#!/bin/sh
set -e
fonts="fontconfig"
if command -v apt-get >/dev/null; then
    [ -z "$NO_FONTS" ] && fonts="libfontconfig1 fonts-dejavu-core" || fonts=""
    apt-get update -q
    apt-get install -qy --no-install-recommends python3-venv xvfb libxkbcommon-x11-0 libxcursor1 libxi6 libxrandr2 libx11-xcb1 $fonts >/dev/null
elif command -v dnf >/dev/null; then
    dnf install -qy python3 xorg-x11-server-Xvfb libxkbcommon-x11 libXcursor libXi libXrandr libX11-xcb fontconfig dejavu-sans-fonts
elif command -v pacman >/dev/null; then
    pacman -Syu --noconfirm --needed python xorg-server-xvfb libxkbcommon-x11 libxcursor libxi libxrandr fontconfig ttf-dejavu >/dev/null
fi
! command -v cargo
python3 -m venv /tmp/clean
/tmp/clean/bin/pip install -q pillow pytest
/tmp/clean/bin/pip install --no-index --find-links "${WHEELS:-wheels}" layrs
/tmp/clean/bin/python -m pytest -q tests/python
Xvfb :9 -screen 0 1000x720x24 >/dev/null 2>&1 &
sleep 2
DISPLAY=:9 /tmp/clean/bin/python -u tests/native/smoke.py
