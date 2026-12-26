import layrs as ly

ui = ly.state(notes=["Buy bread", "Call Ada"], text="", detail=True, status="Ready", dark=True)


def add():
    if ui.text().strip():
        ui.notes = ui.notes() + [ui.text().strip()]
        ui.text = ""


def remove(note):
    ui.notes = [n for n in ui.notes() if n != note]
    ui.status = f"Deleted “{note}”"


def announce():
    ly.notify("Notes", f"You have {len(ui.notes())} notes", on_click=notice_clicked)


def notice_clicked():
    ui.status = "Opened from the notification"
    ly.show_window()


def set_dark(on):
    ui.dark = on
    ly.theme(mode="dark" if on else "light")


async def open_notes():
    path = await ly.open_file(title="Open notes", filters={"Text": "txt"})
    if path:
        with open(path, encoding="utf-8") as file:
            ui.notes = [line.strip() for line in file if line.strip()]


def note_row(note):
    with ly.row(px=12, py=10, radius=8, hover={"bg": "subtle"}, on_click=lambda: ui.status.set(note),
                context_menu=[ly.menu_item("Duplicate", lambda: ui.notes.set(ui.notes() + [f"{note} (copy)"])),
                              "-", ly.menu_item("Delete", lambda: remove(note))]):
        ly.text(note, grow=True)


@ly.app(title="Notes", size=(460, 420))
def main():
    ly.theme(mode="dark")
    ly.menu_bar([
        ly.menu("&File", [
            ly.menu_item("&Open…", open_notes, key="Ctrl+O"),
            ly.menu_item("&Notify", announce),
            ly.menu_item("&Clear", lambda: ui.notes.set([]), disabled=lambda: not ui.notes()),
            "-",
            ly.menu_item("&Quit", ly.quit, key="Ctrl+Q"),
        ]),
        ly.menu("&View", [
            ly.menu_item("&Status bar", lambda: ui.detail.set(not ui.detail()), key="F9", checked=ui.detail),
            ly.menu("&Theme", [
                ly.menu_item("Dark", lambda: set_dark(True), checked=ui.dark),
                ly.menu_item("Light", lambda: set_dark(False), checked=lambda: not ui.dark()),
            ]),
        ]),
    ])
    ly.tray("notebook-pen", tooltip=lambda: f"Notes: {len(ui.notes())}", close_to_tray=True, menu=[
        ly.menu_item("Show", ly.show_window),
        "-",
        ly.menu_item("Quit", ly.quit),
    ])
    with ly.column(fill=True, p=16, gap=12):
        ly.input(bind=ui.text, placeholder="New note, then Enter", on_submit=add)
        ly.list(ui.notes, row=note_row, grow=True)
        ly.text(ui.status, color="muted", size="sm", visible=ui.detail)


ly.run()
