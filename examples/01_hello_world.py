import layrs as ly

count = ly.state(0)


@ly.app(title="Counter", size=(360, 240))
def main():
    with ly.column(fill=True, center=True, gap=16):
        ly.text(lambda: f"Clicks: {count()}", size="2xl", weight="bold")
        ly.button("Add one", on_click=lambda: count.set(count() + 1),
                  bg="primary", color="on-primary", radius="full", px=24, h=40,
                  hover={"bg": "primary/85"})


ly.run()
