import faulthandler
import os
import platform
import sys
import threading
import time
from importlib.metadata import version
from pathlib import Path

from PIL import Image, ImageChops, ImageGrab

import layrs as ly

OUT = Path(os.environ.get("OUT", "native-out"))
TEXT = "NO_FONTS" not in os.environ
SIZE = (480, 320)
MAGENTA, GREEN, WHITE = (224, 16, 127), (16, 160, 64), (255, 255, 255)
done = ly.state(False)
failed = []

if sys.platform == "win32":
    import ctypes

    ctypes.windll.user32.SetProcessDPIAware()


def near(image, color):
    r, g, b = ImageChops.difference(image, Image.new("RGB", image.size, color)).split()
    return ImageChops.lighter(ImageChops.lighter(r, g), b).point(lambda v: 255 if v < 75 else 0)


def area(mask):
    return mask.histogram()[255]


def look(color):
    image = ImageGrab.grab().convert("RGB")
    mask = near(image, color)
    box = mask.getbbox()
    letters = area(near(image.crop(box), WHITE)) if box else 0
    return image, area(mask), letters


def check(name, color):
    start = time.monotonic()
    while True:
        image, filled, letters = look(color)
        ok = filled > SIZE[0] * SIZE[1] * 0.6 and (letters > 300 or not TEXT)
        if ok or time.monotonic() - start > 20:
            break
        time.sleep(0.2)
    OUT.mkdir(parents=True, exist_ok=True)
    image.save(OUT / f"smoke_{name}.png")
    print("ok   " if ok else "FAIL ", name, f"color {filled} px, text {letters} px", flush=True)
    if not ok:
        failed.append(name)


def drive():
    try:
        check("opens", MAGENTA)
        ly.call_soon(done.set, True)
        check("updates", GREEN)
    except BaseException as e:
        failed.append(repr(e))
    finally:
        ly.call_soon(ly.quit)


@ly.app(title="Layrs smoke", size=SIZE)
def main():
    with ly.column(fill=True, center=True, bg=lambda: "#10a040" if done() else "#e0107f"):
        ly.text(lambda: "Funciona" if done() else "Layrs", size="4xl", weight="bold", color="#ffffff")


ly.on_start(lambda: threading.Thread(target=drive, daemon=True).start())
print("layrs", version("layrs"), ly.__file__, platform.platform(), sys.version.split()[0], flush=True)
faulthandler.dump_traceback_later(70, exit=True)
ly.run()
print("FAILED" if failed else "ALL OK", *failed)
sys.exit(bool(failed))
