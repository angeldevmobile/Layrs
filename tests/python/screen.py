from importlib import import_module

import pytest

import layrs as ly
from layrs import _layrs

app = import_module("layrs.app")
widgets = import_module("layrs.widgets")


class Screen:
    def __init__(self, main, width=900, height=640):
        _layrs.Headless(width, height).sync()
        self.ui = _layrs.Headless(width, height)
        self.built = main()
        self.settle()

    def settle(self):
        for _ in range(20):
            self.ui.sync()
            events = self.ui.events()
            if not events:
                return
            app._handle(events, None)
        raise AssertionError("the interface does not settle")

    def texts(self, node=None):
        return [text for _, text in self.ui.texts(node.id if node else 0)]

    def rect(self, target, nth=0):
        if isinstance(target, str):
            target = [node for node, text in self.ui.texts() if text == target][nth]
        return self.ui.rect(getattr(target, "id", target))

    def center(self, target, nth=0):
        x, y, w, h = self.rect(target, nth)
        return x + w / 2, y + h / 2

    def move(self, x, y):
        self.ui.pointer(x, y)
        self.settle()

    def click(self, target, nth=0):
        self.move(*(target if isinstance(target, tuple) else self.center(target, nth)))
        self.ui.press()
        self.settle()
        self.ui.release()
        self.settle()

    def drag(self, start, *stops):
        self.move(*start)
        self.ui.press()
        self.settle()
        for stop in stops:
            self.move(*stop)
        self.ui.release()
        self.settle()

    def key(self, *names):
        for name in names:
            self.ui.key(name)
            self.settle()

    def save(self, path, scale=1.0):
        from PIL import Image

        width, height, pixels = self.ui.image(scale)
        Image.frombytes("RGB", (width, height), pixels).save(path)


def _has_fonts():
    return Screen(lambda: ly.text("some words", align_self="start")).rect("some words")[2] > 0


needs_fonts = pytest.mark.skipif(not _has_fonts(), reason="there are no fonts here")
