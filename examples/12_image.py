import math
import struct
import zlib

import layrs as ly


def sunset(width, height):
    """A PNG made on the spot, so the example needs no files."""
    rows = bytearray()
    for y in range(height):
        rows.append(0)
        for x in range(width):
            sun = max(0.0, 1 - math.hypot(x - width * 0.65, y - height * 0.45) / (height * 0.3))
            hill = y > height * (0.72 + 0.08 * math.sin(x / width * 9))
            glow = min(1.0, sun * 6)
            rows += bytes((24, 20, 48)) if hill else bytes((int(90 + 160 * y / height + glow * 5), int(50 + 90 * y / height + glow * 90), 120))

    def chunk(kind, data):
        return struct.pack(">I", len(data)) + kind + data + struct.pack(">I", zlib.crc32(kind + data))

    header = struct.pack(">IIBBBBB", width, height, 8, 2, 0, 0, 0)
    return b"\x89PNG\r\n\x1a\n" + chunk(b"IHDR", header) + chunk(b"IDAT", zlib.compress(bytes(rows))) + chunk(b"IEND", b"")


photo: ly.Signal[str | bytes] = ly.state(sunset(480, 300))
error = ly.state("")
caption = ly.style(size="sm", color="muted")


async def choose():
    path = await ly.open_file(filters={"Images": ["png", "jpg", "jpeg", "webp", "gif"]})
    if path:
        error.set("")
        photo.set(path)


@ly.app(title="Image", size=(560, 600))
def main():
    with ly.column(fill=True, p=24, gap=12):
        with ly.row(gap=12, align="center"):
            ly.image(photo, fit="cover", w=48, h=48, radius="full", alt="Avatar")
            ly.text("Images", size="2xl", weight="bold", grow=True)
            ly.button("Open…", on_click=choose)
        ly.image(photo, max_h=260, radius=12, alt="Photo", on_error=error.set)
        ly.text(error, color="danger")
        with ly.row(gap=12):
            for fit in ("contain", "cover", "fill"):
                with ly.column(gap=6):
                    ly.image(photo, fit=fit, w=110, h=110, bg="surface", radius=12)
                    ly.text(fit, style=caption)


ly.run()
