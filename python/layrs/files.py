from __future__ import annotations

import asyncio
import os
from collections.abc import Iterable, Mapping
from typing import Any

from . import _layrs

Filters = Mapping[str, str | Iterable[str]]


def _filters(filters: Any) -> list[tuple[str, list[str]]]:
    if filters is None:
        return []
    if not isinstance(filters, dict):
        raise TypeError("filters= expects a dict like {'Images': ['png', 'jpg']}")
    result = []
    for name, extensions in filters.items():
        if isinstance(extensions, str):
            extensions = [extensions]
        clean = [str(e).strip().lstrip("*").lstrip(".") for e in extensions]
        result.append((str(name), [e for e in clean if e] or ["*"]))
    return result


def _text(name: str, value: str | None) -> str | None:
    if value is not None and not isinstance(value, str):
        raise TypeError(f"{name}= expects a str")
    return value


async def _ask(mode: str, title: str | None, filters: Filters | None = None,
               folder: str | os.PathLike[str] | None = None, name: str | None = None) -> list[str]:
    args = (mode, _text("title", title), _filters(filters), None if folder is None else os.fspath(folder),
            _text("name", name))
    return await asyncio.to_thread(_layrs.file_dialog, *args)


async def open_file(*, title: str | None = None, filters: Filters | None = None,
                    folder: str | os.PathLike[str] | None = None) -> str | None:
    paths = await _ask("open", title, filters, folder)
    return paths[0] if paths else None


async def open_files(*, title: str | None = None, filters: Filters | None = None,
                     folder: str | os.PathLike[str] | None = None) -> list[str]:
    return await _ask("open_many", title, filters, folder)


async def open_folder(*, title: str | None = None, folder: str | os.PathLike[str] | None = None) -> str | None:
    paths = await _ask("folder", title, folder=folder)
    return paths[0] if paths else None


async def save_file(*, title: str | None = None, filters: Filters | None = None,
                    folder: str | os.PathLike[str] | None = None, name: str | None = None) -> str | None:
    paths = await _ask("save", title, filters, folder, name)
    return paths[0] if paths else None
