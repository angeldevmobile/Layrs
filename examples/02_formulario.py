import layrs as ly

form = ly.state(name="", email="", password="", sent="")
label = ly.style(size="sm", weight="medium", color="muted")


def send():
    if not form.name() or "@" not in form.email():
        form.sent = "Completa el nombre y un correo válido."
        return
    form.sent = f"¡Listo, {form.name()}! Te escribiremos a {form.email()}."


@ly.app(title="Formulario", size=(420, 460))
def main():
    with ly.column(fill=True, p=32, gap=14):
        ly.text("Crear cuenta", size="2xl", weight="bold")
        with ly.column(gap=6):
            ly.text("Nombre", style=label)
            ly.input(bind=form.name, placeholder="Ana García", on_submit=send)
        with ly.column(gap=6):
            ly.text("Correo", style=label)
            ly.input(bind=form.email, placeholder="ana@correo.com", on_submit=send)
        with ly.column(gap=6):
            ly.text("Contraseña", style=label)
            ly.input(bind=form.password, password=True, placeholder="Mínimo 8 caracteres", on_submit=send)
            ly.text(lambda: f"{len(form.password())} / 8 caracteres", size="xs",
                    color=lambda: "success" if len(form.password()) >= 8 else "muted")
        ly.button("Enviar", on_click=send, mt=6,
                  disabled=lambda: len(form.password()) < 8)
        ly.text(form.sent, color="primary")


ly.run()
