import os
import sys
import tempfile
import time
from pathlib import Path

from pywayland.client import Display
from pywayland.protocol.wayland import WlSeat
from pywayland.scanner import Protocol

XML = """<?xml version="1.0"?><protocol name="devices">
<interface name="zwlr_virtual_pointer_v1" version="1"><request name="motion"><arg name="time" type="uint"/>
<arg name="dx" type="fixed"/><arg name="dy" type="fixed"/></request></interface>
<interface name="zwlr_virtual_pointer_manager_v1" version="1"><request name="create_virtual_pointer">
<arg name="seat" type="object" interface="wl_seat" allow-null="true"/>
<arg name="id" type="new_id" interface="zwlr_virtual_pointer_v1"/></request></interface>
<interface name="zwp_virtual_keyboard_v1" version="1">
<request name="keymap"><arg name="format" type="uint"/><arg name="fd" type="fd"/><arg name="size" type="uint"/></request>
<request name="key"><arg name="time" type="uint"/><arg name="key" type="uint"/><arg name="state" type="uint"/></request>
<request name="modifiers"><arg name="depressed" type="uint"/><arg name="latched" type="uint"/><arg name="locked" type="uint"/>
<arg name="group" type="uint"/></request></interface>
<interface name="zwp_virtual_keyboard_manager_v1" version="1"><request name="create_virtual_keyboard">
<arg name="seat" type="object" interface="wl_seat"/><arg name="id" type="new_id" interface="zwp_virtual_keyboard_v1"/>
</request></interface></protocol>"""

KEYMAP = """xkb_keymap { xkb_keycodes { include "evdev+aliases(qwerty)" }; xkb_types { include "complete" };
xkb_compat { include "complete" }; xkb_symbols { include "pc+es+inet(evdev)" }; };"""

MODS = {"shift": (42, 1), "ctrl": (29, 4), "alt": (56, 8), "altgr": (100, 128)}
CODES = {"Escape": 1, "Return": 28, "Tab": 15, "BackSpace": 14, "F9": 67, "F10": 68, "Down": 108, "Right": 106, "Up": 103,
         "Left": 105, "End": 107, "Home": 102, "Delete": 111, "space": 57, " ": 57, "ñ": 39, "´": 40, "@": ("altgr", 3)}
for row, first in (("1234567890", 2), ("qwertyuiop", 16), ("asdfghjkl", 30), ("zxcvbnm", 44)):
    CODES.update({letter: first + i for i, letter in enumerate(row)})

folder = Path(tempfile.mkdtemp())
(folder / "devices.xml").write_text(XML)
(folder / "made").mkdir()
names = ("zwlr_virtual_pointer_v1", "zwlr_virtual_pointer_manager_v1", "zwp_virtual_keyboard_v1", "zwp_virtual_keyboard_manager_v1")
Protocol.parse_file(str(folder / "devices.xml")).output(
    str(folder / "made"), {"wl_seat": "pywayland.protocol.wayland", **dict.fromkeys(names, ".")})
for file in (folder / "made").rglob("*.py"):
    file.write_text(file.read_text().replace("from .pywayland", "from pywayland"))
sys.path.insert(0, str(folder))
from made.devices import ZwlrVirtualPointerManagerV1, ZwpVirtualKeyboardManagerV1  # noqa: E402


class Devices:
    def __init__(self):
        self.display = Display()
        self.display.connect()
        wanted = {c.name: c for c in (WlSeat, ZwlrVirtualPointerManagerV1, ZwpVirtualKeyboardManagerV1)}
        found = {}

        def seen(registry, name, interface, version):
            if interface in wanted:
                found[interface] = registry.bind(name, wanted[interface], 1)

        self.registry = self.display.get_registry()
        self.registry.dispatcher["global"] = seen
        self.display.roundtrip()
        self.found = found
        self.mouse = found["zwlr_virtual_pointer_manager_v1"].create_virtual_pointer(None)
        self.keyboard = found["zwp_virtual_keyboard_manager_v1"].create_virtual_keyboard(found["wl_seat"])
        text = KEYMAP.encode() + b"\0"
        fd = os.memfd_create("keymap")
        os.write(fd, text)
        self.keyboard.keymap(1, fd, len(text))
        self.display.roundtrip()

    def _send(self, code, down, mods):
        self.keyboard.key(int(time.monotonic() * 1000) & 0xFFFFFFFF, code, int(down))
        self.keyboard.modifiers(mods, 0, 0, 0)
        self.display.roundtrip()

    def press(self, name):
        *mods, last = name.split("+")
        code = CODES[last]
        if isinstance(code, tuple):
            mods, code = [*mods, code[0]], code[1]
        mask = 0
        for mod in mods:
            mask |= MODS[mod][1]
            self._send(MODS[mod][0], True, mask)
        self._send(code, True, mask)
        time.sleep(0.01)
        self._send(code, False, mask)
        for mod in reversed(mods):
            mask &= ~MODS[mod][1]
            self._send(MODS[mod][0], False, mask)
