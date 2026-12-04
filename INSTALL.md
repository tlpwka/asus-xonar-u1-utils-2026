Xonar U1 install
================

Two ways in: build `xonard` yourself (recommended) or download a release file.
Both need Linux with the `hidraw` and `uinput` kernel modules; the audio itself is
handled by `snd-usb-audio`, which needs nothing from this repository.

## Option A - build it yourself (recommended)

    gcc -Wall -o xonard xonard.c        # just the daemon
    make                                # or via Makefile: daemon + xonarctl
    make custom                         # knob sends spare keystrokes instead of media keys

Nothing outside libc and the kernel headers is required. Warnings from a recent gcc
are expected; errors are not.

Test it before installing anything (the node number can differ, check `ls /dev/hidraw*`):

    sudo ./xonard /dev/hidraw0

`xonard` takes one argument, the hidraw node. It opens that node, reads the
vendor/product ID and exits unless it is `0b05:1743`, so it will not touch your
keyboards or any other HID device - that check happens before anything is written.
It then sends three configuration reports (knob interrupts on, LED behaviour and
blink timings) and forwards the knob as `KEY_VOLUMEUP` / `KEY_VOLUMEDOWN` /
`KEY_MUTE` through uinput. The byte meanings are reverse engineered, not official:
read `LICENSE` before use.

### Do not run `sudo make install`

That target is out of date. It copies a `RUN+=` udev rule - systemd-udevd kills
processes started that way once the event finishes - and installs a sleep script
into `/etc/pm/sleep.d/`, which only pm-utils reads. Use the autostart switch below,
or write your own unit.

## Option B - download a release file

If this repository publishes a release for your architecture, take the binary from
its Releases page and make it executable:

    chmod +x ./xonard

Then continue with "Test it" above. Prefer option A when no release matches your
machine; building takes seconds.

## Start automatically (asks for your password once)

  1. Put the built `xonard` binary next to `xonard-tray.py`.
  2. Start the icon: `python3 xonard-tray.py`
  3. Click the icon and tick "Start xonard automatically". This installs:
        /usr/local/bin/xonard
        /etc/systemd/system/xonard@.service
        /etc/udev/rules.d/16-asus-xonar-u1.rules
        /etc/modules-load.d/xonard-uinput.conf
        /usr/lib/systemd/system-sleep/xonard-resume
  4. Tick "Show this icon at login" (writes `~/.config/autostart/xonard-tray.desktop`).

Untick "Start xonard automatically" to remove everything listed in step 3.

Do not keep a hand-started xonard running next to the service: the helper stops any
manual instance first, to avoid double key events.

Needs: python3-gi, gir1.2-gtk-3.0, gir1.2-xapp-1.0 (Linux Mint has them), pkexec.
A Rust tray icon and AppImage packaging are tracked in `WORKPLAN.md`.

## Notes

- The device number can differ: `ls /dev/hidraw*`.
- `xonarctl` does nothing in this tree. `ENABLE_CTL` is 0 in `xonar.h`, so the daemon
  opens no control socket and the utility has nothing to talk to. That is deliberate:
  the socket used to be `/run/xonard.sock` with mode 0666, world writable, accepting an
  arbitrary command byte straight to the device.
