import os
import re
import subprocess
import sys
import threading
import time
import traceback
from pathlib import Path

import layrs as ly

ROOT = Path(__file__).resolve().parents[2]
OUT = os.environ["OUT"]
NOTIFICATION, TRAY = (928, 88), (12, 704)
space = {"__name__": "__main__"}
failed = []


def xdo(*args):
    return subprocess.run(["xdotool", *map(str, args)], capture_output=True, text=True).stdout.strip()


def shot(name):
    subprocess.run(["import", "-window", "root", f"{OUT}/{name}.png"])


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
        xdo("key", "--clearmodifiers", name)
        time.sleep(0.35)


def click(x, y, button=1):
    xdo("mousemove", x, y)
    time.sleep(0.15)
    xdo("click", button)
    time.sleep(0.5)


def clipboard(text=None):
    command = ["xclip", "-selection", "clipboard"]
    if text is None:
        return subprocess.run([*command, "-o"], capture_output=True, text=True, timeout=5).stdout
    subprocess.run(command, input=text, text=True, stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL)


def window():
    found = xdo("search", "--onlyvisible", "--name", "^Notes$").split()
    return found[-1] if found else None


def activate():
    xdo("windowactivate", "--sync", window())
    time.sleep(0.4)


def moved_away_and_back():
    def grab(name):
        subprocess.run(["import", "-window", window(), f"{OUT}/{name}.png"])

    left, top = re.search(r"Position: (-?\d+),(-?\d+)", xdo("getwindowgeometry", window())).groups()
    xdo("mousemove", 995, 640)
    time.sleep(0.5)
    grab("0_before")
    xdo("windowmove", window(), -300, top)
    time.sleep(0.5)
    xdo("windowmove", window(), left, top)
    time.sleep(0.8)
    grab("0_after")

    def changed():
        files = [f"{OUT}/0_before.png", f"{OUT}/0_after.png"]
        out = subprocess.run(["compare", "-metric", "AE", *files, "null:"], capture_output=True, text=True).stderr
        return float(out.split()[0])

    check("the window repaints after leaving the screen", lambda: changed() < 50, lambda: f"{changed()} px")


def drive():
    for _ in range(40):
        if window():
            break
        time.sleep(0.25)
    time.sleep(1)
    ui = space["ui"]
    activate()
    if os.environ.get("NO_TRAY"):
        key("alt+F4")
        time.sleep(3)
        print("FAIL  without a tray, closing must quit", flush=True)
        os._exit(1)
    moved_away_and_back()
    info = subprocess.run(["xwininfo", "-id", window()], capture_output=True, text=True).stdout
    x, y = (int(re.search(rf"Absolute upper-left {axis}: +(-?\d+)", info)[1]) for axis in "XY")
    field = x + 40, y + 65
    click(x + 150, y + 65)
    xdo("type", "hola mundo")
    time.sleep(0.4)
    check("typing", lambda: ui.text() == "hola mundo", lambda: repr(ui.text()))
    key("ctrl+a")
    click(*field, 3)
    shot("1_edit_menu")
    key("Down", "Down", "Return")
    check("copy", lambda: clipboard() == "hola mundo" and ui.text() == "hola mundo", lambda: repr(clipboard()))
    click(*field, 3)
    key("Down", "Return")
    check("cut", lambda: ui.text() == "", lambda: repr(ui.text()))
    click(*field, 3)
    key("Return")
    check("undo", lambda: ui.text() == "hola mundo", lambda: repr(ui.text()))
    click(*field, 3)
    key("Down", "Return")
    check("redo", lambda: ui.text() == "", lambda: repr(ui.text()))
    clipboard("pegado")
    click(*field, 3)
    key("Down", "Return")
    check("paste", lambda: ui.text() == "pegado", lambda: repr(ui.text()))
    click(*field, 3)
    key("End", "Return")
    xdo("type", "Z")
    time.sleep(0.3)
    check("select all", lambda: ui.text() == "Z", lambda: repr(ui.text()))
    key("F9")
    check("F9 shortcut", lambda: ui.detail() is False)
    key("F9", "alt+v", "Down", "Right")
    shot("2_submenu")
    key("Down", "Down", "Return")
    check("light theme from the keyboard", lambda: ui.dark() is False)
    rows = len(ui.notes())
    click(x + 60, y + 110, 3)
    shot("3_context")
    key("Return")
    check("context menu duplicates", lambda: len(ui.notes()) == rows + 1, lambda: ui.notes())
    key("F10", "Down", "Return")
    time.sleep(1)
    shot("4_notification")
    click(*NOTIFICATION)
    check("click on the notification", lambda: "notification" in ui.status(), lambda: ui.status())
    activate()
    key("alt+F4")
    time.sleep(0.5)
    check("closing hides to the tray", lambda: not window())
    shot("5_tray")
    click(*TRAY)
    time.sleep(0.5)
    check("a click on the tray shows it", lambda: bool(window()))
    ly.call_soon(ly.hide_window)
    time.sleep(0.5)
    check("hide_window", lambda: not window())
    click(*TRAY, 3)
    shot("6_tray_menu")
    key("Down", "Return")
    time.sleep(0.5)
    check("the tray menu shows it", lambda: bool(window()))
    activate()
    key("ctrl+q")
    time.sleep(2)
    print("FAIL  Ctrl+Q quits", failed, flush=True)
    os._exit(1)


def guarded():
    try:
        drive()
    except Exception:
        traceback.print_exc()
        shot("error")
        os._exit(2)


threading.Thread(target=guarded, daemon=True).start()
source = ROOT / "examples" / "10_menus.py"
exec(compile(source.read_text(encoding="utf-8"), str(source), "exec"), space)
print("quit normally", "FAILED" if failed else "ALL OK", failed, flush=True)
sys.exit(bool(failed))
