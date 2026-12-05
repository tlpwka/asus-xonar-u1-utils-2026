//! Runs as root (the tray starts it through pkexec): installs or removes the
//! systemd service + udev rule that start the daemon whenever the U1 appears.

use std::fs;
use std::os::unix::fs::PermissionsExt;
use std::path::Path;
use std::process::Command;

use crate::status::{find_node, BIN, MODS, RULE, SLEEP, UNIT};

const UNIT_TEXT: &str = "[Unit]
Description=Asus Xonar U1 knob daemon (%I)
BindsTo=dev-%i.device
After=dev-%i.device

[Service]
Type=simple
SyslogIdentifier=xonard
ExecStartPre=-/sbin/modprobe uinput
ExecStart=/usr/local/bin/xonar-tray daemon /dev/%I
";

const RULE_TEXT: &str = r#"# Start the knob daemon for the Asus Xonar U1 (0b05:1743) when its HID interface appears.
ACTION=="add", SUBSYSTEM=="hidraw", ATTRS{idVendor}=="0b05", ATTRS{idProduct}=="1743", TAG+="systemd", ENV{SYSTEMD_WANTS}+="xonard@%k.service"
"#;

const SLEEP_TEXT: &str = "#!/bin/sh
# After suspend/hibernate, re-send the configuration to the Xonar U1.
[ \"$1\" = post ] && systemctl try-restart 'xonard@*.service'
exit 0
";

pub fn run(args: &[String]) -> Result<(), String> {
    match args.first().map(String::as_str) {
        Some("install") => install(),
        Some("uninstall") => uninstall(),
        _ => Err("usage: xonar-tray helper install|uninstall".to_string()),
    }
}

fn require_root() -> Result<(), String> {
    if unsafe { libc::geteuid() } != 0 {
        return Err("this needs administrator rights (it is started through pkexec)".to_string());
    }
    Ok(())
}

fn write_file(path: &str, text: &str, mode: u32) -> Result<(), String> {
    if let Some(dir) = Path::new(path).parent() {
        fs::create_dir_all(dir).map_err(|e| format!("creating {}: {}", dir.display(), e))?;
    }
    fs::write(path, text).map_err(|e| format!("writing {}: {}", path, e))?;
    fs::set_permissions(path, fs::Permissions::from_mode(mode))
        .map_err(|e| format!("setting permissions of {}: {}", path, e))
}

/// Run a command; problems are only reported, not fatal.
fn best_effort(prog: &str, args: &[&str]) {
    match Command::new(prog).args(args).status() {
        Ok(s) if s.success() => {}
        Ok(s) => eprintln!("{} {}: {}", prog, args.join(" "), s),
        Err(e) => eprintln!("{}: {}", prog, e),
    }
}

fn install() -> Result<(), String> {
    require_root()?;
    let me = std::env::current_exe().map_err(|e| format!("cannot find this program: {}", e))?;

    if me.as_path() != Path::new(BIN) {
        if let Some(dir) = Path::new(BIN).parent() {
            fs::create_dir_all(dir).map_err(|e| format!("creating {}: {}", dir.display(), e))?;
        }
        // Copy next to the target and rename, so a running daemon is not disturbed.
        let tmp = format!("{}.new", BIN);
        fs::copy(&me, &tmp).map_err(|e| format!("copying {} to {}: {}", me.display(), tmp, e))?;
        fs::set_permissions(&tmp, fs::Permissions::from_mode(0o755))
            .map_err(|e| format!("setting permissions of {}: {}", tmp, e))?;
        fs::rename(&tmp, BIN).map_err(|e| format!("installing {}: {}", BIN, e))?;
    }

    write_file(UNIT, UNIT_TEXT, 0o644)?;
    write_file(RULE, RULE_TEXT, 0o644)?;
    write_file(MODS, "uinput\n", 0o644)?;
    write_file(SLEEP, SLEEP_TEXT, 0o755)?;

    best_effort("systemctl", &["daemon-reload"]);
    best_effort("udevadm", &["control", "--reload"]);
    best_effort("modprobe", &["uinput"]);
    // A hand-started old C xonard would give double key events next to the service.
    best_effort("pkill", &["-x", "xonard"]);

    if let Some(node) = find_node() {
        let unit = format!("xonard@{}.service", node);
        let status = Command::new("systemctl")
            .args(["restart", unit.as_str()])
            .status()
            .map_err(|e| format!("systemctl: {}", e))?;
        if !status.success() {
            return Err(format!("could not start {} ({})", unit, status));
        }
    }
    Ok(())
}

fn uninstall() -> Result<(), String> {
    require_root()?;
    best_effort("systemctl", &["stop", "xonard@*.service"]);
    best_effort("pkill", &["-x", "xonard"]);
    for path in [UNIT, RULE, MODS, SLEEP, BIN] {
        match fs::remove_file(path) {
            Ok(()) => {}
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => {}
            Err(e) => eprintln!("removing {}: {}", path, e),
        }
    }
    best_effort("systemctl", &["daemon-reload"]);
    best_effort("udevadm", &["control", "--reload"]);
    Ok(())
}
