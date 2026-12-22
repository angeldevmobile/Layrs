from . import _layrs

STATES = ("hover", "pressed", "focus", "disabled", "active")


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
