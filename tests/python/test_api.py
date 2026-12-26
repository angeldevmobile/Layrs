import importlib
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


def _range(node, start, end):
    from layrs.widgets import handlers

    handlers[node.id]["range"]((start, end))


def test_list_builds_only_the_requested_range():
    built = []
    lst = ly.list(range(1_000_000), row=lambda item, i: built.append(i) or ly.text(f"fila {item}"), h=200)
    first = lst.visible
    assert first and first[0] == 0 and len(first) < 40
    _range(lst, 998, 1008)
    assert lst.visible == list(range(998, 1008))
    _range(lst, 999, 1009)
    assert lst.visible == list(range(999, 1009))
    assert built.count(1000) == 1, "rows still in range are not rebuilt"
    lst._rows.show(5000, 5010, 1000)
    assert lst.visible == [1000] + list(range(5000, 5010)), "the focused row is kept out of range"
    _layrs.flush()


def test_list_reuses_rows_by_key_when_items_change():
    items = ly.state([{"id": i, "name": f"n{i}"} for i in range(5)])
    built = []

    def row(item):
        built.append(item["id"])
        ly.text(item["name"])

    lst = ly.list(items, row=row, key=lambda it: it["id"], h=200)
    _range(lst, 0, 5)
    assert built == [0, 1, 2, 3, 4]
    data = items.peek()
    items.set([{"id": 9, "name": "nuevo"}] + data[:2] + [{"id": 2, "name": "cambiado"}] + data[3:])
    assert lst.visible == [1, 2, 4, 5], "rows 0, 1, 3, 4 are kept and moved one place down"
    _range(lst, 0, 6)
    assert built == [0, 1, 2, 3, 4, 9, 2], "only the new item and the changed one are built"
    _layrs.flush()


def test_list_disposes_rows_that_leave():
    items = ly.state(["a", "b", "c"])
    label = ly.state("x")
    rows = []

    def row(item):
        rows.append(ly.text(lambda: f"{item}{label()}"))

    lst = ly.list(items, row=row, h=90)
    _range(lst, 0, 3)
    first = rows[:3]
    items.set(["d", "e"])
    _range(lst, 0, 2)
    assert lst.visible == [0, 1]
    assert all(not r._effects[0].deps for r in first), "removed rows release their effects"
    label.set("y")
    assert len(rows) == 5, "reading signals inside a row does not re-render the list"
    _layrs.flush()


def test_list_validates_arguments():
    with pytest.raises(ValueError, match="estimate"):
        ly.list([], row=ly.text, estimate=0)
    with pytest.raises(TypeError, match="row"):
        ly.list([], row=None)
    with pytest.raises(TypeError, match="key"):
        ly.list([], row=ly.text, key="id")
    ly.list(["a"], row=ly.text, gap=8, estimate=32, overscan=400)
    _layrs.flush()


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
    pending = [("scroll", 1, (0, 10, 0, 0)), ("click", 2, None), ("range", 1, (0, 9)), ("scroll", 1, (0, 30, 0, 0)),
               ("scroll", 3, (0, 5, 0, 0)), ("range", 1, (2, 12))]
    monkeypatch.setattr(app._layrs, "next_event", lambda timeout=None: pending.pop(0) if pending else None)
    batch = app._batch(("scroll", 1, (0, 0, 0, 0)))
    assert batch == [("click", 2, None), ("scroll", 1, (0, 30, 0, 0)), ("scroll", 3, (0, 5, 0, 0)), ("range", 1, (2, 12))]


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


def test_nav_binds_selection_and_follows_items():
    from layrs.widgets import handlers

    view = ly.state("branches")
    changes = []
    menu = ly.nav([("commits", "C", "Commits"), ("branches", "Ramas"), {"value": "status", "label": "Cambios"}],
                  bind=view, on_change=changes.append, labels_from="md")
    items = list(menu._owned.values())
    assert len(items) == 3
    handlers[items[0].id]["click"]()
    assert view() == "commits" and changes == ["commits"]

    options = ly.state(["a", "b"])
    free = ly.nav(options, direction="row")
    assert len(free._owned) == 2
    options.set(["a", "b", "c"])
    assert len(free._owned) == 3
    _layrs.flush()


def test_nav_defaults_to_first_item_and_validates():
    current = ly.state(None)
    ly.nav(["uno", "dos"], bind=current)
    assert current() == "uno"
    with pytest.raises(TypeError, match="bind"):
        ly.nav(["a"], bind="a")
    with pytest.raises(ValueError, match="value"):
        ly.nav([{"label": "sin valor"}])
    _layrs.flush()


def test_icons_validate_names_and_suggest():
    ok = ly.icon("git-commit", size=24, stroke=1.5, color="primary")
    assert isinstance(ok, ly.Node)
    with pytest.raises(ValueError, match="git-commit"):
        ly.icon("git-comit")
    name = ly.state("x")
    ly.icon(name)
    name.set("check")
    assert "check" in ly.icon.names() and len(ly.icon.names()) > 2000
    assert "ISC" in ly.icon.license()
    _layrs.flush()


def test_nav_uses_lucide_names_as_icons():
    menu = ly.nav([("a", "house", "Inicio"), ("b", "●", "Punto")])
    ly.nav(["x", "y"], arrows=False)
    _layrs.flush()
    assert len(menu._owned) == 2


def test_transition_and_easing_values():
    ly.button("Ok", transition="200ms", easing="ease-out")
    ly.box(transition=0.2, hover={"bg": "subtle"})
    ly.theme(transition=180, easing="ease-in-out")
    with pytest.raises(ValueError, match="easing"):
        ly.box(easing="rebote")
    with pytest.raises(ValueError, match="transition"):
        ly.box(transition="rápido")
    with pytest.raises(ValueError, match="transition"):
        ly.theme(transition=-5)
    ly.theme(transition=120, easing="ease")
    _layrs.flush()


def test_enter_exit_presets():
    assert ly.fade.props == {"enter": {"opacity": 0}, "exit": {"opacity": 0}}
    assert ly.slide("left", 20).props["enter"] == {"opacity": 0, "translate_x": 20}
    merged = ly.pop | ly.style(enter={"opacity": 0.5})
    assert merged.props["enter"] == {"opacity": 0.5, "scale": 0.95}
    node = ly.box(style=ly.slide(), visible=ly.state(False), transition=200)
    node.remove()
    with pytest.raises(ValueError, match="direction"):
        ly.slide("arriba")
    with pytest.raises(ValueError):
        ly.box(enter={"opacidad": 0})
    _layrs.flush()


def test_collapse_presets_combine():
    merged = ly.pop | ly.collapse
    assert merged.props["exit"] == {"opacity": 0, "scale": 0.95, "h": 0}
    assert ly.collapse_x.props["enter"] == {"w": 0}
    ly.box(style=merged, transition=200)
    _layrs.flush()


def test_unknown_theme_colors_raise_with_suggestion():
    ly.theme(colors={"brand": "#ff6600"}, dark={"brand-soft": "#ffaa55"})
    ly.box(bg="brand/50", border="1 brand-soft", hover={"color": "brand"})
    with pytest.raises(ValueError, match="did you mean 'brand'"):
        ly.box(bg="brnad")
    with pytest.raises(ValueError, match="primary"):
        ly.text("x", hover={"color": "primay"})
    with pytest.raises(ValueError, match="unknown color 'nada'"):
        ly.box(border={"base": "1 subtle", "md": "1 nada"})
    with pytest.raises(ValueError, match="unknown color"):
        ly.theme(selection_color="resaltado")
    _layrs.flush()


def test_focus_ring_styles_and_theme():
    ly.button("Ok", ring="2 dashed primary", ring_offset=4, focus_visible={"ring": "3 success"})
    ly.theme(focus_ring="2 primary/60", focus_ring_offset=2)
    focusable = ly.box(on_click=lambda: None)
    focusable.focus()
    with pytest.raises(ValueError, match="unknown color"):
        ly.box(focus_visible={"ring": "2 primero"})
    _layrs.flush()


def test_any_node_takes_focus_handlers():
    from layrs.widgets import handlers

    seen = []
    row = ly.box(on_click=lambda: None, on_focus=lambda: seen.append("in"), on_blur=lambda: seen.append("out"))
    handlers[row.id]["focus"]()
    handlers[row.id]["blur"]()
    assert seen == ["in", "out"]
    with pytest.raises(TypeError, match="on_focus"):
        ly.box(on_focus="no")
    _layrs.flush()


def test_focusable_accepts_values_and_signals():
    ly.button("Negrita", on_click=lambda: None, focusable=False)
    ly.box(on_click=lambda: None, focusable=True)
    allowed = ly.state(True)
    ly.button("Guardar", focusable=allowed)
    allowed.set(False)
    _layrs.flush()


def test_alt_and_live_reach_rust(monkeypatch):
    from layrs import widgets

    alts, lives = [], []
    monkeypatch.setattr(widgets._layrs, "set_alt", lambda node_id, text=None: alts.append((node_id, text)))
    monkeypatch.setattr(widgets._layrs, "set_live", lambda node_id, live: lives.append((node_id, live)))
    close = ly.button("", alt="Cerrar")
    count = ly.state(3)
    shown = ly.text(lambda: str(count()), alt=lambda: f"{count()} resultados", live=True)
    urgent = ly.text("Error", live="assertive")
    plain = ly.icon("x")
    count.set(4)
    assert alts == [(close.id, "Cerrar"), (shown.id, "3 resultados"), (shown.id, "4 resultados")]
    assert lives == [(shown.id, "polite"), (urgent.id, "assertive")]
    assert all(node_id != plain.id for node_id, _ in alts)
    with pytest.raises(ValueError, match="live"):
        ly.text("x", live="loud")
    _layrs.flush()


def test_buttons_are_clickable_even_without_on_click(monkeypatch):
    from layrs import widgets

    seen = {}
    real = widgets._layrs.create

    def spy(node_id, kind, parent, styles, text, clickable, index):
        seen[node_id] = clickable
        return real(node_id, kind, parent, styles, text, clickable, index)

    monkeypatch.setattr(widgets._layrs, "create", spy)
    bare = ly.button("Sin acción")
    plain_box = ly.box()
    clickable_box = ly.box(on_click=lambda: None)
    assert seen[bare.id] is True
    assert seen[plain_box.id] is False
    assert seen[clickable_box.id] is True
    _layrs.flush()


def _serve_briefly(fn):
    import asyncio
    app = importlib.import_module("layrs.app")

    async def main():
        asyncio.get_running_loop().set_task_factory(app._task_factory)
        fn()
        await asyncio.sleep(0.05)

    asyncio.run(main())


def test_async_callbacks_send_changes_after_every_await():
    import asyncio
    app = importlib.import_module("layrs.app")
    from layrs.widgets import handlers

    label = ly.state("a")
    ly.text(label)
    _layrs.flush()
    seen = []

    async def work():
        await asyncio.sleep(0)
        label.set("b")
        await asyncio.sleep(0)
        seen.append(_layrs.has_pending())
        label.set("c")

    button = ly.button("Ir", on_click=work)
    _serve_briefly(lambda: app._handle([("click", button.id, None)], asyncio.Event()))
    assert seen == [False], "lo cambiado antes de un await ya se envió"
    assert not _layrs.has_pending(), "y lo del final también"
    assert handlers[button.id]["click"] is work


def test_errors_in_async_callbacks_are_reported(capsys):
    app = importlib.import_module("layrs.app")

    async def broken():
        raise RuntimeError("falló la carga")

    _serve_briefly(lambda: app._call(broken))
    assert "falló la carga" in capsys.readouterr().err


def test_on_start_registers_functions():
    app = importlib.import_module("layrs.app")

    async def load():
        pass

    before = list(app._on_start)
    assert ly.on_start(load) is load
    assert app._on_start[-1] is load
    app._on_start[:] = before
    with pytest.raises(TypeError, match="on_start"):
        ly.on_start("no")


def test_call_soon_brings_work_from_other_threads():
    import asyncio
    import threading

    app = importlib.import_module("layrs.app")
    count = ly.state(0)
    early = ly.state("")
    ly.call_soon(early.set, "antes")
    errors = []

    def worker():
        try:
            count.set(99)
        except RuntimeError as e:
            errors.append(str(e))
        for _ in range(3):
            ly.call_soon(count.update, lambda n: n + 1)

    async def main():
        app._attach(asyncio.get_running_loop())
        try:
            assert early() == "antes", "lo pedido antes de arrancar se ejecuta al arrancar"
            thread = threading.Thread(target=worker)
            thread.start()
            await asyncio.to_thread(thread.join)
            await asyncio.sleep(0.05)
        finally:
            app._detach()

    asyncio.run(main())
    assert count() == 3
    assert errors and "ly.call_soon" in errors[0], "cambiar el estado desde otro hilo da un error claro"
    count.set(4)
    assert count() == 4, "sin app abierta, cualquier hilo puede cambiarlo"
    with pytest.raises(TypeError, match="call_soon"):
        ly.call_soon("no")
    _layrs.flush()


def test_switch_builds_views_lazily_and_keeps_them_alive():
    view = ly.state("a")
    built = []
    label = ly.state("x")

    def make(name):
        def build():
            built.append(name)
            ly.text(lambda: f"{name}{label()}")
        return build

    with ly.switch(view, keep_alive=True, grow=True) as kept:
        ly.case("a", make("a"))
        ly.case("b", make("b"))
    assert built == ["a"], "solo se construye la vista activa"
    view.set("b")
    view.set("a")
    view.set("b")
    assert built == ["a", "b"], "con keep_alive cada vista se construye una sola vez"
    assert kept.current == "b"
    first_a = [c for c in kept._cases if c.value == "a"][0]
    assert first_a.node is not None and not first_a.visible()

    other = ly.state(1)
    with ly.switch(other) as fresh:
        ly.case(1, make("uno"))
        ly.case(2, make("dos"), keep_alive=True)
    view_one = fresh._cases[0].node
    text_effect = list(view_one._owned.values())[0]._effects[0]
    other.set(2)
    assert fresh._cases[0].node is None, "sin keep_alive la vista se destruye"
    assert not text_effect.deps, "y sus efectos se liberan"
    other.set(1)
    other.set(3)
    assert fresh.current is None, "un valor sin caso no muestra nada"
    assert built == ["a", "b", "uno", "dos", "uno"]
    _layrs.flush()


def test_switch_validates_cases():
    with pytest.raises(RuntimeError, match="ly.switch"):
        ly.case("a", lambda: None)
    with pytest.raises(ValueError, match="'a'"):
        with ly.switch("a"):
            ly.case("a", lambda: None)
            ly.case("a", lambda: None)
    with pytest.raises(TypeError, match="function"):
        with ly.switch("a"):
            ly.case("a", "no")
    from layrs.switch import _open
    assert _open == []
    _layrs.flush()


def test_spinner_takes_size_color_and_visibility():
    loading = ly.state(True)
    ly.spinner()
    ly.spinner(size=32, stroke=3, color="danger", visible=loading, m=24)
    loading.set(False)
    with pytest.raises(ValueError):
        ly.spinner(color="rojoo")
    _layrs.flush()


def test_dynamic_rebuilds_when_what_it_read_changes():
    detail = ly.state(None)
    other = ly.state(0)
    runs = []

    def build():
        d = detail()
        runs.append(d)
        if d is None:
            ly.text("vacío")
        else:
            for line in d:
                ly.text(lambda line=line: f"{line} {other()}")

    area = ly.dynamic(build, p=8)
    assert runs == [None] and len(area._owned) == 1
    detail.set(["a", "b"])
    assert len(area._owned) == 2
    first = list(area._owned.values())[0]
    other.set(1)
    assert runs == [None, ["a", "b"]], "lo que leen los hijos no reconstruye la zona"
    detail.set(None)
    assert len(area._owned) == 1
    assert not first._effects[0].deps, "los nodos anteriores liberan sus efectos"
    with pytest.raises(TypeError, match="dynamic"):
        ly.dynamic("no")
    _layrs.flush()


def test_selected_drives_the_active_state(monkeypatch):
    from layrs import widgets

    calls = []
    real = widgets._layrs.set_active
    monkeypatch.setattr(widgets._layrs, "set_active", lambda i, on: calls.append((i, on)) or real(i, on))
    current = ly.state("a")
    row_a = ly.box(selected=lambda: current() == "a", hover={"bg": "subtle"})
    row_b = ly.box(selected=lambda: current() == "b", active={"bg": "danger/20"})
    plain = ly.box(selected=False)
    assert calls == [(row_a.id, True)], "solo se avisa a Rust de la fila seleccionada al crearla"
    current.set("b")
    assert sorted(calls[1:]) == sorted([(row_a.id, False), (row_b.id, True)])
    assert plain.id not in [i for i, _ in calls]
    _layrs.flush()


def test_list_axis_accepts_y_and_both():
    ly.list(["a"], row=lambda s: ly.text(s), axis="both", h=100)
    with pytest.raises(ValueError, match="axis"):
        ly.list(["a"], row=lambda s: ly.text(s), axis="x")
    _layrs.flush()


def test_dialog_builds_inside_its_panel_and_closes_its_signal():
    from layrs import widgets

    open_ = ly.state(False)
    with ly.column() as view:
        with ly.dialog(open_, w=300) as dlg:
            label = ly.text("¿Seguro?")
    assert dlg.panel != dlg.id
    assert label._owner is dlg
    widgets.handlers[dlg.id]["dismiss"]()
    assert open_.peek() is False
    open_.set(True)
    widgets.handlers[dlg.id]["dismiss"]()
    assert open_.peek() is False
    closed = []
    ly.dialog(True, on_close=lambda: closed.append(1))
    with pytest.raises(TypeError, match="open="):
        ly.dialog("sí")
    view.remove()
    _layrs.flush()


def test_app_render_accepts_auto_cpu_gpu():
    app = importlib.import_module("layrs.app")
    for mode in ("auto", "cpu", "gpu"):
        ly.app(title="t", render=mode)(lambda: None)
        assert app._app["render"] == mode
    with pytest.raises(ValueError, match="render='vulkan'"):
        ly.app(render="vulkan")
    ly.app()(lambda: None)
    assert app._app["render"] == "auto"


def test_file_dialogs_pass_options_and_return_paths(monkeypatch):
    import asyncio
    from layrs import files

    calls = []

    def fake(mode, title=None, filters=(), folder=None, name=None):
        calls.append((mode, title, filters, folder, name))
        return {"open": ["C:/a.png"], "open_many": ["C:/a.png", "C:/b.jpg"], "folder": [], "save": ["C:/informe.csv"]}[mode]

    monkeypatch.setattr(files._layrs, "file_dialog", fake)

    async def flow():
        one = await ly.open_file(title="Abrir imagen", filters={"Imágenes": ["*.png", ".jpg", "gif"], "Todo": []})
        many = await ly.open_files(folder="C:/fotos")
        folder = await ly.open_folder(title="Elige el repositorio")
        saved = await ly.save_file(name="informe.csv", filters={"CSV": "csv"})
        return one, many, folder, saved

    one, many, folder, saved = asyncio.run(flow())
    assert one == "C:/a.png" and many == ["C:/a.png", "C:/b.jpg"] and saved == "C:/informe.csv"
    assert folder is None, "cancelar devuelve None"
    assert calls[0] == ("open", "Abrir imagen", [("Imágenes", ["png", "jpg", "gif"]), ("Todo", ["*"])], None, None)
    assert calls[1][3] == "C:/fotos"
    assert calls[3] == ("save", None, [("CSV", ["csv"])], None, "informe.csv")
    with pytest.raises(TypeError, match="filters"):
        asyncio.run(ly.open_file(filters=["png"]))
    with pytest.raises(TypeError, match="title"):
        asyncio.run(ly.open_folder(title=3))


def test_menus_build_update_and_clean_up(monkeypatch):
    from layrs import menus, widgets

    sent = []
    for name in ("menu_bar", "popup_menu", "tray", "tray_menu", "tray_icon", "tray_tooltip", "window"):
        monkeypatch.setattr(menus._layrs, name, lambda *a, n=name: sent.append((n, *a)))
    monkeypatch.setattr(menus._layrs, "menu_update", lambda i, **k: sent.append(("update", i, k)))

    clicks, on, busy = [], ly.state(True), ly.state(False)
    ly.menu_bar([ly.menu("&Archivo", [ly.menu_item("Abrir", lambda: clicks.append(1), key="Ctrl+O", disabled=busy), "-", None,
                                      ly.menu_item("Ver", checked=on)])])
    (_, [(_, label, _, _, _, (item, separator, check))]) = sent.pop()
    assert label == "&Archivo" and separator is None
    assert item[1:] == ("Abrir", "Ctrl+O", True, None, None) and check[4] is True
    widgets.handlers[item[0]]["click"]()
    assert clicks == [1]
    busy.set(True)
    on.set(False)
    assert sent == [("update", item[0], {"enabled": False}), ("update", check[0], {"checked": False})]

    names = ly.state(["a"])
    sent.clear()
    ly.menu_bar(lambda: [ly.menu_item(n, lambda: None) for n in names()])
    assert item[0] not in widgets.handlers
    names.set(["a", "b"])
    assert [len(s[1]) for s in sent] == [1, 2]
    ly.menu_bar(None)
    names.set([])
    assert sent[-1] == ("menu_bar", None) and not menus._bar.ids

    node = ly.text("fila", context_menu=lambda: [ly.menu_item("Borrar", lambda: clicks.append(2))])
    widgets.handlers[node.id]["context"]()
    kind, [entry] = sent.pop()
    assert kind == "popup_menu"
    widgets.handlers[entry[0]]["click"]()
    assert clicks == [1, 2]

    tip = ly.state("uno")
    ly.tray("bell", tooltip=tip, close_to_tray=True, menu=[ly.menu_item("Salir", ly.quit)])
    assert [s[0] for s in sent] == ["menu_bar", "menu_bar", "menu_bar", "tray", "tray_menu"]
    assert sent[-2][2:] == ("bell", "primary", "uno", True)
    tip.set("dos")
    assert sent[-1] == ("tray_tooltip", "dos")
    ly.tray(None)
    assert sent[-1] == ("window", "remove_tray")

    with pytest.raises(ValueError, match="shortcut"):
        ly.menu_item("x", key="Ctrl+Nada")
    with pytest.raises(TypeError, match="menu_item"):
        ly.menu("x", ["texto"])
    with pytest.raises(ValueError, match="Lucide"):
        ly.tray("no-existe")
    with pytest.raises(TypeError, match="context_menu"):
        ly.text("x", context_menu="x")
    node.remove()
    _layrs.flush()


def test_notify_routes_clicks_and_forgets_old_ones(monkeypatch):
    from layrs import menus, widgets

    sent, clicks = [], []
    monkeypatch.setattr(menus._layrs, "notify", lambda *a: sent.append(a))
    ly.notify("Listo", 3, on_click=lambda: clicks.append(1))
    first = sent[0][0]
    assert sent[0][1:] == ("Listo", "3")
    widgets.handlers[first]["click"]()
    assert clicks == [1]
    for _ in range(menus._NOTICES_KEPT):
        ly.notify("Otra")
    assert first not in widgets.handlers
    assert widgets.handlers[sent[-1][0]]["click"] is ly.show_window
    with pytest.raises(TypeError, match="on_click"):
        ly.notify("x", on_click=3)


def test_an_empty_context_menu_turns_off_the_edit_menu(monkeypatch):
    from layrs import widgets

    sent = []
    monkeypatch.setattr(widgets._layrs, "set_context", lambda i, on: sent.append(on))
    ly.input()
    ly.input(context_menu=[])
    ly.input(context_menu=lambda: [ly.menu_item("Limpiar")])
    assert sent == [False, True]


def test_typed_styles_match_the_engine():
    import re
    from pathlib import Path

    from layrs import _types

    rust = (Path(__file__).parents[2] / "crates/layrs-style/src/decl.rs").read_text(encoding="utf-8")
    known = set(re.findall(r'^            "(\w+)" => (?:self\.\w+ = |\{)', rust, re.M))
    assert len(known) > 70
    assert set(_types.Layer.__annotations__) == known
    states = {"hover", "pressed", "focus", "focus_visible", "active", "drop", "enter", "exit", "disabled"}
    assert set(_types.StyleProps.__annotations__) == known | states
    own = {"focusable", "selected", "alt", "live", "context_menu", "style", "on_click", "on_focus", "on_blur", "tooltip",
           "drag", "drag_group", "on_drop", "on_files"}
    assert set(_types.BoxProps.__annotations__) == known | states | own


def test_textarea_binds_and_validates():
    from layrs.widgets import handlers

    note = ly.state("uno\ndos")
    area = ly.textarea(bind=note, rows=2, max_rows=6, placeholder="Nota", h=200, style={"py": 20})
    handlers[area.id]["change"]("uno\ntres")
    assert note() == "uno\ntres"
    note.set("otra")
    ly.textarea("fijo", disabled=ly.state(True), text_align="center")
    for bad in ({"rows": 0}, {"rows": 5, "max_rows": 2}, {"max_rows": 5000}):
        with pytest.raises(ValueError, match="max_rows"):
            ly.textarea(**bad)
    with pytest.raises(TypeError, match="bind"):
        ly.textarea(bind="texto")
    _layrs.flush()


def _png(width, height, color=(200, 40, 20)):
    import struct
    import zlib

    def chunk(kind, data):
        return struct.pack(">I", len(data)) + kind + data + struct.pack(">I", zlib.crc32(kind + data))

    rows = (b"\0" + bytes(color) * width) * height
    header = struct.pack(">IIBBBBB", width, height, 8, 2, 0, 0, 0)
    return b"\x89PNG\r\n\x1a\n" + chunk(b"IHDR", header) + chunk(b"IDAT", zlib.compress(rows)) + chunk(b"IEND", b"")


def test_image_sources_and_validation(tmp_path):
    path = tmp_path / "ñandú.png"
    path.write_bytes(_png(30, 20))
    src = ly.state(None)
    ly.image(src, fit=ly.state("cover"), w=40, h=40, radius="full", alt="Avatar")
    for value in (path, str(path), path.read_bytes(), bytearray(b"x"), None, ""):
        src.set(value)
    _layrs.flush()
    with pytest.raises(TypeError, match="path, a URL, bytes or None"):
        ly.image(3)
    with pytest.raises(ValueError, match="fit"):
        ly.image(path, fit="stretch")
    with pytest.raises(TypeError, match="on_error"):
        ly.image(path, on_error=3)
    _layrs.flush()


def test_image_errors_reach_the_app(tmp_path, capsys):
    import time

    from layrs.app import _handle

    broken = tmp_path / "rota.png"
    broken.write_bytes(_png(30, 20)[:50])
    errors = []
    nodes = {ly.image(tmp_path / "no-existe.png", on_error=errors.append).id, ly.image(broken).id}
    fine = ly.image(_png(8, 8)).id
    _layrs.flush()
    seen = set()
    limit = time.monotonic() + 20
    while seen != nodes and time.monotonic() < limit:
        event = _layrs.next_event(1)
        if event is not None and event[0] == "image_error":
            seen.add(event[1])
            _handle([event], None)
    assert seen == nodes and fine not in seen
    assert len(errors) == 1 and errors[0]
    assert "rota.png" in capsys.readouterr().err


def test_images_download_from_urls(monkeypatch, capsys):
    import http.server
    import socketserver
    import threading

    from layrs import _download

    png = _png(12, 8)
    asked = []

    class Site(http.server.BaseHTTPRequestHandler):
        def do_GET(self):
            asked.append((self.path, self.headers["User-Agent"]))
            if self.path == "/file":
                self.send_response(302)
                self.send_header("Location", "file:///etc/passwd")
                self.end_headers()
                return
            self.send_response(200 if self.path in ("/a.png", "/big") else 404)
            self.end_headers()
            self.wfile.write(png if self.path == "/a.png" else b"x" * 5000)

        def log_message(self, *args):
            pass

    server = socketserver.ThreadingTCPServer(("127.0.0.1", 0), Site)
    threading.Thread(target=server.serve_forever, daemon=True).start()
    base = f"http://127.0.0.1:{server.server_address[1]}"
    sent = []
    finished = threading.Semaphore(0)
    calls = []
    monkeypatch.setattr(_download, "call_soon", lambda *call: (calls.append(call), finished.release()))
    monkeypatch.setattr(_download, "MAX_BYTES", 4000)
    monkeypatch.setattr(_layrs, "set_image", lambda *args: sent.append(args))

    def settle(count):
        for _ in range(count):
            assert finished.acquire(timeout=20)
        while calls:
            fn, *args = calls.pop()
            fn(*args)

    try:
        errors = []
        src = ly.state(base + "/a.png")
        first, second = ly.image(src), ly.image(base + "/a.png")
        assert sent == [], "nothing blocks while it downloads"
        settle(1)
        assert sorted(sent) == sorted([(first.id, png, base + "/a.png"), (second.id, png, base + "/a.png")])
        assert asked == [("/a.png", "layrs")], "the same URL is asked for once"
        sent.clear()
        third = ly.image(base + "/a.png")
        assert sent == [(third.id, png, base + "/a.png")], "and then comes from memory"

        for path in ("/no", "/file", "/big"):
            ly.image(base + path, on_error=errors.append)
        settle(3)
        assert len(errors) == 3
        assert any("404" in e for e in errors) and any("larger" in e for e in errors)

        sent.clear()
        src.set(base + "/late")
        src.set(None)
        gone = ly.image(base + "/late2", on_error=errors.append)
        gone.remove()
        settle(2)
        assert sent == [(first.id, None)] and len(errors) == 3, "late answers are ignored"
    finally:
        server.shutdown()
        server.server_close()
        _download._cache.clear()


@pytest.mark.parametrize("look", [{"opacity": 0.4}, ly.style(opacity=0.4)])
def test_disabled_is_not_a_style(look):
    with pytest.raises(TypeError, match=r"style=ly.style\(disabled="):
        ly.button("Save", disabled=look)
    with pytest.raises(TypeError, match=r"style=ly.style\(disabled="):
        ly.input(disabled=lambda: look)
    busy = ly.state(False)
    ly.button("Save", disabled=busy, style=ly.style(disabled={"opacity": 0.4}))
    busy.set(True)
    with pytest.raises(TypeError, match="True or False"):
        busy.set(look)


def test_the_icon_of_the_app_is_checked_early(tmp_path):
    with pytest.raises(ValueError, match="png"):
        ly.app(icon="logo.ico")
    with pytest.raises(FileNotFoundError, match="missing"):
        ly.app(icon=tmp_path / "missing.png")
    (tmp_path / "logo.png").write_bytes(b"")
    assert callable(ly.app(icon=tmp_path / "logo.png"))
