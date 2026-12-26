#!/bin/bash
here=$(cd "$(dirname "$0")" && pwd)
export HOME=$(mktemp -d) XDG_RUNTIME_DIR=$(mktemp -d) PYTHON=${PYTHON:-python} here
export XDG_CONFIG_HOME=$HOME/.config GSETTINGS_BACKEND=keyfile XDG_CURRENT_DESKTOP=GNOME XDG_SESSION_TYPE=wayland
unset DISPLAY WAYLAND_DISPLAY
mkdir -p "${OUT:=native-out}" && export OUT
echo 124 > "$OUT/code"
timeout "${LIMIT:-110}" dbus-run-session -- bash -c '
gsettings set org.gnome.shell enabled-extensions "[\"ubuntu-appindicators@ubuntu.com\", \"appindicatorsupport@rgcjonas.gmail.com\"]"
gsettings set org.gnome.shell welcome-dialog-last-shown-version 99
gsettings set org.gnome.mutter center-new-windows true
gnome-shell --headless --unsafe-mode --wayland --virtual-monitor 1280x800 > "$OUT/gnome.txt" 2>&1 &
for i in $(seq 60); do [ -S "$XDG_RUNTIME_DIR/wayland-0" ] && break; sleep 0.5; done
sleep 4
export WAYLAND_DISPLAY=wayland-0
"$PYTHON" -u "$here/gnome.py" > "$OUT/log.txt" 2>&1; echo $? > "$OUT/code"
kill %1'
cat "$OUT/log.txt"
exit "$(cat "$OUT/code")"
