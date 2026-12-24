import asyncio
import threading
import time

import layrs as ly

state = ly.state(loading=True, commits=[], clock="", working=False, result="", pings=0)


def slow_sum(n):
    time.sleep(1.5)
    return sum(range(n))


async def compute():
    state.working = True
    state.result = ""
    total = await asyncio.to_thread(slow_sum, 10_000_000)
    state.result = f"Suma: {total:,}".replace(",", ".")
    state.working = False


def watcher():
    while True:
        time.sleep(1)
        ly.call_soon(state.pings.update, lambda n: n + 1)


threading.Thread(target=watcher, daemon=True).start()


@ly.on_start
async def load():
    await asyncio.sleep(1.2)
    state.commits = [f"Commit {i}" for i in range(1, 6)]
    state.loading = False


@ly.on_start
async def tick():
    while True:
        state.clock = time.strftime("%H:%M:%S")
        await asyncio.sleep(1)


@ly.app(title="Async", size=(460, 380))
def main():
    with ly.column(p=20, gap=12, fill=True):
        with ly.row(align="center"):
            ly.text("Async con Layrs", size="xl", weight="bold", grow=True)
            ly.text(state.clock, mono=True, color="muted")
        with ly.row(gap=8, align="center", visible=state.loading):
            ly.spinner(size=16)
            ly.text("Cargando commits…", color="muted")
        with ly.column(gap=4):
            ly.list(state.commits, row=lambda c: ly.text(c), h=130)
        with ly.row(gap=12, align="center"):
            ly.button(lambda: "Calculando…" if state.working() else "Calcular", on_click=compute,
                      disabled=state.working)
            ly.spinner(visible=state.working)
            ly.text(state.result)
        ly.text(lambda: f"Avisos de un hilo propio: {state.pings()}", color="muted")


ly.run()
