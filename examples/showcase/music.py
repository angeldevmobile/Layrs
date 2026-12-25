import asyncio

import layrs as ly

ly.theme(mode="dark", radius=8, dark={"primary": "#1ed78b", "on-primary": "#04140c", "background": "#0b0f0e", "surface": "#121917",
                            "subtle": "#22302b", "muted": "#8fa39b", "text": "#eef7f2"})

ALBUMS = [("Night Drive", "Velvet Static", "violet"), ("Low Tide", "Marea", "teal"), ("Paper Suns", "The Kites", "amber"),
          ("Red Clay", "Oda Brann", "red"), ("Blue Hours", "Ines Vale", "blue"), ("Pink Noise", "Softwave", "pink")]
TRACKS = [("Afterglow", "Velvet Static", 214), ("Harbour Lights", "Marea", 187), ("Origami", "The Kites", 241),
          ("Slow Burn", "Oda Brann", 199), ("Midnight Ferry", "Ines Vale", 263), ("Cassette", "Softwave", 172)]
COLORS = ["violet", "teal", "amber", "red", "blue", "pink"]

st = ly.state(page="home", track=0, second=74, playing=True, liked={0, 4})
round_button = ly.style(bg="transparent", radius="full", w=36, h=36, center=True, hover={"bg": "subtle"}, transition=120)


def clock(seconds):
    return f"{seconds // 60}:{seconds % 60:02}"


def play(index):
    st.track, st.second, st.playing = index % len(TRACKS), 0, True


def like(index):
    st.liked = st.liked() ^ {index}


def cover(color, size, icon=22, **props):
    with ly.box(h=size, bg=f"{color}-700", radius=10, clip=True, align="end", justify="end", direction="row", **props):
        ly.box(w="34%", h="45%", bg=f"{color}-500")
        ly.box(w="33%", h="70%", bg=f"{color}-400")
        with ly.box(w="33%", h="100%", bg=f"{color}-300", center=True):
            ly.icon("music", size=icon, color=f"{color}-900")


def icon_button(name, action, size=18, alt=None, **props):
    with ly.box(style=round_button, on_click=action, alt=alt or name, **props):
        ly.icon(name, size=size)


def album(title, artist, color, index):
    with ly.column(p=12, gap=10, radius=12, bg="surface", hover={"bg": "subtle", "translate_y": -3}, transition=160,
                   on_click=lambda: play(index)):
        cover(color, 104)
        with ly.column(gap=2):
            ly.text(title, weight="semibold", truncate=True)
            ly.text(artist, size="sm", color="muted", truncate=True)


def track(index):
    title, artist, length = TRACKS[index]
    with ly.row(h=46, px=12, gap=14, align="center", radius=8, hover={"bg": "subtle/70"}, on_click=lambda: play(index),
                bg=lambda: "primary/12" if st.track() == index else "transparent"):
        ly.icon(lambda: "volume-2" if st.track() == index else "music", size=16,
                color=lambda: "primary" if st.track() == index else "muted")
        ly.text(title, grow=True, basis=0, weight="medium", color=lambda: "primary" if st.track() == index else "text")
        ly.text(artist, grow=True, basis=0, color="muted", size="sm", hide_below="md")
        with ly.box(on_click=lambda: like(index), p=6, radius="full", hover={"bg": "subtle"}, alt="Like"):
            ly.icon("heart", size=16, color=lambda: "primary" if index in st.liked() else "muted")
        ly.text(clock(length), color="muted", size="sm", mono=True)


def player():
    with ly.row(h=84, px=20, gap=20, align="center", bg="surface", border_t="1 subtle", shrink=0):
        with ly.row(gap=12, align="center", w=220, shrink=0):
            with ly.box(w=50, h=50, radius=10, center=True, bg=lambda: f"{COLORS[st.track()]}-500", transition=250):
                ly.icon("music", size=22, color="white")
            with ly.column(gap=2):
                ly.text(lambda: TRACKS[st.track()][0], weight="semibold", truncate=True)
                ly.text(lambda: TRACKS[st.track()][1], size="sm", color="muted", truncate=True)
        with ly.column(grow=True, gap=6, align="center"):
            with ly.row(gap=8, align="center"):
                icon_button("skip-back", lambda: play(st.track() - 1), alt="Previous")
                icon_button(lambda: "pause" if st.playing() else "play", lambda: st.playing.set(not st.playing()), alt="Play or pause",
                            bg="primary", color="on-primary", hover={"bg": "primary/85", "scale": 1.06})
                icon_button("skip-forward", lambda: play(st.track() + 1), alt="Next")
            with ly.row(gap=10, align="center", w="100%", max_w=460):
                ly.text(lambda: clock(st.second()), size="xs", color="muted", mono=True)
                with ly.box(grow=True, h=5, radius="full", bg="subtle", clip=True):
                    ly.box(h=5, radius="full", bg="primary", w=lambda: f"{100 * st.second() / TRACKS[st.track()][2]:.2f}%")
                ly.text(lambda: clock(TRACKS[st.track()][2]), size="xs", color="muted", mono=True)
        with ly.row(gap=10, align="center", w=220, pl=70, shrink=0, hide_below="lg"):
            ly.icon("volume-2", size=18, color="muted")
            with ly.box(grow=True, h=5, radius="full", bg="subtle", clip=True):
                ly.box(h=5, w="65%", bg="text", radius="full")


@ly.app(title="Music", size=(1080, 740))
def main():
    with ly.column(fill=True, bg="background"):
        with ly.row(grow=True, min_h=0):
            with ly.column(w={"base": 64, "md": 200}, p=12, gap=18, shrink=0, border_r="1 subtle"):
                with ly.row(gap=10, align="center", px=8, pt=8):
                    ly.icon("disc-3", size=24, color="primary")
                    ly.text("Wavelength", weight="bold", size="lg", hide_below="md")
                ly.nav([("home", "house", "Home"), ("search", "search", "Search"), ("library", "library", "Library"),
                        ("lists", "list-music", "Playlists")], bind=st.page, labels_from="md")
            with ly.scroll(grow=True, min_w=0, p=24, gap=18):
                ly.text("Good evening", size="3xl", weight="bold")
                with ly.grid(cols={"base": 2, "md": 3, "lg": 6}, gap=12):
                    for i, (title, artist, color) in enumerate(ALBUMS):
                        album(title, artist, color, i)
                ly.text("Popular right now", size="xl", weight="bold", pt=4)
                with ly.column(gap=2):
                    for i in range(len(TRACKS)):
                        track(i)
        player()


@ly.on_start
async def tick():
    while True:
        await asyncio.sleep(1)
        if st.playing():
            if st.second() + 1 >= TRACKS[st.track()][2]:
                play(st.track() + 1)
            else:
                st.second = st.second() + 1


ly.run()
