<h1 align="center">Layrs</h1>

<p align="center"><b>Native desktop interfaces for Python, with an engine written in Rust</b></p>

<p align="center">
<a href="https://pypi.org/project/layrs/"><img alt="PyPI version" src="https://flat.badgen.net/pypi/v/layrs?scale=1.4&amp;icon=pypi&amp;label=version&amp;color=blue"></a>
<a href="https://pypi.org/project/layrs/"><img alt="Python versions" src="https://flat.badgen.net/badge/python/3.10%2B/3776ab?scale=1.4"></a>
<a href="https://github.com/angeldevmobile/Layrs#license"><img alt="License: MIT or Apache 2.0" src="https://flat.badgen.net/badge/license/MIT%20%7C%20Apache%202.0/green?scale=1.4"></a>
<a href="https://github.com/angeldevmobile/Layrs/commits/main"><img alt="Last commit" src="https://flat.badgen.net/github/last-commit/angeldevmobile/Layrs/main?scale=1.4&amp;icon=github"></a>
<a href="https://github.com/angeldevmobile/Layrs/pulls"><img alt="PRs welcome" src="https://flat.badgen.net/badge/PRs/welcome/green?scale=1.4&amp;icon=github"></a>
</p>

<p align="center">
<img alt="Rust" src="https://flat.badgen.net/badge/engine/Rust/b7410e?scale=1.1">
<img alt="Windows" src="https://flat.badgen.net/badge/icon/Windows/0078d4?scale=1.1&amp;icon=windows&amp;label">
<img alt="macOS" src="https://flat.badgen.net/badge/icon/macOS/333333?scale=1.1&amp;icon=apple&amp;label">
<img alt="Linux" src="https://flat.badgen.net/badge/icon/Linux/e07b00?scale=1.1&amp;icon=terminal&amp;label">
<a href="https://github.com/angeldevmobile/Layrs/actions/workflows/tests.yml"><img alt="Tests" src="https://github.com/angeldevmobile/Layrs/actions/workflows/tests.yml/badge.svg?branch=main"></a>
</p>

<p align="center">
Responsive, animated and fast, with no browser underneath.
</p>

<p align="center">
<a href="https://github.com/angeldevmobile/Layrs/blob/main/docs/guide.md">📖 Guide</a> ·
<a href="https://github.com/angeldevmobile/Layrs/blob/main/CHANGELOG.md">✨ What's new</a> ·
<a href="https://github.com/angeldevmobile/Layrs/tree/main/examples">🧩 Examples</a> ·
<a href="https://github.com/angeldevmobile/Layrs/issues">💬 Issues</a>
</p>

<p align="center">
<b>English</b> · <a href="https://github.com/angeldevmobile/Layrs/blob/main/README.es.md">Español</a>
</p>

<p align="center"><img src="https://raw.githubusercontent.com/angeldevmobile/Layrs/main/docs/images/demo.gif" alt="A dashboard built with Layrs: charts animate and the theme switches between light and dark"></p>

You describe the interface in Python, in a few lines, with styles written as plain arguments. Layout, drawing and animations run in Rust and never wait for Python, so the window stays smooth while your code is busy.

```python
import layrs as ly

count = ly.state(0)

@ly.app(title="Counter", size=(360, 240))
def main():
    with ly.column(fill=True, center=True, gap=16):
        ly.text(lambda: f"Clicks: {count()}", size="2xl", weight="bold")
        ly.button("Add one", on_click=lambda: count.set(count() + 1),
                  bg="primary", color="on-primary", radius="full", px=24, h=40,
                  hover={"bg": "primary/85"})

ly.run()
```

## Installation

```bash
pip install layrs
```

There is one prebuilt wheel per system, for Python 3.10 and later. You don't need Rust.

| System | Processors |
|---|---|
| Windows | x86-64 |
| macOS | Apple Silicon and Intel |
| Linux (glibc 2.17 or later) | x86-64 and ARM64 |

A minimal Linux without a desktop also needs `fontconfig`, a font and the X11 libraries (`libxkbcommon-x11`, `libXcursor`, `libXi`, `libXrandr`, `libX11-xcb`). There is no wheel for Alpine (musl).

## Made with Layrs

Real windows, each one a single Python file. Click an image to see its code.

<table>
<tr>
<td width="50%"><a href="https://github.com/angeldevmobile/Layrs/blob/main/examples/showcase/music.py"><img src="https://raw.githubusercontent.com/angeldevmobile/Layrs/main/docs/images/music.png" alt="Music player: covers, playback, likes and hover animations"></a><br><sub>Music player: covers, playback, likes and hover animations</sub></td>
<td width="50%"><a href="https://github.com/angeldevmobile/Layrs/blob/main/examples/showcase/board.py"><img src="https://raw.githubusercontent.com/angeldevmobile/Layrs/main/docs/images/board.png" alt="Task board: three reactive columns and a progress bar"></a><br><sub>Task board: three reactive columns and a progress bar</sub></td>
</tr>
<tr>
<td width="50%"><a href="https://github.com/angeldevmobile/Layrs/blob/main/examples/showcase/chat.py"><img src="https://raw.githubusercontent.com/angeldevmobile/Layrs/main/docs/images/chat.png" alt="Chat: bubbles, contacts and async replies"></a><br><sub>Chat: bubbles, contacts and async replies</sub></td>
<td width="50%"><a href="https://github.com/angeldevmobile/Layrs/blob/main/examples/showcase/dashboard.py"><img src="https://raw.githubusercontent.com/angeldevmobile/Layrs/main/docs/images/dashboard-dark.png" alt="Dashboard in dark mode: 100,000 sample orders with search, dialogs and live updates"></a><br><sub>Dashboard in dark mode: 100,000 sample orders with search, dialogs and live updates</sub></td>
</tr>
</table>

The same dashboard adapts to a narrow window without extra code paths: the sidebar shrinks to icons and the grid drops to two columns.

<p align="center"><img src="https://raw.githubusercontent.com/angeldevmobile/Layrs/main/docs/images/dashboard-narrow.png" alt="The dashboard in a narrow window" width="360"></p>

Run them from a clone of the repository:

```bash
python examples/showcase/dashboard.py
python examples/showcase/music.py
python examples/showcase/board.py
python examples/showcase/chat.py
```

There is more in [`examples/`](https://github.com/angeldevmobile/Layrs/tree/main/examples), including a [Git client](https://github.com/angeldevmobile/Layrs/blob/main/examples/git/app.py) with history, diffs, branches and stash (its interface is in Spanish).

### Loading animations included

Six spinners, bars and rings, in any size and colour. The engine moves them, so they never freeze while Python works. If none fits, draw your own with `ly.canvas`.

[![Six spinners, two progress rings, two progress bars and a wave drawn on a canvas, all moving](https://raw.githubusercontent.com/angeldevmobile/Layrs/main/docs/images/loading.gif)](https://github.com/angeldevmobile/Layrs/blob/main/examples/15_loading.py)

```python
ly.spinner("dots", size=32, color="success")     # ring, dots, bars, orbit, pulse, wave
ly.progress(done, h=10, color="warning")
ly.progress_ring(done, size=72, label=lambda v: f"{v:.0f} MB")
```

## What you can do

- **Everyday widgets.** Checkboxes, dropdowns with search, date picker, sliders, sortable tables, popovers and tooltips.
- **Charts and canvas.** Line, bar and pie charts, and a surface to draw whatever you need.
- **Big apps.** Several windows, drag and drop, keyboard shortcuts and rich text.
- **Live reload.** `python -m layrs app.py` shows your changes when you save, and keeps the state.
- **Layouts that adapt.** Flexbox, grid, breakpoints and correct fractional scaling (125 %, 150 %).
- **Reactive state.** Change a value and only what depends on it updates. No rebuilds, no virtual DOM.
- **Huge lists.** `ly.list` only builds the visible rows, so a million rows scroll smoothly.
- **Animation.** Transitions between states, and widgets that animate as they appear, leave or change size.
- **Async.** Callbacks can be `async`, and `ly.call_soon` brings results back from other threads.
- **Themes.** Colour tokens, light and dark mode, and more than 2,500 [Lucide](https://lucide.dev) icons included.
- **System integration.** File dialogs, menus, shortcuts, tray icon, notifications and input methods (IME).
- **Accessibility.** Screen readers see buttons, fields, lists and dialogs through AccessKit.

## Styles

Every style is an argument. There are no separate style sheets. The [guide](https://github.com/angeldevmobile/Layrs/blob/main/docs/guide.md) covers all of them, and the rest of the API.

```python
with ly.column(bg="surface", border="1 subtle", radius=12, p=16, gap=8, shadow="md"):
    ly.text("Hello", size="lg", weight="bold", color="primary")
    ly.box(bg="blue-500", h=8, radius="full")
    ly.box(bg="primary/40", h=8, border="2 dashed danger")
```

Colours can be theme tokens (`primary`), palette entries (`blue-500`) or hex values, all with optional opacity (`primary/40`).

**States and transitions**

```python
ly.button("Save",
    bg="primary", color="on-primary", radius=8, px=16, h=36,
    hover={"bg": "primary/85"},
    pressed={"bg": "primary/70", "scale": 0.98},
    style=ly.style(disabled={"opacity": 0.4}),   # its look while disabled=True
    transition=120)
```

**Responsive values.** Breakpoints are `sm` 640, `md` 768, `lg` 1024 and `xl` 1280, and you can change them in the theme.

```python
ly.grid(cols={"base": 1, "md": 2, "lg": 4}, gap=12)
ly.box(p={"base": 8, "md": 16}, direction={"base": "column", "md": "row"})
ly.text("Author", hide_below="lg")
```

**Reusable styles** combine with `|`:

```python
card = ly.style(bg="surface", border="1 subtle", radius=12, p=16)
alert = card | ly.style(border="1 danger", bg="danger/10")

with ly.column(style=alert, gap=8):
    ly.text("Something went wrong")
```

**Theme**

```python
ly.theme(
    colors={"primary": "#7c3aed"},
    dark={"primary": "#a78bfa", "surface": "#18181b"},
    radius=8,
    mode="system",      # light | dark | system
)
```

## State, views and lists

```python
import asyncio
import layrs as ly

state = ly.state(view="files", files=[], loading=True)

def files_view():
    ly.spinner(visible=state.loading, m=24)
    ly.list(state.files, row=lambda name: ly.text(name, px=16, py=8), grow=True)

def about_view():
    ly.text("Made with Layrs", p=24)

@ly.app(title="Files", size=(800, 500))
def main():
    with ly.row(fill=True):
        ly.nav([("files", "folder", "Files"), ("about", "info", "About")], bind=state.view, p=8, w=180)
        with ly.switch(state.view, keep_alive=True, grow=True):
            ly.case("files", files_view)
            ly.case("about", about_view)

@ly.on_start
async def load():
    await asyncio.sleep(1)
    state.files = [f"File {i}" for i in range(1_000_000)]
    state.loading = False

ly.run()
```

With `keep_alive=True` each view is created once, so going back to it is instant and keeps its scroll position and text.

## Desktop integration

```python
async def open_image():
    path = await ly.open_file(title="Open image", filters={"Images": ["png", "jpg"]})
    if path:
        ly.notify("Image opened", path)

ly.menu_bar([
    ly.menu("&File", [
        ly.menu_item("&Open…", open_image, key="Ctrl+O"),
        "-",
        ly.menu_item("&Quit", ly.quit, key="Ctrl+Q"),
    ]),
])
ly.tray("bell", tooltip="My app", close_to_tray=True, menu=[ly.menu_item("Quit", ly.quit)])
```

- **Dialogs:** `ly.open_file`, `ly.open_files`, `ly.open_folder` and `ly.save_file` use the system ones, and the window stays alive while they are open.
- **Menus:** `context_menu=` works on any widget, and `ly.input` already brings undo, redo, cut, copy and paste. `Ctrl` in `key=` means `Cmd` on macOS.
- **Text areas:** `ly.textarea(bind=note, rows=3, max_rows=8, on_submit=send)` is a field with several lines. It grows up to `max_rows` and then scrolls; `Ctrl+Enter` calls `on_submit`.
- **Images:** `ly.image("photo.jpg", w=48, h=48, fit="cover", radius="full", alt="Ada")` shows PNG, JPEG, WebP, GIF and SVG, animated ones too, from a path, a URL or `bytes`. They load in the background, keep their space while they do, and thumbnails stay sharp. `on_error=` tells you when one cannot be shown.
- **Undo:** `Ctrl+Z` and `Ctrl+Y` (or `Ctrl+Shift+Z`) work in every text field, except passwords.
- **Linux:** Layrs draws the menus itself. The tray needs a desktop that supports it (on GNOME, the AppIndicator extension).

## Accessibility

Text buttons, fields and lists work with screen readers without extra code. For icons, and to announce changes, use `alt` and `live`:

```python
ly.button("×", on_click=ly.quit, alt="Close")
ly.text("3 results", live=True)
```

## Performance

Measured on an Intel Core i7-1165G7 laptop with Windows 11 and Python 3.13. Method and full figures: [metrics](https://github.com/angeldevmobile/Layrs/blob/main/docs/metricas.md) (in Spanish).

| | |
|---|---|
| Memory of a simple window | 19 MB |
| Full frame at 1920×1080, on the CPU | 6.8 ms |
| Hovering a button at 1920×1080 | 1.4 ms |
| First frame of a list with 1,000,000 rows | 11 ms |

Layrs draws on the CPU up to 2560×1440 and on the GPU above that. `ly.app(render="cpu")` or `render="gpu"` picks one.

## How it works

Python declares the interface once and then sends small changes. Rust keeps the widget tree and does the rest: layout with `taffy`, text with `parley`, drawing with `vello`, windows with `winit` and accessibility with `accesskit`. Layrs draws its own controls, like Flutter does, instead of using the system's. More in the [architecture notes](https://github.com/angeldevmobile/Layrs/blob/main/docs/arquitectura.md) (in Spanish).

## Status

Layrs is in **alpha**: it works on all three systems, but the API may still change. Known gaps:

- On Linux it has been tested on X11, and on Wayland with GNOME, KDE Plasma and Sway.

Ideas and problems are welcome in the [issues](https://github.com/angeldevmobile/Layrs/issues).

## Development

You need [Rust](https://rustup.rs) and Python 3.10 or later.

```bash
git clone https://github.com/angeldevmobile/Layrs.git && cd Layrs
python -m venv .venv
source .venv/bin/activate          # Windows: .venv\Scripts\activate
pip install maturin pytest
maturin develop --release
python examples/01_hello_world.py
```

```bash
cargo test --workspace --exclude layrs-py
pytest tests/python
```

## License

Your choice of [MIT](https://github.com/angeldevmobile/Layrs/blob/main/LICENSE-MIT) or [Apache 2.0](https://github.com/angeldevmobile/Layrs/blob/main/LICENSE-APACHE). The included icons are from [Lucide](https://lucide.dev), under the ISC license, with some derived from Feather under MIT ([full notice](https://github.com/angeldevmobile/Layrs/blob/main/crates/layrs-icons/data/LICENSE-lucide)).

Unless you state otherwise, any contribution you submit for inclusion in Layrs, as defined in the Apache 2.0 license, is dual licensed as above, without additional terms or conditions.
