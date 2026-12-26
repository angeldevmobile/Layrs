import re
from importlib import import_module
from pathlib import Path

import pytest

import layrs as ly
from layrs import _layrs, _types

app = import_module("layrs.app")
ROOT = Path(__file__).parents[2]
GUIDE = (ROOT / "docs" / "guide.md").read_text(encoding="utf-8")


def blocks(name):
    text = (ROOT / name).read_text(encoding="utf-8")
    return [pytest.param(m[1], id=f"{name}:{text[:m.start()].count(chr(10)) + 2}")
            for m in re.finditer(r"^```python\n(.*?)^```", text, re.S | re.M)]


@pytest.mark.parametrize("code", blocks("docs/guide.md"))
def test_guide_examples_run(code, monkeypatch):
    built = []

    def run(main=None, **options):
        (main or app._app["main"])()
        built.append(True)

    monkeypatch.setattr(ly, "run", run)
    monkeypatch.setattr(app, "_on_start", [])
    monkeypatch.setattr(app, "_early", [])
    exec(compile(code, "guide", "exec"), {"ly": ly, "__name__": "guide", "__file__": __file__})
    _layrs.flush()
    assert bool(built) == ("ly.run()" in code)


def test_guide_names_the_whole_api():
    missing = [name for name in ly.__all__ if not re.search(rf"\bly\.{name}\b", GUIDE)]
    assert set(missing) <= {"Signal", "Style"}


def test_guide_lists_every_style_and_theme_option():
    names = {*_types.StyleProps.__annotations__, *_types.ThemeOptions.__annotations__}
    assert not [name for name in names if f"`{name}`" not in GUIDE]


def test_guide_links_lead_somewhere():
    anchors = {re.sub(r"[^\w -]", "", h.lower()).replace(" ", "-") for h in re.findall(r"^#+ (.+)$", GUIDE, re.M)}
    assert set(re.findall(r"\]\(#([^)]+)\)", GUIDE)) <= anchors
