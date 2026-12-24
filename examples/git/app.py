import asyncio
import os
import sys
import time

import layrs as ly
from repo import Change, GitError, Repo

POLL_SECONDS = 2.5

st = ly.state(
    view="commits", repo_name="", head="", ready=False, loading=True, error="",
    commits=[], query="", selected=None, detail=None, file=None,
    changes=[], change=None, message="", busy=False,
    branches=[], log_diff=[], log_title="", work_diff=[], work_title="",
)
repo = [None]


def ago(ts):
    delta = time.time() - ts
    if delta < 60:
        return "ahora"
    if delta < 3600:
        return f"hace {int(delta // 60)} min"
    if delta < 86400:
        return f"hace {int(delta // 3600)} h"
    if delta < 86400 * 30:
        days = int(delta // 86400)
        return f"hace {days} día" + ("s" if days > 1 else "")
    return time.strftime("%d/%m/%Y", time.localtime(ts))


async def attempt(work):
    try:
        return await work
    except GitError as e:
        st.error = str(e)


async def refresh_log():
    st.commits = await repo[0].log()
    st.loading = False


async def refresh_status():
    r = repo[0]
    head, changes, branches = await asyncio.gather(r.head(), r.status(), r.branches())
    if head != st.head.peek():
        st.head = head
        await refresh_log()
    st.changes = changes
    st.branches = branches
    current = st.change.peek()
    if current is not None and current not in changes:
        st.change = None
        show_diff("work", [], "")


def show_diff(where, lines, title):
    getattr(st, f"{where}_diff").set([line.replace("\t", "    ") for line in lines])
    getattr(st, f"{where}_title").set(title)


@ly.on_start
async def start():
    path = sys.argv[1] if len(sys.argv) > 1 else os.getcwd()
    try:
        repo[0] = await Repo.open(path)
    except GitError as e:
        st.error = f"{path} no es un repositorio de git: {e}"
        st.loading = False
        return
    st.repo_name = repo[0].name
    st.ready = True
    await attempt(refresh_status())
    while True:
        await asyncio.sleep(POLL_SECONDS)
        await attempt(refresh_status())


async def select_commit(commit):
    if st.selected.peek() == commit.hash:
        return
    st.selected = commit.hash
    st.file = None
    detail = await attempt(repo[0].detail(commit.hash))
    if detail is not None and st.selected.peek() == commit.hash:
        st.detail = detail
        if detail.files:
            await select_file(detail.files[0])
        else:
            show_diff("log", [], "")


async def select_file(stat):
    detail = st.detail.peek()
    st.file = stat.path
    lines = await attempt(repo[0].commit_diff(detail.commit.hash, stat.path))
    if lines is not None and st.file.peek() == stat.path:
        show_diff("log", lines, stat.path)


async def select_change(change):
    st.change = change
    lines = await attempt(repo[0].diff(change))
    if lines is not None and st.change.peek() == change:
        show_diff("work", lines, change.path)


async def toggle(change):
    r = repo[0]
    was_selected = st.change.peek() == change
    await attempt(r.unstage(change.path) if change.staged else r.stage(change.path))
    await attempt(refresh_status())
    moved = next((c for c in st.changes.peek() if c.path == change.path and c.staged != change.staged), None)
    if was_selected and moved is not None:
        await select_change(moved)


async def commit():
    message = st.message.peek().strip()
    if not message:
        return
    st.busy = True
    try:
        if await attempt(repo[0].commit(message)) is None and not st.error.peek():
            st.message = ""
        await attempt(refresh_status())
    finally:
        st.busy = False


async def switch_branch(name):
    st.busy = True
    try:
        await attempt(repo[0].switch(name))
        await attempt(refresh_status())
    finally:
        st.busy = False


def matching_commits():
    query = st.query().strip().lower()
    commits = st.commits()
    if not query:
        return commits
    return [c for c in commits if query in c.subject.lower() or query in c.author.lower() or c.hash.startswith(query)]


def badge(label, color="primary"):
    ly.text(label, size="xs", color=color, bg=f"{color}/15", px=6, py=1, radius=4, shrink=0)


def commit_row(c):
    with ly.column(gap=3, px=16, py=9, border_b="1 subtle", transition=80,
                   bg=lambda: "primary/15" if st.selected() == c.hash else "transparent",
                   hover={"bg": "subtle"}, on_click=lambda: select_commit(c), on_focus=lambda: select_commit(c)):
        with ly.row(gap=6, align="center"):
            ly.text(c.subject, grow=True, truncate=True)
            for ref in c.refs[:2]:
                badge(ref.replace("HEAD -> ", ""))
        with ly.row(gap=8, align="center"):
            ly.text(c.short, mono=True, color="primary", size="sm", shrink=0)
            ly.text(c.author, color="muted", size="sm", truncate=True, grow=True)
            ly.text(ago(c.time), color="muted", size="sm", shrink=0)


def stat_row(stat):
    with ly.row(gap=8, px=16, py=5, align="center", transition=80,
                bg=lambda: "primary/15" if st.file() == stat.path else "transparent",
                hover={"bg": "subtle"}, on_click=lambda: select_file(stat), on_focus=lambda: select_file(stat)):
        ly.text(stat.path, size="sm", truncate=True, grow=True)
        if stat.added is None:
            ly.text("binario", size="sm", color="muted")
        else:
            ly.text(f"+{stat.added}", size="sm", color="success", mono=True, shrink=0)
            ly.text(f"-{stat.removed}", size="sm", color="danger", mono=True, shrink=0)


def diff_row(line, i):
    if line.startswith("+") and not line.startswith("+++"):
        color, bg = "success", "success/10"
    elif line.startswith("-") and not line.startswith("---"):
        color, bg = "danger", "danger/10"
    elif line.startswith("@@"):
        color, bg = "primary", "primary/10"
    elif line.startswith(("diff ", "index ", "+++", "---", "new file", "deleted file", "similarity", "rename")):
        color, bg = "muted", "transparent"
    else:
        color, bg = "text", "transparent"
    ly.text(line or " ", mono=True, size="sm", color=color, bg=bg, px=12, py=1)


def diff_panel(where):
    lines, title = getattr(st, f"{where}_diff"), getattr(st, f"{where}_title")
    with ly.column(grow=True, min_h=0, min_w=0):
        with ly.row(gap=8, px=16, h=36, align="center", border_b="1 subtle", shrink=0):
            ly.icon("file-diff", size=16, color="muted")
            ly.text(lambda: title() or "Elige un archivo para ver sus cambios", color="muted", size="sm",
                    truncate=True)
        ly.list(lines, row=diff_row, grow=True)


def commits_view():
    with ly.row(grow=True, min_h=0):
        with ly.column(w=420, shrink=0, border_r="1 subtle"):
            with ly.row(p=12, gap=8, align="center", border_b="1 subtle", shrink=0):
                ly.input(bind=st.query, placeholder="Buscar mensaje, autor o hash…", grow=True, w="auto")
                ly.text(lambda: f"{len(matching_commits())}", color="muted", size="sm", shrink=0)
            with ly.row(gap=8, p=16, align="center", visible=st.loading):
                ly.spinner(size=16)
                ly.text("Leyendo el historial…", color="muted")
            ly.list(matching_commits, row=commit_row, key=lambda c: c.hash, grow=True)
        with ly.column(grow=True, min_w=0):
            with ly.column(gap=6, p=16, border_b="1 subtle", shrink=0, visible=lambda: st.detail() is not None):
                ly.text(lambda: st.detail().commit.subject if st.detail() else "", size="lg", weight="bold")
                ly.text(lambda: st.detail().body if st.detail() else "", color="muted",
                        visible=lambda: bool(st.detail() and st.detail().body))
                with ly.row(gap=8, align="center"):
                    ly.icon("user", size=14, color="muted")
                    ly.text(lambda: f"{st.detail().commit.author} · {ago(st.detail().commit.time)}"
                            if st.detail() else "", size="sm", color="muted", grow=True)
                    ly.text(lambda: st.detail().commit.hash if st.detail() else "", mono=True, size="xs",
                            color="muted")
            ly.text("Elige un commit de la lista", color="muted", p=16, visible=lambda: st.detail() is None)
            ly.list(lambda: st.detail().files if st.detail() else [], row=stat_row, key=lambda s: s.path,
                    h=lambda: min(200, 30 * len(st.detail().files) + 8) if st.detail() else 0, shrink=0,
                    border_b="1 subtle")
            diff_panel("log")


CODE_COLORS = {"M": "warning", "A": "success", "?": "success", "D": "danger", "R": "primary", "U": "danger"}


def change_items():
    changes = st.changes()
    unstaged = [c for c in changes if not c.staged]
    staged = [c for c in changes if c.staged]
    items = []
    if unstaged:
        items.append(("Sin preparar", len(unstaged)))
        items.extend(unstaged)
    if staged:
        items.append(("Preparados", len(staged)))
        items.extend(staged)
    return items


def change_key(item):
    return item if isinstance(item, tuple) else (item.path, item.staged, item.code)


def change_row(item):
    if isinstance(item, tuple):
        title, count = item
        with ly.row(px=16, pt=14, pb=6, align="center"):
            ly.text(title.upper(), size="xs", weight="bold", color="muted", grow=True)
            ly.text(str(count), size="xs", color="muted")
        return
    code = item.code
    with ly.row(gap=10, px=16, py=6, align="center", transition=80,
                bg=lambda: "primary/15" if st.change() == item else "transparent",
                hover={"bg": "subtle"}, on_click=lambda: select_change(item), on_focus=lambda: select_change(item)):
        ly.text("U" if code == "?" else code, mono=True, size="sm", weight="bold", color=CODE_COLORS.get(code, "muted"),
                w=14, shrink=0)
        ly.text(item.path, size="sm", truncate=True, grow=True)
        ly.button("−" if item.staged else "+", on_click=lambda: toggle(item), focusable=False,
                  bg="subtle", color="text", h=24, w=28, px=0, size="sm")


def changes_view():
    with ly.row(grow=True, min_h=0):
        with ly.column(w=380, shrink=0, border_r="1 subtle"):
            ly.text("No hay cambios", color="muted", p=16, visible=lambda: not st.changes())
            ly.list(change_items, row=change_row, key=change_key, grow=True)
            with ly.column(gap=8, p=12, border_t="1 subtle", shrink=0):
                ly.input(bind=st.message, placeholder="Mensaje del commit", w="100%", on_submit=commit)
                ly.button(lambda: "Confirmando…" if st.busy() else
                          f"Confirmar {sum(c.staged for c in st.changes())} archivo(s)",
                          on_click=commit, w="100%",
                          disabled=lambda: st.busy() or not st.message().strip()
                          or not any(c.staged for c in st.changes()))
        diff_panel("work")


def branch_items():
    branches = st.branches()
    local = [b for b in branches if not b.remote]
    remote = [b for b in branches if b.remote]
    items = [("Locales", len(local))] + local
    if remote:
        items += [("Remotas", len(remote))] + remote
    return items


def branch_row(item):
    if isinstance(item, tuple):
        title, count = item
        with ly.row(px=20, pt=16, pb=6):
            ly.text(title.upper(), size="xs", weight="bold", color="muted", grow=True)
            ly.text(str(count), size="xs", color="muted")
        return
    with ly.row(gap=10, px=20, py=10, align="center", border_b="1 subtle"):
        ly.icon("cloud" if item.remote else "git-branch", size=16, color="primary" if item.current else "muted")
        with ly.column(gap=2, grow=True, min_w=0):
            with ly.row(gap=8, align="center"):
                ly.text(item.name, weight="bold" if item.current else "normal", truncate=True)
                if item.current:
                    badge("actual", "success")
            details = [item.short, ago(item.time)]
            if item.upstream:
                details.append(f"sigue a {item.upstream}" + (f" ({item.track})" if item.track else ""))
            ly.text(" · ".join(details), size="sm", color="muted", truncate=True)
        if not item.remote and not item.current:
            ly.button("Cambiar", on_click=lambda: switch_branch(item.name), disabled=st.busy,
                      bg="subtle", color="text", h=30, px=12, size="sm")


def branches_view():
    ly.list(branch_items, row=branch_row, key=lambda b: b if isinstance(b, tuple) else b.name, grow=True)


@ly.app(title="Layrs Git", size=(1180, 720))
def main():
    with ly.row(fill=True):
        with ly.column(w={"base": 64, "md": 220}, shrink=0, p=12, gap=10, border_r="1 subtle", bg="surface"):
            with ly.column(gap=2, px=8, pt=4, pb=8, hide_below="md"):
                ly.text(lambda: st.repo_name() or "…", weight="bold", size="lg", truncate=True)
                with ly.row(gap=6, align="center"):
                    ly.icon("git-branch", size=14, color="muted")
                    ly.text(st.head, size="sm", color="muted", truncate=True)
            ly.nav([("commits", "git-commit", "Historial"), ("changes", "file-diff", "Cambios"),
                    ("branches", "git-branch", "Ramas")], bind=st.view, labels_from="md")
            ly.text(lambda: f"{len(st.changes())} cambio(s) sin confirmar" if st.changes() else "",
                    size="sm", color="warning", px=8, hide_below="md")
        with ly.column(grow=True, min_w=0):
            with ly.row(gap=10, px=16, py=10, align="center", bg="danger/12", border_b="1 danger/40",
                        visible=lambda: bool(st.error()), style=ly.collapse, transition=150):
                ly.icon("triangle-alert", size=16, color="danger")
                ly.text(st.error, color="danger", grow=True, size="sm")
                ly.button("Cerrar", on_click=lambda: st.error.set(""), bg="transparent", color="danger",
                          h=28, px=10, size="sm")
            with ly.switch(st.view, keep_alive=True, grow=True, min_h=0, visible=st.ready):
                ly.case("commits", commits_view)
                ly.case("changes", changes_view)
                ly.case("branches", branches_view)


ly.run()
