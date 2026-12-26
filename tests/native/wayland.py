import json
import os
import re
import subprocess
import sys
import threading
import time
import traceback
from pathlib import Path

import layrs as ly
from wayland_input import Devices

ROOT = Path(__file__).resolve().parents[2]
OUT = os.environ["OUT"]
space = {"__name__": "__main__"}
devices = Devices()
failed = []


def sway(*args):
    return json.loads(subprocess.run(["swaymsg", "-r", *map(str, args)], capture_output=True, text=True).stdout or "null")


def window():
    def walk(node):
        if node.get("name") == "Notes" and node.get("pid"):
            return node
        return next(filter(None, map(walk, node["nodes"] + node["floating_nodes"])), None)

    return walk(sway("-t", "get_tree"))


def shot(name):
    subprocess.run(["grim", f"{OUT}/{name}.png"])


def check(name, test, seen=lambda: ""):
    start = time.monotonic()
    while not (ok := test()) and time.monotonic() - start < 6:
        time.sleep(0.1)
    print("ok   " if ok else "FAIL ", name, f"{time.monotonic() - start:.1f}s", seen(), flush=True)
    if not ok:
        failed.append(name)
        shot("fail_" + re.sub(r"\W+", "_", name))


def key(*names):
    for name in names:
        devices.press(name)
        time.sleep(0.35)


def write(text):
    for letter in text:
        devices.press(letter)
    time.sleep(0.4)


def click(x, y, button=1):
    sway("seat", "-", "cursor", "set", x, y)
    time.sleep(0.15)
    sway("seat", "-", "cursor", "press", f"button{button}")
    sway("seat", "-", "cursor", "release", f"button{button}")
    time.sleep(0.5)


def clipboard(text=None):
    if text is None:
        return subprocess.run(["wl-paste", "-n"], capture_output=True, text=True, timeout=5).stdout
    subprocess.run(["wl-copy"], input=text, text=True, stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL)


def drive():
    check("the window opens", lambda: bool(window()))
    time.sleep(1)
    shot("0_open")
    ui = space["ui"]
    rect = window()["rect"]
    scale = float(os.environ.get("SCALE", 1))
    wanted = [460, min(420, int(720 / scale * 0.88))]
    check("size", lambda: [window()["rect"][k] for k in ("width", "height")] == wanted, lambda: (window()["rect"], wanted))
    rect = window()["rect"]
    x, y = rect["x"], rect["y"]
    field = x + 40, y + 65
    click(x + 150, y + 65)
    write("hola mundo ñ@")
    check("typing", lambda: ui.text() == "hola mundo ñ@", lambda: repr(ui.text()))
    key("ctrl+a", "ctrl+c")
    check("copy", lambda: clipboard() == "hola mundo ñ@", lambda: repr(clipboard()))
    clipboard("pegado")
    key("ctrl+v")
    check("paste", lambda: ui.text() == "pegado", lambda: repr(ui.text()))
    click(*field, 3)
    shot("1_edit_menu")
    key("Return")
    check("undo from the edit menu", lambda: ui.text() == "hola mundo ñ@", lambda: repr(ui.text()))
    key("F9")
    check("F9 shortcut", lambda: ui.detail() is False)
    key("F9", "alt+v", "Down", "Right", "Down", "Down", "Return")
    check("light theme from the keyboard", lambda: ui.dark() is False)
    rows = len(ui.notes())
    click(x + 60, y + 110, 3)
    shot("3_context")
    key("Return")
    check("context menu duplicates", lambda: len(ui.notes()) == rows + 1, lambda: ui.notes())
    sway("[title=Notes]", "resize", "set", 700, 500)
    time.sleep(0.6)
    shot("4_resized")
    ly.call_soon(ly.hide_window)
    check("hide_window", lambda: not window())
    ly.call_soon(ly.show_window)
    check("show_window", lambda: bool(window()))
    time.sleep(0.5)
    shot("5_shown")
    ui_text = ui.text()
    click(window()["rect"]["x"] + 150, window()["rect"]["y"] + 65)
    write("x")
    check("typing after showing", lambda: ui.text() != ui_text, lambda: repr(ui.text()))
    sway("[title=Notes]", "kill")
    time.sleep(3)
    print("FAIL  without a tray, closing must quit", failed, flush=True)
    os._exit(1)


def guarded():
    try:
        drive()
    except Exception:
        traceback.print_exc()
        os._exit(2)


threading.Thread(target=guarded, daemon=True).start()
source = ROOT / "examples" / "10_menus.py"
exec(compile(source.read_text(encoding="utf-8"), str(source), "exec"), space)
print("quit normally", "FAILED" if failed else "ALL OK", failed, flush=True)
sys.exit(bool(failed))
