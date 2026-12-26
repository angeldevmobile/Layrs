import json
import os
import re
import subprocess
import sys
import threading
import time
import traceback
from pathlib import Path

import dbus
import layrs as ly

ROOT = Path(__file__).resolve().parents[2]
OUT = os.path.abspath(os.environ["OUT"])
space = {"__name__": "__main__"}
failed = []
bus = dbus.SessionBus()
shell = dbus.Interface(bus.get_object("org.gnome.Shell", "/org/gnome/Shell"), "org.gnome.Shell")
remote = bus.get_object("org.gnome.Mutter.RemoteDesktop", "/org/gnome/Mutter/RemoteDesktop")
path = dbus.Interface(remote, "org.gnome.Mutter.RemoteDesktop").CreateSession()
devices = dbus.Interface(bus.get_object("org.gnome.Mutter.RemoteDesktop", path), "org.gnome.Mutter.RemoteDesktop.Session")
devices.Start()

CODES = {"ctrl": 29, "alt": 56, "shift": 42, "Return": 28, "Escape": 1, "F9": 67, "F10": 68, "Down": 108, "Right": 106, " ": 57}
for row, first in (("qwertyuiop", 16), ("asdfghjkl", 30), ("zxcvbnm", 44)):
    CODES.update({letter: first + i for i, letter in enumerate(row)})


def ask(code):
    ok, answer = shell.Eval(code)
    if not ok:
        raise RuntimeError(str(answer))
    return json.loads(answer) if answer else None


def window():
    return ask("""(() => { const a = global.get_window_actors().map(a => a.meta_window).filter(w => w.title === 'Notes')[0];
        if (!a) return null; const r = a.get_frame_rect(), b = a.get_buffer_rect();
        return {x: r.x, y: r.y, w: r.width, h: r.height, bx: b.x, by: b.y, focus: a.has_focus(), minimized: a.minimized,
                wmclass: a.get_wm_class(), x11: a.get_client_type() === 1}; })()""")


def shot(name):
    screen = dbus.Interface(bus.get_object("org.gnome.Shell.Screenshot", "/org/gnome/Shell/Screenshot"), "org.gnome.Shell.Screenshot")
    screen.Screenshot(True, False, f"{OUT}/{name}.png")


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
        codes = [CODES[part] for part in name.split("+")]
        for code in codes:
            devices.NotifyKeyboardKeycode(dbus.UInt32(code), True)
        for code in reversed(codes):
            devices.NotifyKeyboardKeycode(dbus.UInt32(code), False)
        time.sleep(0.35)


def write(text):
    for letter in text:
        code = dbus.UInt32(CODES[letter])
        devices.NotifyKeyboardKeycode(code, True)
        devices.NotifyKeyboardKeycode(code, False)
        time.sleep(0.02)
    time.sleep(0.4)


def move(x, y):
    for _ in range(3):
        at = ask("(() => { const [x, y] = global.get_pointer(); return [x, y]; })()")
        devices.NotifyPointerMotionRelative(float(x - at[0]), float(y - at[1]))
        time.sleep(0.1)


def click(x, y, button=272):
    move(x, y)
    devices.NotifyPointerButton(dbus.Int32(button), True)
    devices.NotifyPointerButton(dbus.Int32(button), False)
    time.sleep(0.5)


def clipboard():
    return ask("""(() => { global.__text = global.__text ?? null;
        imports.gi.St.Clipboard.get_default().get_text(imports.gi.St.ClipboardType.CLIPBOARD, (_, t) => { global.__text = t; });
        return global.__text; })()""")


def copy_elsewhere(text):
    subprocess.run(["wl-copy"], input=text, text=True, timeout=10, stdout=subprocess.DEVNULL, stderr=subprocess.DEVNULL)
    time.sleep(0.8)


def tray():
    return ask("""(() => { 
        return Object.keys(Main.panel.statusArea).filter(k => k.startsWith('appindicator')).map(k => {
            const a = Main.panel.statusArea[k].container ?? Main.panel.statusArea[k];
            const [x, y] = a.get_transformed_position(); return [x + a.width / 2, y + a.height / 2]; }); })()""")


def drive():
    ask("(() => { Main.overview.hide(); return 1; })()")
    check("the window opens", lambda: bool(window()))
    time.sleep(1.5)
    ui = space["ui"]
    at = window()
    print("window", at, flush=True)
    shot("0_open")
    top = at["by"] - at["y"]
    check("native Wayland, with a title bar", lambda: not at["x11"] and top > 20, lambda: top)
    check("size", lambda: (at["w"], at["h"] - top) == (460, 420), lambda: (at["w"], at["h"] - top))
    check("it has the focus", lambda: window()["focus"])
    x, y = at["x"], at["y"] + top
    click(x + 150, y + 65)
    key("shift")
    write("hola mundo")
    check("typing", lambda: ui.text() == "hola mundo", lambda: repr(ui.text()))
    key("ctrl+a", "ctrl+c")
    check("copy", lambda: clipboard() == "hola mundo", lambda: repr(clipboard()))
    copy_elsewhere("pegado")
    key("ctrl+v")
    check("paste", lambda: ui.text() == "pegado", lambda: repr(ui.text()))
    key("F9")
    check("F9 shortcut", lambda: ui.detail() is False)
    click(x + 60, y + 110, 273)
    shot("1_context")
    rows = len(ui.notes())
    key("Return")
    check("context menu duplicates", lambda: len(ui.notes()) == rows + 1, lambda: ui.notes())
    move(at["x"] + 200, at["y"] + top // 2)
    devices.NotifyPointerButton(dbus.Int32(272), True)
    for _ in range(10):
        devices.NotifyPointerMotionRelative(-10.0, 5.0)
        time.sleep(0.03)
    devices.NotifyPointerButton(dbus.Int32(272), False)
    check("the title bar moves the window", lambda: window()["x"] < at["x"] - 50, lambda: (at["x"], window()["x"]))
    check("tray icon", lambda: len(tray()) == 1, tray)
    ask("""(() => { global.get_window_actors().map(a => a.meta_window)
        .filter(w => w.title === 'Notes')[0].delete(global.get_current_time()); return 1; })()""")
    check("closing hides to the tray", lambda: not window())
    if tray():
        shot("2_tray")
        click(*tray()[0])
        time.sleep(0.5)
        shot("3_tray_click")
        key("Escape")
    ly.call_soon(ly.show_window)
    check("show_window", lambda: bool(window()), window)
    check("the same size", lambda: (window()["w"], window()["h"]) == (at["w"], at["h"]), window)
    check("it has the focus again", lambda: window()["focus"])
    time.sleep(0.5)
    shot("4_shown")
    ly.call_soon(ly.notify, "Notes", "Hello")
    time.sleep(1)
    shot("5_notification")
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
