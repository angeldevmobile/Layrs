from __future__ import annotations

import queue
import threading
from collections import OrderedDict
from collections.abc import Callable

from .app import call_soon

MAX_BYTES = 64 << 20
CACHE_BYTES = 32 << 20
TIMEOUT = 20.0
WORKERS = 4

Done = Callable[["bytes | None", str], object]

_jobs: queue.SimpleQueue[str] = queue.SimpleQueue()
_waiting: dict[str, list[Done]] = {}
_cache: OrderedDict[str, bytes] = OrderedDict()
_workers: list[threading.Thread] = []


def is_url(text: str) -> bool:
    return text.lower().startswith(("http://", "https://"))


def cached(url: str) -> bytes | None:
    data = _cache.get(url)
    if data is not None:
        _cache.move_to_end(url)
    return data


def fetch(url: str, done: Done) -> None:
    if url in _waiting:
        _waiting[url].append(done)
        return
    _waiting[url] = [done]
    if len(_workers) < min(WORKERS, len(_waiting)):
        worker = threading.Thread(target=_work, name="layrs-download", daemon=True)
        _workers.append(worker)
        worker.start()
    _jobs.put(url)


def _work() -> None:
    while True:
        url = _jobs.get()
        data, error = _get(url)
        call_soon(_finish, url, data, error)


def _get(url: str) -> tuple[bytes | None, str]:
    from urllib.error import HTTPError, URLError
    from urllib.request import Request, urlopen

    try:
        with urlopen(Request(url, headers={"User-Agent": "layrs"}), timeout=TIMEOUT) as reply:
            data = reply.read(MAX_BYTES + 1)
    except HTTPError as e:
        return None, f"the server answered {e.code} {e.reason}"
    except URLError as e:
        return None, f"could not download it: {e.reason}"
    except Exception as e:
        return None, f"could not download it: {e or type(e).__name__}"
    if len(data) > MAX_BYTES:
        return None, f"the download is larger than {MAX_BYTES >> 20} MB"
    return data, ""


def _finish(url: str, data: bytes | None, error: str) -> None:
    if data is not None:
        _cache[url] = data
        while sum(map(len, _cache.values())) > CACHE_BYTES:
            _cache.popitem(last=False)
    for done in _waiting.pop(url, []):
        done(data, error)
