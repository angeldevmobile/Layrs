import itertools

import layrs as ly

state = ly.state(panel=True, toasts=[], wide=False)
ids = itertools.count(1)

card = ly.style(p=16, gap=6, radius="theme", bg="surface", border="1 subtle")
toast = ly.style(direction="row", align="center", gap=10, px=14, h=44, radius="theme", bg="surface",
                 border="1 subtle", shadow="md", transition=220)


def add_toast():
    state.toasts.set(state.toasts() + [next(ids)])


def close(n):
    state.toasts.set([t for t in state.toasts() if t != n])


@ly.app(title="Animations", size=(760, 460))
def main():
    with ly.row(fill=True, p=24, gap=24):
        with ly.column(gap=12, w=300, shrink=0):
            ly.text("Appear and disappear", size="xl", weight="bold")
            ly.button(lambda: "Hide panel" if state.panel() else "Show panel",
                      on_click=lambda: state.panel.set(not state.panel()))
            with ly.column(style=[card, ly.slide("down") | ly.collapse], visible=state.panel, transition=250):
                with ly.row(gap=8, align="center"):
                    ly.icon("layers", color="primary")
                    ly.text("Sliding panel", weight="medium")
                ly.text("It enters from the top and leaves the same way.", color="muted")
            ly.text("Everything below moves with it.", color="muted")
            ly.button("New notification", on_click=add_toast, bg="emerald-600", hover={"bg": "emerald-500"})
            with ly.box(on_click=lambda: state.wide.set(not state.wide()), h=36, radius="theme", bg="primary/20",
                        w=lambda: 300 if state.wide() else 120, transition=300, easing="ease-in-out",
                        hover={"bg": "primary/30"}, justify="center", px=12):
                ly.text(lambda: "Shorter" if state.wide() else "Longer", truncate=True)

        with ly.column(gap=8, grow=True) as stack:
            ly.text("Notifications", size="xl", weight="bold")
            shown = {}

            def sync():
                wanted = state.toasts()
                for n in list(shown):
                    if n not in wanted:
                        shown.pop(n).remove()
                with stack:
                    for n in wanted:
                        if n not in shown:
                            with ly.row(style=[toast, ly.pop | ly.collapse]) as item:
                                ly.icon("bell", color="primary")
                                ly.text(f"Notification {n}", grow=True)
                                with ly.box(on_click=lambda n=n: close(n), p=4, radius="theme",
                                            hover={"bg": "subtle"}, transition="theme"):
                                    ly.icon("x", size=16, color="muted")
                            shown[n] = item

            ly.effect(sync)


ly.run()
