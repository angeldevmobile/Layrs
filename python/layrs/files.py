import asyncio
import os

from . import _layrs


def _filters(filters):
    if filters is None:
        return []
    if not isinstance(filters, dict):
        raise TypeError("filters= espera un dict como {'Imágenes': ['png', 'jpg']}")
    result = []
    for name, extensions in filters.items():
        if isinstance(extensions, str):
            extensions = [extensions]
        clean = [str(e).strip().lstrip("*").lstrip(".") for e in extensions]
        result.append((str(name), [e for e in clean if e] or ["*"]))
    return result


def _text(name, value):
    if value is not None and not isinstance(value, str):
        raise TypeError(f"{name}= espera un texto")
    return value


async def _ask(mode, title, filters=None, folder=None, name=None):
    args = (mode, _text("title", title), _filters(filters), None if folder is None else os.fspath(folder),
            _text("name", name))
    return await asyncio.to_thread(_layrs.file_dialog, *args)


async def open_file(*, title=None, filters=None, folder=None):
    paths = await _ask("open", title, filters, folder)
    return paths[0] if paths else None


async def open_files(*, title=None, filters=None, folder=None):
    return await _ask("open_many", title, filters, folder)


async def open_folder(*, title=None, folder=None):
    paths = await _ask("folder", title, folder=folder)
    return paths[0] if paths else None


async def save_file(*, title=None, filters=None, folder=None, name=None):
    paths = await _ask("save", title, filters, folder, name)
    return paths[0] if paths else None
