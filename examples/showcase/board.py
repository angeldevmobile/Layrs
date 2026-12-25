import layrs as ly

ly.theme(mode="light", radius=8, colors={"primary": "#e2553d", "background": "#faf7f2", "surface": "#ffffff", "subtle": "#ece6dc", "muted": "#7d7467", "text": "#2a2521"})

COLUMNS = [("todo", "To do", "slate-500"), ("doing", "In progress", "amber-500"), ("done", "Done", "emerald-500")]
TAGS = {"Design": "violet-600", "Code": "sky-600", "Docs": "emerald-600", "Bug": "rose-600"}
PEOPLE = {"A": "violet-500", "M": "sky-500", "J": "amber-500"}

tasks = ly.state([
    {"id": 1, "title": "Sketch the onboarding screens", "tag": "Design", "who": "A", "at": "todo"},
    {"id": 2, "title": "Write the install guide", "tag": "Docs", "who": "J", "at": "todo"},
    {"id": 3, "title": "Export to CSV", "tag": "Code", "who": "M", "at": "todo"},
    {"id": 4, "title": "Search with filters", "tag": "Code", "who": "M", "at": "doing"},
    {"id": 5, "title": "Window flickers when resized", "tag": "Bug", "who": "A", "at": "doing"},
    {"id": 6, "title": "Pick the accent colour", "tag": "Design", "who": "A", "at": "done"},
    {"id": 7, "title": "Keyboard shortcuts", "tag": "Code", "who": "J", "at": "done"},
    {"id": 8, "title": "Release checklist", "tag": "Docs", "who": "J", "at": "done"},
])
draft = ly.state("")


def move(task, step):
    order = [key for key, _, _ in COLUMNS]
    place = order[min(max(order.index(task["at"]) + step, 0), len(order) - 1)]
    tasks.set([{**t, "at": place} if t["id"] == task["id"] else t for t in tasks()])


def add():
    title = draft().strip()
    if title:
        number = max((t["id"] for t in tasks()), default=0) + 1
        tasks.set(tasks() + [{"id": number, "title": title, "tag": "Code", "who": "M", "at": "todo"}])
        draft.set("")


def arrow(icon, action, shown, alt):
    with ly.box(on_click=action, p=5, radius=6, hover={"bg": "subtle"}, visible=shown, alt=alt):
        ly.icon(icon, size=16, color="muted")


def card(task):
    tone = TAGS[task["tag"]]
    with ly.column(bg="surface", border="1 subtle", radius=12, p=14, gap=12, shadow="sm", transition=140,
                   hover={"border": "1 primary/50", "shadow": "md"}):
        ly.text(task["tag"], size="xs", weight="semibold", color=tone, bg=f"{tone}/12", px=8, py=3, radius="full",
                align_self="start")
        ly.text(task["title"], weight="medium")
        with ly.row(align="center", gap=2):
            with ly.box(w=26, h=26, radius="full", bg=PEOPLE[task["who"]], center=True):
                ly.text(task["who"], size="xs", weight="bold", color="white")
            ly.box(grow=True)
            arrow("arrow-left", lambda: move(task, -1), task["at"] != "todo", "Move back")
            arrow("arrow-right", lambda: move(task, 1), task["at"] != "done", "Move forward")


def lane(key, title, tone):
    def mine():
        return [t for t in tasks() if t["at"] == key]

    with ly.column(bg="subtle/45", radius=16, p=12, gap=10, min_w=0, min_h=0):
        with ly.row(align="center", gap=8, px=4, h=28):
            ly.box(w=9, h=9, radius="full", bg=tone)
            ly.text(title, weight="semibold")
            ly.text(lambda: str(len(mine())), size="sm", color="muted")
        ly.list(mine, row=card, key=lambda t: t["id"], gap=10, grow=True)


@ly.app(title="Board", size=(1080, 740))
def main():
    with ly.column(fill=True, bg="background", p={"base": 14, "md": 24}, gap=18):
        with ly.row(align="center", gap=12):
            with ly.column(grow=True, gap=2):
                ly.text("Product launch", size="2xl", weight="bold")
                ly.text(lambda: f"{sum(t['at'] == 'done' for t in tasks())} of {len(tasks())} tasks done",
                        color="muted", size="sm")
            ly.input(bind=draft, placeholder="Add a task…", on_submit=add, w=240, h=38, bg="surface")
            ly.button("Add", on_click=add, h=38, px=18, disabled=lambda: not draft().strip())
        with ly.box(h=6, radius="full", bg="subtle", clip=True, shrink=0):
            ly.box(h=6, bg="primary", radius="full", transition=300,
                   w=lambda: f"{100 * sum(t['at'] == 'done' for t in tasks()) / max(len(tasks()), 1):.1f}%")
        with ly.grid(cols=3, gap=14, grow=True, min_h=0):
            for column in COLUMNS:
                lane(*column)


ly.run()
