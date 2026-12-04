#!/bin/sh
# xonard-helper.sh - privileged helper for xonard-tray (run through pkexec).
#
#   install /path/to/xonard   copy the daemon to /usr/local/bin and set it up to
#                             start automatically whenever the Xonar U1 is plugged in
#   uninstall                 remove all of that again
#   start | stop | restart    control the running daemon (needs the install above)
#
# Everything it touches is listed in the variables below.
set -eu

PREFIX="${XONARD_PREFIX:-}"          # only used for testing; pkexec clears the environment
BIN="$PREFIX/usr/local/bin/xonard"
UNIT="$PREFIX/etc/systemd/system/xonard@.service"
RULE="$PREFIX/etc/udev/rules.d/16-asus-xonar-u1.rules"
MODS="$PREFIX/etc/modules-load.d/xonard-uinput.conf"
SLEEP="$PREFIX/usr/lib/systemd/system-sleep/xonard-resume"
HID_ID="0003:00000B05:00001743"

# Run a system command (skipped when testing with a fake prefix).
ctl() { [ -n "$PREFIX" ] || "$@"; }

# Print the hidraw node (e.g. hidraw1) of the Xonar U1, or nothing.
find_node() {
    for u in /sys/class/hidraw/hidraw*/device/uevent; do
        [ -e "$u" ] || continue
        if grep -qi "^HID_ID=$HID_ID\$" "$u"; then
            basename "$(dirname "$(dirname "$u")")"
            return 0
        fi
    done
    return 0
}

installed() { [ -f "$UNIT" ] && [ -f "$RULE" ] && [ -x "$BIN" ]; }

cmd="${1:-}"
case "$cmd" in
install)
    src="${2:-}"
    [ -n "$src" ] && [ -f "$src" ] && [ -x "$src" ] || { echo "install: need the path of the built xonard binary" >&2; exit 2; }
    mkdir -p "$(dirname "$BIN")" "$(dirname "$UNIT")" "$(dirname "$RULE")" "$(dirname "$MODS")" "$(dirname "$SLEEP")"
    install -m 755 "$src" "$BIN"

    cat > "$UNIT" <<'UNITEOF'
[Unit]
Description=Asus Xonar U1 knob daemon (%I)
BindsTo=dev-%i.device
After=dev-%i.device

[Service]
Type=forking
ExecStartPre=-/sbin/modprobe uinput
ExecStart=/usr/local/bin/xonard /dev/%I
UNITEOF

    cat > "$RULE" <<'RULEEOF'
# Start xonard for the Asus Xonar U1 (0b05:1743) when its HID interface appears.
ACTION=="add", SUBSYSTEM=="hidraw", ATTRS{idVendor}=="0b05", ATTRS{idProduct}=="1743", TAG+="systemd", ENV{SYSTEMD_WANTS}+="xonard@%k.service"
RULEEOF

    echo uinput > "$MODS"

    cat > "$SLEEP" <<'SLEEPEOF'
#!/bin/sh
# After suspend/hibernate, re-send the configuration to the Xonar U1 if xonard is running.
[ "$1" = post ] && systemctl try-restart 'xonard@*.service'
exit 0
SLEEPEOF
    chmod 755 "$SLEEP"

    ctl systemctl daemon-reload
    ctl udevadm control --reload
    ctl modprobe uinput || true
    # A hand-started xonard would give double key events next to the service.
    ctl killall -q xonard || true
    node="$(find_node)"
    [ -z "$node" ] || ctl systemctl start "xonard@$node.service"
    ;;

uninstall)
    ctl systemctl stop 'xonard@*.service' || true
    ctl killall -q xonard || true
    rm -f "$UNIT" "$RULE" "$MODS" "$SLEEP" "$BIN"
    ctl systemctl daemon-reload
    ctl udevadm control --reload
    ;;

start|stop|restart)
    installed || { echo "$cmd: xonard is not installed (enable autostart first)" >&2; exit 2; }
    node="$(find_node)"
    [ -n "$node" ] || { echo "$cmd: Xonar U1 not found" >&2; exit 3; }
    case "$cmd" in
        start|restart) ctl killall -q xonard || true ;;   # no duplicate daemons
    esac
    case "$cmd" in
        start)   ctl systemctl start   "xonard@$node.service" ;;
        stop)    ctl systemctl stop    "xonard@$node.service" ;;
        restart) ctl systemctl restart "xonard@$node.service" ;;
    esac
    ;;

*)
    echo "usage: $0 install BIN | uninstall | start | stop | restart" >&2
    exit 1
    ;;
esac
