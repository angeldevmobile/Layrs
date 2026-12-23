import layrs as ly

state = ly.state(view="commits", tab="todos")

ICONS = {"commits": "git-commit", "branches": "git-branch", "status": "file-diff"}

tab_item = ly.style(h=34, px=14, radius=0, border_b="2 transparent",
                    hover={"bg": "transparent"}, active={"bg": "transparent", "border_b": "2 primary"})


def page(name, title, lines):
    with ly.column(gap=10, grow=True, visible=lambda: state.view() == name):
        with ly.row(gap=10, align="center"):
            ly.icon(ICONS[name], size=26, color="primary")
            ly.text(title, size="2xl", weight="bold")
        if name == "commits":
            ly.nav([("todos", "Todos"), ("mios", "Míos"), ("fusiones", "Fusiones")],
                   bind=state.tab, direction="row", gap=0, border_b="1 subtle", item_style=tab_item)
            ly.text(lambda: f"Filtro activo: {state.tab()}", color="muted")
        for line in lines:
            ly.text(line)


@ly.app(title="Navegación", size=(900, 480))
def main():
    with ly.row(fill=True):
        with ly.column(p=12, gap=8, border_r="1 subtle", w={"base": 64, "md": 220}, shrink=0):
            ly.text("Layrs Git", weight="bold", px=12, py=8, hide_below="md")
            ly.nav([("commits", "git-commit", "Commits"), ("branches", "git-branch", "Ramas"), ("status", "file-diff", "Cambios")],
                   bind=state.view, labels_from="md")
        with ly.column(p=24, grow=True):
            page("commits", "Commits", ["a1b2c3d  Arregla el scroll", "e4f5a6b  Agrega ly.nav"])
            page("branches", "Ramas", ["main", "feature/nav", "fix/scroll"])
            page("status", "Cambios", ["M  python/layrs/nav.py", "A  examples/05_nav.py"])


ly.run()
