"""Local pattern bridge server.

The injected `NightreignPatternBridge.dll` POSTs the current Kimi MMV219
`pattern_id` here.  The map plugin queries the latest value and can use it as
the authoritative pattern source, with screenshot recognition as fallback.
"""

from __future__ import annotations

import json
import logging
import os
import threading
import time
from http.server import BaseHTTPRequestHandler, ThreadingHTTPServer
from typing import Any

log = logging.getLogger(__name__)

DEFAULT_PORT = 38999
_lock = threading.Lock()
_latest: dict[str, Any] | None = None
_server: ThreadingHTTPServer | None = None
_token = os.environ.get("NIGHTREIGN_BRIDGE_TOKEN", "")


def _empty() -> dict[str, Any]:
    return {
        "schema": 1,
        "pattern_id": -1,
        "valid": False,
        "source": "none",
        "updated_at": 0,
        "extra": [],
        "received_at": 0.0,
    }


class _Handler(BaseHTTPRequestHandler):
    def _reply(self, code: int, payload: dict[str, Any]) -> None:
        body = json.dumps(payload, ensure_ascii=False).encode("utf-8")
        self.send_response(code)
        self.send_header("Content-Type", "application/json; charset=utf-8")
        self.send_header("Content-Length", str(len(body)))
        self.send_header("Cache-Control", "no-store")
        self.end_headers()
        self.wfile.write(body)

    def do_GET(self) -> None:
        if self.path != "/api/pattern":
            self._reply(404, {"error": "not found"})
            return
        with _lock:
            payload = dict(_latest) if _latest is not None else _empty()
        self._reply(200, payload)

    def do_POST(self) -> None:
        if self.path != "/api/pattern":
            self._reply(404, {"error": "not found"})
            return
        if _token and self.headers.get("X-Bridge-Token", "") != _token:
            self._reply(403, {"error": "bad token"})
            return
        try:
            length = int(self.headers.get("Content-Length", "0"))
        except ValueError:
            self._reply(400, {"error": "bad length"})
            return
        if length <= 0 or length > 64 * 1024:
            self._reply(400, {"error": "bad body"})
            return
        try:
            payload = json.loads(self.rfile.read(length).decode("utf-8"))
        except (UnicodeDecodeError, json.JSONDecodeError):
            self._reply(400, {"error": "bad json"})
            return
        if not isinstance(payload, dict):
            self._reply(400, {"error": "object required"})
            return
        try:
            pattern_id = int(payload.get("pattern_id", -1))
        except (TypeError, ValueError):
            self._reply(400, {"error": "bad pattern_id"})
            return
        valid = bool(payload.get("valid", pattern_id >= 0))
        source = str(payload.get("source", "unknown"))
        extra = payload.get("extra", [])
        if not isinstance(extra, list):
            extra = []
        stored = {
            "schema": int(payload.get("schema", 1)),
            "pattern_id": pattern_id,
            "valid": valid,
            "source": source,
            "updated_at": int(payload.get("updated_at", time.time())),
            "extra": extra,
            "received_at": time.time(),
        }
        with _lock:
            global _latest
            _latest = stored
        log.debug("pattern bridge: %s", stored)
        self._reply(200, {"ok": True})

    def log_message(self, fmt: str, *args: Any) -> None:
        log.debug("pattern bridge: " + fmt, *args)


def start(port: int | None = None) -> str:
    """Start the bridge once; returns a human-readable status string."""
    global _server
    with _lock:
        if _server is not None:
            host, bound = _server.server_address[:2]
            return f"already listening on {host}:{bound}"
        try:
            requested = DEFAULT_PORT if port is None else port
            server = ThreadingHTTPServer(("127.0.0.1", requested), _Handler)
        except OSError as exc:
            log.warning("pattern bridge could not listen: %s", exc)
            return f"failed: {exc}"
        server.daemon_threads = True
        thread = threading.Thread(
            target=server.serve_forever,
            name="nightreign-pattern-bridge",
            daemon=True,
        )
        thread.start()
        _server = server
        host, bound = server.server_address[:2]
        log.info("pattern bridge listening on %s:%s", host, bound)
        return f"listening on {host}:{bound}"


def stop() -> None:
    global _server
    with _lock:
        server, _server = _server, None
    if server is not None:
        server.shutdown()
        server.server_close()


def port() -> int | None:
    with _lock:
        if _server is None:
            return None
        return int(_server.server_address[1])


def latest() -> dict[str, Any] | None:
    with _lock:
        return dict(_latest) if _latest is not None else None


def latest_extra() -> dict[str, str]:
    """Flatten the latest ``extra`` array into a key/value mapping."""
    with _lock:
        payload = dict(_latest) if _latest is not None else None
    if payload is None or not payload.get("valid"):
        return {}
    items = payload.get("extra", [])
    if not isinstance(items, list):
        return {}
    return {
        str(item["key"]): str(item.get("value", ""))
        for item in items
        if isinstance(item, dict) and "key" in item
    }


def game_state() -> dict[str, bool | int | None]:
    """Kimi DamageMeter pause state carried in ``extra``.

    ``None`` means the plugin has not reported that field yet; callers must
    not treat it as ``False``.
    """
    extra = latest_extra()

    def flag(key: str) -> bool | None:
        value = extra.get(key)
        return None if value is None else value == "1"

    def seconds(key: str) -> int | None:
        try:
            return int(extra[key])
        except (KeyError, ValueError):
            return None

    return {
        "ring_paused": flag("game.ring_paused"),
        "ring_seconds": seconds("game.ring_pause_seconds"),
        "game_paused": flag("game.paused"),
        "game_seconds": seconds("game.pause_seconds"),
    }


def latest_pattern(max_age: float = 10.0) -> int | None:
    with _lock:
        payload = _latest
        if payload is None:
            return None
        if not payload.get("valid"):
            return None
        if time.time() - float(payload.get("received_at", 0.0)) > max_age:
            return None
        try:
            pattern_id = int(payload.get("pattern_id", -1))
        except (TypeError, ValueError):
            return None
        return pattern_id if pattern_id >= 0 else None
