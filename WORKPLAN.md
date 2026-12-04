# Work plan

Ordered by what hurts most. Nothing here is started work.

- [ ] 1. Tray icon in Rust instead of Python 3 (no python3-gi / GTK3 / XApp)
- [ ] 2. Package the tray icon as an AppImage (privileged half stays on the host)
- [ ] 3a. Decide `xonarctl`: fix the socket permissions or delete it
- [ ] 3b. Drop the old `make install` path (`RUN+=` rule, `/etc/pm/sleep.d`)

## 1. Tray icon in Rust instead of Python 3

`xonard-tray.py` needs `python3-gi`, `gir1.2-gtk-3.0` and `gir1.2-xapp-1.0`. On a
plain GNOME or KDE install that is three packages to explain, and the XApp binding
is Linux Mint specific (the script already falls back to the deprecated
`Gtk.StatusIcon`, which most modern panels do not draw at all).

Target: one binary next to `xonard`, no interpreter, no GObject introspection
typelibs.

- Framework: a Rust tray icon on top of the `org.kde.StatusNotifierWatcher` D-Bus
  spec (`libapp`-style, or `tray-icon` + `muda`), so neither GTK nor XApp.
- Same behaviour as today: connected/running status, start/stop/restart, the two
  checkboxes, icons from `xonar-active.svg` / `xonar-inactive.svg`.
- Keep calling `xonard-helper.sh` through `pkexec`, so the privilege boundary does
  not move. A Rust tray icon must not gain root by itself.
- Ship a `.desktop` file for "show this icon at login" instead of generating one,
  and install it to `~/.config/autostart/`.
- Exit criteria: works on Linux Mint (XApp present) and on stock GNOME without any
  extra package; `cargo build --release` produces a binary under 5 MB stripped.

## 2. Packaging as an AppImage

Today "install" means root, a udev rule and a systemd unit, which is exactly what
an AppImage cannot carry. Split the two halves before packaging:

- The **unprivileged** half (the tray icon) goes into the AppImage: no root, no
  system files.
- The **privileged** half (`xonard`, service, udev rule, `uinput` module) stays on
  the host and is installed by `pkexec xonard-helper.sh install`. The AppImage
  ships a copy of the helper and passes its own path to pkexec; note that pkexec
  resolves polkit policies from the host only, so either add a policy file or call
  `pkexec sh -c` with an absolute path.
- Build: `appimage-builder` or `linuxdeploy`, one recipe per arch, output attached
  to the release. Keep glibc as the only bundled runtime library.
- Exit criteria: `./xonar-tray-*.AppImage` shows the icon on a distro it was not
  built on, and its "start automatically" checkbox still installs the service.

## 3. Deferred

- `xonarctl` is dead while `ENABLE_CTL` is 0 (see INSTALL.md). Either fix the socket
  permissions (`/run/xonard.sock` was mode 0666 and accepted an arbitrary command
  byte) or delete it.
- The old `make install` path (`RUN+=` udev rule, `/etc/pm/sleep.d`) is still in the
  Makefile. Remove it once nobody needs pm-utils.

## Status of TODO (checked against the sources, not run on hardware)

1. *Create some cleaning function (exit)* - **not done**. `main()` ends in a bare
   `while(1)` with no exit path: no signal handler (`signal.h` is included and
   unused), no `UI_DEV_DESTROY`, no `close()`, and `destroyIPC()` is defined but
   never called. Killing the daemon leaves the uinput device alive until it is
   reaped.
2. *Make it compliant with udev-systemd* - **done for the runtime setup, not for the
   Makefile**. `xonard-helper.sh` installs a rule using `TAG+="systemd"` and
   `ENV{SYSTEMD_WANTS}+="xonard@%k.service"`, a template unit (`Type=forking`, which
   matches xonard's own daemonizing), `modules-load.d` for uinput, and a
   `systemd/system-sleep` hook that restarts the service after suspend. The Makefile
   still installs the old `RUN+=` rule and the pm-utils script under
   `/etc/pm/sleep.d/`.
3. *Accept custom keymap from config file* - **not done**. Keycodes are compile-time
   only: `CUSTOM_KEYBIND` in `xonar.h` swaps the media keys for
   `KEY_KATAKANA`/`KEY_HIRAGANA`/`KEY_KATAKANAHIRAGANA`. No source file opens or
   parses a config, so there is nothing to fall back from.
