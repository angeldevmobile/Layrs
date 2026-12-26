import layrs as ly

authors = ["ada", "alan", "grace", "linus", "margaret", "dennis"]


def make_commit(i):
    sha = f"{(i * 2654435761) % 16**7:07x}"
    title = f"Change number {i:,}"
    body = "Long description: this commit touches several modules and explains the reason for the change. " * (i % 3) if i % 5 == 0 else ""
    return sha, title, authors[i % 6], body


commits = ly.state([make_commit(i) for i in range(1_000_000)])
selected = ly.state(None)
jump = ly.state("")
first_visible = ly.state(0)
next_number = [1_000_000]


def commit_row(commit):
    sha, title, author, body = commit
    with ly.column(gap=4, px=16, py=10, border_b="1 subtle",
                   bg=lambda: "primary/15" if selected() == sha else "transparent",
                   hover={"bg": "subtle"}, on_click=lambda: selected.set(sha),
                   on_focus=lambda: selected.set(sha)):
        with ly.row(gap=12, align="center"):
            ly.text(sha, mono=True, color="muted", size="sm", shrink=0)
            ly.text(title, grow=True, truncate=True)
            ly.text(author, color="muted", size="sm", shrink=0)
        if body:
            ly.text(body, size="sm", color="muted")


def go():
    if jump().strip().isdigit():
        history.scroll_to_index(min(int(jump()), len(commits.peek()) - 1))


def add_on_top():
    commits.update(lambda old: [make_commit(next_number[0])] + old)
    next_number[0] += 1


@ly.app(title="List", size=(560, 640))
def main():
    global history
    with ly.column(fill=True):
        with ly.row(gap=8, p=12, align="center", border_b="1 subtle", shrink=0):
            ly.text(lambda: f"{len(commits()):,} commits", grow=True)
            ly.input(bind=jump, placeholder="Go to row…", w=130, on_submit=go)
            ly.button("Go", on_click=go)
            ly.button("Add on top", on_click=add_on_top, bg="subtle", color="text")
        history = ly.list(commits, row=commit_row, key=lambda c: c[0], grow=True)


ly.run()
