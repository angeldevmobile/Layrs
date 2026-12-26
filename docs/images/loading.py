import runpy
import sys
from importlib import import_module
from pathlib import Path

from PIL import Image

ROOT = Path(__file__).parents[2]
sys.path[:0] = [str(ROOT / "tests" / "python")]

import layrs as ly
from screen import Screen

FRAMES, STEP = 80, 0.04
example = runpy.run_path(str(ROOT / "examples" / "15_loading.py"))
build = import_module("layrs.app")._app["main"]


def main():
    ly.theme(mode="dark", transition=0)
    build()


screen = Screen(main, 660, 290)
frames = []
for i in range(FRAMES):
    example["time"].set(i / FRAMES * 2)
    example["done"].set(min(100, round(i / FRAMES * 125)))
    screen.settle()
    width, height, pixels = screen.ui.image(1.25, 60 + i * STEP)
    frames.append(Image.frombytes("RGB", (width, height), pixels))
palette = frames[FRAMES // 2].quantize(128)
frames = [f.quantize(palette=palette, dither=Image.Dither.NONE) for f in frames]
frames[0].save(ROOT / "docs" / "images" / "loading.gif", save_all=True, append_images=frames[1:], duration=int(STEP * 1000), loop=0)
