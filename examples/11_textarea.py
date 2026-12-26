import layrs as ly

note = ly.state("Dear diary,\n\nToday I wrote a text area.")
sent = ly.state("")
caption = ly.style(size="sm", color="muted")


def send():
    if note().strip():
        sent.set(f"Sent {len(note().split())} words.")
        note.set("")


@ly.app(title="Text area", size=(520, 520))
def main():
    with ly.column(fill=True, p=24, gap=10):
        ly.text("New note", size="2xl", weight="bold")
        ly.text("Grows from 3 to 8 lines, then scrolls. Ctrl+Enter sends it.", style=caption)
        ly.textarea(bind=note, placeholder="Write something…", rows=3, max_rows=8, on_submit=send)
        with ly.row(gap=10, align="center"):
            ly.text(lambda: f"{len(note())} characters, {len(note().splitlines())} lines", style=caption, grow=True)
            ly.button("Send", on_click=send, disabled=lambda: not note().strip())
        ly.text(sent, color="success")
        ly.text("Fills the space that is left", style=caption)
        ly.textarea("\n".join(f"Line {i}" for i in range(1, 41)), grow=True, mono=True)


ly.run()
