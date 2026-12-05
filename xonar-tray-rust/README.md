# xonar-tray

Panel icon, knob daemon and installer for the Asus Xonar U1, in one Rust binary.

* `xonar-tray` - the tray icon (what you normally run)
* `xonar-tray daemon /dev/hidrawN` - the knob daemon, a port of `xonard` (run by systemd)
* `xonar-tray helper install|uninstall` - the root part, started by the tray through `pkexec`

The tray menu shows whether the U1 is connected and the daemon is running, has
Start / Stop / Restart, "Start xonard automatically" (installs the service) and
"Show this icon at login".

## Build

```
sudo apt install build-essential pkg-config libdbus-1-dev
curl --proto '=https' --tlsv1.2 -sSf https://sh.rustup.rs | sh     # if you have no recent Rust
cargo build --release
cargo test                      # decoder logic + ioctl numbers
./target/release/xonar-tray
```

## AppImage

Download `appimagetool` from https://github.com/AppImage/appimagetool/releases,
make it executable, put it in your PATH, then:

```
./build-appimage.sh
./XonarTray-x86_64.AppImage
```

The AppImage needs `libdbus-1` on the host (every desktop has it) and `libfuse2`
to start. Build it on the oldest system you want to support (glibc is the limit).

Using it: run the AppImage, click the knob icon, tick "Start xonard automatically"
(it copies the program to `/usr/local/bin/xonar-tray`, so the service does not
depend on the AppImage file), then tick "Show this icon at login". The login entry
points at the AppImage file, so do not move it afterwards (untick and tick again if you do).

## What the install adds (and unticking removes)

    /usr/local/bin/xonar-tray
    /etc/systemd/system/xonard@.service
    /etc/udev/rules.d/16-asus-xonar-u1.rules
    /etc/modules-load.d/xonard-uinput.conf
    /usr/lib/systemd/system-sleep/xonard-resume

Logs: `sudo journalctl -t xonard -f`   Status: `systemctl status 'xonard@*'`

## License

The knob protocol and decoding come from `xonard` by Alessandro Pignotti
(GPL-3.0-or-later). This port is under the same licence.
