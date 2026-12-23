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


def _scroll_event(node, y, height=200.0):
    from layrs.widgets import handlers

    handlers[node.id]["scroll"]((0.0, y, 300.0, height))


def test_list_renders_only_visible_rows():
    built = []
    lst = ly.list(range(100_000), row=lambda item, i: built.append(i) or ly.text(f"fila {item}"),
                  row_height=40, overscan=2, h=200)
    assert lst.visible == list(range(0, 33))
    _scroll_event(lst, 0.0)
    assert lst.visible == list(range(0, 8))
    _scroll_event(lst, 40_000.0)
    assert lst.visible == list(range(998, 1008))
    assert lst._list.heights == [998 * 40, (100_000 - 1008) * 40]
    assert len(built) == 33 + 10
    _scroll_event(lst, 40_040.0)
    assert lst.visible == list(range(999, 1009))
    assert len(built) == 44
    _layrs.flush()


def test_list_follows_items_signal_and_disposes_rows():
    items = ly.state(["a", "b", "c"])
    label = ly.state("x")
    rows = []

    def row(item):
        rows.append(ly.text(lambda: f"{item}{label()}"))

    lst = ly.list(items, row=row, row_height=30, h=90)
    first = rows[:3]
    assert all(len(r._effects) == 1 for r in first)
    items.set(["d", "e"])
    assert lst.visible == [0, 1]
    assert all(not r._effects[0].deps for r in first), "removed rows release their effects"
    label.set("y")
    assert len(rows) == 5, "reading signals inside a row does not re-render the list"
    _layrs.flush()


def test_list_validates_arguments():
    with pytest.raises(ValueError, match="gap"):
        ly.list([], row=ly.text, gap=4)
    with pytest.raises(TypeError, match="row"):
        ly.list([], row=None)


def test_removing_a_node_disposes_nested_effects():
    name = ly.state("a")
    with ly.column() as outer:
        with ly.row():
            inner = ly.text(lambda: name())
    outer.remove()
    assert not inner._effects[0].deps
    _layrs.flush()


def test_dispatch_keeps_only_latest_scroll_per_node(monkeypatch):
    import sys

    app = sys.modules["layrs.app"]
    pending = [("scroll", 1, (0, 10, 0, 0)), ("click", 2, None), ("scroll", 1, (0, 30, 0, 0)), ("scroll", 3, (0, 5, 0, 0))]
    monkeypatch.setattr(app._layrs, "next_event", lambda timeout=None: pending.pop(0) if pending else None)
    batch = app._batch(("scroll", 1, (0, 0, 0, 0)))
    assert batch == [("click", 2, None), ("scroll", 1, (0, 30, 0, 0)), ("scroll", 3, (0, 5, 0, 0))]


def test_configurable_styles_and_theme():
    ly.input(password="*", placeholder_color="red-500", selection_color="primary/50", caret_color="danger")
    ly.scroll(scrollbar="always", scrollbar_color="primary", scrollbar_size=10)
    ly.theme(scrollbar={"show": "never", "size": 8, "min_thumb": 30}, scroll_step=64, input_width=260,
             caret_blink=0, double_click=400, placeholder_color="muted/70")
    with pytest.raises(ValueError, match="scrollbar"):
        ly.scroll(scrollbar="sometimes")
    with pytest.raises(ValueError, match="scroll_step"):
        ly.theme(scroll_step=0)
    with pytest.raises(ValueError, match="password"):
        ly.input(password="**")
    _layrs.flush()
