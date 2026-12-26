import pytest

import layrs as ly
from screen import Screen, needs_fonts


def test_rich_text_joins_its_parts_and_follows_states():
    name = ly.state("Ada")
    screen = Screen(lambda: ly.rich_text("Hola ", ly.span(name, weight="bold"), ", ", lambda: ly.span("ñandú 🎉", mono=True)))
    assert screen.texts() == ["Hola Ada, ñandú 🎉"]
    name.set("")
    screen.settle()
    assert screen.texts() == ["Hola , ñandú 🎉"]
    screen.ui.image()


@needs_fonts
def test_rich_text_links():
    seen = []
    screen = Screen(lambda: ly.rich_text(ly.span("one", on_click=lambda: seen.append(1)), " and ",
                                         ly.span("two", on_click=lambda: seen.append(2)), align_self="start"))
    x, y, w, h = screen.rect(screen.built)
    screen.click((x + 5, y + h / 2))
    screen.click((x + w / 2, y + h / 2))
    screen.click((x + w - 5, y + h / 2))
    assert seen == [1, 2]


@pytest.mark.parametrize("span", [{"color": "nothing"}, {"size": "giant"}, {"weight": "heavy"}])
def test_wrong_spans_are_reported(span):
    with pytest.raises(ValueError):
        ly.rich_text(ly.span("a", **span))


@needs_fonts
def test_selecting_and_copying_text():
    screen = Screen(lambda: ly.text("Copy these words", selectable=True, align_self="start"))
    x, y, w, h = screen.rect("Copy these words")
    screen.drag((x + 1, y + h / 2), (x + w + 20, y + h / 2))
    screen.key("Ctrl+c")
    assert screen.ui.clipboard() == "Copy these words"
    screen.click((x + 300, y + 200))
    assert screen.ui.marked() is None
    middle = (x + w / 2, y + h / 2)
    screen.click(middle)
    screen.click(middle)
    assert screen.ui.marked() == "these"
    screen.key("Ctrl+a")
    assert screen.ui.marked() == "Copy these words"


@needs_fonts
def test_selecting_inside_a_button_like_box_does_not_click():
    seen = []

    def main():
        with ly.box(on_click=lambda: seen.append(1), p=10, align_self="start"):
            ly.text("Some words here", selectable=True)

    screen = Screen(main)
    x, y, w, h = screen.rect("Some words here")
    screen.drag((x + 1, y + 5), (x + w, y + 5))
    assert seen == [] and screen.ui.marked()
    screen.click((x + 5, y + 5))
    assert seen == [1]


def test_text_that_changes_loses_the_selection():
    words = ly.state("some words")
    screen = Screen(lambda: ly.text(words, selectable=True, align_self="start"))
    x, y, w, h = screen.rect("some words")
    screen.drag((x + 1, y + 5), (x + w, y + 5))
    words.set("é")
    screen.settle()
    assert screen.ui.marked() is None


def board(seen, **target):
    with ly.row(gap=20, p=20):
        card = ly.box(w=60, h=40, bg="primary", drag={"id": 7}, on_click=lambda: seen.append("click"))
        zone = ly.box(w=200, h=200, on_drop=seen.append, drop={"bg": "#00ff00"}, **target)
    return card, zone


def test_drag_and_drop():
    seen = []
    screen = Screen(lambda: board(seen))
    card, zone = screen.built
    screen.drag(screen.center(card), screen.center(zone))
    assert seen == [{"id": 7}]
    screen.click(card)
    assert seen == [{"id": 7}, "click"]


def test_drop_styles_and_escape():
    seen = []
    screen = Screen(lambda: board(seen))
    card, zone = screen.built
    x, y, _, _ = screen.rect(zone)

    def corner():
        width, _, pixels = screen.ui.image()
        return tuple(pixels[(int(y + 5) * width + int(x + 5)) * 3:][:3])

    plain = corner()
    screen.move(*screen.center(card))
    screen.ui.press()
    screen.move(*screen.center(zone))
    assert corner() == (0, 255, 0) != plain
    screen.key("Escape")
    assert corner() == plain
    screen.ui.release()
    screen.settle()
    assert seen == []


@pytest.mark.parametrize("target", [{"drag_group": "other"}, {"disabled": True}])
def test_targets_that_do_not_take_the_card(target):
    seen = []
    screen = Screen(lambda: board(seen, **target))
    card, zone = screen.built
    screen.drag(screen.center(card), screen.center(zone))
    assert seen == []


def test_removing_the_card_while_it_is_dragged():
    seen = []
    screen = Screen(lambda: board(seen))
    card, zone = screen.built
    screen.move(*screen.center(card))
    screen.ui.press()
    screen.move(*screen.center(zone))
    card.remove()
    screen.settle()
    screen.move(5, 5)
    screen.ui.release()
    screen.settle()
    assert seen == []


def test_files_go_to_the_widget_under_the_pointer():
    seen = []

    def main():
        with ly.row(gap=20, p=20):
            ly.box(w=100, h=100, on_files=lambda paths: seen.append(("a", paths)))
            return ly.box(w=100, h=100, on_files=lambda paths: seen.append(("b", paths)))

    screen = Screen(main)
    screen.move(*screen.center(screen.built))
    screen.ui.files(["one.txt", "two.txt"])
    screen.settle()
    screen.move(500, 500)
    screen.ui.files(["three.txt"])
    screen.settle()
    assert seen == [("b", ["one.txt", "two.txt"])]
