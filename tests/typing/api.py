from datetime import date
from typing import Any

from typing_extensions import assert_type

import layrs as ly

count = ly.state(0)
name = ly.state("Ada")
chosen = ly.state(None)
form = ly.state(email="", sent=False)
Commit = tuple[str, int]
commits: ly.Signal[list[Commit]] = ly.state([("a1b2c3", 1)])

assert_type(count, ly.Signal[int])
assert_type(count(), int)
assert_type(name.peek(), str)
assert_type(chosen, ly.Signal[Any])
assert_type(form.email, ly.Signal[Any])
assert_type(ly.untracked(max, 1, 2), int)
count.update(lambda n: n + 1)
chosen.set("anything")
form.sent = True

card = ly.style(bg="surface", p={"base": 8, "md": 16}, hover={"bg": "subtle"}, disabled={"opacity": 0.5})
assert_type(card | ly.pop, ly.Style)


async def save() -> None:
    assert_type(await ly.open_file(filters={"Images": ["png"], "Text": "txt"}), str | None)
    assert_type(await ly.open_files(), list[str])


def short_row(commit: Commit) -> None:
    ly.text(commit[0])


def numbered_row(commit: Commit, index: int) -> None:
    ly.text(f"{index} {commit[0]}")


@ly.on_start
async def load() -> None:
    ly.call_soon(count.set, 3)


@ly.app(title="Types", size=(640, 480), render="cpu", icon="logo.png")
def main() -> None:
    with ly.column(fill=True, gap=lambda: 8 if count() else 16, style=[card, ly.fade, None, {"p": 4}]) as root:
        assert_type(root, ly.Node)
        ly.text(count, size="2xl", weight="bold", color=lambda: "danger" if count() > 9 else "text")
        ly.text(size={"base": "sm", "md": 18}, visible=form.sent, radius=(8, 8, 0, 0))
        ly.button("Save", save, disabled=lambda: not name(), hover={"scale": 1.02}, transition="120ms")
        ly.input(bind=name, password="*", on_change=lambda text: name.set(text.upper()))
        ly.textarea(bind=name, rows=2, max_rows=8, on_submit=save, grow=True, size="sm")
        ly.image("photo.png", fit="cover", w=40, h=40, radius="full", alt="Avatar", on_error=lambda message: print(message))
        ly.image(name)
        ly.image(b"...", visible=form.sent)
        ly.icon("bell", size=16, stroke=1.5)
        assert_type(ly.icon.names(), list[str])
        ly.spinner(size=16)
        ly.spinner(lambda: "dots" if form.sent() else "ring", color="success")
        ly.progress_ring(count, max=10, size=80, label=lambda v: f"{v + 1}", color="primary", on_click=lambda: None)
        ly.grid({"base": 1, "md": "200 1fr"}, gap=8)
        ly.nav([("a", "house", "Home"), ("b", "Other")], bind=chosen, direction="row")
        history = ly.list(commits, row=lambda commit: ly.text(commit[0]), key=lambda commit: commit[1], grow=True)
        history.scroll_to_index(3)
        ly.list(commits, row=short_row)
        ly.list(commits, row=numbered_row)
        ly.list(range(10), row=lambda i: ly.text(i))
        with ly.scroll("both", on_scroll=lambda info: count.set(int(info.y))) as area:
            area.scroll_to(y="end")
        with ly.switch(chosen, keep_alive=True, grow=True) as views:
            ly.case("a", lambda: ly.text("a"))
        assert_type(views.current, Any)
        ly.dynamic(lambda: ly.text(name()), gap=4)
        ly.checkbox("Send", bind=form.sent, on_change=lambda on: print(on), tooltip="Now")
        ly.toggle("Dark", value=lambda: count() > 3, disabled=form.sent)
        ly.radio([("a", "A"), "b"], bind=chosen, direction="row", gap=4)
        ly.select(["a", "b"], bind=chosen, placeholder="Pick", search=True, w=200)
        ly.date_picker(bind=chosen, min=date(2026, 1, 1), on_change=lambda day: print(day.year))
        ly.slider(bind=count, min=0, max=10, step=0.5, on_commit=lambda v: print(v + 1), grow=1)
        ly.progress(lambda: count(), max=10, color="success")
        with ly.popover(form.sent, placement="top-end", match_width=True, p=8, align="center"):
            ly.text("x")
        rows = ly.table(commits, [(0, "Hash"), ly.table_column(1, "Count", width=80, align="end")], bind=chosen, grow=1)
        assert_type(rows.widths, list[float | None])
        assert_type(ly.shortcut("Ctrl+K", save).key, str)
        ly.rich_text("a ", ly.span(name, weight="bold", color="primary", on_click=save), 3, selectable=True, size="lg")
        ly.canvas(lambda p: p.line([(0, 0), (p.width, 5)], color="primary"), h=100,
                  on_press=lambda at: print(at.x + 1), on_move=lambda at: print(at and at.y))
        ly.line_chart(["a", "b"], {"x": [1, 2.5], "y": [None, 3]}, area=True, colors={"x": "primary"}, h=200)
        ly.bar_chart(lambda: ["a"], lambda: [count()], stacked=True, horizontal=True, format=lambda v: f"{v + 1}")
        ly.pie_chart(["a"], [1], hole=0, legend=False)
        ly.box(drag={"id": 1}, drag_group="cards", on_drop=lambda card: print(card["id"]), drop={"bg": "primary/10"},
               on_files=lambda paths: print(paths[0].upper()))
    with ly.window(form.sent, title=lambda: name(), size=(300, 200), on_close=lambda: None, p=10) as extra:
        assert_type(extra.id, int)
    with ly.dialog(form.sent, w=440):
        ly.text("Hi", context_menu=[ly.menu_item("Copy", save), "-"])


ly.menu_bar([ly.menu("&File", [ly.menu_item("&Quit", ly.quit, key="Ctrl+Q", checked=form.sent), "-"])])
ly.tray("bell", tooltip=lambda: name(), menu=lambda: [ly.menu_item("Quit", ly.quit)])
ly.theme(colors={"brand": "#ff6600"}, mode="dark", scrollbar={"show": "always"}, transition=120)

ly.box(colour="red")  # type: ignore
ly.box(direction="diagonal")  # type: ignore
ly.box(hover={"backgroud": "red"})  # type: ignore
ly.text("x", size="huge")  # type: ignore
ly.button("x", on_click=3)  # type: ignore
ly.input(on_change=lambda: None)  # type: ignore
ly.textarea(password=True)  # type: ignore
ly.image(3)  # type: ignore
ly.image("a.png", fit="stretch")  # type: ignore
ly.grid(display="flex")  # type: ignore
ly.dialog(True, visible=True)  # type: ignore
ly.theme(mode="sepia")  # type: ignore
ly.call_soon(count.set, "3")  # type: ignore
ly.checkbox(on_change=lambda: None)  # type: ignore
ly.popover(True, placement="left")  # type: ignore
ly.table_column("a", align="middle")  # type: ignore
ly.shortcut("F5")  # type: ignore
ly.spinner("square")  # type: ignore
ly.progress_ring(label="x")  # type: ignore
ly.span("a", colour="red")  # type: ignore
ly.canvas(lambda: None)  # type: ignore
ly.line_chart(["a"], ["x"])  # type: ignore
ly.window(True, size=300)  # type: ignore
ly.box(on_files=lambda: None)  # type: ignore
count.set("3")  # type: ignore
