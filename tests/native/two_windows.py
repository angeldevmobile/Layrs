import faulthandler
import io
import os
import subprocess
import sys
import threading
import time
from pathlib import Path

from PIL import Image, ImageChops, ImageGrab

import layrs as ly

OUT = Path(os.environ.get("OUT", "native-out"))
MAGENTA, GREEN = (224, 16, 127), (16, 160, 64)
opened = ly.state(False)
count = ly.state(0)
failed = []

if sys.platform == "win32":
    import ctypes

    ctypes.windll.user32.SetProcessDPIAware()


def grab():
    if "WAYLAND_DISPLAY" in os.environ:
        return Image.open(io.BytesIO(subprocess.run(["grim", "-"], capture_output=True).stdout)).convert("RGB")
    return ImageGrab.grab().convert("RGB")


def filled(image, color):
    r, g, b = ImageChops.difference(image, Image.new("RGB", image.size, color)).split()
    return ImageChops.lighter(ImageChops.lighter(r, g), b).point(lambda v: 255 if v < 75 else 0).histogram()[255]


def check(name, main, second):
    start = time.monotonic()
    while True:
        image = grab()
        sizes = filled(image, MAGENTA), filled(image, GREEN)
        ok = (sizes[0] > 20000) is main and (sizes[1] > 20000) is second
        if ok or time.monotonic() - start > 12:
            break
        time.sleep(0.2)
    OUT.mkdir(parents=True, exist_ok=True)
    image.save(OUT / f"windows_{name}.png")
    print("ok   " if ok else "FAIL ", name, sizes, flush=True)
    if not ok:
        failed.append(name)


def drive():
    try:
        check("main alone", True, False)
        for name in ("open", "open again"):
            ly.call_soon(opened.set, True)
            check(name, True, True)
            ly.call_soon(count.set, count.peek() + 1)
            time.sleep(0.3)
            ly.call_soon(opened.set, False)
            check(f"closed after {name}", True, False)
        ly.call_soon(opened.set, True)
        check("open at the end", True, True)
    except BaseException as error:
        failed.append(repr(error))
        print("FAIL ", repr(error), flush=True)
    ly.call_soon(ly.quit)


@ly.app(title="First", size=(700, 500))
def main():
    ly.box(bg="#e0107f", w="100%", h="100%")
    with ly.window(opened, title=lambda: f"Second {count()}", size=(300, 220), bg="#10a040", center=True):
        ly.text(count, color="white")


@ly.on_start
def start():
    threading.Thread(target=drive, daemon=True).start()


faulthandler.dump_traceback_later(90, exit=True)
ly.run()
print("closed", failed)
os._exit(1 if failed else 0)
