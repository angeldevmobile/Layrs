# Layrs guide

This guide covers the whole public API of Layrs 0.2.0. The first half explains how to build an app; the second half is a reference for [widgets](#widgets), [styles](#styles) and [desktop features](#desktop-integration).

Every example assumes `import layrs as ly`.

- [A first app](#a-first-app)
- [State](#state)
- [Layout](#layout)
- [Interfaces that change shape](#interfaces-that-change-shape)
- [Async and threads](#async-and-threads)
- [Widgets](#widgets)
- [Styles](#styles)
- [Animation](#animation)
- [Theme](#theme)
- [Desktop integration](#desktop-integration)
- [Keyboard and focus](#keyboard-and-focus)
- [Accessibility](#accessibility)
- [Live reload](#live-reload)
- [Sharing your app](#sharing-your-app)
- [Common mistakes](#common-mistakes)

## A first app

```bash
pip install layrs
```

```python
import layrs as ly

name = ly.state("")

@ly.app(title="Greeter", size=(400, 240))
def main():
    with ly.column(fill=True, center=True, gap=12):
        ly.input(bind=name, placeholder="Your name", w=220)
        ly.text(lambda: f"Hello, {name() or 'stranger'}!", size="xl")

ly.run()
```

- `@ly.app` registers the function that builds the interface. It runs **once**.
- A widget goes inside the `with` block where you create it. Widgets outside any block go straight in the window, one below another.
- `ly.state` holds a value that can change. The text receives a function, so Layrs calls it again whenever `name` changes.

`ly.app` accepts:

| Argument | Default | |
|---|---|---|
| `title` | `"Layrs"` | Window title |
| `size` | `(800, 600)` | Initial width and height |
| `icon` | `None` | From 0.2.1. Path of a `.png` for the window and the taskbar. It should be square, 256×256 or more. On macOS and Wayland the icon comes from the installed app instead |
| `render` | `"auto"` | `"cpu"`, `"gpu"` or `"auto"`, which uses the CPU on screens up to 2560×1440 and the GPU above that |
| `reply_wait` | `32` | Longest time, in milliseconds, that the window waits for Python to build new list rows before drawing |

`ly.run()` opens the window and returns when it closes. You can also skip the decorator: `ly.run(main, title="Greeter", size=(400, 240))`.

## State

`ly.state(value)` creates a signal:

```python
count = ly.state(0)

count()                       # read it
count.set(5)                  # change it
count.update(lambda n: n + 1) # change it from its current value
count.peek()                  # read it without depending on it
```

With names instead of a value, it creates a group of signals. Read a field by calling it, and change it by assigning to it:

```python
form = ly.state(email="", sent=False)

form.email()              # read
form.email = "ada@x.org"  # change; the same as form.email.set("ada@x.org")
```

### Using state in widgets

Almost every argument accepts a plain value, a signal or a function. With a signal or a function, the widget follows the value:

```python
count = ly.state(0)

ly.text(count)                                    # a signal
ly.text(lambda: f"{count()} clicks")              # a function
ly.text("Too many", visible=lambda: count() > 9)  # any style can change
ly.button("Reset", on_click=lambda: count.set(0), disabled=lambda: count() == 0)
```

Only the arguments that read the state are updated. The function that built the interface does not run again.

`count()` on its own is a plain value: `ly.text(count())` shows the number once and never changes.

### Lists and dicts

A signal notifies when it receives a **different** value. Changing a list in place does not count, so give it a new one:

```python
tasks = ly.state(["Buy bread"])

tasks.set(tasks() + ["Call Ada"])                # works
tasks.set([t for t in tasks() if t != "Call Ada"])  # works
# tasks().append("Call Ada") changes the list, but the interface does not notice
```

### Effects

`ly.effect(fn)` runs `fn` now and again each time a signal it read changes. Use it for things that are not widgets, such as saving settings:

```python
dark = ly.state(True)

saver = ly.effect(lambda: print("dark mode:", dark()))
dark.set(False)   # prints again
saver.dispose()   # stops it
```

Inside an effect, `ly.untracked(fn, *args)` calls a function without depending on the signals it reads.

## Layout

Boxes place their children with flexbox or grid, as in CSS. Sizes are in logical pixels, so the layout is the same at any screen scale.

```python
with ly.row(align="center", gap=8, p=16):
    ly.text("Inbox", size="lg", grow=True)   # takes the free space
    ly.button("Refresh")
    ly.button("New")
```

- `ly.column` and `ly.box` place children one below another, `ly.row` side by side.
- `justify` places children along the direction of the box, and `align` across it. `center=True` centres both ways.
- `grow=True` takes the free space, `fill=True` takes all the width and height, and `gap` separates children.
- `wrap=True` moves children that do not fit to a new line.

`ly.grid` places children in columns:

```python
with ly.grid(cols=3, gap=12):             # three equal columns
    ly.box(bg="blue-500", h=60)
    ly.box(bg="blue-500", h=60, col_span=2)

with ly.grid(cols="200 1fr auto", gap=12):  # fixed, flexible and as wide as its content
    ly.text("Name")
    ly.text("Description")
    ly.text("Price")
```

### Responsive values

Any style accepts a dict with a value for each window width. `base` applies from 0 and each of the others from its breakpoint up:

```python
ly.grid(cols={"base": 1, "md": 2, "lg": 4}, gap=12)
ly.text("Details", hide_below="lg")   # hidden when the window is narrower than lg
```

The breakpoints are `sm` 640, `md` 768, `lg` 1024 and `xl` 1280. They follow the width of the window, not of the parent box, and you can change them in the [theme](#theme).

## Interfaces that change shape

There are four ways to show different widgets as the state changes.

**Show and hide.** `visible=` keeps the widget and its contents. It is the simplest choice for something small.

```python
loading = ly.state(True)
ly.spinner(visible=loading)
```

**Views.** `ly.switch` shows one `ly.case` at a time, and builds each one the first time it is needed:

```python
view = ly.state("home")

def home():
    ly.text("Home", size="2xl")

def settings():
    ly.text("Settings", size="2xl")

with ly.switch(view, keep_alive=True, grow=True):
    ly.case("home", home)
    ly.case("settings", settings)
```

With `keep_alive=True` a hidden view keeps its text and scroll position. Without it, the view is removed when you leave and built again when you come back. `ly.case(..., keep_alive=...)` decides for one view. If no case matches, nothing is shown.

**Rebuilt areas.** `ly.dynamic(fn)` runs `fn` to build its contents, and builds them again when a signal that `fn` read changes. It suits details whose shape depends on the data:

```python
user = ly.state({"name": "Ada", "tags": ["admin", "staff"]})

def details():
    ly.text(user()["name"], weight="bold")
    for tag in user()["tags"]:
        ly.text(tag, color="muted")

ly.dynamic(details, gap=4)
```

**Lists.** For repeated rows use [`ly.list`](#lists), which only builds what can be seen.

You can also add and remove widgets by hand. Every widget is a `ly.Node`: open it again with `with` to add children, and call `remove()` to delete it:

```python
with ly.column() as messages:
    ly.text("Welcome")

def add(text):
    with messages:
        return ly.text(text)

line = add("One more")
line.remove()
```

## Async and threads

Callbacks can be normal functions or `async` ones. Changes appear on screen at each `await`:

```python
import asyncio
import layrs as ly

result = ly.state("")
working = ly.state(False)

def slow():
    return sum(range(10_000_000))

async def compute():
    working.set(True)
    result.set(f"{await asyncio.to_thread(slow):,}")
    working.set(False)

@ly.app(title="Async")
def main():
    with ly.column(p=20, gap=12):
        ly.button("Compute", on_click=compute, disabled=working)
        ly.text(result)

ly.run()
```

- A callback that takes long stops the others. Send blocking work to a thread with `asyncio.to_thread`, as above, and assign the result afterwards.
- `@ly.on_start` registers a function, normal or `async`, that runs when the app starts. You can register several.
- State can only change in the interface thread. From a thread of your own, use `ly.call_soon(fn, *args)`:

```python
import threading

progress = ly.state(0)

def worker():
    for i in range(101):
        ly.call_soon(progress.set, i)

threading.Thread(target=worker, daemon=True).start()
```

When the window closes, the tasks still running are cancelled.

## Widgets

Every widget accepts [styles](#styles) and these arguments, except where noted:

| Argument | |
|---|---|
| `style` | A `ly.style(...)`, a dict or a list of them, applied before the other arguments |
| `on_click` | Called without arguments. It makes any widget clickable, also with the keyboard |
| `on_focus`, `on_blur` | Called when the widget gets or loses the focus |
| `disabled` | `True` turns off clicks and focus, and applies the `disabled` style |
| `selected` | `True` applies the `active` style, by default a light `primary` background |
| `focusable` | `False` keeps the widget clickable, but it never takes the focus |
| `tooltip` | A short text, shown when the pointer rests on the widget or the keyboard focuses it |
| `drag`, `drag_group`, `on_drop`, `on_files` | See [Drag and drop](#drag-and-drop) |
| `context_menu` | A list of [menu items](#menus), or a function that returns one |
| `alt`, `live` | See [Accessibility](#accessibility) |

All of them return a node with `focus()`, `blur()` and `remove()`.

### Boxes

`ly.box`, `ly.row`, `ly.column` and `ly.grid(cols=1)` hold other widgets. A row with `on_click` works as a button with any content:

```python
with ly.row(on_click=lambda: print("opened"), gap=8, p=8, align="center", radius=8, hover={"bg": "subtle"}):
    ly.icon("folder")
    ly.text("Open project")
```

### Text

`ly.text(content)` shows any value as text. It wraps to the width it has; `truncate=True` keeps one line and ends it with "…".

```python
ly.text("A title", size="2xl", weight="bold")
ly.text("A path that may be long", truncate=True, mono=True, color="muted")
```

`selectable=True` lets the user select the text with the mouse and copy it with `Ctrl+C` or the right-click menu. A selection covers one text at a time.

`ly.rich_text` joins parts with different styles in one paragraph. Each part is a value, a signal, a function or a `ly.span`:

```python
name = ly.state("Ada")

ly.rich_text("Hello, ", ly.span(name, weight="bold"), ". Read the ",
             ly.span("guide", on_click=lambda: print("opened")), " or run ",
             ly.span("pip install layrs", mono=True, color="muted"), selectable=True)
```

`ly.span` accepts `color`, `size`, `weight`, `italic`, `mono`, `underline`, `strike` and `on_click`. With `on_click` it looks like a link. Links work with the mouse only, so offer the same action in a button too if it matters.

Text styles are not inherited: `color=` on a box does not change the text inside it. Set them on each `ly.text`, or share a [reusable style](#reusable-styles).

### Buttons

`ly.button(label, on_click)` comes with a colour, a size and styles for hover and press. If you change `bg`, its hover and pressed colours follow.

```python
ly.button("Save", on_click=lambda: print("saved"))
ly.button("Delete", bg="danger", color="on-danger")
ly.button("Cancel", bg="subtle", color="text")
```

### Text fields

`ly.input` has one line, and `ly.textarea` several:

```python
email = ly.state("")
secret = ly.state("")
note = ly.state("")

def send():
    print(email(), note())

ly.input(bind=email, placeholder="Email", on_submit=send)
ly.input(bind=secret, password=True)
ly.textarea(bind=note, rows=3, max_rows=8, on_submit=send)
```

| Argument | |
|---|---|
| `bind` | A signal that always has the text of the field. It works both ways |
| `value` | The text, if you do not use `bind` |
| `placeholder` | Hint shown while the field is empty |
| `on_change` | Called with the text after each change |
| `on_submit` | Called on `Enter` in `ly.input` and on `Ctrl+Enter` in `ly.textarea` |
| `password` | Only in `ly.input`. `True` hides the text; a character such as `"*"` hides it with that one |
| `rows`, `max_rows` | Only in `ly.textarea`. It starts with `rows` lines (3), grows up to `max_rows` and then scrolls. Without `max_rows` its height does not change |

Undo, redo, cut, copy and paste work with the usual shortcuts and with the right-click menu. Setting the text from your code clears the undo history.

### Checkboxes, switches and options

```python
send = ly.state(True)
wifi = ly.state(False)
size = ly.state("m")

ly.checkbox("Email me", bind=send)
ly.toggle("Wi-Fi", bind=wifi, on_change=print)
ly.radio([("s", "Small"), ("m", "Medium"), ("l", "Large")], bind=size, direction="row")
```

`bind` works both ways, as in text fields. Without it, `value` sets the start and `on_change` receives each choice. If `value` is a signal or a function, the widget follows it and only changes when it does. A `ly.checkbox` whose value is `None` shows a dash, for "some of them".

The options of `ly.radio` are values or `(value, label)` pairs, and can be a signal. The arrows choose, and `Tab` stops once in the group.

### Dropdowns

`ly.select(options)` shows the chosen option and opens the list below, or above if there is no room:

```python
city = ly.state(None)
ly.select(["Berlin", "Bogotá", "Lima", "Madrid"], bind=city, placeholder="City", search=True)
```

| Argument | |
|---|---|
| `options` | Values or `(value, label)` pairs, or a signal or function that gives them. Ten thousand are fine |
| `bind`, `value`, `on_change` | As in `ly.checkbox` |
| `placeholder` | Shown while nothing is chosen |
| `search` | `True` or `False` shows or hides the search field. By default it appears with 8 options or more. It ignores accents and capitals |
| `search_placeholder` | Hint of the search field |

### Dates

`ly.date_picker` works with `datetime.date` values:

```python
from datetime import date

due = ly.state(None)
ly.date_picker(bind=due, min=date(2026, 1, 1), format="%d %b %Y")
```

`min` and `max` limit the choice, `format` is a `strftime` pattern and `week_start` is `"monday"` or `"sunday"`. With the calendar open, the arrows move by days and weeks, `Page Up` and `Page Down` by months, and with `Shift` by years.

### Sliders and progress

```python
volume = ly.state(40)

ly.slider(bind=volume, min=0, max=100, step=5, on_commit=lambda v: print("saved", v))
ly.progress(volume, max=100)
ly.progress()
```

`on_change` is called while the thumb moves, and `on_commit` once when it is released. `step=None` allows any value. `ly.progress` without a value, or with `None`, moves without end. `color=` changes its colour.

`ly.progress_ring` is the round version, with the value in the middle:

```python
done = ly.state(30)

ly.progress_ring(done)
ly.progress_ring(done, max=50, size=96, stroke=8, color="success", label=lambda v: f"{v:.0f} MB")
```

`label` is `True` for the percentage, `False` for nothing, or a function that receives the value. Without a value, the ring spins. For any other shape, draw it on a [canvas](#canvas).

### Icons

`ly.icon(name, size=None, stroke=None)` draws one of the [Lucide](https://lucide.dev/icons) icons included in Layrs. `ly.icon.names()` lists them, and `ly.icon.license()` returns their licence.

```python
ly.icon("bell", size=20, color="primary", stroke=1.5)
```

### Images

`ly.image(src)` shows PNG, JPEG, WebP, GIF and SVG, including animations. `src` is a path, an `http(s)` URL, `bytes` or `None`.

```python
problem = ly.state("")
ly.image("photo.jpg", w=48, h=48, fit="cover", radius="full", alt="Ada", on_error=problem.set)
```

| `fit` | |
|---|---|
| `"contain"` | The whole image, without distortion. The default |
| `"cover"` | Fills the box and crops the rest |
| `"fill"` | Stretches to the box |

- Without `w` or `h`, the image uses its own size and shrinks if there is no room. With one of them, the other keeps the proportion.
- Give `w` and `h` to images from a URL. Their size is not known until they arrive, so the layout would move.
- `on_error` receives a message. Without it, the error is printed to the console.
- Downloads are limited to 64 MB, and are kept in memory only while the app is open.
- SVG files cannot load other images.

### Spinner

`ly.spinner(kind)` shows that something is in progress. `kind` is `"ring"` (the default), `"dots"`, `"bars"`, `"orbit"`, `"pulse"` or `"wave"`:

```python
loading = ly.state(True)

ly.spinner()
ly.spinner("dots", size=32, color="success", visible=loading)
```

`size` is 20 by default, and `stroke` is the line width of the ring. The animation runs in the engine, so it stays smooth while your code is busy. While hidden it costs nothing.

### Scroll

`ly.scroll(axis="y")` scrolls its contents. `axis` can be `"y"`, `"x"` or `"both"`. It needs a limited size, for example with `h=` or `grow=True`:

```python
with ly.scroll(grow=True, p=16, gap=8, on_scroll=lambda info: print(info.y)) as area:
    for i in range(50):
        ly.text(f"Line {i}")

area.scroll_to(y="end")   # a number, "start" or "end"
```

`on_scroll` receives a `ly.ScrollInfo` with `x`, `y`, `width` and `height`. After `scroll_to(y="end")` the area stays at the end as contents grow, until the user scrolls.

### Lists

`ly.list(items, row)` calls `row` with each item, but only builds the rows near the visible part, so a million items are fine. Like `ly.scroll`, it needs a limited size.

```python
people = ly.state([{"id": 1, "name": "Ada"}, {"id": 2, "name": "Alan"}])
chosen = ly.state(None)

def person(item):
    with ly.row(px=12, py=8, on_click=lambda: chosen.set(item["id"]),
                selected=lambda: chosen() == item["id"]):
        ly.text(item["name"])

table = ly.list(people, row=person, key=lambda item: item["id"], grow=True)
table.scroll_to_index(1)
```

| Argument | |
|---|---|
| `items` | Any iterable, or a signal or function that gives one |
| `row` | Builds a row. With two parameters it also receives the index: `row(item, index)` |
| `key` | Returns something unique for each item, so rows survive when the list changes. By default, the item itself if it is hashable |
| `gap` | Space between rows |
| `estimate` | Expected row height. It improves the scrollbar before rows are measured |
| `overscan` | Pixels built above and below the visible part (200) |
| `axis` | `"both"` also scrolls sideways, up to the widest row |
| `on_scroll` | As in `ly.scroll` |

The list has `scroll_to(y)`, `scroll_to_index(index)` and `visible`, with the indexes of the rows that are built. Reading a signal directly in `row` does not subscribe to it; use a function, as `selected=` does above.

### Tables

`ly.table(rows, columns)` builds only the visible rows, like `ly.list`. A click on a heading sorts, and dragging its edge changes the width:

```python
files = ly.state([{"name": "notes.txt", "size": 1200}, {"name": "photo.png", "size": 830000}])
current = ly.state(None)

ly.table(files, [
    "name",
    ly.table_column("size", "Size", width=110, align="end", cell=lambda f: ly.text(f"{f['size'] / 1000:.1f} KB")),
], key=lambda f: f["name"], bind=current, on_click=print, grow=1)
```

| Argument | |
|---|---|
| `rows` | Any iterable of dicts, tuples or objects, or a signal or function that gives one |
| `columns` | Keys, `(key, title)` pairs or `ly.table_column(...)` |
| `key` | Something unique for each row, as in `ly.list` |
| `bind` | Signal with the key of the chosen row |
| `on_click` | Called with the row |
| `sort` | `(key, descending)` to start sorted, or a signal with that pair, to read it or change it |
| `row_height` | Height of every row (36) |

`ly.table_column(key, title=None)` describes one column. `key` is a dict key, an attribute, a position or a function that receives the row.

| Argument | |
|---|---|
| `width` | Fixed width in pixels. Without it, the column shares the space that is left |
| `min_width` | It never gets narrower than this (60) |
| `align` | `"start"`, `"center"` or `"end"` |
| `cell` | A function that receives the row and builds the content |
| `sort` | `False` turns it off; a function receives the row and returns what to sort by |
| `resizable` | `False` fixes the width |

### Charts

```python
months = ["Jan", "Feb", "Mar", "Apr"]
sales = ly.state({"Online": [12, 18, 15, 24], "Shops": [20, 17, 19, 16]})

ly.line_chart(months, sales)
ly.bar_chart(months, sales, stacked=True)
ly.line_chart(months, [3, 5, None, 9], area=True, smooth=True, h=160)
ly.pie_chart(["Rent", "Food", "Travel"], [900, 420, 260])
```

The first argument holds the labels, and the second one a list of numbers, or a dict of lists to compare several series. `None` leaves a gap. Both accept signals and functions, and the chart is drawn again when they change. Resting the pointer on a chart shows its values, and a screen reader hears them all.

| Argument | |
|---|---|
| `min`, `max` | Limits of the values. By default they come from the data, and bars and areas start at 0 |
| `format` | A function that turns a number into the text to show: `format=lambda v: f"{v:.0f} €"` |
| `colors` | A dict from the name of a series to its colour. Without names, one colour. Set it if series come and go, so that each one keeps its colour |
| `legend`, `axes` | `False` hides them. `ly.pie_chart` has no `axes`, `min` or `max` |
| `area`, `smooth`, `markers` | Only in `ly.line_chart`: fill below the line, a curve through the points, and a dot on each one |
| `stacked`, `horizontal` | Only in `ly.bar_chart` |
| `hole` | Only in `ly.pie_chart`: size of the hole, from 0 to 1 (0.62) |

The colours are the theme tokens `chart-1` to `chart-8`, chosen to be told apart also with colour blindness. A chart takes up to 8 series. In `ly.pie_chart`, the parts from the eighth on are added up as "Other". A chart is 260 pixels tall unless you set `h` or `grow`.

### Canvas

`ly.canvas(draw)` gives you a surface to draw on. `draw` receives a painter, and runs again when the size or a signal that it reads changes:

```python
points = ly.state([])

def draw(p):
    p.rect(0, 0, p.width, p.height, fill="surface", stroke="subtle", radius=8)
    if len(points()) > 1:
        p.line(points(), color="primary", width=3)
    p.text(p.width / 2, 12, "Draw here", color="muted", anchor="center")

ly.canvas(draw, h=240, on_press=lambda at: points.set([at]), on_drag=lambda at: points.set(points() + [at]))
```

| Method | Draws |
|---|---|
| `line(points)` | A line through the points. `smooth=True` makes it a curve, for points that go from left to right |
| `polygon(points)` | A closed shape |
| `rect(x, y, w, h)` | A rectangle. `radius` is a number, or one for each corner |
| `circle(x, y, radius)`, `ellipse(x, y, rx, ry)` | |
| `arc(x, y, radius, start, end)` | A slice, in degrees clockwise from the top. `inner` leaves a hole |
| `path(d)` | An SVG path, such as `"M0 0 L10 10"` |
| `text(x, y, content)` | One line. `anchor` is `"start"`, `"center"` or `"end"`, and `baseline` is `"top"`, `"middle"` or `"bottom"` |

Shapes accept `fill`, `stroke`, `width` and, except `arc`, `dashed`. Lines use `color`. Every colour can be a theme token. `p.width` and `p.height` are the size of the canvas, and nothing is drawn outside it.

`on_press`, `on_drag`, `on_release` and `on_move` receive a point with `x` and `y` inside the canvas. `on_move` receives `None` when the pointer leaves. Give the canvas an `alt=` if the drawing carries information. The types for annotations are `ly.Painter`, `ly.Point` and `ly.Span`.

### Navigation

`ly.nav(items, bind=...)` is a group of options with one chosen, for sidebars and tabs:

```python
view = ly.state("files")

ly.nav([("files", "folder", "Files"), ("about", "info", "About")], bind=view, w=180, labels_from="md")
ly.nav([("day", "Day"), ("week", "Week")], direction="row", on_change=print)
```

Each item is `(value, label)`, `(value, icon, label)`, a dict with `value`, `label` and `icon`, or a single value.

| Argument | |
|---|---|
| `bind` | Signal with the chosen value. If it is `None`, it takes the first one |
| `on_change` | Called with the value that the user chooses |
| `direction` | `"column"` or `"row"` |
| `labels_from` | Hides the labels below that breakpoint and leaves the icons |
| `item_style`, `label_style`, `icon_style` | Styles for each part. Their `active` state is the chosen item |
| `arrows` | `False` makes each option a stop for `Tab` instead of moving with the arrows |

### Dialogs

`ly.dialog(open)` shows a panel over the window while `open` is true:

```python
asking = ly.state(False)

def delete():
    print("deleted")
    asking.set(False)

with ly.dialog(asking, w=360):
    ly.text("Delete this file?", size="lg", weight="bold")
    with ly.row(gap=8, justify="end"):
        ly.button("Cancel", on_click=lambda: asking.set(False), bg="subtle", color="text")
        ly.button("Delete", on_click=delete, bg="danger", color="on-danger")
```

`Escape` or a click outside sets the signal to `False`. If `open` is a function, or you want something else to happen, use `on_close=`. `backdrop="black/55"` is the colour behind the panel. The focus stays inside the dialog, and goes back to where it was when it closes.

### Popovers

`ly.popover(open, anchor=...)` is a small panel next to a widget. It closes with `Escape` or a click outside:

```python
showing = ly.state(False)

button = ly.button("Filters", on_click=lambda: showing.set(not showing()))
with ly.popover(showing, anchor=button, w=240, p=12, gap=8):
    ly.checkbox("Only mine")
    ly.checkbox("Unread")
```

`placement` is `"bottom"` or `"top"`, alone or followed by `-center` or `-end`; if there is no room, it opens on the other side. `offset` is the distance to the widget, and `match_width=True` makes it at least as wide.

## Styles

Every style is an argument. A misspelled name or an impossible value raises an error that says what is accepted.

### Sizes and spacing

Lengths are numbers in pixels, or `"50%"`, `"2rem"`, `"fill"` (100 %) and `"auto"`.

| Style | |
|---|---|
| `w`, `h` | Width and height |
| `min_w`, `min_h`, `max_w`, `max_h` | Limits |
| `fill` | `True` for all the width and height |
| `p`, `px`, `py`, `pt`, `pr`, `pb`, `pl` | Padding: all sides, horizontal, vertical, or one side |
| `m`, `mx`, `my`, `mt`, `mr`, `mb`, `ml` | Margin, in the same way |
| `gap`, `gap_x`, `gap_y` | Space between children |

When several apply, the most specific wins: `p=16, pt=0` leaves the top without padding.

### Placement

| Style | Values |
|---|---|
| `direction` | `"row"`, `"column"` |
| `align`, `align_self` | `"start"`, `"center"`, `"end"`, `"stretch"`, `"baseline"` |
| `justify` | `"start"`, `"center"`, `"end"`, `"between"`, `"around"`, `"evenly"` |
| `center` | `True` centres the children both ways |
| `grow`, `shrink` | A number or a bool: share of the free space, or of the missing space |
| `basis` | Size before growing or shrinking |
| `wrap` | `True` to continue on another line |
| `display` | `"flex"`, `"grid"` |
| `cols`, `rows` | Grid tracks: `3`, `"200 1fr auto"` or `[200, "1fr", "auto"]` |
| `col_span`, `row_span` | Tracks that a child occupies |
| `visible`, `hidden` | Show or hide. A hidden widget takes no space |
| `hide_below`, `hide_above` | Hide below a breakpoint, or from it up |

### Appearance

| Style | Values |
|---|---|
| `bg`, `color` | A [colour](#colours) |
| `border`, `border_t`, `border_r`, `border_b`, `border_l` | `1`, `"1 subtle"`, `"2 dashed danger"` |
| `radius` | A number, `"full"`, `"theme"` or four numbers from the top left, clockwise |
| `shadow` | `"none"`, `"sm"`, `"md"`, `"lg"`, `"xl"` |
| `opacity` | From 0 to 1 |
| `scale`, `translate_x`, `translate_y` | Change the drawing without moving the rest |
| `clip` | `True` cuts what goes outside the box |
| `ring`, `ring_offset` | An outline outside the box, written like a border, that takes no space |
| `stroke` | Line width of icons and spinners |

### Text styles

| Style | Values |
|---|---|
| `size` | A number, or `"xs"` 12, `"sm"` 14, `"base"` 16, `"lg"` 18, `"xl"` 20, `"2xl"` 24, `"3xl"` 30, `"4xl"` 36, `"5xl"` 48 |
| `weight` | A number, or `"thin"`, `"light"`, `"normal"`, `"medium"`, `"semibold"`, `"bold"`, `"black"` |
| `mono`, `italic` | `True` or `False` |
| `font` | The name of an installed font |
| `text_align` | `"start"`, `"left"`, `"center"`, `"end"`, `"right"` |
| `truncate` | `True` for one line that ends with "…" |
| `line_height` | Multiple of the size (1.3) |

Some widgets have their own: `placeholder_color`, `selection_color` and `caret_color` in text fields; `scrollbar` (`"hover"`, `"always"`, `"never"`), `scrollbar_color` and `scrollbar_size` where there is scroll.

### Colours

- **Theme tokens:** `background`, `surface`, `text`, `muted`, `subtle`, `primary`, `on-primary`, `danger`, `on-danger`, `success`, `warning` and `chart-1` to `chart-8`. They change between light and dark mode, so prefer them.
- **Palette:** a name and a step, such as `blue-500`. The names are `slate`, `gray`, `zinc`, `neutral`, `stone`, `red`, `orange`, `amber`, `yellow`, `lime`, `green`, `emerald`, `teal`, `cyan`, `sky`, `blue`, `indigo`, `violet`, `purple`, `fuchsia`, `pink` and `rose`. The steps are 50, 100 to 900 in hundreds, and 950.
- **Hex:** `#rgb`, `#rgba`, `#rrggbb` or `#rrggbbaa`.
- `white`, `black` and `transparent`.

All accept an opacity in percent: `primary/40`.

### States

A state is a dict of styles that applies on top of the others while it lasts:

```python
ly.box(h=40, bg="surface", border="1 subtle", transition=120, on_click=lambda: None,
       hover={"border": "1 muted"},
       pressed={"scale": 0.98},
       focus_visible={"ring": "2 primary"})
```

| State | Applies |
|---|---|
| `hover` | With the pointer over it |
| `active` | While `selected=` is true |
| `focus` | With the focus |
| `focus_visible` | With the focus, if it came from the keyboard. Always in text fields |
| `pressed` | While it is pressed |
| `drop` | While something that it accepts is dragged over it |
| `disabled` | While `disabled=` is true |
| `enter`, `exit` | See [Animation](#animation) |

If several apply at once, the lower in the table wins.

In a widget, `disabled=` says whether it is disabled, so it takes `True` or `False`. To change how that looks, use `style=`:

```python
ly.button("Save", disabled=True, style=ly.style(disabled={"opacity": 0.3}))
```

### Reusable styles

`ly.style(...)` saves a group of styles, and `|` combines them. The one on the right wins:

```python
card = ly.style(bg="surface", border="1 subtle", radius=12, p=16)
alert = card | ly.style(border="1 danger", bg="danger/10")

with ly.column(style=alert, gap=8):
    ly.text("Something went wrong")
ly.box(style=[card, {"p": 8}], w=200)   # a list also works, and arguments win over style
```

## Animation

`transition=` animates any change of style: a state, a reactive value, the theme or the size.

```python
wide = ly.state(False)

ly.box(h=36, bg="primary/20", on_click=lambda: wide.set(not wide()),
       w=lambda: 300 if wide() else 120,
       transition=300, easing="ease-in-out")
```

- `transition` accepts milliseconds (`120`), `"120ms"`, `"0.2s"` or `"theme"`.
- `easing` accepts `"linear"`, `"ease"`, `"ease-in"`, `"ease-out"` and `"ease-in-out"`.

`enter` and `exit` say how a widget looks just before it appears and just after it leaves, when you create it, show it, hide it or remove it. These styles cover the usual cases, and combine with `|`:

| Style | |
|---|---|
| `ly.fade` | Changes the opacity |
| `ly.pop` | Changes the opacity and grows a little |
| `ly.slide("up", distance=16)` | Moves in that direction as it appears: `"up"`, `"down"`, `"left"` or `"right"`. It leaves the way it came |
| `ly.collapse`, `ly.collapse_x` | Open and close the space it takes, in height or in width |

```python
open_panel = ly.state(True)

with ly.column(style=ly.fade | ly.collapse, visible=open_panel, transition=200):
    ly.text("This panel opens and closes")

ly.box(enter={"opacity": 0, "translate_y": -16}, exit={"opacity": 0})
```

Without `transition=`, they last what the theme says. Rows of `ly.list` do not animate when they are removed.

## Theme

Call `ly.theme` before `ly.run`, or at any moment to change the app while it is open. Only what you pass changes.

```python
ly.theme(
    colors={"primary": "#7c3aed", "brand": "orange-500"},
    dark={"primary": "#a78bfa"},
    mode="system",
    radius=8,
)
ly.text("Our own colour", color="brand")
```

| Option | Default | |
|---|---|---|
| `colors` | | Colours, in hex or from the palette. You can add new names |
| `dark` | | Different values for dark mode |
| `mode` | `"system"` | `"light"`, `"dark"` or `"system"` |
| `radius` | `6` | The value of `radius="theme"` |
| `font`, `mono_font` | The system's | Fonts for normal text and for `mono=True` |
| `rem` | `16` | Pixels in `"1rem"` |
| `breakpoints` | See [above](#responsive-values) | Replaces all of them: `{"narrow": 500, "wide": 1100}` |
| `transition`, `easing` | `120`, `"ease"` | The values of `transition="theme"` and of animations without one |
| `focus_ring`, `focus_ring_offset` | `"2 primary/60"`, `2` | Outline of the focused widget. `focus_ring=0` removes it |
| `scrollbar` | | A dict with `show` (`"hover"`), `color` (`"muted"`), `size` (6) and `min_thumb` (24) |
| `scroll_step` | `48` | Pixels for each step of the wheel |
| `input_width` | `200` | Width of a text field without `w` or `grow` |
| `placeholder_color`, `selection_color` | `"muted"`, `"primary/30"` | Colours in text fields |
| `caret_blink`, `double_click` | The system's on Windows, `530` and `500` elsewhere | In milliseconds. `caret_blink=0` stops the blinking |

`colors` also sets the colour in dark mode, unless `dark` gives another one in the same call or later.

## Desktop integration

### File dialogs

These open the system's dialogs. They are `async`, so use `await` inside an `async` function:

```python
async def choose():
    path = await ly.open_file(title="Open image", filters={"Images": ["png", "jpg"], "All files": "*"})
    if path:
        print(path)

async def export():
    path = await ly.save_file(name="report.pdf", folder=".")
    print(path)
```

| Function | Returns |
|---|---|
| `ly.open_file(title, filters, folder)` | A path, or `None` if the user cancels |
| `ly.open_files(title, filters, folder)` | A list of paths, empty if the user cancels |
| `ly.open_folder(title, folder)` | A path or `None` |
| `ly.save_file(title, filters, folder, name)` | A path or `None`. It does not write the file |

Every argument is optional and goes by name.

### Menus

A menu is a list of `ly.menu_item`, `ly.menu` for submenus and `"-"` for separators. `None` is skipped, which helps with optional items.

```python
details = ly.state(True)

def new_file():
    print("new")

ly.menu_bar([
    ly.menu("&File", [
        ly.menu_item("&New", new_file, key="Ctrl+N"),
        "-",
        ly.menu_item("&Quit", ly.quit, key="Ctrl+Q"),
    ]),
    ly.menu("&View", [
        ly.menu_item("&Details", lambda: details.set(not details()), checked=details),
    ]),
])

ly.text("Right-click me", context_menu=[ly.menu_item("Copy", lambda: print("copied"))])
```

- `&` marks the access key, used with `Alt`. Write `&&` for a real `&`.
- `key` is a shortcut such as `"Ctrl+Shift+S"` or `"F5"`. `Ctrl` means `Cmd` on macOS. Shortcuts do not act while a `ly.dialog` is open.
- The label, `disabled=` and `checked=` accept signals and functions. So does the whole list, in which case the menu is rebuilt.
- `ly.menu_bar(None)` removes the bar.

### Tray, notifications and window

```python
ly.tray("bell", tooltip="My app", close_to_tray=True,
        menu=[ly.menu_item("Show", ly.show_window), ly.menu_item("Quit", ly.quit)])

def finished():
    ly.notify("Export finished", "report.pdf is ready", on_click=ly.show_window)
```

- `ly.tray(icon)` takes the name of an icon or the path of a `.png`. `color` tints the icon, and `on_click`, by default, shows the window. With `close_to_tray=True`, closing the window only hides it. `ly.tray(None)` removes the icon.
- `ly.notify(title, body)` shows a system notification. A click on it shows the window, unless you give `on_click`.
- `ly.show_window()`, `ly.hide_window()` and `ly.quit()` act on the window and the app.
- On Linux the tray depends on the desktop. GNOME needs the AppIndicator extension.

### Drag and drop

`drag=` makes a widget draggable and says what it carries. `on_drop=` receives that value where the user lets go:

```python
todo, done = ly.state(["Paint", "Sand"]), ly.state([])

def finish(task):
    todo.set([t for t in todo() if t != task])
    done.set(done() + [task])

with ly.row(gap=16):
    ly.list(todo, lambda task: ly.text(task, drag=task, p=8), h=200, grow=1)
    ly.list(done, lambda task: ly.text(task, p=8), h=200, grow=1, on_drop=finish, drop={"bg": "primary/15"})
```

- `drag` can be any value except `None`. If it is a signal or a function, it is read when the user drops.
- `drag_group="cards"` on both sides keeps apart things that do not mix.
- `Escape` cancels the drag.
- A drag stays inside its window. Offer another way to do the same with the keyboard.

`on_files=` receives a list of paths when the user drops files from the system on a widget:

```python
ly.box(h=120, border="2 muted dashed", radius=12, center=True, drop={"border": "2 primary dashed"},
       on_files=lambda paths: print(paths))
```

On Linux with Wayland, files cannot be dropped yet.

### Several windows

`ly.window(open)` is another window of the app. It is shown while `open` is true, and what you put in it lives in the same state:

```python
settings = ly.state(False)

ly.button("Settings", on_click=lambda: settings.set(True))
with ly.window(settings, title="Settings", size=(420, 320), p=20, gap=12):
    ly.toggle("Notifications")
```

The close button sets the signal to `False`. If `open` is a function, or you want to ask first, use `on_close=`. The content is built once and keeps its state while the window is closed. Closing the main window ends the app. The menu bar and the keys of its items belong to the main window; `ly.shortcut` works in all of them.

## Keyboard and focus

This works without extra code:

| Keys | |
|---|---|
| `Tab`, `Shift+Tab` | Move through text fields and everything clickable |
| `Enter`, `Space` | Press the focused widget |
| `Escape` | Closes a dialog, or removes the focus |
| Arrows, `Home`, `End` | Move inside `ly.nav`, `ly.list` and `ly.table`, and change `ly.radio` and `ly.slider` |
| `Page Up`, `Page Down` | Move one page in `ly.list` |
| `Shift+F10`, menu key | Open the context menu |

To put the focus somewhere, for example in the first field when the app starts, keep the widget and call `focus()`:

```python
search = ly.input(placeholder="Search")

@ly.on_start
def start():
    search.focus()
```

For shortcuts of your own, use `key=` in a [menu item](#menus), or `ly.shortcut` if there is no menu:

```python
search = ly.input(placeholder="Search")
ly.shortcut("Ctrl+K", search.focus)
ly.shortcut("F5", lambda: print("reload"))
```

A shortcut lasts as long as the view that creates it, and `remove()` takes it away. It does not work under an open dialog, and it leaves the editing keys alone while the user types: `Delete` or `Ctrl+C` only reach your shortcut outside a text field. `Ctrl` means `Cmd` on macOS.

## Accessibility

Screen readers see text, buttons, fields, lists and dialogs without extra code. Two arguments complete what they cannot guess:

```python
results = ly.state(3)

with ly.box(on_click=ly.quit, alt="Close", p=8):   # a name for something without text
    ly.icon("x")
ly.text(lambda: f"{results()} results", live=True)  # read aloud when it changes
```

`live` accepts `True` or `"polite"`, which waits for a pause, and `"assertive"`, which interrupts. Use `alt` in images that carry information; without it they are treated as decoration.

## Live reload

Start the app like this while you work on it:

```bash
python -m layrs app.py
```

Each time you save one of its `.py` files, the interface is built again in the same window, in about a tenth of a second for a small app.

- The signals keep their value, unless you change the line that creates them. Only plain values are kept, such as numbers, texts, dates, lists and dicts; objects of your own classes start again.
- With an error, the window shows it. Save again once it is fixed.
- `@ly.on_start` functions run again, and async tasks are cancelled first. Threads and other things that you started yourself go on, so your code may start them twice. The environment variable `LAYRS_LIVE` is `1` in this mode.
- The initial size of the window, `icon` and `render` need a restart.

## Sharing your app

[PyInstaller](https://pyinstaller.org) turns an app into a program that opens without installing Python or Layrs. It finds the Layrs engine by itself, so there is nothing to configure:

```bash
pip install pyinstaller
pyinstaller --windowed --name "My app" app.py
```

The result is the folder `dist/My app`. Share the whole folder, not only the `.exe` in it.

| Option | What it does |
|---|---|
| `--windowed` | Opens without a console behind the window |
| `--onefile` | Makes a single file instead of a folder. It unpacks itself each time it opens |
| `--icon app.ico` | Icon of the `.exe` file. On Windows its windows use it too, from Layrs 0.2.1, unless you set `icon=` in `ly.app` |
| `--add-data "assets;assets"` | Includes a folder with your images and other files. On macOS and Linux, write `:` instead of `;` |

As a reference, the [dashboard example](../examples/14_dashboard.py) takes 37 MB as a folder and 17 MB as a single file on Windows.

**Your files.** Look for them next to the code, not in the folder the app was opened from:

```python
from pathlib import Path

ASSETS = Path(__file__).parent / "assets"

@ly.app(title="My app")
def main():
    ly.image(ASSETS / "logo.png", w=96)
```

**Errors.** Without a console, nobody sees the errors of your code. Write them to a file, at the top of `app.py`:

```python
import sys
from pathlib import Path

if sys.stderr is None:
    sys.stderr = open(Path.home() / "my-app.log", "a", encoding="utf-8", buffering=1)
```

- PyInstaller makes programs for the system it runs on. For Windows, macOS and Linux, run it on each one.
- Windows may warn about an unknown publisher when someone downloads your app. Signing it with a certificate identifies you as the publisher.
- These steps have been tried on Windows and Linux, not yet on macOS.

## Common mistakes

**The text never changes.** `ly.text(count())` reads the value once. Pass the signal, `ly.text(count)`, or a function, `ly.text(lambda: count())`.

**The list changes, but the screen does not.** You changed it in place. Set a new list: `items.set(items() + [new])`.

**Every button in a loop does the same.** This is how Python closures work: they all see the last value. Fix the value with a default argument:

```python
for name in ("Ada", "Alan"):
    ly.button(name, on_click=lambda name=name: print(name))
```

**`row` receives an index you did not expect.** `ly.list` passes the index to any `row` with two positional parameters, even if the second one has a default value. Make it keyword-only: `def row(item, *, compact=True)`.

**The list or the scroll area is empty or too tall.** It needs a limited height: `h=`, or `grow=True` inside a parent with a height, such as a column with `fill=True`.

**"the state was changed from another thread".** Use `ly.call_soon(state.set, value)`. See [Async and threads](#async-and-threads).

**The window stops responding to clicks.** A callback is blocking. Move the slow part to `asyncio.to_thread`.

There are complete programs in [`examples/`](../examples).
