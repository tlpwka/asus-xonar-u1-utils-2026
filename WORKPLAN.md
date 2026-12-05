# Work plan

Ordered by what hurts most. Nothing here is started work. Every item below has an issue
that holds the detail; this list only orders them and records what is done.

- [ ] 1. Tray icon in Rust instead of Python 3 (no python3-gi / GTK3 / XApp) - section 1
- [ ] 2. Package the tray icon as an AppImage (privileged half stays on the host) - section 2
- [ ] 3a. Decide `xonarctl`: keep it disabled, then harden the socket or delete it - issue #8
- [ ] 3b. Drop the old `make install` path (`RUN+=` rule, `/etc/pm/sleep.d`) - issue #6
- [ ] 4. Clean exit path: signal handler, `UI_DEV_DESTROY`, close the fds - issue #5
- [ ] 5. Accept custom keymap from a config file, fall back to media keys - issue #7

Items 4 and 5 are lines 1 and 3 of `TODO`. Line 2 ("Make it compliant with udev-systemd")
is the same remaining work as 3b, so it is tracked by issue #6 alone: the runtime setup is
already systemd-compliant through `xonard-helper.sh` (`TAG+="systemd"`, a `Type=forking`
template unit, `modules-load.d` for uinput, a `system-sleep` hook), and only the Makefile's
old rule and pm-utils script are left.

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

Both lines of this section are now issues rather than notes kept here: `xonarctl` is
issue #8 (it stays dead while `ENABLE_CTL` is 0; issue #3's build failure was fixed by
keeping a stub `main()`), and the old `make install` path is issue #6.
