#!/usr/bin/env python3
"""xonard-tray - panel icon to manage the xonard daemon for the Asus Xonar U1.

* shows whether the U1 is connected and xonard is running
* start / stop / restart xonard
* switch "start xonard automatically" on or off (installs/removes a systemd
  service + udev rule through xonard-helper.sh, with a password prompt)
* switch "show this icon at login" on or off

Needs: python3-gi, gir1.2-gtk-3.0, gir1.2-xapp-1.0 (Linux Mint has them),
pkexec, and the built `xonard` binary next to this script.
"""
import glob
import os
import subprocess
import sys

import gi

gi.require_version("Gtk", "3.0")
from gi.repository import Gio, GLib, Gtk  # noqa: E402

try:
    gi.require_version("XApp", "1.0")
    from gi.repository import XApp  # noqa: E402
    HAVE_XAPP = True
except (ValueError, ImportError):
    HAVE_XAPP = False

HERE = os.path.dirname(os.path.abspath(__file__))
HELPER = os.path.join(HERE, "xonard-helper.sh")
LOCAL_BIN = os.path.join(HERE, "xonard")
ICON_ON = os.path.join(HERE, "xonar-active.svg")
ICON_OFF = os.path.join(HERE, "xonar-inactive.svg")

HID_ID = "0003:00000B05:00001743"
SYS_BIN = "/usr/local/bin/xonard"
SYS_UNIT = "/etc/systemd/system/xonard@.service"
SYS_RULE = "/etc/udev/rules.d/16-asus-xonar-u1.rules"
AUTOSTART = os.path.expanduser("~/.config/autostart/xonard-tray.desktop")

AUTOSTART_TEXT = """[Desktop Entry]
Type=Application
Name=Xonar U1 tray
Comment=Panel icon for the xonard knob daemon
Exec=python3 {script}
Icon={icon}
X-GNOME-Autostart-enabled=true
"""


# ---------------------------------------------------------------- status ---
def find_node():
    """Return the hidraw node name (e.g. 'hidraw1') of the Xonar U1, or None."""
    for uevent in sorted(glob.glob("/sys/class/hidraw/hidraw*/device/uevent")):
        try:
            with open(uevent) as f:
                if any(line.strip().upper() == "HID_ID=" + HID_ID for line in f):
                    return uevent.split("/")[4]
        except OSError:
            continue
    return None


def daemon_running():
    return subprocess.run(["pgrep", "-x", "xonard"],
                          stdout=subprocess.DEVNULL).returncode == 0


def autostart_installed():
    return (os.path.isfile(SYS_UNIT) and os.path.isfile(SYS_RULE)
            and os.access(SYS_BIN, os.X_OK))


def tray_autostart_enabled():
    return os.path.isfile(AUTOSTART)


def set_tray_autostart(enable):
    if enable:
        os.makedirs(os.path.dirname(AUTOSTART), exist_ok=True)
        with open(AUTOSTART, "w") as f:
            f.write(AUTOSTART_TEXT.format(script=os.path.abspath(__file__),
                                          icon=ICON_ON))
    else:
        try:
            os.remove(AUTOSTART)
        except FileNotFoundError:
            pass


# ------------------------------------------------------------------- app ---
class TrayApp(Gtk.Application):
    def __init__(self):
        super().__init__(application_id="local.xonard.tray")
        self.icon = None
        self.busy = False
        self._updating = False

    # -- setup
    def do_activate(self):
        if self.icon is not None:      # second launch: already running
            return
        if not os.access(HELPER, os.X_OK):
            try:
                os.chmod(HELPER, 0o755)
            except OSError:
                pass
        self.build_menu()
        if HAVE_XAPP:
            self.icon = XApp.StatusIcon()
            self.icon.set_name("xonard-tray")
            self.icon.set_primary_menu(self.menu)
            self.icon.set_secondary_menu(self.menu)
            self.icon.set_visible(True)
        else:                           # other desktops: classic tray icon
            self.icon = Gtk.StatusIcon()
            self.icon.connect("popup-menu", self._popup_legacy)
            self.icon.connect("activate", self._popup_legacy, 1, 0)
        self.hold()                     # keep running without a window
        self.refresh()
        GLib.timeout_add_seconds(2, self.refresh)

    def _popup_legacy(self, icon, button, time):
        self.menu.popup(None, None, Gtk.StatusIcon.position_menu, icon, button, time)

    def build_menu(self):
        m = self.menu = Gtk.Menu()

        self.item_dev = Gtk.MenuItem(label="")
        self.item_dev.set_sensitive(False)
        self.item_run = Gtk.MenuItem(label="")
        self.item_run.set_sensitive(False)
        m.append(self.item_dev)
        m.append(self.item_run)
        m.append(Gtk.SeparatorMenuItem())

        self.item_start = Gtk.MenuItem(label="Start xonard")
        self.item_start.connect("activate", lambda _w: self.helper(["start"]))
        self.item_stop = Gtk.MenuItem(label="Stop xonard")
        self.item_stop.connect("activate", lambda _w: self.helper(["stop"]))
        self.item_restart = Gtk.MenuItem(label="Restart xonard")
        self.item_restart.connect("activate", lambda _w: self.helper(["restart"]))
        for it in (self.item_start, self.item_stop, self.item_restart):
            m.append(it)
        m.append(Gtk.SeparatorMenuItem())

        self.item_auto = Gtk.CheckMenuItem(label="Start xonard automatically")
        self.item_auto.connect("toggled", self.on_toggle_auto)
        self.item_login = Gtk.CheckMenuItem(label="Show this icon at login")
        self.item_login.connect("toggled", self.on_toggle_login)
        m.append(self.item_auto)
        m.append(self.item_login)
        m.append(Gtk.SeparatorMenuItem())

        quit_item = Gtk.MenuItem(label="Quit tray icon")
        quit_item.connect("activate", lambda _w: self.quit())
        m.append(quit_item)
        m.show_all()

    # -- refresh
    def refresh(self):
        node = find_node()
        running = daemon_running()
        installed = autostart_installed()

        self.item_dev.set_label("Xonar U1: connected (%s)" % node if node
                                else "Xonar U1: not connected")
        self.item_run.set_label("xonard: running" if running else "xonard: not running")

        can_control = installed and node is not None and not self.busy
        self.item_start.set_sensitive(can_control and not running)
        self.item_stop.set_sensitive(can_control and running)
        self.item_restart.set_sensitive(can_control)

        self._updating = True
        self.item_auto.set_active(installed)
        self.item_auto.set_sensitive(not self.busy)
        self.item_login.set_active(tray_autostart_enabled())
        self._updating = False

        tip = ("Xonar U1 knob: active" if running
               else "Xonar U1 knob: inactive" if node
               else "Xonar U1 not connected")
        icon_path = ICON_ON if running else ICON_OFF
        if HAVE_XAPP:
            self.icon.set_icon_name(icon_path)
            self.icon.set_tooltip_text(tip)
        else:
            self.icon.set_from_file(icon_path)
            self.icon.set_tooltip_text(tip)
        return True                      # keep the timer running

    # -- actions
    def helper(self, args):
        """Run xonard-helper.sh as root via pkexec, without blocking the UI."""
        if self.busy:
            return
        try:
            proc = subprocess.Popen(["pkexec", HELPER] + args,
                                    stderr=subprocess.PIPE, text=True)
        except OSError as e:
            self.message("Could not run pkexec: %s" % e, Gtk.MessageType.ERROR)
            return
        self.busy = True
        self.refresh()
        GLib.child_watch_add(GLib.PRIORITY_DEFAULT, proc.pid, self._helper_done, proc)

    def _helper_done(self, _pid, status, proc):
        err = ""
        if proc.stderr:
            err = proc.stderr.read().strip()
            proc.stderr.close()
        self.busy = False
        code = os.waitstatus_to_exitcode(status)
        # 126 / 127 = authentication dialog cancelled or refused: stay silent
        if code not in (0, 126, 127) and err:
            self.message(err, Gtk.MessageType.ERROR)
        self.refresh()

    def on_toggle_auto(self, item):
        if self._updating:
            return
        want = item.get_active()
        # Undo the visual flip; refresh() sets the real state when the helper ends.
        self._updating = True
        item.set_active(not want)
        self._updating = False
        if want:
            binary = LOCAL_BIN if os.access(LOCAL_BIN, os.X_OK) else (
                SYS_BIN if os.access(SYS_BIN, os.X_OK) else None)
            if binary is None:
                self.message("The xonard program was not found next to this script.\n\n"
                             "Build it first:\n  gcc -Wall -o xonard xonard.c\n"
                             "and copy it into:\n  %s" % HERE, Gtk.MessageType.ERROR)
                return
            if not self.confirm(
                    "Install xonard for automatic start?\n\n"
                    "As administrator this will:\n"
                    " - copy %s to /usr/local/bin/xonard\n"
                    " - add a systemd service and a udev rule so that xonard\n"
                    "   starts whenever the Xonar U1 is plugged in\n"
                    " - load the 'uinput' kernel module at boot\n"
                    " - restart xonard after suspend/hibernate" % binary):
                return
            self.helper(["install", binary])
        else:
            self.helper(["uninstall"])

    def on_toggle_login(self, item):
        if self._updating:
            return
        try:
            set_tray_autostart(item.get_active())
        except OSError as e:
            self.message("Could not change login startup: %s" % e, Gtk.MessageType.ERROR)
        self.refresh()

    # -- dialogs
    def message(self, text, kind=Gtk.MessageType.INFO):
        d = Gtk.MessageDialog(message_type=kind, buttons=Gtk.ButtonsType.OK, text=text)
        d.set_title("Xonar U1 tray")
        d.run()
        d.destroy()

    def confirm(self, text):
        d = Gtk.MessageDialog(message_type=Gtk.MessageType.QUESTION,
                              buttons=Gtk.ButtonsType.OK_CANCEL, text=text)
        d.set_title("Xonar U1 tray")
        ok = d.run() == Gtk.ResponseType.OK
        d.destroy()
        return ok


if __name__ == "__main__":
    sys.exit(TrayApp().run(sys.argv))
