import layrs as ly

ly.theme(
    colors={"primary": "#6d5dfc", "background": "#f6f6fb", "surface": "#ffffff", "subtle": "#e7e7f0", "muted": "#6f7183"},
    dark={"primary": "#8b7dff", "background": "#0e0e14", "surface": "#17171f", "subtle": "#282833", "muted": "#9a9bae"},
    radius=8, mode="light",
)

DATA = {
    "Week": ([42, 58, 49, 71, 64, 88, 76], ["Mon", "Tue", "Wed", "Thu", "Fri", "Sat", "Sun"],
             ("$12,480", "1,204", "318", "3.8%")),
    "Month": ([55, 48, 62, 70, 66, 81, 74, 90, 84, 97], ["1", "4", "7", "10", "13", "16", "19", "22", "25", "28"],
              ("$48,920", "4,870", "1,265", "4.2%")),
    "Year": ([30, 36, 41, 39, 52, 58, 63, 61, 74, 80, 88, 96],
             ["Jan", "Feb", "Mar", "Apr", "May", "Jun", "Jul", "Aug", "Sep", "Oct", "Nov", "Dec"],
             ("$512,300", "52,140", "14,380", "4.6%")),
}
ORDERS = [
    ("Olivia Reyes", "Studio headphones", "$249.00", "Paid"),
    ("Noah Lindqvist", "Desk lamp", "$89.00", "Pending"),
    ("Amara Okafor", "Mechanical keyboard", "$159.00", "Paid"),
    ("Kenji Mori", "Laptop stand", "$64.00", "Refunded"),
]
CHANNELS = [("Direct", 46, "primary"), ("Search", 31, "sky-500"), ("Social", 15, "amber-500"), ("Email", 8, "emerald-500")]
STATUS = {"Paid": "emerald-500", "Pending": "amber-500", "Refunded": "rose-500"}

page = ly.state("overview")
span = ly.state("Month")
dark = ly.state(False)

card = ly.style(bg="surface", border="1 subtle", radius=14, p=18, gap=12)
ghost = ly.style(bg="transparent", color="muted", hover={"bg": "subtle"}, radius=8)


def toggle_theme():
    dark.set(not dark())
    ly.theme(mode="dark" if dark() else "light")


def sidebar():
    with ly.column(w={"base": 64, "md": 210}, shrink=0, bg="surface", border_r="1 subtle", p=12, gap=16):
        with ly.row(align="center", gap=10, px=6, pt=6):
            with ly.box(w=28, h=28, radius=8, bg="primary", center=True):
                ly.icon("zap", size=16, color="on-primary")
            ly.text("Northwind", weight="bold", size="lg", hide_below="md")
        ly.nav([("overview", "layout-dashboard", "Overview"), ("orders", "shopping-cart", "Orders"),
                ("customers", "users", "Customers"), ("products", "package", "Products"),
                ("settings", "settings", "Settings")], bind=page, labels_from="md")


def metric(icon, label, index, delta, up=True):
    with ly.column(style=card, gap=8):
        with ly.row(align="center", gap=8):
            ly.icon(icon, size=16, color="muted")
            ly.text(label, size="sm", color="muted", truncate=True)
        ly.text(lambda: DATA[span()][2][index], size="2xl", weight="bold")
        with ly.row(align="center", gap=4):
            tone = "emerald-500" if up else "rose-500"
            ly.icon("trending-up" if up else "trending-down", size=14, color=tone)
            ly.text(delta, size="sm", color=tone, weight="medium")


def chart():
    with ly.column(style=card, col_span={"base": 1, "lg": 2}):
        with ly.row(align="center"):
            ly.text("Revenue", weight="semibold", size="lg", grow=True)
            with ly.row(bg="background", radius=8, p=3, gap=2):
                for name in DATA:
                    ly.button(name, on_click=lambda n=name: span.set(n), h=28, px=12, size="sm", radius=6,
                              bg=lambda n=name: "surface" if span() == n else "transparent",
                              color=lambda n=name: "text" if span() == n else "muted",
                              hover={"bg": "surface"})
        with ly.row(h=176, gap={"base": 6, "md": 10}, align="end"):
            for i in range(12):
                def shown(i=i):
                    return i < len(DATA[span()][0])

                with ly.column(grow=True, basis=0, min_w=0, gap=6, align="center", visible=shown):
                    ly.box(w="100%", radius=6, transition=350, easing="ease-out", hover={"bg": "primary"},
                           h=lambda i=i: DATA[span()][0][i] * 1.5 if i < len(DATA[span()][0]) else 0,
                           bg=lambda i=i: "primary" if i == len(DATA[span()][0]) - 1 else "primary/35")
                    ly.text(lambda i=i: DATA[span()][1][i] if i < len(DATA[span()][1]) else "", size="xs", color="muted")


def channels():
    with ly.column(style=card, gap=16):
        ly.text("Traffic sources", weight="semibold", size="lg")
        for name, share, color in CHANNELS:
            with ly.column(gap=6):
                with ly.row():
                    ly.text(name, size="sm", grow=True)
                    ly.text(f"{share}%", size="sm", color="muted")
                with ly.box(h=8, radius="full", bg="subtle", clip=True):
                    ly.box(w=f"{share}%", h=8, radius="full", bg=color)


def orders():
    with ly.column(style=card, gap=4):
        ly.text("Recent orders", weight="semibold", size="lg", pb=6)
        for name, product, price, status in ORDERS:
            with ly.row(align="center", gap=12, h=38, px=8, radius=8, hover={"bg": "subtle/50"}):
                with ly.box(w=28, h=28, radius="full", bg="primary/15", center=True, shrink=0):
                    ly.text(name[0], size="sm", weight="bold", color="primary")
                ly.text(name, grow=True, basis=0, truncate=True, weight="medium", size="sm")
                ly.text(product, grow=True, basis=0, truncate=True, color="muted", size="sm", hide_below="md")
                with ly.box(w=86, shrink=0):
                    ly.text(status, size="xs", weight="medium", color=STATUS[status], bg=f"{STATUS[status]}/15",
                            radius="full", px=10, py=3, text_align="center")
                ly.text(price, size="sm", weight="medium", w=64, text_align="end")


@ly.app(title="Dashboard", size=(1120, 750))
def main():
    with ly.row(fill=True, bg="background"):
        sidebar()
        with ly.scroll(grow=True, min_w=0, p={"base": 14, "md": 24}, gap=16):
            with ly.row(align="center", gap=10):
                with ly.column(grow=True, min_w=0, gap=2):
                    ly.text("Overview", size="2xl", weight="bold")
                    ly.text("How the shop is doing", color="muted", size="sm")
                ly.button(lambda: "Light" if dark() else "Dark", on_click=toggle_theme, style=ghost, h=36, px=14)
                ly.button("New order", radius=8, h=36, px=16, hide_below="md")
            with ly.grid(cols={"base": 2, "lg": 4}, gap=14):
                metric("wallet", "Revenue", 0, "12.5%")
                metric("shopping-cart", "Orders", 1, "8.1%")
                metric("users", "New customers", 2, "2.4%", up=False)
                metric("zap", "Conversion", 3, "0.6%")
            with ly.grid(cols={"base": 1, "lg": 3}, gap=14):
                chart()
                channels()
            orders()


ly.run()
