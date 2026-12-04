
Xonar U1 tray icon
==================
# Installation instruction

Files
  xonard-tray.py      the panel icon (Python + GTK)
  xonard-helper.sh    root helper, started by the icon through pkexec
  xonar-active.svg / xonar-inactive.svg   panel icons

Setup (once)
  1. Put your built xonard binary in this folder (next to xonard-tray.py).
        gcc -Wall -o xonard xonard.c      # from the patched xonard.c
  2. Start the icon:
        python3 xonard-tray.py
  3. Click the icon and tick "Start xonard automatically".
     Confirm the dialog and enter your password once. This installs:
        /usr/local/bin/xonard
        /etc/systemd/system/xonard@.service
        /etc/udev/rules.d/16-asus-xonar-u1.rules
        /etc/modules-load.d/xonard-uinput.conf
        /usr/lib/systemd/system-sleep/xonard-resume
  4. Tick "Show this icon at login" so the icon appears after every login.
     (It writes ~/.config/autostart/xonard-tray.desktop.)

Untick "Start xonard automatically" to remove everything listed in step 3.

Do not keep a hand-started xonard running next to the service: the helper
stops any manual xonard before it starts the service, to avoid double keys.

Needs: python3-gi, gir1.2-gtk-3.0, gir1.2-xapp-1.0 (Linux Mint has them), pkexec.
