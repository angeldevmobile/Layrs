import layrs as ly

ly.theme(colors={"primary": "#7c3aed"}, radius=8)

card = ly.style(bg="surface", border="1 subtle", radius=12, p=16, gap=6, shadow="sm")
danger = card | ly.style(border="1 danger", bg="danger/10")

swatches = ["red", "amber", "green", "teal", "blue", "violet", "pink", "slate"]


@ly.app(title="Styles", size=(900, 620))
def main():
    with ly.column(fill=True, p={"base": 12, "md": 24}, gap=16):
        with ly.row(align="center", gap=12):
            ly.text("Layrs", size="2xl", weight="bold")
            ly.text("styles written as arguments", color="muted", grow=True, hide_below="md")
            ly.button("Action", radius="full", px=20)

        with ly.grid(cols={"base": 1, "md": 2, "lg": 4}, gap=12):
            for title, body, style in [
                ("Card", "Surface, subtle border and sm shadow.", card),
                ("Danger", "card | ly.style(...) combines styles.", danger),
                ("Dashed", "border='2 dashed primary'", card | ly.style(border="2 dashed primary", shadow="none")),
                ("Large shadow", "shadow='lg' and radius=20", card | ly.style(shadow="lg", radius=20)),
            ]:
                with ly.column(style=style):
                    ly.text(title, weight="semibold")
                    ly.text(body, size="sm", color="muted")

        with ly.row(gap=8, wrap=True):
            for name in swatches:
                with ly.column(gap=4, align="center"):
                    with ly.row(radius=6, clip=True):
                        for step in (200, 400, 600, 800):
                            ly.box(bg=f"{name}-{step}", w=18, h=32)
                    ly.text(name, size="xs", color="muted")

        with ly.row(gap=8, wrap=True):
            ly.button("Primary")
            ly.button("Danger", bg="danger", color="on-danger", hover={"bg": "danger/85"})
            ly.button("Outline", bg="transparent", color="primary", border="1 primary",
                      hover={"bg": "primary/10"})
            ly.button("Disabled", disabled=True)


ly.run()
