//! What the tray needs to know: is the U1 plugged in, is the daemon running,
//! is the service installed, is the icon set to start at login.

use std::env;
use std::fs;
use std::path::{Path, PathBuf};

pub const BIN: &str = "/usr/local/bin/xonar-tray";
pub const UNIT: &str = "/etc/systemd/system/xonard@.service";
pub const RULE: &str = "/etc/udev/rules.d/16-asus-xonar-u1.rules";
pub const MODS: &str = "/etc/modules-load.d/xonard-uinput.conf";
pub const SLEEP: &str = "/usr/lib/systemd/system-sleep/xonard-resume";

const HID_ID: &str = "0003:00000B05:00001743";

#[derive(Default, Clone)]
pub struct Status {
    pub node: Option<String>,
    pub running: bool,
    pub installed: bool,
    pub login: bool,
    pub busy: bool,
}

impl Status {
    pub fn probe() -> Status {
        Status {
            node: find_node(),
            running: daemon_running(),
            installed: installed(),
            login: login_enabled(),
            busy: false,
        }
    }
}

/// The hidraw node (e.g. "hidraw1") of the Xonar U1, if it is plugged in.
pub fn find_node() -> Option<String> {
    let wanted = format!("HID_ID={}", HID_ID);
    let mut names: Vec<String> = fs::read_dir("/sys/class/hidraw")
        .ok()?
        .filter_map(|e| e.ok())
        .map(|e| e.file_name().to_string_lossy().into_owned())
        .filter(|n| n.starts_with("hidraw"))
        .collect();
    names.sort();
    for name in names {
        let path = format!("/sys/class/hidraw/{}/device/uevent", name);
        if let Ok(text) = fs::read_to_string(&path) {
            if text.lines().any(|l| l.trim().eq_ignore_ascii_case(&wanted)) {
                return Some(name);
            }
        }
    }
    None
}

/// True if our daemon (`xonar-tray daemon ...`) or the old C `xonard` is running.
pub fn daemon_running() -> bool {
    let entries = match fs::read_dir("/proc") {
        Ok(e) => e,
        Err(_) => return false,
    };
    for entry in entries.filter_map(|e| e.ok()) {
        let name = entry.file_name();
        let name = name.to_string_lossy();
        if !name.bytes().all(|b| b.is_ascii_digit()) {
            continue;
        }
        let raw = match fs::read(format!("/proc/{}/cmdline", name)) {
            Ok(r) => r,
            Err(_) => continue,
        };
        let mut parts = raw.split(|b| *b == 0);
        let arg0 = match parts.next() {
            Some(a) => String::from_utf8_lossy(a).into_owned(),
            None => continue,
        };
        let base = arg0.rsplit('/').next().unwrap_or("").to_string();
        if base == "xonard" {
            return true;
        }
        if base == "xonar-tray" {
            if let Some(arg1) = parts.next() {
                if arg1 == &b"daemon"[..] {
                    return true;
                }
            }
        }
    }
    false
}

pub fn installed() -> bool {
    Path::new(UNIT).is_file() && Path::new(RULE).is_file() && Path::new(BIN).is_file()
}

// ---- "show this icon at login" ---------------------------------------------
fn config_dir() -> Option<PathBuf> {
    if let Some(x) = env::var_os("XDG_CONFIG_HOME") {
        if !x.is_empty() {
            return Some(PathBuf::from(x));
        }
    }
    env::var_os("HOME").map(|h| PathBuf::from(h).join(".config"))
}

pub fn cache_dir() -> Option<PathBuf> {
    if let Some(x) = env::var_os("XDG_CACHE_HOME") {
        if !x.is_empty() {
            return Some(PathBuf::from(x).join("xonar-tray"));
        }
    }
    env::var_os("HOME").map(|h| PathBuf::from(h).join(".cache").join("xonar-tray"))
}

fn login_path() -> Option<PathBuf> {
    config_dir().map(|d| d.join("autostart").join("xonar-tray.desktop"))
}

pub fn login_enabled() -> bool {
    login_path().map(|p| p.is_file()).unwrap_or(false)
}

/// Path to start the tray from: the AppImage file if we run from one, else this binary.
fn own_command() -> Option<PathBuf> {
    if let Some(a) = env::var_os("APPIMAGE") {
        if !a.is_empty() {
            return Some(PathBuf::from(a));
        }
    }
    env::current_exe().ok()
}

pub fn set_login(enable: bool) -> Result<(), String> {
    let path = login_path().ok_or("cannot find the config directory (HOME is not set)")?;
    if enable {
        let exe = own_command().ok_or("cannot find the path of this program")?;
        if let Some(dir) = path.parent() {
            fs::create_dir_all(dir).map_err(|e| format!("creating {}: {}", dir.display(), e))?;
        }
        let text = format!(
            "[Desktop Entry]\nType=Application\nName=Xonar U1 tray\n\
             Comment=Panel icon for the Xonar U1 knob daemon\n\
             Exec=\"{}\"\nX-GNOME-Autostart-enabled=true\n",
            exe.display()
        );
        fs::write(&path, text).map_err(|e| format!("writing {}: {}", path.display(), e))
    } else {
        match fs::remove_file(&path) {
            Ok(()) => Ok(()),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(()),
            Err(e) => Err(format!("removing {}: {}", path.display(), e)),
        }
    }
}
