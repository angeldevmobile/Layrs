import layrs as ly

form = ly.state(name="", email="", password="", sent="")
label = ly.style(size="sm", weight="medium", color="muted")


def send():
    if not form.name() or "@" not in form.email():
        form.sent = "Enter your name and a valid email."
        return
    form.sent = f"Done, {form.name()}! We'll write to you at {form.email()}."


@ly.app(title="Form", size=(420, 460))
def main():
    with ly.column(fill=True, p=32, gap=14):
        ly.text("Create account", size="2xl", weight="bold")
        with ly.column(gap=6):
            ly.text("Name", style=label)
            ly.input(bind=form.name, placeholder="Ada Lovelace", on_submit=send)
        with ly.column(gap=6):
            ly.text("Email", style=label)
            ly.input(bind=form.email, placeholder="ada@example.com", on_submit=send)
        with ly.column(gap=6):
            ly.text("Password", style=label)
            ly.input(bind=form.password, password=True, placeholder="At least 8 characters", on_submit=send)
            ly.text(lambda: f"{len(form.password())} / 8 characters", size="xs",
                    color=lambda: "success" if len(form.password()) >= 8 else "muted")
        ly.button("Send", on_click=send, mt=6,
                  disabled=lambda: len(form.password()) < 8)
        ly.text(form.sent, color="primary")


ly.run()
