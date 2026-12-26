#!/bin/bash
here=$(cd "$(dirname "$0")" && pwd)
export HOME=$(mktemp -d) XDG_RUNTIME_DIR=$(mktemp -d) PYTHON=${PYTHON:-python} here SCALE=${SCALE:-1}
export XDG_CONFIG_HOME=$HOME/.config XDG_CURRENT_DESKTOP=KDE XDG_SESSION_TYPE=wayland KDE_FULL_SESSION=true KDE_SESSION_VERSION=6
export KWIN_WAYLAND_NO_PERMISSION_CHECKS=1 KWIN_SCREENSHOT_NO_PERMISSION_CHECKS=1 KWIN_COMPOSE=Q LIBGL_ALWAYS_SOFTWARE=1
unset DISPLAY WAYLAND_DISPLAY
mkdir -p "${OUT:=native-out}" "$XDG_CONFIG_HOME" && export OUT
echo 124 > "$OUT/code"
timeout "${LIMIT:-110}" dbus-run-session -- bash -c '
kwin_wayland --virtual --width 1280 --height 800 --scale "$SCALE" --no-lockscreen --socket wayland-0 > "$OUT/kwin.txt" 2>&1 &
for i in $(seq 60); do [ -S "$XDG_RUNTIME_DIR/wayland-0" ] && break; sleep 0.5; done
export WAYLAND_DISPLAY=wayland-0 QT_QPA_PLATFORM=wayland
kded6 > "$OUT/kded.txt" 2>&1 &
plasmashell --no-respawn > "$OUT/plasma.txt" 2>&1 &
sleep 8
"$PYTHON" -u "$here/kde.py" > "$OUT/log.txt" 2>&1; echo $? > "$OUT/code"
kill $(jobs -p)'
cat "$OUT/log.txt"
exit "$(cat "$OUT/code")"
