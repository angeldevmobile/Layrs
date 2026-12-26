from datetime import date

import pytest

import layrs as ly
from layrs import _layrs
from screen import Screen, needs_fonts


@pytest.fixture(autouse=True)
def english(monkeypatch):
    monkeypatch.setattr(_layrs, "spanish", lambda: False)


@needs_fonts
def test_checkbox_by_mouse_and_keyboard():
    on, seen = ly.state(None), []
    screen = Screen(lambda: ly.checkbox("Send", bind=on, on_change=seen.append))
    screen.click("Send")
    assert on() is True
    screen.key("Space")
    assert on() is False and seen == [True, False]


@needs_fonts
def test_checkbox_that_follows_a_state_only_reports():
    on, seen = ly.state(False), []
    screen = Screen(lambda: ly.checkbox("Send", value=on, on_change=seen.append))
    screen.click("Send")
    assert on() is False and seen == [True]


def test_disabled_controls_do_not_change():
    on, size, volume = ly.state(False), ly.state("a"), ly.state(5)

    def main():
        ly.toggle("Wifi", bind=on, disabled=True)
        ly.radio(["a", "b"], bind=size, disabled=True)
        return ly.slider(bind=volume, disabled=True, w=200)

    screen = Screen(main)
    screen.click("Wifi")
    screen.click("b")
    screen.click(screen.built)
    assert (on(), size(), volume()) == (False, "a", 5)


@needs_fonts
def test_toggle():
    on = ly.state(False)
    screen = Screen(lambda: ly.toggle("Wifi", bind=on))
    screen.click("Wifi")
    assert on() is True


def test_controls_answer_on_their_own_mark():
    sent, wifi, size = ly.state(False), ly.state(False), ly.state("a")
    built = []

    def main():
        built.append(ly.checkbox("Send", bind=sent))
        built.append(ly.toggle("Wifi", bind=wifi))
        built.append(ly.radio(["a", "b"], bind=size))

    screen = Screen(main)
    for node, down in zip(built, (0.5, 0.5, 0.75)):
        x, y, w, h = screen.rect(node)
        screen.click((x + 6, y + h * down))
    assert (sent(), wifi(), size()) == (True, True, "b")


@needs_fonts
def test_radio_moves_with_the_arrows_and_takes_one_tab_stop():
    size, name = ly.state("m"), ly.state("")

    def main():
        ly.radio([("s", "Small"), ("m", "Medium"), ("l", "Large")], bind=size)
        return ly.input(bind=name)

    screen = Screen(main)
    screen.key("Tab", "Down")
    assert size() == "l"
    screen.key("Down")
    assert size() == "s"
    screen.key("Up", "Up")
    assert size() == "m"
    screen.key("Tab")
    assert screen.ui.focused() == screen.built.id
    screen.click("Small")
    assert size() == "s"


@needs_fonts
def test_radio_options_can_change():
    options, size = ly.state(["a", "b"]), ly.state("a")
    screen = Screen(lambda: ly.radio(options, bind=size))
    options.set(["b", "c"])
    screen.settle()
    assert screen.texts() == ["b", "c"]
    screen.click("c")
    assert size() == "c"


def test_slider_by_mouse_and_keyboard():
    volume, done = ly.state(50), []
    screen = Screen(lambda: ly.slider(bind=volume, w=218, align_self="start", on_commit=done.append))
    x, y, w, h = screen.rect(screen.built)
    assert w == 218
    screen.drag((x + 109, y + 12), (x + 159, y + 12), (x + 5000, y + 12))
    assert volume() == 100 and done == [100]
    screen.drag((x + 59, y + 12), (x + 59, y + 12))
    assert volume() == 25
    screen.drag((x + 62, y + 12), (x + 82, y + 12))
    assert volume() == 35, "holding the thumb off its centre does not make it jump"
    screen.key("Right", "PageUp", "Home", "Left", "End")
    assert volume() == 100


def test_slider_steps_without_rounding_noise():
    value = ly.state(0.0)
    screen = Screen(lambda: ly.slider(bind=value, min=0, max=1, step=0.1, w=200))
    screen.key("Tab", "Right", "Right", "Right")
    assert value() == 0.3
    with pytest.raises(ValueError):
        ly.slider(min=3, max=3)
    with pytest.raises(ValueError):
        ly.slider(step=0)


def pixels_of(screen, at):
    return screen.ui.image(1.0, at)[2]


@pytest.mark.parametrize("kind", ["ring", "dots", "bars", "orbit", "pulse", "wave"])
def test_every_spinner_moves_and_stays_in_its_box(kind):
    chosen = ly.state(kind)

    def main():
        with ly.box(p=20, bg="#ffffff", w="100%", h="100%"):
            ly.spinner(chosen, size=40, color="#ff0000")

    screen = Screen(main, 80, 80)
    first, second = pixels_of(screen, 10.0), pixels_of(screen, 10.25)
    assert first != second
    outside = [y * 80 + x for y in range(80) for x in range(80) if not (19 <= x <= 60 and 19 <= y <= 60)]
    for frame in (first, second):
        assert all(frame[i * 3:i * 3 + 3] == b"\xff\xff\xff" for i in outside)
    chosen.set("ring" if kind != "ring" else "dots")
    screen.settle()
    assert pixels_of(screen, 10.0) != first


def test_unknown_spinner_is_reported():
    with pytest.raises(ValueError, match="'dots'"):
        ly.spinner("square")


def test_progress_ring_shows_its_value():
    value = ly.state(25)

    def main():
        ly.progress_ring(value, max=50, size=80, color="#ff0000")
        return ly.progress_ring(value, max=50, label=lambda v: f"{v:.0f} MB")

    screen = Screen(main, 200, 200)
    red = lambda: sum(1 for r, g, b in zip(*[iter(pixels_of(screen, 99.0))] * 3) if (r, g, b) == (255, 0, 0))
    assert screen.texts() == ["50%", "25 MB"]
    half = red()
    value.set(100)
    screen.settle()
    assert screen.texts() == ["100%", "50 MB"] and red() > half * 1.7
    value.set(None)
    screen.settle()
    assert screen.texts() == [] and pixels_of(screen, 10.0) != pixels_of(screen, 10.3)
    with pytest.raises(ValueError, match="greater than 0"):
        ly.progress_ring(1, max=0)


def test_progress_fills_and_accepts_no_value():
    value = ly.state(25)
    screen = Screen(lambda: ly.progress(value, w=200, align_self="start"))
    fill = min(screen.built._owned)
    value.set(None)
    screen.settle()
    assert screen.ui.rect(fill) is None
    value.set(400)
    screen.settle()
    with pytest.raises(ValueError):
        ly.progress(1, max=0)


CITIES = ["Barcelona", "Berlin", "Bogotá", "Boston", "Lima", "Madrid", "Paris", "Quito", "Rome", "Tokyo"]


def test_select_with_search_ignores_accents():
    city = ly.state(None)
    screen = Screen(lambda: ly.select(CITIES, bind=city, placeholder="City"))
    screen.click("City")
    assert "Berlin" in screen.texts()
    screen.key(*"bogota", "Enter")
    assert city() == "Bogotá"
    assert screen.texts() == ["Bogotá", "chevron-down"]
    assert screen.ui.focused() == screen.built.id, "the focus goes back to the field"


def test_select_by_keyboard_without_search():
    size, seen = ly.state("m"), []
    screen = Screen(lambda: ly.select([("s", "Small"), ("m", "Medium"), ("l", "Large")], bind=size, on_change=seen.append))
    screen.key("Tab", "Down", "Down", "Enter")
    assert size() == "l" and seen == ["l"]
    screen.key("Enter", "Home", "Space")
    assert size() == "s"
    screen.key("Enter", "Down", "Escape")
    assert size() == "s" and screen.texts() == ["Small", "chevron-down"]


def test_select_closes_when_clicking_outside_or_on_itself():
    screen = Screen(lambda: ly.select(["a", "b"], placeholder="Pick", w=200))
    screen.click("Pick")
    assert "a" in screen.texts()
    screen.click("Pick")
    assert "a" not in screen.texts()
    screen.click("Pick")
    screen.click((800, 600))
    assert "a" not in screen.texts()


def test_select_shows_the_chosen_one_in_a_long_list():
    number = ly.state(5000)
    screen = Screen(lambda: ly.select(range(10_000), bind=number))
    screen.click(screen.built)
    assert screen.texts().count("5000") == 2
    screen.key("Down", "Enter")
    assert number() == 5001


def test_select_opens_upwards_near_the_bottom():
    def main():
        with ly.column(fill=True, justify="end"):
            return ly.select(["a", "b", "c"], placeholder="Pick")

    screen = Screen(main)
    screen.click("Pick")
    assert screen.rect("c")[1] < screen.rect(screen.built)[1]


def test_select_options_can_change():
    options = ly.state(["a"])
    screen = Screen(lambda: ly.select(options, value="b", placeholder="Pick"))
    assert screen.texts()[0] == "Pick"
    options.set(["a", "b"])
    screen.settle()
    assert screen.texts()[0] == "b"


def test_popover_stays_inside_the_window_and_dismisses():
    opened = ly.state(True)

    def main():
        with ly.row(fill=True, justify="end"):
            button = ly.button("Open", lambda: opened.set(not opened()))
        with ly.popover(opened, anchor=button, w=300) as panel:
            ly.text("Inside")
        return panel

    screen = Screen(main)
    x, y, w, h = screen.rect(screen.built)
    assert x + w <= 900 and w == 300 and y > 36
    screen.click("Inside")
    assert opened()
    screen.key("Escape")
    assert not opened() and "Inside" not in screen.texts()
    with pytest.raises(ValueError):
        ly.popover(opened, placement="left")


def test_tooltip_waits_and_goes_away_on_click():
    screen = Screen(lambda: ly.button("Save", tooltip="Ctrl+S"))
    screen.move(*screen.center("Save"))
    assert "Ctrl+S" not in screen.texts()
    screen.ui.wait(1)
    assert "Ctrl+S" in screen.texts()
    screen.click("Save")
    screen.ui.wait(1)
    assert "Ctrl+S" not in screen.texts()


def test_date_picker_by_mouse():
    due = ly.state(date(2026, 12, 26))
    screen = Screen(lambda: ly.date_picker(bind=due))
    screen.click("2026-12-26")
    assert "December 2026" in screen.texts()
    first = screen.rect("1", 0)
    assert abs(screen.center("1")[0] - screen.center("Tu")[0]) < 1 and first[1] < screen.rect("8")[1]
    screen.click("chevron-right")
    assert "January 2027" in screen.texts()
    screen.click("15")
    assert due() == date(2027, 1, 15) and "January 2027" not in screen.texts()


def test_date_picker_by_keyboard_and_limits():
    due = ly.state(date(2024, 1, 31))
    screen = Screen(lambda: ly.date_picker(bind=due, min=date(2023, 6, 10), max=date(2024, 3, 5), format="%d/%m/%y"))
    screen.key("Tab", "Enter", "PageDown", "Enter")
    assert due() == date(2024, 2, 29) and screen.texts()[0] == "29/02/24"
    screen.key("Enter", "Shift+PageDown", "Enter")
    assert due() == date(2024, 3, 5)
    screen.key("Enter", "Shift+PageUp", "Down", "Left", "Enter")
    assert due() == date(2023, 6, 16)
    with pytest.raises(ValueError):
        ly.date_picker(min=date(2024, 1, 2), max=date(2024, 1, 1))


def test_date_picker_week_can_start_on_sunday():
    screen = Screen(lambda: ly.date_picker(value=date(2026, 2, 1), week_start="sunday"))
    screen.click("2026-02-01")
    assert abs(screen.center("1")[0] - screen.center("Su")[0]) < 1


PEOPLE = [{"name": "ada", "age": 36}, {"name": "Grace", "age": None}, {"name": "Alan", "age": 7}]


def shown(screen, names=("ada", "Grace", "Alan")):
    return [text for text in screen.texts() if text in names]


def test_table_sorts_by_clicking_a_heading():
    screen = Screen(lambda: ly.table(PEOPLE, ["name", "age"], h=300))
    screen.click("Name")
    assert shown(screen) == ["ada", "Alan", "Grace"]
    screen.click("Name")
    assert shown(screen) == ["Grace", "Alan", "ada"]
    screen.click("Name")
    assert shown(screen) == ["ada", "Grace", "Alan"]
    screen.click("Age")
    assert shown(screen) == ["Alan", "ada", "Grace"]
    screen.click("Age")
    assert shown(screen) == ["ada", "Alan", "Grace"], "empty values stay at the end"


def test_table_columns_resize_and_the_heading_follows_the_scroll():
    screen = Screen(lambda: ly.table(PEOPLE, [ly.table_column("name", width=100), "age"], w=300, h=200, align_self="start"))
    head, cell = screen.rect("Age"), screen.rect("36")
    assert head[0] == cell[0]
    edge = screen.rect("Name")[0] - 12 + 100
    screen.drag((edge - 4, 18), (edge + 396, 18))
    assert screen.built.widths == [500, None]
    assert screen.texts()[0] == "Name" and shown(screen) == ["ada", "Grace", "Alan"], "resizing does not sort"
    screen.move(100, 100)
    screen.ui.wheel(250, 0)
    screen.settle()
    assert screen.rect("Age")[0] == screen.rect("36")[0] and screen.rect("Name")[0] < 0
    screen.drag((edge + 396 - 250, 18), (edge - 54, 18))
    assert screen.built.widths[0] == 300
    assert screen.rect("Name")[0] == screen.rect("ada")[0]


def test_table_selects_rows_and_reacts():
    rows, chosen, clicks = ly.state(PEOPLE), ly.state(None), []
    screen = Screen(lambda: ly.table(rows, ["name"], key=lambda r: r["name"], bind=chosen, on_click=clicks.append, h=300))
    screen.click("Grace")
    assert chosen() == "Grace" and clicks == [PEOPLE[1]]
    screen.key("Down", "Enter")
    assert chosen() == "Alan"
    rows.set(PEOPLE[:1])
    screen.settle()
    assert shown(screen) == ["ada"]


def test_table_cells_can_hold_widgets_and_read_objects():
    class Point:
        def __init__(self, x):
            self.x = x

    sorting = ly.state(("x", True))
    columns = [("x", "X"), ly.table_column(lambda p: p.x * 2, "Double", cell=lambda p: ly.button(f"b{p.x}"), sort=False)]
    screen = Screen(lambda: ly.table([Point(1), Point(2)], columns, sort=sorting, h=300))
    assert [t for t in screen.texts() if t in "b1 b2".split()] == ["b2", "b1"]
    with pytest.raises(ValueError):
        ly.table([], [])
    with pytest.raises(TypeError):
        ly.table_column(3.5)


@needs_fonts
def test_shortcuts_without_a_menu():
    seen, name = [], ly.state("")

    def main():
        ly.shortcut("Ctrl+K", lambda: seen.append("k"))
        ly.shortcut("Delete", lambda: seen.append("delete"))
        ly.shortcut("Ctrl+C", lambda: seen.append("copy"))
        return ly.input(bind=name)

    screen = Screen(main)
    screen.key("Ctrl+k", "Delete", "k")
    assert seen == ["k", "delete"]
    screen.click(screen.built)
    screen.key("a", "Home", "Delete", "Ctrl+c", "Ctrl+k")
    assert name() == "" and seen == ["k", "delete", "k"], "text editing keeps its keys"
    with pytest.raises(ValueError, match="Ctrl"):
        ly.shortcut("Ctrl+Nothing", print)


def test_shortcuts_live_as_long_as_their_view():
    seen, view = [], ly.state("a")

    def main():
        with ly.switch(view):
            ly.case("a", lambda: ly.shortcut("F2", lambda: seen.append("a")))
            ly.case("b", lambda: ly.text("b"))

    screen = Screen(main)
    screen.key("F2")
    view.set("b")
    screen.settle()
    screen.key("F2")
    assert seen == ["a"]


def test_new_widgets_give_back_their_memory():
    many = ly.state(True)

    def build():
        if many():
            ly.select(CITIES, placeholder="City")
            ly.table(PEOPLE, ["name", "age"], h=200)
            ly.slider()
            ly.date_picker()
            ly.radio(["a", "b"])

    from layrs.widgets import handlers

    many.set(False)
    screen = Screen(lambda: ly.dynamic(build))
    before = len(handlers)
    for _ in range(3):
        many.set(True)
        screen.settle()
        many.set(False)
        screen.settle()
    assert len(handlers) == before
