import layrs as ly

N = 1_000_000
authors = ["ana", "luis", "eva", "marta", "jon", "sofía"]
commits = [(f"{(i * 2654435761) % 16**7:07x}", f"Cambio número {i:,}".replace(",", "."), authors[i % 6])
           for i in range(N)]

selected = ly.state(None)
jump = ly.state("")
first_visible = ly.state(0)


def commit_row(commit, i):
    sha, message, author = commit
    with ly.row(gap=12, px=16, h=44, align="center", border_b="1 subtle",
                bg=lambda: "primary/15" if selected() == i else "transparent",
                hover={"bg": "subtle"}, on_click=lambda: selected.set(i)):
        ly.text(sha, mono=True, color="muted", size="sm", shrink=0)
        ly.text(message, grow=True, truncate=True)
        ly.text(author, color="muted", size="sm", shrink=0)


def go():
    if jump().strip().isdigit():
        index = min(int(jump()), N - 1)
        selected.set(index)
        history.scroll_to_index(index)


@ly.app(title="Lista", size=(560, 640))
def main():
    global history
    with ly.column(fill=True):
        with ly.row(gap=8, p=12, align="center", border_b="1 subtle", shrink=0):
            ly.text(lambda: f"{N:,} commits · desde la fila {first_visible():,}".replace(",", "."), grow=True)
            ly.input(bind=jump, placeholder="Ir a la fila…", w=140, on_submit=go)
            ly.button("Ir", on_click=go)
        history = ly.list(commits, row=commit_row, row_height=44, grow=True,
                          on_scroll=lambda info: first_visible.set(int(info.y // 44)))


ly.run()
