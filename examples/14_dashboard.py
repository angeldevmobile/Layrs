from pathlib import Path

import layrs as ly

MONTHS = "Jan Feb Mar Apr May Jun Jul Aug Sep Oct Nov Dec".split()
SALES = {"Online": [42, 48, 45, 60, 72, 68, 80, 95, 91, 88, 102, 110], "Shops": [30, 34, 38, 36, 42, 50, 49, 52, 60, 64, 61, 70]}

columns = ly.state({"To do": ["Call the supplier", "Send the invoice"], "Doing": ["Quarterly report"], "Done": []})
files = ly.state([])
strokes = ly.state([])
sketching = ly.state(False)

CARD = ly.style(bg="surface", border="1 subtle", radius=12, p=16, gap=12)


def move(task, target):
    columns.set({name: [t for t in tasks if t != task] + ([task] if name == target else []) for name, tasks in columns().items()})


def board():
    for name, tasks in columns().items():
        with ly.column(grow=1, basis=0, gap=8, p=10, radius=10, bg="subtle/50", on_drop=lambda task, name=name: move(task, name),
                       drop={"bg": "primary/15"}):
            ly.text(name, weight="semibold", size="sm")
            for task in tasks:
                ly.text(task, drag=task, bg="surface", border="1 subtle", radius=8, p=10, size="sm")


def sketch(p):
    for stroke in strokes():
        p.line(stroke, color="primary", width=3)
    if not strokes():
        p.text(p.width / 2, p.height / 2, "Draw here", color="muted", anchor="center", baseline="middle")


@ly.app(title="Dashboard", size=(1040, 720))
def main():
    with ly.column(fill=True, p=20, gap=16):
        with ly.row(align="center", justify="between"):
            ly.rich_text("Sales grew ", ly.span("12 %", weight="bold", color="success"), " this year. ",
                         ly.span("Open the sketch", on_click=lambda: sketching.set(True)), selectable=True)
            ly.button("Sketch", on_click=lambda: sketching.set(True))
        with ly.grid({"base": 1, "md": 2}, gap=16):
            with ly.column(style=CARD):
                ly.text("Sales by month", weight="semibold")
                ly.line_chart(MONTHS, SALES, h=220)
            with ly.column(style=CARD):
                ly.text("Share", weight="semibold")
                ly.pie_chart(list(SALES), [sum(v) for v in SALES.values()], h=220)
        with ly.column(style=CARD, grow=1):
            ly.dynamic(board, direction="row", gap=12, grow=1)
        with ly.box(center=True, h=56, shrink=0, radius=10, border="1 muted dashed", on_files=files.set,
                    drop={"border": "2 primary dashed"}):
            ly.text(lambda: ", ".join(Path(f).name for f in files()) or "Drop files here", color="muted")
    with ly.window(sketching, title="Sketch", size=(520, 380), p=16, gap=12):
        ly.canvas(sketch, h="auto", grow=1, style=ly.style(border="1 subtle", radius=8, bg="surface"),
                  on_press=lambda at: strokes.set([*strokes(), [at]]),
                  on_drag=lambda at: strokes.set([*strokes()[:-1], [*strokes()[-1], at]]))
        ly.button("Clear", on_click=lambda: strokes.set([]), align_self="start")


if __name__ == "__main__":
    ly.run()
