import os
import re
import subprocess
import sys
import threading
import time
import traceback
from pathlib import Path

import Foundation
import objc
import Quartz as Q

import layrs as ly

ROOT = Path(__file__).resolve().parents[2]
OUT = Path(os.environ.get("OUT", "native-out"))
OUT.mkdir(parents=True, exist_ok=True)
KEYS = {"a": 0, "o": 31, "q": 12, "z": 6, "down": 125, "up": 126, "right": 124, "left": 123, "enter": 36, "esc": 53, "f9": 101, "end": 119}
CMD, CTRL = Q.kCGEventFlagMaskCommand, Q.kCGEventFlagMaskControl
space = {"__name__": "__main__"}
failed = []


def shot(name):
    subprocess.run(["screencapture", "-x", str(OUT / f"{name}.png")])


def check(name, test, seen=lambda: ""):
    start = time.monotonic()
    while not (ok := test()) and time.monotonic() - start < 6:
        time.sleep(0.1)
    print("ok   " if ok else "FAIL ", name, f"{time.monotonic() - start:.1f}s", seen(), flush=True)
    if not ok:
        failed.append(name)
        shot("fail_" + re.sub(r"\W+", "_", name))


def key(name, flags=0):
    for down in (True, False):
        event = Q.CGEventCreateKeyboardEvent(None, KEYS[name], down)
        Q.CGEventSetFlags(event, flags)
        Q.CGEventPost(Q.kCGHIDEventTap, event)
        time.sleep(0.05)
    time.sleep(0.4)


def type_text(text):
    for char in text:
        for down in (True, False):
            event = Q.CGEventCreateKeyboardEvent(None, 0, down)
            Q.CGEventKeyboardSetUnicodeString(event, 1, char)
            Q.CGEventPost(Q.kCGHIDEventTap, event)
        time.sleep(0.04)
    time.sleep(0.3)


def mouse(kind, x, y, button=Q.kCGMouseButtonLeft, flags=0):
    event = Q.CGEventCreateMouseEvent(None, kind, (x, y), button)
    Q.CGEventSetFlags(event, flags)
    Q.CGEventPost(Q.kCGHIDEventTap, event)
    time.sleep(0.12)


def click(x, y, right=False, flags=0):
    mouse(Q.kCGEventMouseMoved, x, y)
    down, up, button = (
        (Q.kCGEventRightMouseDown, Q.kCGEventRightMouseUp, Q.kCGMouseButtonRight)
        if right
        else (Q.kCGEventLeftMouseDown, Q.kCGEventLeftMouseUp, Q.kCGMouseButtonLeft)
    )
    mouse(down, x, y, button, flags)
    mouse(up, x, y, button, flags)
    time.sleep(0.6)


def windows(own=True):
    found = Q.CGWindowListCopyWindowInfo(Q.kCGWindowListOptionOnScreenOnly, Q.kCGNullWindowID)
    return [w for w in found if not own or w["kCGWindowOwnerPID"] == os.getpid()]


def bounds(layer):
    for w in windows():
        if w["kCGWindowLayer"] == layer:
            b = w["kCGWindowBounds"]
            return b["X"], b["Y"], b["Width"], b["Height"]
    return None


def clipboard(text=None):
    if text is None:
        return subprocess.run(["pbpaste"], capture_output=True, text=True).stdout
    subprocess.run(["pbcopy"], input=text, text=True)


def menu_titles():
    script = f'tell application "System Events" to get name of menu bar items of menu bar 1 of (first process whose unix id is {os.getpid()})'
    done = subprocess.run(["osascript", "-e", script], capture_output=True, text=True, timeout=15)
    return (done.stdout + done.stderr).strip()


class Center(Foundation.NSObject):
    def removeDeliveredNotification_(self, notification):
        pass


class Clicked(Foundation.NSObject):
    def identifier(self):
        return self.found.identifier()

    @objc.typedSelector(b"q@:")
    def activationType(self):
        return Foundation.NSUserNotificationActivationTypeContentsClicked


def click_notification(text):
    center = Foundation.NSUserNotificationCenter.defaultUserNotificationCenter()
    found = lambda: [n for n in center.deliveredNotifications() if str(n.informativeText()) == text]
    check("the system took the notification", lambda: bool(found()), lambda: [str(n.identifier()) for n in found()])
    clicked = Clicked.alloc().init()
    clicked.found = found()[-1]
    done = threading.Event()

    def deliver():
        try:
            center.delegate().userNotificationCenter_didActivateNotification_(Center.alloc().init(), clicked)
        except Exception:
            traceback.print_exc()
        done.set()

    Foundation.NSOperationQueue.mainQueue().addOperationWithBlock_(deliver)
    done.wait(5)
    center.removeAllDeliveredNotifications()


def drive():
    time.sleep(4)
    ui = space["ui"]
    x, y, w, h = bounds(0)
    print("window", x, y, w, h, flush=True)
    top = y + h - 420
    field = top + 34
    click(x + 200, field)
    shot("1_start")
    print("menus:", menu_titles(), flush=True)
    type_text("hola mundo")
    check("typing", lambda: ui.text() == "hola mundo", lambda: repr(ui.text()))
    key("a", CMD)
    clipboard("")
    click(x + 40, field, right=True)
    shot("2_edit_menu")
    key("down"), key("down"), key("down"), key("enter")
    check("copy from the edit menu", lambda: clipboard() == "hola mundo", lambda: repr(clipboard()))
    click(x + 40, field, flags=CTRL)
    key("down"), key("down"), key("enter")
    check("cut with ctrl+click", lambda: ui.text() == "", lambda: repr(ui.text()))
    click(x + 40, field, right=True)
    key("down"), key("enter")
    check("undo", lambda: ui.text() == "hola mundo", lambda: repr(ui.text()))
    click(x + 40, field, right=True)
    key("down"), key("down"), key("enter")
    check("redo", lambda: ui.text() == "", lambda: repr(ui.text()))
    clipboard("pegado")
    click(x + 40, field, right=True)
    shot("3_paste")
    key("down"), key("down"), key("enter")
    check("paste", lambda: ui.text() == "pegado", lambda: repr(ui.text()))
    key("f9")
    check("F9 shortcut", lambda: ui.detail() is False)
    rows = len(ui.notes())
    click(x + 100, top + 86, right=True)
    shot("4_context")
    key("down"), key("enter")
    check("context menu duplicates", lambda: len(ui.notes()) == rows + 1, lambda: ui.notes())
    item = bounds(25)
    print("status item", item, flush=True)
    click(x + 14, y + 14)
    time.sleep(0.5)
    check("closing hides the window", lambda: bounds(0) is None)
    if item:
        click(item[0] + item[2] / 2, item[1] + item[3] / 2)
        shot("6_tray_menu")
        key("down"), key("enter")
        time.sleep(0.8)
        check("the tray menu shows it", lambda: bounds(0) is not None)
    else:
        check("status item", lambda: False)
        ly.call_soon(ly.show_window)
        time.sleep(1)
    for wait in (1, 5):
        ly.call_soon(ui.status.set, "")
        ly.call_soon(space["announce"])
        time.sleep(wait)
        shot(f"7_notification_{wait}s")
        click_notification(f"You have {len(ui.notes())} notes")
        check(f"a click after {wait} s reaches the app", lambda: "notification" in ui.status(), lambda: ui.status())
    shot("9_end")
    key("q", CMD)
    time.sleep(2)
    check("Cmd+Q quits", lambda: False)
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
