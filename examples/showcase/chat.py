import asyncio

import layrs as ly

ly.theme(mode="dark", radius=10, dark={"primary": "#5b8cff", "background": "#0f1220", "surface": "#161a2c", "subtle": "#262c45", "muted": "#8f97b8", "text": "#edf0ff"})

CONTACTS = [("maya", "Maya Torres", "See you at the station!", "rose", True), ("leo", "Leo Brandt", "Sent the files", "amber", True),
            ("team", "Weekend hike", "Priya: who brings snacks?", "emerald", False), ("sam", "Sam Okoye", "Thanks a lot", "violet", False),
            ("ivy", "Ivy Chen", "Let's talk on Monday", "sky", False)]
CHATS = {key: ly.state([(1, False, last)]) for key, _, last, _, _ in CONTACTS}
CHATS["maya"].set([
    (1, False, "Hey! Are we still on for Saturday?"),
    (2, True, "Yes! I found a train at 9:15"),
    (3, False, "Perfect. Do I need to book a seat?"),
    (4, True, "No need, it's never full. Bring a jacket though, it gets windy by the lake."),
    (5, False, "Will do. See you at the station!"),
])
current = ly.state("maya")
draft = ly.state("")
typing = ly.state(False)


def contact():
    return next(c for c in CONTACTS if c[0] == current())


async def send():
    text, key = draft().strip(), current()
    if not text:
        return
    chat = CHATS[key]
    chat.set(chat() + [(len(chat()) + 1, True, text)])
    draft.set("")
    typing.set(True)
    await asyncio.sleep(1.4)
    typing.set(False)
    chat.set(chat() + [(len(chat()) + 1, False, "Sounds great!")])


def avatar(name, color, size=40):
    with ly.box(w=size, h=size, radius="full", bg=f"{color}-500", center=True, shrink=0):
        ly.text(name[0], weight="bold", color="white")


def person(key, name, last, color, online):
    with ly.row(gap=12, p=10, radius=12, align="center", on_click=lambda: current.set(key),
                bg=lambda: "primary/18" if current() == key else "transparent", hover={"bg": "subtle"}):
        avatar(name, color)
        with ly.column(grow=True, min_w=0, gap=2, hide_below="md"):
            ly.text(name, weight="semibold", truncate=True)
            ly.text(lambda: CHATS[key]()[-1][2], size="sm", color="muted", truncate=True)
        if online:
            ly.box(w=9, h=9, radius="full", bg="emerald-400", shrink=0, hide_below="md")


def bubble(message):
    _, mine, text = message
    with ly.row(justify="end" if mine else "start", px=24, py=5):
        ly.text(text, px=16, py=10, max_w=420, bg="primary" if mine else "subtle", color="white" if mine else "text",
                radius=(18, 18, 5, 18) if mine else (18, 18, 18, 5))


@ly.app(title="Chat", size=(1080, 740))
def main():
    with ly.row(fill=True, bg="background"):
        with ly.column(w={"base": 76, "md": 290}, shrink=0, bg="surface", border_r="1 subtle", p=12, gap=6):
            ly.text("Messages", size="2xl", weight="bold", px=8, py=8, hide_below="md")
            for item in CONTACTS:
                person(*item)
        with ly.column(grow=True, min_w=0):
            with ly.row(h=68, px=24, gap=12, align="center", border_b="1 subtle", shrink=0):
                with ly.column(grow=True, gap=2):
                    ly.text(lambda: contact()[1], weight="bold", size="lg")
                    ly.text(lambda: "Typing…" if typing() else "Online" if contact()[4] else "Last seen today", size="sm",
                            color=lambda: "primary" if typing() else "muted")
                ly.icon("phone", size=20, color="muted")
                ly.icon("video", size=20, color="muted")
            ly.list(lambda: CHATS[current()](), row=bubble, key=lambda m: (current.peek(), m[0]), grow=True, pt=14)
            with ly.row(p=16, gap=10, align="center", border_t="1 subtle", shrink=0):
                ly.input(bind=draft, placeholder="Write a message…", on_submit=send, grow=True, h=44, px=16,
                         radius="full", bg="surface")
                with ly.box(w=44, h=44, radius="full", bg="primary", center=True, on_click=send, alt="Send",
                            hover={"bg": "primary/85", "scale": 1.05}, transition=120):
                    ly.icon("send", size=18, color="white")


ly.run()
