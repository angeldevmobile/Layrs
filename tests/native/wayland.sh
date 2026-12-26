#!/bin/bash
here=$(cd "$(dirname "$0")" && pwd)
export HOME=$(mktemp -d) XDG_RUNTIME_DIR=$(mktemp -d) PYTHON=${PYTHON:-python} here
export XDG_CONFIG_HOME=$HOME/.config WLR_BACKENDS=headless WLR_LIBINPUT_NO_DEVICES=1 WLR_RENDERER=pixman LIBSEAT_BACKEND=noop
unset DISPLAY WAYLAND_DISPLAY
mkdir -p "${OUT:=native-out}" && export OUT
cat > "$HOME/sway" <<CONFIG
output HEADLESS-1 resolution 1000x720 scale ${SCALE:-1}
xwayland ${XWAYLAND:-disable}
default_border none
for_window [title=".*"] floating enable
exec bash -c '"$PYTHON" -u "$here/${SCRIPT:-wayland.py}" > "$OUT/log.txt" 2>&1; echo \$? > "$OUT/code"; swaymsg exit'
CONFIG
echo 124 > "$OUT/code"
timeout "${LIMIT:-75}" dbus-run-session -- sway -c "$HOME/sway" > "$OUT/sway.txt" 2>&1
cat "$OUT/log.txt"
exit "$(cat "$OUT/code")"
