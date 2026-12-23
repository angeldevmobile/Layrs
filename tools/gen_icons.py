import json
import shutil
import sys
import xml.etree.ElementTree as ET
from pathlib import Path

NS = "{http://www.w3.org/2000/svg}"
OUT = Path(__file__).resolve().parent.parent / "crates" / "layrs-icons" / "data"


def num(v):
    s = f"{float(v):.3f}".rstrip("0").rstrip(".")
    return "0" if s == "-0" else s


def f(el, k, default=0.0):
    return float(el.get(k, default))


def to_path(el):
    tag = el.tag.removeprefix(NS)
    if tag == "path":
        return el.get("d")
    if tag in ("circle", "ellipse"):
        cx, cy = f(el, "cx"), f(el, "cy")
        rx = f(el, "r") if tag == "circle" else f(el, "rx")
        ry = f(el, "r") if tag == "circle" else f(el, "ry")
        a = f"a{num(rx)} {num(ry)} 0 1 0"
        return f"M{num(cx - rx)} {num(cy)}{a} {num(2 * rx)} 0{a} {num(-2 * rx)} 0z"
    if tag == "rect":
        x, y, w, h = f(el, "x"), f(el, "y"), f(el, "width"), f(el, "height")
        rx = el.get("rx", el.get("ry"))
        ry = el.get("ry", rx)
        rx, ry = min(float(rx or 0), w / 2), min(float(ry or 0), h / 2)
        if not rx or not ry:
            return f"M{num(x)} {num(y)}h{num(w)}v{num(h)}h{num(-w)}z"
        a = f"a{num(rx)} {num(ry)} 0 0 1"
        return (
            f"M{num(x + rx)} {num(y)}h{num(w - 2 * rx)}{a} {num(rx)} {num(ry)}v{num(h - 2 * ry)}"
            f"{a} {num(-rx)} {num(ry)}h{num(2 * rx - w)}{a} {num(-rx)} {num(-ry)}v{num(2 * ry - h)}"
            f"{a} {num(rx)} {num(-ry)}z"
        )
    if tag == "line":
        return f"M{num(f(el, 'x1'))} {num(f(el, 'y1'))}L{num(f(el, 'x2'))} {num(f(el, 'y2'))}"
    if tag in ("polyline", "polygon"):
        pts = el.get("points").replace(",", " ").split()
        pairs = [f"{num(pts[i])} {num(pts[i + 1])}" for i in range(0, len(pts), 2)]
        return "M" + "L".join(pairs) + ("z" if tag == "polygon" else "")
    raise ValueError(f"etiqueta no soportada: {tag}")


def icon(svg):
    root = ET.parse(svg).getroot()
    stroked, filled = [], []
    for el in root:
        if set(el.attrib) & {"transform", "stroke-width", "opacity"}:
            raise ValueError(f"{svg.name}: atributo no soportado {el.attrib}")
        fill = el.get("fill", "none")
        (stroked if fill == "none" else filled).append(to_path(el))
    return "|".join(stroked), "|".join(filled)


def main(package):
    package = Path(package)
    canonical = set(json.loads((package / "icon-nodes.json").read_text(encoding="utf-8")))
    version = json.loads((package / "package.json").read_text(encoding="utf-8"))["version"]
    icons = {p.stem: icon(p) for p in sorted((package / "icons").glob("*.svg"))}
    owner = {}
    lines = []
    for name in sorted(icons, key=lambda n: (n not in canonical, n)):
        data = icons[name]
        if data in owner:
            lines.append(f"{name}\t={owner[data]}")
        else:
            owner[data] = name
            lines.append(f"{name}\t{data[0]}\t{data[1]}")
    OUT.mkdir(parents=True, exist_ok=True)
    (OUT / "lucide.txt").write_text("\n".join(sorted(lines)) + "\n", encoding="utf-8", newline="\n")
    shutil.copy(package / "LICENSE", OUT / "LICENSE-lucide")
    (OUT / "VERSION").write_text(f"lucide-static {version}\n", encoding="utf-8", newline="\n")
    print(f"{len(icons)} iconos, {len(owner)} distintos, lucide {version}")


if __name__ == "__main__":
    main(sys.argv[1])
