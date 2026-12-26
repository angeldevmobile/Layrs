# Changelog

## Unreleased

### New

- **`icon=` in `ly.app`**: the path of a `.png` for the window and the taskbar.
- On Windows, an app turned into an `.exe` shows the icon of that file in its windows.
- The guide explains how to share an app with PyInstaller.

## 0.2.0 (26 December 2026)

This release adds the everyday widgets, charts, a canvas, drag and drop, several windows and live reload. Code written for 0.1.2 keeps working.

### New

- **`ly.checkbox`, `ly.toggle` and `ly.radio`**.
- **`ly.select`**: a dropdown list, with a search field that ignores accents and capitals.
- **`ly.date_picker`**: a calendar in a popover, with limits and its own keys.
- **`ly.slider`, `ly.progress` and `ly.progress_ring`**.
- **`ly.spinner` has six kinds**: `ring`, `dots`, `bars`, `orbit`, `pulse` and `wave`.
- **`ly.table`**: sorts by clicking a heading, and its columns change width by dragging. It only builds the visible rows.
- **`ly.popover`**: a panel next to any widget.
- **`tooltip=`** on every widget.
- **`ly.shortcut`**: keyboard shortcuts without a menu.
- **`ly.line_chart`, `ly.bar_chart` and `ly.pie_chart`**: with legend, values under the pointer and colours for light and dark mode.
- **`ly.canvas`**: a surface to draw on, with shapes, SVG paths and text, that reports the pointer.
- **`ly.rich_text` and `ly.span`**: several styles and links in one paragraph.
- **`selectable=True`** in `ly.text` and `ly.rich_text`: select and copy.
- **Drag and drop**: `drag=`, `on_drop=` and the `drop` style on every widget, and `on_files=` for files from the system (not on Wayland yet).
- **`ly.window`**: more windows in the same app.
- **Live reload**: `python -m layrs app.py` shows your changes when you save, and keeps the state.

Screen readers know the kind, state and value of the new controls, and hear the data of the charts.

### Tested

- Wayland on KDE Plasma, at 100 % and 125 %. It needed no changes.

### Known limits

- Dropping files from the system has only been tried by hand on Windows.
- Links inside `ly.rich_text` work with the mouse only, and a selection covers one text at a time.

To upgrade: `pip install --upgrade layrs`

## 0.1.2 (26 December 2026)

This release makes Layrs work well on Linux with Wayland. It has been tested on GNOME and Sway, but not yet on KDE.

### Fixed

- **Wayland:** copy and paste work without XWayland.
- **Wayland:** `ly.hide_window()` and `close_to_tray=True` hide the window. They did nothing before.
- **Wayland:** windows open at the size you ask for with fractional scaling (125 %, 150 %) and on GNOME, where the title bar used to take space from the content.

### Changed

- A dict in `disabled=`, such as `ly.button("Save", disabled={"opacity": 0.4})`, now raises an error that explains what to write. It used to disable the widget for good without a warning. An example in the 0.1.1 README made this mistake. To change how a disabled widget looks, use `style=ly.style(disabled={...})`.

To upgrade: `pip install --upgrade layrs`

## 0.1.1 (26 December 2026)

This release adds multi-line text fields, images, undo and redo, and types for the whole API.

### New

- **`ly.textarea`**: a text field with several lines. It grows from `rows` to `max_rows` and then scrolls. `Ctrl+Enter` calls `on_submit`. Typing stays fast in long texts: about 3 ms per key with 100 KB of varied text in a real window.
- **`ly.image`**: PNG, JPEG, WebP, GIF and SVG, including animations, from a path, a URL or `bytes`. Images load in the background, and RGB colour profiles are respected. Use `fit=` to choose how they fill their box, `alt=` to describe them and `on_error=` to know when one cannot be shown.
- **Undo and redo** in `ly.input` and `ly.textarea`: `Ctrl+Z`, `Ctrl+Y`, `Ctrl+Shift+Z` and the right-click menu. Password fields keep no history.
- **Types for the whole public API.** Editors complete style arguments such as `bg=` or `hover={...}`, and mypy and pyright report misspelled ones.

### Changed

- Error messages are now in English. They were in Spanish in 0.1.0.
- `ly.text` breaks words of 20 characters or more, such as URLs and paths, when they do not fit. They used to overflow.
- The numbered examples are in English, and there are new ones for text areas and images.

### Fixed

- `Ctrl+Backspace` at the end of a text, after a one-letter word, also erased the word before it.
- Text drawn on the CPU could move by one pixel when it was repainted after a scroll.

### Known limits

- Layrs is in alpha, and the API may still change.
- On Linux it has been tested on X11, not yet on Wayland.
- `ly.textarea` has not been tried yet with a real input method (Chinese, Japanese, Korean) or a screen reader.
- Opening a text of 1 MB in `ly.textarea` takes about 0.6 s.

To upgrade: `pip install --upgrade layrs`

## 0.1.0 (25 December 2026)

First public release.
