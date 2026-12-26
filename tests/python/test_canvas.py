import pytest

import layrs as ly
from layrs import _layrs
from layrs.charts import _show, _ticks
from screen import Screen


@pytest.fixture(autouse=True)
def english(monkeypatch):
    monkeypatch.setattr(_layrs, "spanish", lambda: False)


def test_canvas_draws_again_when_its_size_or_a_state_changes():
    radius, seen = ly.state(10), []

    def draw(p):
        seen.append((p.width, p.height, radius()))
        p.circle(50, 50, radius(), fill="primary")

    screen = Screen(lambda: ly.canvas(draw, w=200, h=100))
    assert seen == [(200, 100, 10)]
    radius.set(20)
    screen.settle()
    assert seen[-1] == (200, 100, 20) and len(seen) == 2


def test_canvas_reports_the_pointer_in_its_own_coordinates():
    seen = []

    def main():
        with ly.box(p=30):
            return ly.canvas(lambda p: None, w=200, h=100, on_press=lambda at: seen.append(("press", at)),
                             on_drag=lambda at: seen.append(("drag", at)), on_release=lambda at: seen.append(("release", at)),
                             on_move=lambda at: seen.append(("move", at)))

    screen = Screen(main)
    screen.drag((40, 50), (60, 70))
    screen.move(400, 400)
    assert seen == [("move", (10, 20)), ("press", (10, 20)), ("drag", (30, 40)), ("release", (30, 40)), ("move", None)]


def test_canvas_paints_and_clips():
    def main():
        with ly.box(p=20, bg="#ffffff", w="100%", h="100%"):
            ly.canvas(lambda p: p.rect(-50, -50, 500, 100, fill="#ff0000"), w=100, h=100)

    width, _, pixels = Screen(main, 200, 200).ui.image()
    at = lambda x, y: tuple(pixels[(y * width + x) * 3:][:3])
    assert at(30, 30) == (255, 0, 0)
    assert at(30, 90) == at(10, 30) == at(130, 30) == (255, 255, 255)


@pytest.mark.parametrize("draw, message", [
    (lambda p: p.circle(0, float("nan"), 5), "finite"),
    (lambda p: p.path("M 0 zero"), "invalid path"),
    (lambda p: p.rect(0, 0, 5, 5, fill="nothing"), "nothing"),
    (lambda p: p.text(0, 0, "a", anchor="left"), "anchor"),
])
def test_wrong_drawings_say_what_is_wrong(draw, message):
    node = ly.canvas(lambda p: None)
    painter = ly.Painter(10, 10)
    with pytest.raises(ValueError, match=message):
        draw(painter)
        _layrs.set_drawing(node.id, painter._ops)


def test_ticks_and_numbers():
    assert _ticks(0, 97, 5) == [0, 20, 40, 60, 80, 100]
    assert _ticks(-3, 4, 4) == [-4, -2, 0, 2, 4]
    assert _ticks(0, 0, 4)[0] == 0 and _ticks(5, 5, 4)[-1] >= 5
    assert [_show(v) for v in (1234567, 0.25, 12.5, 150.04, -3)] == ["1,234,567", "0.25", "12.5", "150", "-3"]


def test_numbers_in_spanish(monkeypatch):
    monkeypatch.setattr(_layrs, "spanish", lambda: True)
    assert [_show(v) for v in (1234567, 12.5)] == ["1.234.567", "12,5"]


CHARTS = [
    lambda labels, values: ly.line_chart(labels, values, area=True, smooth=True, markers=True),
    lambda labels, values: ly.bar_chart(labels, values),
    lambda labels, values: ly.bar_chart(labels, values, stacked=True),
    lambda labels, values: ly.bar_chart(labels, values, horizontal=True, stacked=True),
    lambda labels, values: ly.line_chart(labels, values, axes=False, legend=False, h=40),
]


@pytest.mark.parametrize("chart", CHARTS)
@pytest.mark.parametrize("labels, values", [
    ([], []), ([], {}), (["a"], [None]), (["a"], [0]), (["a"], [5]), (["a", "b"], [-1, -2]),
    (["a", "b", "c"], {"x": [1, None, 3], "y": [float("nan"), 2, -2]}), (range(300), {"x": list(range(300))}),
])
def test_charts_draw_any_data(chart, labels, values, capsys):
    screen = Screen(lambda: chart(labels, values), 400, 300)
    for x in (0, 60, 200, 399):
        screen.move(x, 120)
    screen.ui.image()
    assert capsys.readouterr().err == ""


def test_charts_follow_the_data():
    values = ly.state({"Sales": [1, 2]})
    screen = Screen(lambda: ly.line_chart(["Jan", "Feb"], values))
    assert screen.texts() == []
    values.set({"Sales": [1, 2], "Costs": [3, 4]})
    screen.settle()
    assert screen.texts() == ["Sales", "Costs"]


@pytest.mark.parametrize("build, message", [
    (lambda: ly.line_chart(["a"], [1, 2]), "1 labels and 2 values"),
    (lambda: ly.bar_chart(["a"], ["x"]), "numbers"),
    (lambda: ly.bar_chart(["a"], {str(i): [i] for i in range(9)}), "8 series"),
    (lambda: ly.pie_chart(["a"], [-1]), "negative"),
    (lambda: ly.pie_chart(["a"], [1], hole=2), "hole"),
])
def test_wrong_chart_data_is_reported(build, message):
    with pytest.raises((ValueError, TypeError), match=message):
        build()


def test_pie_shows_shares_and_groups_the_smallest():
    screen = Screen(lambda: ly.pie_chart(["Rent", "Food"], [75, 25]))
    assert screen.texts() == ["Rent", "75%", "Food", "25%"]
    many = Screen(lambda: ly.pie_chart([f"n{i}" for i in range(12)], [1] * 12))
    assert many.texts()[-2:] == ["Other", "41.7%"] and len(many.texts()) == 16
    empty = Screen(lambda: ly.pie_chart(["a"], [0]))
    assert empty.texts() == ["a", "0%"]
