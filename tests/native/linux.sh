#!/bin/bash
here=$(cd "$(dirname "$0")" && pwd)
export DISPLAY=:9 LC_MESSAGES=es_ES.UTF-8 HOME=$(mktemp -d) XDG_RUNTIME_DIR=$(mktemp -d) PYTHON=${PYTHON:-python}
export XDG_CONFIG_HOME=$HOME/.config
unset LC_ALL
config=$HOME/.config/xfce4/xfconf/xfce-perchannel-xml
mkdir -p "$config" "${OUT:=native-out}" && cp "$here/panel.xml" "$config/xfce4-panel.xml"
export OUT here
Xvfb :9 -screen 0 1000x720x24 >/dev/null 2>&1 &
trap 'kill %1' EXIT
sleep 1
timeout 75 dbus-run-session -- bash -c '
xfwm4 --compositor=off >/dev/null 2>&1 &
[ -z "$NO_TRAY" ] && (xfce4-panel --disable-wm-check >/dev/null 2>&1 &)
"$(ls /usr/lib/*/xfce4/notifyd/xfce4-notifyd)" >/dev/null 2>&1 &
sleep 2
"$PYTHON" -u "$here/linux.py"'
