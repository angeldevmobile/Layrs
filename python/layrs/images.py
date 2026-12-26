from __future__ import annotations

import os
import sys
from collections.abc import Callable
from typing import TYPE_CHECKING, Any, Literal

from . import _download, _layrs
from .state import Effect
from .widgets import Node, _bind, _create, _handler, handlers

if TYPE_CHECKING:
    from typing_extensions import Unpack

    from ._types import ImageProps, ImageSource, Reactive

_FITS = ("contain", "cover", "fill")


def _source(value: object) -> str | bytes | None:
    if value is None or value == "":
        return None
    if isinstance(value, (bytes, bytearray, memoryview)):
        return bytes(value)
    if isinstance(value, (str, os.PathLike)):
        path = os.fsdecode(value)
        return path if _download.is_url(path) else os.path.abspath(path)
    raise TypeError(f"ly.image expects a path, a URL, bytes or None, not {type(value).__name__}")


def _fit(value: Any) -> str:
    if value not in _FITS:
        raise ValueError(f"fit must be 'contain', 'cover' or 'fill', not {value!r}")
    return value


def image(src: Reactive[ImageSource], *, fit: Reactive[Literal["contain", "cover", "fill"]] = "contain",
          on_error: Callable[[str], object] | None = None, **props: Unpack[ImageProps]) -> Node:
    node_id = _layrs.new_id()
    effects: list[Effect] = []
    shown: list[object] = [None]

    def load(value: object) -> None:
        source = _source(value)
        shown[0] = "image" if isinstance(source, bytes) else source
        if not isinstance(source, str) or not _download.is_url(source):
            _layrs.set_image(node_id, source)
            return
        url = source
        data = _download.cached(url)
        if data is not None:
            _layrs.set_image(node_id, data, url)
            return

        def done(data: bytes | None, error: str) -> None:
            if shown[0] != url or node_id not in handlers:
                return
            if data is None:
                _layrs.set_image(node_id, None)
                failed(error)
            else:
                _layrs.set_image(node_id, data, url)

        _download.fetch(url, done)

    def failed(message: str) -> None:
        if on_error is not None:
            on_error(message)
        else:
            print(f"layrs: could not show {shown[0]!r}: {message}", file=sys.stderr)

    _handler("on_error", on_error)
    first = _bind(src, load, effects)
    _source(first)
    how = _fit(_bind(fit, lambda v: _layrs.set_fit(node_id, _fit(v)), effects))
    styles: dict[str, Any] = dict(props)
    if any(isinstance(styles.get(k), (int, float)) for k in ("w", "h")):
        styles.setdefault("shrink", 0)
    node = _create("image", node_id=node_id, effects=effects, events={"image_error": failed}, **styles)
    if how != "contain":
        _layrs.set_fit(node_id, how)
    if first is not None:
        load(first)
    return node
