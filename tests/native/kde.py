import os
import re
import subprocess
import sys
import tempfile
import threading
import time
import traceback
from pathlib import Path

import dbus
import dbus.mainloop.glib
import dbus.service
import layrs as ly
from gi.repository import GLib
from PIL import Image
from pywayland.client import Display
from pywayland.scanner import Protocol

ROOT = Path(__file__).resolve().parents[2]
OUT = os.path.abspath(os.environ["OUT"])
SCALE = float(os.environ.get("SCALE", 1))
space = {"__name__": "__main__"}
failed = []

XML = """<?xml version="1.0"?><protocol name="devices"><interface name="org_kde_kwin_fake_input" version="4">
<request name="authenticate"><arg name="application" type="string"/><arg name="reason" type="string"/></request>
<request name="pointer_motion"><arg name="delta_x" type="fixed"/><arg name="delta_y" type="fixed"/></request>
<request name="button"><arg name="button" type="uint"/><arg name="state" type="uint"/></request>
<request name="axis"><arg name="axis" type="uint"/><arg name="value" type="fixed"/></request>
<request name="touch_down" since="2"><arg name="id" type="uint"/><arg name="x" type="fixed"/><arg name="y" type="fixed"/></request>
<request name="touch_motion" since="2"><arg name="id" type="uint"/><arg name="x" type="fixed"/><arg name="y" type="fixed"/></request>
<request name="touch_up" since="2"><arg name="id" type="uint"/></request>
<request name="touch_cancel" since="2"/><request name="touch_frame" since="2"/>
<request name="pointer_motion_absolute" since="3"><arg name="x" type="fixed"/><arg name="y" type="fixed"/></request>
<request name="keyboard_key" since="4"><arg name="button" type="uint"/><arg name="state" type="uint"/></request>
</interface></protocol>"""
folder = Path(tempfile.mkdtemp())
(folder / "devices.xml").write_text(XML)
(folder / "made").mkdir()
Protocol.parse_file(str(folder / "devices.xml")).output(str(folder / "made"), {"org_kde_kwin_fake_input": "."})
sys.path.insert(0, str(folder))
from made.devices import OrgKdeKwinFakeInput  # noqa: E402

display = Display()
display.connect()
found = []
registry = display.get_registry()
registry.dispatcher["global"] = lambda r, name, interface, version: (
    found.append(r.bind(name, OrgKdeKwinFakeInput, 4)) if interface == "org_kde_kwin_fake_input" else None)
display.roundtrip()
fake = found[0]
fake.authenticate("layrs", "window tests")
display.roundtrip()

CODES = {"ctrl": 29, "alt": 56, "shift": 42, "Return": 28, "Escape": 1, "F9": 67, "Down": 108, " ": 57}
for row, first in (("qwertyuiop", 16), ("asdfghjkl", 30), ("zxcvbnm", 44)):
    CODES.update({letter: first + i for i, letter in enumerate(row)})

dbus.mainloop.glib.DBusGMainLoop(set_as_default=True)
dbus.mainloop.glib.threads_init()
bus = dbus.SessionBus()
answers = []


class Answers(dbus.service.Object):
    @dbus.service.method("dev.layrs.Test", in_signature="s")
    def say(self, text):
        answers.append(str(text))


own_name = dbus.service.BusName("dev.layrs.Test", bus)
listener = Answers(bus, "/")
threading.Thread(target=GLib.MainLoop().run, daemon=True).start()
scripts = dbus.Interface(bus.get_object("org.kde.KWin", "/Scripting", introspect=False), "org.kde.kwin.Scripting")
runs = [0]


def kwin(code):
    runs[0] += 1
    name = f"layrs{runs[0]}"
    file = folder / f"{name}.js"
    file.write_text(f'const say = t => callDBus("dev.layrs.Test", "/", "dev.layrs.Test", "say", String(t));\n'
                    f'const notes = () => workspace.windowList().filter(w => w.caption === "Notes" && !w.deleted)[0];\n{code}')
    answers.clear()
    number = scripts.loadScript(str(file), name)
    dbus.Interface(bus.get_object("org.kde.KWin", f"/Scripting/Script{number}", introspect=False), "org.kde.kwin.Script").run()
    for _ in range(100):
        if answers:
            break
        time.sleep(0.02)
    scripts.unloadScript(name)
    return answers[0] if answers else None


def window():
    text = kwin("""const w = notes(); say(w ? [w.frameGeometry.x, w.frameGeometry.y, w.frameGeometry.width, w.frameGeometry.height,
        w.clientGeometry.x, w.clientGeometry.y, w.clientGeometry.width, w.clientGeometry.height, Number(w.active),
        Number(w.waylandClient ?? -1)].join(" ") : "none");""")
    if text in (None, "none"):
        return None
    keys = ("x", "y", "w", "h", "cx", "cy", "cw", "ch", "active", "wayland")
    return dict(zip(keys, map(float, text.split())))


def shot(name):
    if not os.environ.get("SHOTS"):
        return
    shots = dbus.Interface(bus.get_object("org.kde.KWin", "/org/kde/KWin/ScreenShot2"), "org.kde.KWin.ScreenShot2")
    read, write = os.pipe()
    data = bytearray()

    def drain():
        while part := os.read(read, 1 << 16):
            data.extend(part)

    reader = threading.Thread(target=drain)
    reader.start()
    try:
        info = shots.CaptureWorkspace(dbus.Dictionary({"include-cursor": True}, signature="sv"), dbus.types.UnixFd(write))
    finally:
        os.close(write)
    reader.join(5)
    size = int(info["width"]), int(info["height"])
    Image.frombytes("RGBA", size, bytes(data), "raw", "BGRA", int(info["stride"])).convert("RGB").save(f"{OUT}/{name}.png")


def check(name, test, seen=lambda: ""):
    start = time.monotonic()
    while not (ok := test()) and time.monotonic() - start < 6:
        time.sleep(0.1)
    print("ok   " if ok else "FAIL ", name, f"{time.monotonic() - start:.1f}s", seen(), flush=True)
    if not ok:
        failed.append(name)
        shot("fail_" + re.sub(r"\W+", "_", name))


def send(code, down):
    fake.keyboard_key(code, int(down))
    display.roundtrip()


def key(*names):
    for name in names:
        codes = [CODES[part] for part in name.split("+")]
        for code in codes:
            send(code, True)
        for code in reversed(codes):
            send(code, False)
        time.sleep(0.35)


def write(text):
    for letter in text:
        send(CODES[letter], True)
        send(CODES[letter], False)
        time.sleep(0.02)
    time.sleep(0.4)


def move(x, y):
    fake.pointer_motion_absolute(float(x), float(y))
    display.roundtrip()
    time.sleep(0.15)


def press(down, button=272):
    fake.button(button, int(down))
    display.roundtrip()


def click(x, y, button=272):
    move(x, y)
    press(True, button)
    press(False, button)
    time.sleep(0.5)


def clipboard(text=None):
    if text is None:
        return subprocess.run(["wl-paste", "-n"], capture_output=True, text=True, timeout=10).stdout
    subprocess.run(["wl-copy"], input=text, text=True, timeout=10, stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL)
    time.sleep(0.8)


def tray():
    try:
        watcher = bus.get_object("org.kde.StatusNotifierWatcher", "/StatusNotifierWatcher")
        read = dbus.Interface(watcher, "org.freedesktop.DBus.Properties")
        return [str(i) for i in read.Get("org.kde.StatusNotifierWatcher", "RegisteredStatusNotifierItems")]
    except dbus.DBusException as e:
        return str(e)


def drive():
    while "ui" not in space:
        time.sleep(0.05)
    ui = space["ui"]
    check("the window opens", lambda: bool(window()))
    time.sleep(1.5)
    at = window()
    print("window", at, flush=True)
    shot("0_open")
    top = at["cy"] - at["y"]
    check("title bar", lambda: top > 15, lambda: top)
    check("size", lambda: abs(at["cw"] - 460) < 1 and abs(at["ch"] - 420) < 1, lambda: (at["cw"], at["ch"]))
    check("it has the focus", lambda: window()["active"])
    x, y = at["cx"], at["cy"]
    click(x + 150, y + 65)
    write("hola mundo")
    check("typing", lambda: ui.text() == "hola mundo", lambda: repr(ui.text()))
    key("ctrl+a", "ctrl+c")
    check("copy", lambda: clipboard() == "hola mundo", lambda: repr(clipboard()))
    clipboard("pegado")
    click(x + 150, y + 65)
    key("ctrl+a", "ctrl+v")
    check("paste", lambda: ui.text() == "pegado", lambda: repr(ui.text()))
    key("F9")
    check("F9 shortcut", lambda: ui.detail() is False)
    rows = len(ui.notes())
    click(x + 60, y + 110, 273)
    shot("1_context")
    key("Return")
    check("context menu duplicates", lambda: len(ui.notes()) == rows + 1, lambda: ui.notes())
    move(at["x"] + 150, at["y"] + top / 2)
    press(True)
    for step in range(1, 11):
        move(at["x"] + 150 - 10 * step, at["y"] + top / 2 + 5 * step)
    press(False)
    check("the title bar moves the window", lambda: window()["x"] < at["x"] - 50, lambda: (at["x"], window()["x"]))
    check("tray icon", lambda: len(tray()) == 1 and isinstance(tray(), list), tray)
    ly.call_soon(ly.notify, "Notes", "Hello")
    time.sleep(1.5)
    shot("2_tray_and_notification")
    kwin("notes().closeWindow(); say(1);")
    check("closing hides to the tray", lambda: not window())
    time.sleep(0.5)
    item = tray()[0]
    name, path = (item.split("/", 1) + ["StatusNotifierItem"])[:2]
    dbus.Interface(bus.get_object(name, "/" + path), "org.kde.StatusNotifierItem").Activate(0, 0)
    check("the tray icon shows it", lambda: bool(window()), window)
    time.sleep(0.5)
    check("the same size", lambda: (window()["cw"], window()["ch"]) == (at["cw"], at["ch"]), window)
    check("it has the focus again", lambda: window()["active"])
    shot("3_shown")
    ly.call_soon(ly.quit)
    time.sleep(3)
    print("FAIL  quit", failed, flush=True)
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
