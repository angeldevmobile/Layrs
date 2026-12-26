from datetime import date

import layrs as ly

NAMES = [("Ada", "London", 36), ("Grace", "New York", 85), ("Alan", "London", 41), ("Katherine", "Hampton", 101),
         ("Linus", "Helsinki", 56), ("Margaret", "Boston", 89)]
PEOPLE = [{"id": i, "name": name, "city": city, "age": age, "joined": date(2020 + i % 6, 1 + i % 12, 1 + i % 28)}
          for i in range(120) for name, city, age in [NAMES[i % len(NAMES)]]]
CITIES = ["Barcelona", "Berlin", "Bogotá", "Boston", "Buenos Aires", "Helsinki", "Lima", "London", "Madrid", "New York",
          "Paris", "Quito", "Rome", "Tokyo"]

settings = ly.state(email=True, dark=True, size="m", city=None, volume=40, due=None, person=None, help=False)


@ly.app(title="Widgets", size=(900, 640))
def main():
    ly.effect(lambda: ly.theme(mode="dark" if settings.dark() else "light"))
    ly.shortcut("Ctrl+D", lambda: settings.dark.set(not settings.dark()))
    with ly.row(fill=True, p=20, gap=20):
        with ly.column(w=280, gap=14, shrink=0):
            ly.checkbox("Email me when it is done", bind=settings.email)
            ly.toggle("Dark mode", bind=settings.dark, tooltip="Ctrl+D")
            ly.radio([("s", "Small"), ("m", "Medium"), ("l", "Large")], bind=settings.size, direction="row", gap=16)
            ly.select(CITIES, bind=settings.city, placeholder="City")
            ly.date_picker(bind=settings.due)
            with ly.row(gap=10, align="center"):
                ly.slider(bind=settings.volume, grow=1, tooltip="Volume")
                ly.text(settings.volume, w=30, text_align="end")
            ly.progress(settings.volume)
            ly.progress()
            button = ly.button("Help", lambda: settings.help.set(not settings.help()))
            with ly.popover(settings.help, anchor=button, p=14, w=240, gap=6):
                ly.text("Everything here works with the keyboard", weight="medium")
                ly.text("Tab moves, the arrows choose and Escape closes.", color="muted", size="sm")
        ly.table(PEOPLE, ["name", "city", ly.table_column("age", width=80, align="end"), ("joined", "Joined on")],
                 key=lambda person: person["id"], bind=settings.person, grow=1)


if __name__ == "__main__":
    ly.run()
