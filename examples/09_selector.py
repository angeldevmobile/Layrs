import os
import subprocess
import sys
from datetime import datetime

import layrs as ly

HOME = os.path.expanduser("~")
START = os.path.abspath(sys.argv[1] if len(sys.argv) > 1 else os.getcwd())

st = ly.state(open=False, folder=START, selected=None, query="", chosen=None)

PLACES = [
    ("Inicio", "house", HOME),
    ("Escritorio", "monitor", os.path.join(HOME, "Desktop")),
    ("Documentos", "file-text", os.path.join(HOME, "Documents")),
    ("Descargas", "download", os.path.join(HOME, "Downloads")),
]
RECENT = [(os.path.basename(START) or START, "folder", START),
          (os.path.basename(os.path.dirname(START)) or os.path.dirname(START), "folder", os.path.dirname(START))]


def entries():
    folder, query = st.folder(), st.query().lower()
    try:
        names = os.listdir(folder)
    except OSError:
        return []
    items = []
    for name in names:
        if query and query not in name.lower():
            continue
        path = os.path.join(folder, name)
        try:
            info = os.stat(path)
        except OSError:
            continue
        is_dir = os.path.isdir(path)
        items.append((not is_dir, name.lower(), name, path, is_dir, info.st_mtime, info.st_size))
    return [i[2:] for i in sorted(items)]


def branch(path):
    if not os.path.isdir(os.path.join(path, ".git")):
        return None
    try:
        out = subprocess.run(["git", "-C", path, "branch", "--show-current"], capture_output=True, text=True, timeout=2)
        return out.stdout.strip() or "HEAD"
    except OSError:
        return "?"


def when(t):
    return datetime.fromtimestamp(t).strftime("%d %b %Y, %H:%M")


def size(n):
    for unit in ("B", "KB", "MB", "GB"):
        if n < 1024:
            return f"{n:.0f} {unit}"
        n /= 1024
    return f"{n:.1f} TB"


def target():
    return st.selected() or st.folder()


def place(label, icon, path):
    active = lambda: os.path.normcase(st.folder()) == os.path.normcase(path)
    with ly.row(gap=10, px=10, h=34, align="center", radius=8, selected=active,
                hover={"bg": "subtle"}, on_click=lambda: (st.folder.set(path), st.selected.set(None))):
        ly.icon(icon, size=16, color=lambda: "primary" if active() else "muted")
        ly.text(label, size="sm", color=lambda: "primary" if active() else "text", truncate=True)


def crumbs():
    parts = st.folder().split(os.sep)
    with ly.row(gap=2, align="center", grow=True, min_w=0):
        for i, part in enumerate(parts[-3:]):
            path = os.sep.join(parts[: len(parts) - 3 + i + 1])
            if i:
                ly.icon("chevron-right", size=14, color="muted")
            ly.button(part, on_click=lambda p=path: (st.folder.set(p), st.selected.set(None)),
                      bg="transparent", color="text" if i == 2 else "muted", h=28, px=8, size="sm",
                      weight="bold" if i == 2 else "normal")


def file_row(item):
    name, path, is_dir, mtime, nbytes = item
    picked = lambda: st.selected() == path
    repo = is_dir and os.path.isdir(os.path.join(path, ".git"))
    with ly.row(gap=12, px=12, h=40, align="center", radius=8, selected=picked, hover={"bg": "subtle"},
                on_click=lambda: st.selected.set(path)):
        ly.icon("git-branch" if repo else "folder" if is_dir else "file", size=18,
                color="primary" if is_dir else "muted")
        ly.text(name, grow=True, truncate=True, min_w=0)
        ly.text(when(mtime), size="sm", color="muted", w=150, shrink=0)
        ly.text("Carpeta" if is_dir else size(nbytes), size="sm", color="muted", w=80, shrink=0, text_align="right")


def footer_info():
    b = branch(target())
    with ly.row(gap=8, align="center", grow=True, min_w=0):
        if b:
            ly.icon("circle-check", size=16, color="success")
            ly.text(f"Repositorio git · rama {b}", size="sm", color="success", truncate=True)
        else:
            ly.icon("circle-alert", size=16, color="warning")
            ly.text("Esta carpeta no es un repositorio git", size="sm", color="warning", truncate=True)


def choose(path):
    st.chosen.set(path)
    st.open.set(False)


async def system_dialog():
    path = await ly.open_folder(title="Abrir repositorio", folder=st.folder())
    if path:
        st.folder.set(path)
        st.chosen.set(path)


def chosen_text():
    path = st.chosen()
    if path is None:
        return "Ningún repositorio abierto"
    b = branch(path)
    return f"{path} · rama {b}" if b else f"{path} · no es un repositorio git"


@ly.app(title="Selector de carpetas", size=(1180, 720))
def main():
    with ly.column(grow=True, align="center", justify="center", gap=12, p=24):
        ly.icon("git-branch", size=40, color="muted")
        ly.text(chosen_text, size="lg", weight="bold", text_align="center")
        with ly.row(gap=8):
            ly.button("Diálogo del sistema", on_click=system_dialog, bg="subtle", color="text")
            ly.button("Selector de Layrs", on_click=lambda: st.open.set(True))

    with ly.dialog(st.open, w=820, h=540, p=0, gap=0):
        with ly.row(px=20, h=56, align="center", border_b="1 subtle", shrink=0):
            ly.text("Abrir repositorio", size="lg", weight="bold", grow=True)
            with ly.row(w=32, h=32, radius=8, align="center", justify="center", hover={"bg": "subtle"},
                        on_click=lambda: st.open.set(False), alt="Cerrar"):
                ly.icon("x", size=18, color="muted")
        with ly.row(grow=True, min_h=0):
            with ly.column(w=200, p=10, gap=2, border_r="1 subtle", shrink=0):
                ly.text("LUGARES", size="xs", color="muted", px=10, pt=4, pb=4)
                for p in PLACES:
                    place(*p)
                ly.text("RECIENTES", size="xs", color="muted", px=10, pt=14, pb=4)
                for p in RECENT:
                    place(*p)
            with ly.column(grow=True, min_w=0, p=12, gap=8):
                with ly.row(gap=8, align="center", shrink=0):
                    with ly.row(w=32, h=32, radius=8, bg="subtle", align="center", justify="center", hover={"bg": "subtle/70"},
                                on_click=lambda: (st.folder.set(os.path.dirname(st.folder())), st.selected.set(None)),
                                alt="Subir una carpeta"):
                        ly.icon("arrow-up", size=16)
                    ly.dynamic(crumbs, grow=True, min_w=0)
                    ly.input(bind=st.query, placeholder="Buscar", w=200)
                with ly.row(px=12, gap=12, shrink=0):
                    ly.text("Nombre", size="xs", color="muted", grow=True, pl=30)
                    ly.text("Modificado", size="xs", color="muted", w=150)
                    ly.text("Tamaño", size="xs", color="muted", w=80, text_align="right")
                ly.list(entries, row=file_row, key=lambda item: item[1], grow=True)
        with ly.row(px=20, h=64, gap=10, align="center", border_t="1 subtle", shrink=0):
            ly.dynamic(footer_info, grow=True, min_w=0)
            ly.button("Cancelar", on_click=lambda: st.open.set(False), bg="subtle", color="text")
            ly.button("Abrir", on_click=lambda: choose(target()))


ly.run()
