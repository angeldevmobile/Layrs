import asyncio
import math

import layrs as ly

SPINNERS = {"ring": "primary", "dots": "chart-2", "bars": "chart-3", "orbit": "chart-4", "pulse": "chart-5", "wave": "chart-7"}
done = ly.state(0)
time = ly.state(0.0)
CARD = ly.style(bg="surface", border="1 subtle", radius=12, p=16, gap=12, align="center", justify="center")


def signal(p):
    points = [(x, p.height / 2 + math.sin(x / 14 + time() * 2 * math.pi) * p.height * 0.35) for x in range(0, int(p.width) + 5, 5)]
    p.line(points, color="chart-7", width=3, smooth=True)


def loader(kind, color):
    with ly.column(style=CARD):
        ly.spinner(kind, size=36, stroke=4, color=color)
        ly.text(kind, size="xs", color="muted")


@ly.app(title="Loading", size=(660, 400))
def main():
    with ly.column(fill=True, p=20, gap=16, justify="center"):
        with ly.grid(6, gap=12):
            for kind, color in SPINNERS.items():
                loader(kind, color)
        with ly.grid(3, gap=12):
            with ly.row(style=CARD, gap=20):
                ly.progress_ring(done, size=72, stroke=7)
                ly.progress_ring(done, size=72, stroke=7, color="success", label=lambda v: f"{v / 10:.0f}/10")
            with ly.column(style=CARD, align="stretch", gap=16):
                ly.progress()
                ly.progress(done, h=10, color="chart-2")
            with ly.column(style=CARD, align="stretch"):
                ly.canvas(signal, h=48)
                ly.text("your own, with ly.canvas", size="xs", color="muted", text_align="center")


@ly.on_start
async def work():
    while True:
        await asyncio.sleep(1 / 60)
        time.set(time() + 1 / 60)
        done.set(int(time() * 25) % 101)


if __name__ == "__main__":
    ly.run()
