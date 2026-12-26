import asyncio
import os
import subprocess
import sys

import pytest

import layrs as ly
from layrs import live, widgets
from screen import Screen, app


def test_window_has_its_own_interface():
    opened, count = ly.state(False), ly.state(0)

    def main():
        ly.text("main")
        with ly.window(opened, title=lambda: f"n {count()}", p=10) as window:
            ly.button("Add", on_click=lambda: count.set(count() + 1))
            ly.text(count)
        return window

    screen = Screen(main)
    window = screen.built
    assert screen.texts() == ["main"]
    assert screen.ui.windows() == [(window.id, "n 0", False)]
    opened.set(True)
    screen.settle()
    screen.ui.enter(window.id)
    screen.click("Add")
    assert screen.texts() == ["Add", "1"] and screen.ui.windows() == [(window.id, "n 1", True)]
    widgets.handlers[window.id]["dismiss"]()
    assert opened() is False
    window.remove()
    screen.settle()
    assert screen.ui.windows() == [] and screen.texts() == ["main"]


def test_shortcuts_and_theme_reach_every_window():
    seen = []

    def main():
        ly.shortcut("Ctrl+K", lambda: seen.append(1))
        with ly.window(True) as window:
            ly.text("second")
        ly.shortcut("Ctrl+J", lambda: seen.append(2))
        ly.theme(dark={"background": "#112233"}, mode="dark")
        return window

    screen = Screen(main)
    screen.ui.enter(screen.built.id)
    screen.key("Ctrl+k", "Ctrl+j")
    assert seen == [1, 2]
    _, _, pixels = screen.ui.image()
    ly.theme(mode="system")
    assert tuple(pixels[-3:]) == (0x11, 0x22, 0x33)


def test_window_checks_its_arguments():
    with pytest.raises(TypeError, match="open="):
        ly.window("yes")
    with pytest.raises(ValueError, match="size"):
        ly.window(True, size=(0, 10))


APP = """
import layrs as ly
import {name}
count = ly.state(0)

@ly.app()
def main():
    name = ly.state("Ada")
    other = ly.state([1, 2])
    main.states = (count, name, other)
    ly.text({name}.TITLE)
    ly.text(lambda: f"{{name()}} {{count()}}")

ly.run()
"""


@pytest.fixture
def project(tmp_path, monkeypatch):
    name = f"helper_{os.getpid()}_{tmp_path.name.replace('-', '_')}"
    script, helper = tmp_path / "app.py", tmp_path / f"{name}.py"
    script.write_text(APP.format(name=name), encoding="utf-8")
    helper.write_text("TITLE = 'one'\n", encoding="utf-8")
    monkeypatch.setitem(sys.modules, "__main__", sys.modules["__main__"])
    monkeypatch.syspath_prepend(str(tmp_path))
    monkeypatch.setattr(sys, "dont_write_bytecode", True)
    monkeypatch.setattr(app, "_on_start", [])
    monkeypatch.setitem(app._app, "main", None)
    made = live.Project(script)
    made.helper = helper
    yield made
    sys.modules.pop(name, None)


def write(path, text):
    before = path.stat().st_mtime_ns
    path.write_text(text, encoding="utf-8")
    os.utime(path, ns=(before + 10**9, before + 10**9))


def reload(project, screen):
    async def go():
        project.reload()

    asyncio.run(go())
    screen.settle()


def test_live_reload_keeps_the_state(project):
    screen = Screen(project.build)
    assert screen.texts() == ["one", "Ada 0"]
    count, name, _ = project.main.states
    count.set(5)
    name.set("Eva")
    screen.settle()
    write(project.helper, "TITLE = 'two'\n")
    assert project.changed() == [project.helper.resolve()]
    reload(project, screen)
    assert screen.texts() == ["two", "Eva 5"] and project.changed() == []
    write(project.script, project.script.read_text().replace('ly.state("Ada")', 'ly.state("Alan")'))
    reload(project, screen)
    assert screen.texts() == ["two", "Alan 5"]


def test_live_reload_with_a_syntax_error_keeps_the_interface(project, capsys):
    screen = Screen(project.build)
    good = project.helper.read_text()
    write(project.helper, "TITLE = (\n")
    reload(project, screen)
    assert screen.texts()[:2] == ["one", "Ada 0"] and any("SyntaxError" in t for t in screen.texts())
    write(project.helper, good.replace("one", "fixed"))
    reload(project, screen)
    assert screen.texts() == ["fixed", "Ada 0"]


def test_live_reload_shows_an_error_and_recovers(project, capsys):
    screen = Screen(project.build)
    project.main.states[0].set(3)
    write(project.helper, "TITLE = 1 / 0\n")
    reload(project, screen)
    assert screen.texts()[0].startswith("ZeroDivisionError")
    write(project.helper, "TITLE = 'back'\n")
    reload(project, screen)
    assert screen.texts() == ["back", "Ada 3"]


def test_live_command_explains_itself():
    found = subprocess.run([sys.executable, "-m", "layrs"], capture_output=True, text=True, timeout=60)
    assert found.returncode == 2 and "python -m layrs app.py" in found.stdout
    missing = subprocess.run([sys.executable, "-m", "layrs", "nothing.py"], capture_output=True, text=True, timeout=60)
    assert missing.returncode == 1 and "nothing.py" in missing.stderr
