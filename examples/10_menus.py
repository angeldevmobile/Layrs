import layrs as ly

ui = ly.state(notes=["Comprar pan", "Llamar a Ana"], text="", detail=True, status="Listo", dark=True)


def add():
    if ui.text().strip():
        ui.notes = ui.notes() + [ui.text().strip()]
        ui.text = ""


def remove(note):
    ui.notes = [n for n in ui.notes() if n != note]
    ui.status = f"Se borró «{note}»"


def announce():
    ly.notify("Notas", f"Tienes {len(ui.notes())} notas", on_click=notice_clicked)


def notice_clicked():
    ui.status = "Se abrió desde la notificación"
    ly.show_window()


def set_dark(on):
    ui.dark = on
    ly.theme(mode="dark" if on else "light")


async def open_notes():
    path = await ly.open_file(title="Abrir notas", filters={"Texto": "txt"})
    if path:
        with open(path, encoding="utf-8") as file:
            ui.notes = [line.strip() for line in file if line.strip()]


def note_row(note):
    with ly.row(px=12, py=10, radius=8, hover={"bg": "subtle"}, on_click=lambda: ui.status.set(note),
                context_menu=[ly.menu_item("Duplicar", lambda: ui.notes.set(ui.notes() + [f"{note} (copia)"])),
                              "-", ly.menu_item("Borrar", lambda: remove(note))]):
        ly.text(note, grow=True)


@ly.app(title="Notas", size=(460, 420))
def main():
    ly.theme(mode="dark")
    ly.menu_bar([
        ly.menu("&Archivo", [
            ly.menu_item("&Abrir…", open_notes, key="Ctrl+O"),
            ly.menu_item("&Notificar", announce),
            ly.menu_item("&Vaciar", lambda: ui.notes.set([]), disabled=lambda: not ui.notes()),
            "-",
            ly.menu_item("&Salir", ly.quit, key="Ctrl+Q"),
        ]),
        ly.menu("&Ver", [
            ly.menu_item("&Barra de estado", lambda: ui.detail.set(not ui.detail()), key="F9", checked=ui.detail),
            ly.menu("&Tema", [
                ly.menu_item("Oscuro", lambda: set_dark(True), checked=ui.dark),
                ly.menu_item("Claro", lambda: set_dark(False), checked=lambda: not ui.dark()),
            ]),
        ]),
    ])
    ly.tray("notebook-pen", tooltip=lambda: f"Notas: {len(ui.notes())}", close_to_tray=True, menu=[
        ly.menu_item("Mostrar", ly.show_window),
        "-",
        ly.menu_item("Salir", ly.quit),
    ])
    with ly.column(fill=True, p=16, gap=12):
        ly.input(bind=ui.text, placeholder="Nueva nota y Enter", on_submit=add)
        ly.list(ui.notes, row=note_row, grow=True)
        ly.text(ui.status, color="muted", size="sm", visible=ui.detail)


ly.run()
