import layrs as ly

draft = ly.state("")
tags = ["Todos", "Diseño", "Rust", "Python", "Render", "Layout", "Texto", "Eventos", "Tema", "Docs"]
bubble = ly.style(bg="subtle", radius=10, px=12, py=8, align_self="start", max_w="80%")


def message(text, mine=False):
    with ly.box(style=bubble | ly.style(bg="primary", color="on-primary", align_self="end") if mine else bubble):
        ly.text(text, color="on-primary" if mine else "text")


def send():
    text = draft().strip()
    if not text:
        return
    with chat:
        message(text, mine=True)
    draft.set("")
    chat.scroll_to(y="end")


@ly.app(title="Scroll", size=(420, 560))
def main():
    global chat
    with ly.column(fill=True, p=16, gap=12):
        with ly.scroll(axis="x", gap=8, pb=10, shrink=0):
            for tag in tags:
                ly.button(tag, bg="subtle", color="text", radius="full", h=30, px=14,
                          hover={"bg": "muted/30"})
        with ly.scroll(grow=True, gap=8, p=12, bg="surface", radius=12, border="1 subtle") as chat:
            for i in range(1, 31):
                message(f"Mensaje número {i}. " + "Texto de relleno. " * (i % 4), mine=i % 5 == 0)
        with ly.row(gap=8, shrink=0):
            ly.input(bind=draft, placeholder="Escribe un mensaje…", grow=True, on_submit=send)
            ly.button("Enviar", on_click=send)
    chat.scroll_to(y="end")


ly.run()
