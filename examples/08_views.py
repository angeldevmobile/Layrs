import time

import layrs as ly

view = ly.state("commits")


def commits_view():
    ly.text("Commits", size="xl", weight="bold", px=20, pt=20, pb=8)
    ly.list(range(100_000), row=lambda i: ly.text(f"Commit {i}", px=20, py=8, border_b="1 subtle"), grow=True)


def notes_view():
    with ly.column(p=20, gap=10):
        ly.text("Notes", size="xl", weight="bold")
        ly.input(placeholder="Type something and switch views…", w="100%")
        ly.text("With keep_alive the text is still here when you come back.", color="muted")


def temporary_view():
    with ly.column(p=20, gap=10):
        ly.text("Temporary", size="xl", weight="bold")
        ly.text(f"Created at {time.strftime('%H:%M:%S')}")
        ly.text("Without keep_alive it is destroyed when you leave and built again when you return.", color="muted")


@ly.app(title="Views", size=(640, 420))
def main():
    with ly.row(fill=True):
        with ly.column(p=12, w=180, border_r="1 subtle", shrink=0):
            ly.nav([("commits", "git-commit", "Commits"), ("notes", "notebook-pen", "Notes"),
                    ("temp", "timer", "Temporary")], bind=view)
        with ly.switch(view, keep_alive=True, grow=True):
            ly.case("commits", commits_view)
            ly.case("notes", notes_view)
            ly.case("temp", temporary_view, keep_alive=False)


ly.run()
