//! The panel icon (StatusNotifierItem through the `ksni` crate) and its menu.

use std::fs;
use std::os::unix::fs::PermissionsExt;
use std::process::Command;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{channel, RecvTimeoutError, Sender};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use ksni::menu::{CheckmarkItem, StandardItem};
use ksni::{MenuItem, Tray, TrayService};

use crate::icon;
use crate::status::{cache_dir, find_node, set_login, Status, BIN};

pub enum Action {
    Start,
    Stop,
    Restart,
    SetInstalled(bool),
    SetLogin(bool),
    Refresh,
}

struct XonarTray {
    st: Status,
    tx: Mutex<Sender<Action>>,
}

impl XonarTray {
    fn send(&self, action: Action) {
        if let Ok(tx) = self.tx.lock() {
            let _ = tx.send(action);
        }
    }
}

impl Tray for XonarTray {
    fn id(&self) -> String {
        "xonar-tray".to_string()
    }

    fn title(&self) -> String {
        if self.st.running {
            "Xonar U1 knob: active".to_string()
        } else if self.st.node.is_some() {
            "Xonar U1 knob: inactive".to_string()
        } else {
            "Xonar U1 not connected".to_string()
        }
    }

    // Empty name: the panel uses the pixmap below.
    fn icon_name(&self) -> String {
        String::new()
    }

    fn icon_pixmap(&self) -> Vec<ksni::Icon> {
        vec![icon::render(self.st.running)]
    }

    fn menu(&self) -> Vec<MenuItem<Self>> {
        let st = &self.st;
        let can_control = st.installed && st.node.is_some() && !st.busy;
        let device_label = match &st.node {
            Some(n) => format!("Xonar U1: connected ({})", n),
            None => "Xonar U1: not connected".to_string(),
        };
        let run_label = if st.running {
            "xonard: running"
        } else {
            "xonard: not running"
        };

        vec![
            StandardItem {
                label: device_label,
                enabled: false,
                ..Default::default()
            }
            .into(),
            StandardItem {
                label: run_label.to_string(),
                enabled: false,
                ..Default::default()
            }
            .into(),
            MenuItem::Separator,
            StandardItem {
                label: "Start xonard".to_string(),
                enabled: can_control && !st.running,
                activate: Box::new(|t: &mut Self| t.send(Action::Start)),
                ..Default::default()
            }
            .into(),
            StandardItem {
                label: "Stop xonard".to_string(),
                enabled: can_control && st.running,
                activate: Box::new(|t: &mut Self| t.send(Action::Stop)),
                ..Default::default()
            }
            .into(),
            StandardItem {
                label: "Restart xonard".to_string(),
                enabled: can_control,
                activate: Box::new(|t: &mut Self| t.send(Action::Restart)),
                ..Default::default()
            }
            .into(),
            MenuItem::Separator,
            CheckmarkItem {
                label: "Start xonard automatically".to_string(),
                checked: st.installed,
                enabled: !st.busy,
                activate: Box::new(|t: &mut Self| {
                    let want = !t.st.installed;
                    t.send(Action::SetInstalled(want))
                }),
                ..Default::default()
            }
            .into(),
            CheckmarkItem {
                label: "Show this icon at login".to_string(),
                checked: st.login,
                activate: Box::new(|t: &mut Self| {
                    let want = !t.st.login;
                    t.send(Action::SetLogin(want))
                }),
                ..Default::default()
            }
            .into(),
            MenuItem::Separator,
            StandardItem {
                label: "Quit tray icon".to_string(),
                activate: Box::new(|_t: &mut Self| std::process::exit(0)),
                ..Default::default()
            }
            .into(),
        ]
    }
}

// ---- helpers ----------------------------------------------------------------
fn notify(title: &str, body: &str) {
    eprintln!("xonar-tray: {}: {}", title, body);
    let _ = Command::new("notify-send")
        .args(["-a", "Xonar U1", "-i", "audio-card", title, body])
        .status();
}

/// Ask for confirmation with zenity when it is installed; without it, go ahead
/// (the administrator password prompt is the second safeguard).
fn confirm(text: &str) -> bool {
    match Command::new("zenity")
        .args(["--question", "--title=Xonar U1", "--width=460", "--text", text])
        .status()
    {
        Ok(s) => s.success(),
        Err(_) => true,
    }
}

/// Run a command; the cancelled-password cases of pkexec (126/127) are not errors.
fn run_cmd(prog: &str, args: &[&str]) -> Result<(), String> {
    let out = Command::new(prog)
        .args(args)
        .output()
        .map_err(|e| format!("cannot run {}: {}", prog, e))?;
    if out.status.success() {
        return Ok(());
    }
    match out.status.code() {
        Some(126) | Some(127) if prog == "pkexec" => Ok(()),
        code => {
            let text = String::from_utf8_lossy(&out.stderr).trim().to_string();
            if text.is_empty() {
                Err(format!("{} failed (exit code {:?})", prog, code))
            } else {
                Err(text)
            }
        }
    }
}

fn service_ctl(verb: &str) -> Result<(), String> {
    let node = find_node().ok_or("the Xonar U1 is not connected")?;
    let unit = format!("xonard@{}.service", node);
    run_cmd("pkexec", &["systemctl", verb, unit.as_str()])
}

fn install_flow() -> Result<(), String> {
    if !confirm(
        "Install the Xonar U1 knob service?\n\n\
         As administrator this will:\n\
         - copy this program to /usr/local/bin/xonar-tray\n\
         - add a systemd service and a udev rule that start the knob daemon\n\
         \x20 whenever the Xonar U1 is plugged in\n\
         - load the 'uinput' kernel module at boot\n\
         - restart the daemon after suspend/hibernate",
    ) {
        return Ok(());
    }
    // The program may live inside an AppImage mount that root cannot enter,
    // so hand pkexec a plain copy of it.
    let exe = std::env::current_exe().map_err(|e| format!("cannot find this program: {}", e))?;
    let dir = cache_dir().ok_or("cannot find the cache directory (HOME is not set)")?;
    fs::create_dir_all(&dir).map_err(|e| format!("creating {}: {}", dir.display(), e))?;
    let copy = dir.join("xonar-tray-install");
    let _ = fs::remove_file(&copy);
    fs::copy(&exe, &copy).map_err(|e| format!("copying {}: {}", exe.display(), e))?;
    fs::set_permissions(&copy, fs::Permissions::from_mode(0o755))
        .map_err(|e| format!("setting permissions of {}: {}", copy.display(), e))?;
    let result = run_cmd(
        "pkexec",
        &[copy.to_str().ok_or("unusable path")?, "helper", "install"],
    );
    let _ = fs::remove_file(&copy);
    result
}

fn uninstall_flow() -> Result<(), String> {
    if !confirm("Remove the Xonar U1 knob service?\n\nThe knob will stop working until you install it again.") {
        return Ok(());
    }
    run_cmd("pkexec", &[BIN, "helper", "uninstall"])
}

/// Run something slow (password prompt, systemctl) off the main loop.
fn spawn_worker<F>(busy: &Arc<AtomicBool>, tx: &Sender<Action>, what: &'static str, job: F)
where
    F: FnOnce() -> Result<(), String> + Send + 'static,
{
    if busy.swap(true, Ordering::SeqCst) {
        return;
    }
    let busy = Arc::clone(busy);
    let tx = tx.clone();
    std::thread::spawn(move || {
        if let Err(e) = job() {
            notify(what, &e);
        }
        busy.store(false, Ordering::SeqCst);
        let _ = tx.send(Action::Refresh);
    });
}

fn handle(action: Action, busy: &Arc<AtomicBool>, tx: &Sender<Action>) {
    match action {
        Action::Refresh => {}
        Action::Start => spawn_worker(busy, tx, "Start xonard", || service_ctl("start")),
        Action::Stop => spawn_worker(busy, tx, "Stop xonard", || service_ctl("stop")),
        Action::Restart => spawn_worker(busy, tx, "Restart xonard", || service_ctl("restart")),
        Action::SetInstalled(true) => spawn_worker(busy, tx, "Install xonard", install_flow),
        Action::SetInstalled(false) => spawn_worker(busy, tx, "Remove xonard", uninstall_flow),
        Action::SetLogin(on) => {
            if let Err(e) = set_login(on) {
                notify("Show icon at login", &e);
            }
        }
    }
}

pub fn run() -> Result<(), String> {
    let (tx, rx) = channel::<Action>();
    let busy = Arc::new(AtomicBool::new(false));

    let tray = XonarTray {
        st: Status::probe(),
        tx: Mutex::new(tx.clone()),
    };
    let service = TrayService::new(tray);
    let handle_to_tray = service.handle();
    service.spawn();
    notify(
        "Xonar U1 tray is running",
        "Look for the knob icon in your panel's system tray.",
    );

    loop {
        match rx.recv_timeout(Duration::from_secs(2)) {
            Ok(action) => handle(action, &busy, &tx),
            Err(RecvTimeoutError::Timeout) => {}
            Err(RecvTimeoutError::Disconnected) => return Ok(()),
        }
        let mut st = Status::probe();
        st.busy = busy.load(Ordering::SeqCst);
        handle_to_tray.update(move |t: &mut XonarTray| t.st = st);
    }
}
