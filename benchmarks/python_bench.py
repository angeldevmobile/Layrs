import statistics
import time

import layrs as ly
from layrs import _layrs


def median_ms(fn, runs=9):
    times = []
    for _ in range(runs):
        start = time.perf_counter()
        fn()
        times.append((time.perf_counter() - start) * 1000)
    return statistics.median(times)


def build(rows):
    def run():
        with ly.column() as root:
            for i in range(rows):
                with ly.row(gap=12, p=12, align="center", hover={"bg": "subtle"}):
                    ly.text(f"Elemento {i}", grow=True)
                    ly.text(f"#{i}", color="muted", size="sm")
                    ly.button("Abrir", on_click=lambda: None)
        _layrs.flush()
        root.remove()
        _layrs.flush()
    return run


def update(bound):
    count = ly.state(0)
    with ly.column() as root:
        for _ in range(bound):
            ly.text(lambda: f"Clics: {count()}")
    _layrs.flush()

    def run():
        count.set(count.peek() + 1)
        _layrs.flush()
    ms = median_ms(run, 31)
    root.remove()
    _layrs.flush()
    return ms


def signals(n):
    values = [ly.state(i) for i in range(n)]
    total = []
    ly.effect(lambda: total.append(sum(v() for v in values)))

    def run():
        values[n // 2].set(values[n // 2].peek() + 1)
    return median_ms(run, 31)


if __name__ == "__main__":
    for rows in (250, 2500):
        ms = median_ms(build(rows))
        print(f"crear {rows * 4} widgets desde Python y quitarlos: {ms:.1f} ms ({ms * 1000 / (rows * 4):.1f} µs por widget)")
    for bound in (1, 1000):
        print(f"cambiar una señal leída por {bound} textos: {update(bound):.3f} ms")
    print(f"cambiar 1 de 1000 señales que lee un efecto: {signals(1000):.3f} ms")
