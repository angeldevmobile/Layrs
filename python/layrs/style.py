from . import _layrs

STATES = ("hover", "pressed", "focus", "focus_visible", "disabled", "active", "enter", "exit")


class Style:
    __slots__ = ("props",)

    def __init__(self, **props):
        self.props = props

    def __or__(self, other):
        if not isinstance(other, Style):
            return NotImplemented
        merged = dict(self.props)
        for key, value in other.props.items():
            if key in STATES and isinstance(merged.get(key), dict) and isinstance(value, dict):
                merged[key] = {**merged[key], **value}
            else:
                merged[key] = value
        return Style(**merged)

    def __repr__(self):
        args = ", ".join(f"{k}={v!r}" for k, v in self.props.items())
        return f"ly.style({args})"


def style(**props):
    return Style(**props)


def _presence(**hidden):
    return Style(enter=dict(hidden), exit=dict(hidden))


fade = _presence(opacity=0)
pop = _presence(opacity=0, scale=0.95)
collapse = _presence(h=0)
collapse_x = _presence(w=0)

_SLIDES = {"up": ("translate_y", 1), "down": ("translate_y", -1), "left": ("translate_x", 1), "right": ("translate_x", -1)}


def slide(direction="up", distance=16):
    if direction not in _SLIDES:
        raise ValueError(f"slide: dirección '{direction}' no válida (up, down, left, right)")
    key, sign = _SLIDES[direction]
    return _presence(opacity=0, **{key: sign * distance})


def theme(**options):
    _layrs.theme(options)


def as_dicts(value):
    if value is None:
        return []
    if isinstance(value, Style):
        return [value.props]
    if isinstance(value, dict):
        return [value]
    if isinstance(value, (list, tuple)):
        return [d for item in value for d in as_dicts(item)]
    raise TypeError(f"style= espera ly.style(...), un dict o una lista de ellos, no {type(value).__name__}")
