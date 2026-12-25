import asyncio
import random
import sqlite3
import time
from collections import Counter

import layrs as ly

ly.theme(
    colors={"primary": "#6d5dfc", "background": "#f6f6fb", "surface": "#ffffff", "subtle": "#e7e7f0", "muted": "#6f7183"},
    dark={"primary": "#8b7dff", "background": "#0e0e14", "surface": "#17171f", "subtle": "#282833", "muted": "#9a9bae"},
    radius=8, mode="light",
)

HOUR, DAY = 3600, 86400
SPANS = {"Day": (DAY, "%Hh"), "Month": (30 * DAY, "%d"), "Year": (365 * DAY, "%b")}
FIRST = "Olivia Noah Amara Kenji Lucía Mateo Freya Omar Priya Hugo Ines Tomasz Zoe Emil Nadia Leo Sofia Ravi Clara Yusuf".split()
LAST = "Reyes Lindqvist Okafor Mori Ferrer Novak Haddad Silva Berg Kapoor Moreau Costa Weber Tanaka Dunne Rossi".split()
PRODUCTS = [("Studio headphones", 249, "headphones"), ("Desk lamp", 89, "lamp-desk"), ("Mechanical keyboard", 159, "keyboard"),
            ("Laptop stand", 64, "laptop"), ("Webcam 4K", 129, "webcam"), ("Wireless mouse", 59, "mouse"),
            ("Monitor 27\"", 329, "monitor"), ("USB microphone", 119, "mic")]
CHANNELS = {"Direct": ("primary", 46), "Search": ("sky-500", 31), "Social": ("amber-500", 15), "Email": ("emerald-500", 8)}
STATUS = {"Paid": ("emerald-500", 82), "Pending": ("amber-500", 11), "Refunded": ("rose-500", 7)}
SIZES = {"1,000": 1_000, "10,000": 10_000, "100,000": 100_000, "500,000": 500_000}
ORDER = """SELECT o.id, c.name, p.name, o.qty, o.total, o.status, o.channel, o.at
           FROM orders o JOIN customers c ON c.id = o.customer JOIN products p ON p.id = o.product"""


def build(count):
    rng, now = random.Random(7), int(time.time())
    midnight = now - now % DAY + time.timezone
    db = sqlite3.connect(":memory:", check_same_thread=False)
    db.executescript("""
        CREATE TABLE customers(id INTEGER PRIMARY KEY, name TEXT, email TEXT, joined INT);
        CREATE TABLE products(id INTEGER PRIMARY KEY, name TEXT, price REAL, icon TEXT, stock INT);
        CREATE TABLE orders(id INTEGER PRIMARY KEY, customer INT, product INT, qty INT, total REAL, status TEXT, channel TEXT, at INT);
        CREATE TABLE visits(at INTEGER PRIMARY KEY, n INT);
    """)
    people = max(100, count // 25)

    def moment(hours):
        at = midnight - int(730 * (1 - rng.random() ** 0.65)) * DAY + hours * HOUR + rng.randrange(HOUR)
        return at if at <= now else at - DAY

    def person(i):
        first, last = rng.choice(FIRST), rng.choice(LAST)
        return i, f"{first} {last}", f"{first}.{last}{i}@example.com".lower(), moment(rng.randrange(24))

    hours = rng.choices(range(24), [1, 1, 1, 1, 1, 2, 4, 6, 9, 11, 12, 12, 13, 12, 11, 10, 11, 12, 13, 14, 12, 8, 4, 2], k=count)
    channels = rng.choices(list(CHANNELS), [c[1] for c in CHANNELS.values()], k=count)
    states = rng.choices(list(STATUS), [s[1] for s in STATUS.values()], k=count)
    moments = sorted(moment(h) for h in hours)
    orders = []
    for i, at in enumerate(moments):
        product, qty = rng.randrange(len(PRODUCTS)), rng.choice((1, 1, 1, 2, 3))
        orders.append((i + 1, rng.randrange(people) + 1, product + 1, qty, PRODUCTS[product][1] * qty, states[i], channels[i], at))
    db.executemany("INSERT INTO customers VALUES(?,?,?,?)", map(person, range(1, people + 1)))
    db.executemany("INSERT INTO products VALUES(?,?,?,?,?)",
                   [(i + 1, *p, rng.randrange(4, 120)) for i, p in enumerate(PRODUCTS)])
    db.executemany("INSERT INTO orders VALUES(?,?,?,?,?,?,?,?)", orders)
    db.executemany("INSERT INTO visits VALUES(?,?)",
                   [(at * HOUR, n * rng.randrange(20, 30)) for at, n in Counter(m // HOUR for m in moments).items()])
    db.executescript("""CREATE INDEX by_time ON orders(at); CREATE INDEX by_customer ON orders(customer, status, total);
                        CREATE INDEX by_product ON orders(product, status, qty); CREATE INDEX by_status ON orders(status);""")
    return db


db = [None]
page = ly.state("overview")
span = ly.state("Month")
dark = ly.state(False)
live = ly.state(False)
stats = ly.state(None)
orders = ly.state([])
customers = ly.state([])
products = ly.state([])
search = ly.state("")
people_search = ly.state("")
status = ly.state("All")
opened = ly.state(None)
size = ly.state(100_000)
loading = ly.state(False)
timing = ly.state(load="", overview="", orders="", customers="", products="")
form = ly.state(open=False, name="", product=1, qty=1, error="")

card = ly.style(bg="surface", border="1 subtle", radius=14, p=18, gap=12)
ghost = ly.style(bg="transparent", color="muted", hover={"bg": "subtle"}, radius=8, h=36, px=14)
line = ly.style(align="center", gap=12, h=38, px=8, radius=8, hover={"bg": "subtle/50"})


def rows(sql, *args):
    return db[0].execute(sql, args).fetchall()


def money(value):
    return f"${value / 1e6:,.2f}M" if value >= 1e6 else f"${value:,.0f}"


def timed(name):
    def wrap(fn):
        def run(*_):
            start = time.perf_counter()
            fn()
            getattr(timing, name).set(f"{(time.perf_counter() - start) * 1000:.1f} ms")
        return run
    return wrap


def totals(start, end):
    count, revenue = rows("SELECT count(*), total(CASE WHEN status != 'Refunded' THEN total END) FROM orders WHERE at >= ? AND at < ?",
                          start, end)[0]
    joined = rows("SELECT count(*) FROM customers WHERE joined >= ? AND joined < ?", start, end)[0][0]
    visits = rows("SELECT total(n) FROM visits WHERE at >= ? AND at < ?", start, end)[0][0]
    return revenue, count, joined, 100 * count / visits if visits else 0


@timed("overview")
def load_overview():
    length, label = SPANS[span()]
    end = int(time.time()) + 1
    start = end - length
    now, before = totals(start, end), totals(start - length, start)
    bars = dict(rows("SELECT (at - ?) * 12 / ?, total(total) FROM orders WHERE at >= ? AND at < ? AND status != 'Refunded' GROUP BY 1",
                     start, length, start, end))
    shares = dict(rows("SELECT channel, count(*) FROM orders WHERE at >= ? AND at < ? GROUP BY 1", start, end))
    stats.set({
        "values": (money(now[0]), f"{now[1]:,}", f"{now[2]:,}", f"{now[3]:.1f}%"),
        "deltas": [100 * (a - b) / b if b else 0 for a, b in zip(now, before)],
        "bars": [bars.get(i, 0) for i in range(12)],
        "labels": [time.strftime(label, time.localtime(start + (i + 0.5) * length / 12)) for i in range(12)],
        "shares": {name: round(100 * shares.get(name, 0) / max(now[1], 1)) for name in CHANNELS},
        "recent": rows(ORDER + " ORDER BY o.id DESC LIMIT 4"),
    })


@timed("orders")
def load_orders():
    where, args = ["1"], []
    if status() != "All":
        where.append("status = ?")
        args.append(status())
    if text := search().strip():
        where.append("(customer IN (SELECT id FROM customers WHERE name LIKE ?) OR product IN (SELECT id FROM products WHERE name LIKE ?) OR id = ?)")
        args += [f"%{text}%", f"%{text}%", text.lstrip("#")]
    orders.set(rows(f"SELECT id, status FROM orders WHERE {' AND '.join(where)} ORDER BY id DESC", *args))


@timed("customers")
def load_customers():
    customers.set(rows("""SELECT c.id, c.name, c.email, count(o.id), total(CASE WHEN o.status != 'Refunded' THEN o.total END) spent
                          FROM customers c LEFT JOIN orders o ON o.customer = c.id WHERE c.name LIKE ? OR c.email LIKE ?
                          GROUP BY c.id ORDER BY spent DESC""", *[f"%{people_search().strip()}%"] * 2))


@timed("products")
def load_products():
    products.set(rows("""SELECT p.id, p.name, p.price, p.icon, p.stock, total(o.qty) FROM products p
                         LEFT JOIN orders o ON o.product = p.id AND o.status != 'Refunded' GROUP BY p.id ORDER BY p.id"""))


LOADERS = {"overview": load_overview, "orders": load_orders, "customers": load_customers, "products": load_products}


def refresh(*_):
    LOADERS.get(page(), lambda: None)()


def insert(customer, product, qty, state="Paid", channel="Direct"):
    now = int(time.time())
    price = rows("SELECT price FROM products WHERE id = ?", product)[0][0]
    db[0].execute("INSERT INTO orders(customer, product, qty, total, status, channel, at) VALUES(?,?,?,?,?,?,?)",
                  (customer, product, qty, price * qty, state, channel, now))
    db[0].execute("UPDATE products SET stock = max(stock - ?, 0) WHERE id = ?", (qty, product))
    db[0].execute("INSERT INTO visits VALUES(?, 24) ON CONFLICT(at) DO UPDATE SET n = n + 24", (now // HOUR * HOUR,))


def open_form():
    load_products()
    form.name, form.product, form.qty, form.error, form.open = "", 1, 1, "", True


def create_order():
    name = form.name().strip()
    stock = next(p[4] for p in products() if p[0] == form.product())
    if not name:
        form.error = "Write the customer's name."
    elif form.qty() > stock:
        form.error = f"Only {stock} left in stock."
    else:
        found = rows("SELECT id FROM customers WHERE name = ? COLLATE NOCASE ORDER BY id LIMIT 1", name)
        customer = found[0][0] if found else db[0].execute(
            "INSERT INTO customers(name, email, joined) VALUES(?,?,?)",
            (name, f"{'.'.join(name.lower().split())}@example.com", int(time.time()))).lastrowid
        insert(customer, form.product(), form.qty(), "Pending")
        form.open = False
        refresh()


def set_status(value):
    db[0].execute("UPDATE orders SET status = ? WHERE id = ?", (value, opened()[0]))
    opened.set(None)
    refresh()


def restock(product):
    db[0].execute("UPDATE products SET stock = stock + 50 WHERE id = ?", (product,))
    load_products()


async def regenerate(count):
    if loading():
        return
    size.set(count)
    loading.set(True)
    start = time.perf_counter()
    db[0] = await asyncio.to_thread(build, count)
    timing.load = f"{time.perf_counter() - start:.2f} s"
    loading.set(False)
    for load in LOADERS.values():
        load()


def toggle_theme():
    dark.set(not dark())
    ly.theme(mode="dark" if dark() else "light")


def pick(value, choices, on_pick):
    with ly.row(bg="subtle/60", radius=8, p=3, gap=2, align_self="start", shrink=0):
        for key, label in choices:
            ly.button(label, on_click=lambda k=key: on_pick(k), h=28, px=12, size="sm", radius=6,
                      bg=lambda k=key: "surface" if value() == k else "transparent",
                      color=lambda k=key: "text" if value() == k else "muted", hover={"bg": "surface"})


def choose_span(name):
    span.set(name)
    load_overview()


def choose_status(name):
    status.set(name)
    load_orders()


def badge(name):
    tone = STATUS[name][0]
    ly.text(name, size="xs", weight="medium", color=tone, bg=f"{tone}/15", radius="full", px=10, py=3, w=86,
            shrink=0, text_align="center")


def initial(name):
    with ly.box(w=28, h=28, radius="full", bg="primary/15", center=True, shrink=0):
        ly.text(name[0], size="sm", weight="bold", color="primary")


def order_line(order, full=False):
    number, name, product, qty, total, state, channel, at = order
    with ly.row(style=line, on_click=lambda: opened.set(order)):
        if full:
            ly.text(f"#{number}", size="sm", color="muted", mono=True, w=74, shrink=0, hide_below="md")
        initial(name)
        ly.text(name, grow=True, basis=0, truncate=True, weight="medium", size="sm")
        ly.text(f"{qty} × {product}", grow=True, basis=0, truncate=True, color="muted", size="sm", hide_below="md")
        if full:
            ly.text(time.strftime("%d %b %Y, %H:%M", time.localtime(at)), size="sm", color="muted", w=140, shrink=0, hide_below="lg")
        badge(state)
        ly.text(money(total), size="sm", weight="medium", w=64, shrink=0, text_align="end")


def header(title, subtitle):
    with ly.row(align="center", gap=8, shrink=0):
        with ly.column(grow=True, min_w=0, gap=2):
            ly.text(title, size="2xl", weight="bold", truncate=True)
            ly.text(subtitle, color="muted", size="sm", truncate=True)
        with ly.row(style=ghost, align="center", gap=8, on_click=lambda: live.set(not live())):
            ly.box(w=8, h=8, radius="full", bg=lambda: "emerald-500" if live() else "muted")
            ly.text("Live", color=lambda: "emerald-500" if live() else "muted")
        ly.button(lambda: "Light" if dark() else "Dark", on_click=toggle_theme, style=ghost, hide_below="md")
        ly.button("New order", on_click=open_form, h=36, px=16)


def metric(icon, label, index):
    def delta():
        return stats()["deltas"][index]

    def tone():
        return "emerald-500" if delta() >= 0 else "rose-500"

    with ly.column(style=card, gap=8):
        with ly.row(align="center", gap=8):
            ly.icon(icon, size=16, color="muted")
            ly.text(label, size="sm", color="muted", truncate=True)
        ly.text(lambda: stats()["values"][index], size="2xl", weight="bold", truncate=True)
        with ly.row(align="center", gap=4):
            ly.icon(lambda: "trending-up" if delta() >= 0 else "trending-down", size=14, color=tone)
            ly.text(lambda: f"{abs(delta()):.1f}%", size="sm", color=tone, weight="medium")


def chart():
    def height(i):
        return max(4, 146 * stats()["bars"][i] / (max(stats()["bars"]) or 1))

    with ly.column(style=card, col_span={"base": 1, "lg": 2}):
        with ly.row(align="center"):
            ly.text("Revenue", weight="semibold", size="lg")
            ly.text(lambda: f"best: {money(max(stats()['bars']))}", size="sm", color="muted", px=10, truncate=True,
                    hide_below="md")
            ly.box(grow=True)
            pick(span, [(name, name) for name in SPANS], choose_span)
        with ly.row(h=176, gap={"base": 6, "md": 10}, align="end"):
            for i in range(12):
                with ly.column(grow=True, basis=0, min_w=0, gap=6, align="center"):
                    ly.box(w="100%", radius=6, transition=350, easing="ease-out", hover={"bg": "primary"},
                           h=lambda i=i: height(i), bg="primary" if i == 11 else "primary/35",
                           alt=lambda i=i: f"{stats()['labels'][i]}: {money(stats()['bars'][i])}")
                    ly.text(lambda i=i: stats()["labels"][i], size="xs", color="muted")


def sources():
    with ly.column(style=card, gap=16):
        ly.text("Traffic sources", weight="semibold", size="lg")
        for name, (color, _) in CHANNELS.items():
            with ly.column(gap=6):
                with ly.row():
                    ly.text(name, size="sm", grow=True)
                    ly.text(lambda n=name: f"{stats()['shares'][n]}%", size="sm", color="muted")
                with ly.box(h=8, radius="full", bg="subtle", clip=True):
                    ly.box(w=lambda n=name: f"{stats()['shares'][n]}%", h=8, radius="full", bg=color, transition=350)


def overview_page():
    with ly.scroll(grow=True, min_h=0, p={"base": 14, "md": 24}, gap=16):
        header("Overview", lambda: f"Compared with the previous {span().lower()}")
        with ly.grid(cols={"base": 2, "lg": 4}, gap=14):
            metric("wallet", "Revenue", 0)
            metric("shopping-cart", "Orders", 1)
            metric("users", "New customers", 2)
            metric("zap", "Conversion", 3)
        with ly.grid(cols={"base": 1, "lg": 3}, gap=14):
            chart()
            sources()
        with ly.column(style=card, gap=4):
            ly.text("Recent orders", weight="semibold", size="lg", pb=6)
            ly.dynamic(lambda: [order_line(order) for order in stats()["recent"]])


def orders_page():
    with ly.column(grow=True, min_h=0, p={"base": 14, "md": 24}, gap=16):
        header("Orders", lambda: f"{len(orders()):,} orders found in {timing.orders()}")
        with ly.row(gap=12, wrap=True, align="center"):
            ly.input(bind=search, on_change=load_orders, placeholder="Customer, product or number…", w=280, h=36, bg="surface")
            pick(status, [(name, name) for name in ("All", *STATUS)], choose_status)
        with ly.column(style=card, p=10, grow=True, min_h=0):
            ly.list(orders, row=lambda o: order_line(rows(ORDER + " WHERE o.id = ?", o[0])[0], full=True), grow=True)


def customers_page():
    def row(customer):
        _, name, email, count, spent = customer
        with ly.row(style=line, h=46):
            initial(name)
            with ly.column(grow=True, basis=0, min_w=0):
                ly.text(name, weight="medium", size="sm", truncate=True)
                ly.text(email, color="muted", size="xs", truncate=True)
            ly.text(f"{count} orders", size="sm", color="muted", w=90, text_align="end", hide_below="md")
            ly.text(money(spent), size="sm", weight="medium", w=90, text_align="end")

    with ly.column(grow=True, min_h=0, p={"base": 14, "md": 24}, gap=16):
        header("Customers", lambda: f"{len(customers()):,} customers, best buyers first")
        ly.input(bind=people_search, on_change=load_customers, placeholder="Name or email…", w=280, h=36, bg="surface")
        with ly.column(style=card, p=10, grow=True, min_h=0):
            ly.list(customers, row=row, grow=True)


def products_page():
    def cards():
        with ly.grid(cols={"base": 1, "sm": 2, "lg": 4}, gap=14):
            for number, name, price, icon, stock, sold in products():
                low = stock < 15
                with ly.column(style=card, gap=10):
                    with ly.box(h=84, radius=10, bg="primary/10", center=True):
                        ly.icon(icon, size=34, color="primary")
                    ly.text(name, weight="semibold", truncate=True)
                    with ly.row(align="center"):
                        ly.text(money(price), weight="medium", grow=True)
                        ly.text(f"{sold:,.0f} sold", size="sm", color="muted")
                    with ly.row(align="center"):
                        ly.text(f"{stock} in stock", size="sm", color="rose-500" if low else "muted", grow=True)
                        ly.button("Restock", on_click=lambda n=number: restock(n), h=28, px=10, size="sm", bg="primary/12",
                                  color="primary", hover={"bg": "primary/22"})

    with ly.scroll(grow=True, min_h=0, p={"base": 14, "md": 24}, gap=16):
        header("Products", lambda: f"{sum(p[4] < 15 for p in products())} running low")
        ly.dynamic(cards)


def settings_page():
    with ly.scroll(grow=True, min_h=0, p={"base": 14, "md": 24}, gap=16):
        header("Settings", "Sample data and measurements")
        with ly.column(style=card):
            ly.text("Sample data", weight="semibold", size="lg")
            ly.text("Every customer and order is made up and lives in memory. Pick how many orders to create.", color="muted", size="sm")
            with ly.row(gap=12, align="center"):
                pick(size, [(count, label) for label, count in SIZES.items()], regenerate)
                ly.spinner(visible=loading)
        with ly.column(style=card, gap=4):
            ly.text("Measurements", weight="semibold", size="lg", pb=6)
            ly.text("Time spent in Python: the query plus the update of the interface. Drawing is not included.", color="muted", size="sm", pb=6)
            for label, value in [("Create the data", timing.load), ("Overview", timing.overview), ("Orders and search", timing.orders),
                                 ("Customers", timing.customers), ("Products", timing.products)]:
                with ly.row(h=34, align="center", border_b="1 subtle"):
                    ly.text(label, size="sm", grow=True)
                    ly.text(value, size="sm", mono=True, weight="medium")


def order_dialog():
    def body():
        order = opened()
        if order is None:
            return
        number, name, product, qty, total, state, channel, at = order
        with ly.row(align="center", gap=12):
            ly.text(f"Order #{number}", size="xl", weight="bold", grow=True)
            badge(state)
        for label, value in [("Customer", name), ("Product", f"{qty} × {product}"), ("Total", money(total)), ("Source", channel),
                             ("Date", time.strftime("%d %b %Y, %H:%M", time.localtime(at)))]:
            with ly.row(h=32, align="center"):
                ly.text(label, color="muted", size="sm", w=100)
                ly.text(value, size="sm", weight="medium")
        with ly.row(gap=8, justify="end", pt=12):
            ly.button("Close", on_click=lambda: opened.set(None), style=ghost)
            if state != "Refunded":
                ly.button("Refund", on_click=lambda: set_status("Refunded"), bg="danger/12", color="danger", h=36,
                          hover={"bg": "danger/20"})
            if state == "Pending":
                ly.button("Mark as paid", on_click=lambda: set_status("Paid"), h=36)

    with ly.dialog(lambda: opened() is not None, on_close=lambda: opened.set(None), w=420):
        ly.dynamic(body)


def new_order_dialog():
    def total():
        return next((p[2] for p in products() if p[0] == form.product()), 0) * form.qty()

    def step(by):
        form.qty = max(1, form.qty() + by)

    with ly.dialog(form.open, w=460, gap=12):
        ly.text("New order", size="xl", weight="bold")
        ly.input(bind=form.name, placeholder="Customer name", on_submit=create_order,
                 on_change=lambda _: form.error.set(""), w="100%", h=38)
        with ly.grid(cols=2, gap=6):
            for i, (name, _, icon) in enumerate(PRODUCTS, 1):
                with ly.row(gap=8, px=10, h=36, align="center", radius=8, on_click=lambda i=i: form.product.set(i),
                            border=lambda i=i: "1 primary" if form.product() == i else "1 subtle",
                            bg=lambda i=i: "primary/10" if form.product() == i else "transparent"):
                    ly.icon(icon, size=16, color="muted")
                    ly.text(name, size="sm", truncate=True)
        with ly.row(align="center", gap=10):
            ly.button("−", on_click=lambda: step(-1), style=ghost, alt="Fewer")
            ly.text(lambda: str(form.qty()), weight="bold", w=24, text_align="center")
            ly.button("+", on_click=lambda: step(1), style=ghost, alt="More")
            ly.box(grow=True)
            ly.text(lambda: money(total()), size="xl", weight="bold")
        ly.text(form.error, color="danger", size="sm", visible=lambda: bool(form.error()))
        with ly.row(gap=8, justify="end"):
            ly.button("Cancel", on_click=lambda: form.open.set(False), style=ghost)
            ly.button("Create order", on_click=create_order, h=36)


def sidebar():
    with ly.column(w={"base": 64, "md": 210}, shrink=0, bg="surface", border_r="1 subtle", p=12, gap=16):
        with ly.row(align="center", gap=10, px=6, pt=6):
            with ly.box(w=28, h=28, radius=8, bg="primary", center=True):
                ly.icon("zap", size=16, color="on-primary")
            ly.text("Northwind", weight="bold", size="lg", hide_below="md")
        ly.nav([("overview", "layout-dashboard", "Overview"), ("orders", "shopping-cart", "Orders"),
                ("customers", "users", "Customers"), ("products", "package", "Products"),
                ("settings", "settings", "Settings")], bind=page, labels_from="md", on_change=refresh)


@ly.app(title="Dashboard", size=(1120, 750))
def main():
    start = time.perf_counter()
    db[0] = build(size())
    timing.load = f"{time.perf_counter() - start:.2f} s"
    for load in LOADERS.values():
        load()
    with ly.row(fill=True, bg="background"):
        sidebar()
        with ly.switch(page, keep_alive=True, grow=True, min_w=0, min_h=0):
            for name, view in [("overview", overview_page), ("orders", orders_page), ("customers", customers_page),
                               ("products", products_page), ("settings", settings_page)]:
                ly.case(name, view)
    order_dialog()
    new_order_dialog()


@ly.on_start
async def simulate():
    while True:
        await asyncio.sleep(1)
        if live() and not loading():
            buyer = random.randrange(rows("SELECT count(*) FROM customers")[0][0]) + 1
            insert(buyer, random.randrange(len(PRODUCTS)) + 1, random.choice((1, 1, 2)),
                   random.choice(("Paid", "Paid", "Pending")), random.choice(list(CHANNELS)))
            refresh()


ly.run()
