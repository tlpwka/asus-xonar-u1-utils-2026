//! xonar-tray: panel icon + knob daemon + installer for the Asus Xonar U1, in one binary.
//!
//!   xonar-tray                      run the tray icon (normal use)
//!   xonar-tray daemon /dev/hidrawN  run the knob daemon (started by systemd, as root)
//!   xonar-tray helper install       install the service (started by the tray via pkexec)
//!   xonar-tray helper uninstall     remove it again

mod daemon;
mod helper;
mod icon;
mod status;
mod tray;

const USAGE: &str = "usage: xonar-tray [daemon /dev/hidrawN | helper install|uninstall | --version]";

fn main() {
    let args: Vec<String> = std::env::args().collect();
    let result: Result<(), String> = match args.get(1).map(String::as_str) {
        None => tray::run(),
        Some("daemon") => match args.get(2) {
            Some(path) => daemon::run(path),
            None => Err(USAGE.to_string()),
        },
        Some("helper") => helper::run(&args[2..]),
        Some("--version") | Some("-V") => {
            println!("xonar-tray {}", env!("CARGO_PKG_VERSION"));
            Ok(())
        }
        Some("--help") | Some("-h") => {
            println!("{}", USAGE);
            Ok(())
        }
        Some(other) => Err(format!("unknown command '{}'\n{}", other, USAGE)),
    };
    if let Err(e) = result {
        eprintln!("xonar-tray: {}", e);
        std::process::exit(1);
    }
}
