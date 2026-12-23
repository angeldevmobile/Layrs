import pytest

import layrs as ly
from layrs import _layrs


def test_signal_notifies_effects():
    count = ly.state(0)
    seen = []
    ly.effect(lambda: seen.append(count()))
    count.set(1)
    count.set(1)
    count.update(lambda n: n + 1)
    assert seen == [0, 1, 2]


def test_store_fields_are_signals():
    s = ly.state(view="commits", loading=True)
    seen = []
    ly.effect(lambda: seen.append(s.view()))
    s.view = "branches"
    assert seen == ["commits", "branches"]
    assert s.loading.peek() is True


def test_effect_tracks_only_current_dependencies():
    flag, a, b = ly.state(True), ly.state("a"), ly.state("b")
    runs = []
    ly.effect(lambda: runs.append(a() if flag() else b()))
    flag.set(False)
    a.set("a2")
    assert runs == ["a", "b"]


def test_styles_merge_with_pipe():
    card = ly.style(bg="surface", radius=12, hover={"bg": "subtle"})
    danger = card | ly.style(bg="danger/10", hover={"border": "1 danger"})
    assert danger.props["bg"] == "danger/10"
    assert danger.props["radius"] == 12
    assert danger.props["hover"] == {"bg": "subtle", "border": "1 danger"}


def test_widgets_build_a_tree():
    with ly.column(gap=8) as col:
        label = ly.text("Hola", size="lg")
        btn = ly.button("Ok", on_click=lambda: None)
    assert col.id < label.id < btn.id
    _layrs.flush()


def test_reactive_text_and_props():
    name = ly.state("Ana")
    ly.text(lambda: f"Hola {name()}", color=lambda: "primary" if name() == "Ana" else "muted")
    name.set("Luis")
    _layrs.flush()


@pytest.mark.parametrize(
    "props, fragment",
    [
        ({"colour": "red-500"}, "colour"),
        ({"bg": "blue-555"}, "blue-555"),
        ({"w": "ancho"}, "ancho"),
        ({"direction": "diagonal"}, "diagonal"),
        ({"hover": {"bg": "#12"}}, "hover"),
    ],
)
def test_invalid_styles_raise_clear_errors(props, fragment):
    with pytest.raises(ValueError, match=fragment):
        ly.box(**props)


def test_theme_validation():
    ly.theme(colors={"primary": "#7c3aed"}, mode="dark", radius=8)
    with pytest.raises(ValueError):
        ly.theme(mode="sepia")
    with pytest.raises(ValueError):
        ly.theme(colors={"primary": "primary"})


def test_input_bind_follows_ui_changes():
    from layrs.widgets import handlers

    name = ly.state("Ana")
    seen = []
    field = ly.input(bind=name, placeholder="Nombre", on_change=seen.append, on_submit=lambda: seen.append("ok"))
    handlers[field.id]["change"]("Luis")
    handlers[field.id]["submit"]()
    assert name() == "Luis"
    assert seen == ["Luis", "ok"]
    name.set("Eva")
    _layrs.flush()


def test_input_validates_arguments():
    with pytest.raises(TypeError, match="bind"):
        ly.input(bind="texto")
    with pytest.raises(TypeError, match="on_submit"):
        ly.input(on_submit="no")
    ly.input(password=True, w="100%")
    _layrs.flush()


def test_scroll_splits_props_between_viewport_and_content():
    from layrs.widgets import _split

    outer, inner = _split({"h": 200, "bg": "surface", "gap": 8, "p": 12, "direction": "row"})
    assert outer == {"h": 200, "bg": "surface"}
    assert inner == {"gap": 8, "p": 12, "direction": "row"}
    with ly.scroll(h=200, gap=8, p=12, bg="surface") as area:
        item = ly.text("fila")
    assert area.content == area.id + 1 and item.id > area.content
    area.scroll_to(y="end")
    with pytest.raises(ValueError, match="axis"):
        ly.scroll(axis="z")
