"""Local bridge for the injected NightreignPatternBridge plugin.

Two isolated channels are served on the same loopback port:

- ``/api/pattern``: Kimi MMV219 map pattern (change + 5 s keepalive)
- ``/api/game``: DamageMeter pause state (1 s)

The map plugin uses the pattern channel as the authoritative pattern source,
with screenshot recognition as fallback.  The day timer uses the game channel
to freeze its countdown while Kimi pauses the game or the ring.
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
GAME_FRESH_SECONDS = 2.5
_lock = threading.Lock()
_pattern: dict[str, Any] | None = None
_game: dict[str, Any] | None = None
_server: ThreadingHTTPServer | None = None
_token = os.environ.get("NIGHTREIGN_BRIDGE_TOKEN", "")


def _empty_pattern() -> dict[str, Any]:
    return {
        "schema": 1,
        "pattern_id": -1,
        "valid": False,
        "source": "none",
        "updated_at": 0,
        "extra": [],
        "received_at": 0.0,
    }


def _empty_game() -> dict[str, Any]:
    return {
        "schema": 1,
        "available": False,
        "source": "damage-meter-log",
        "ring_paused": None,
        "ring_seconds": None,
        "game_paused": None,
        "game_seconds": None,
        "session": None,
        "log_path": None,
        "updated_at": 0,
        "received_at": 0.0,
    }


def _optional_bool(value: Any) -> bool | None:
    return None if value is None else bool(value)


def _optional_int(value: Any) -> int | None:
    if value is None:
        return None
    try:
        return max(0, int(value))
    except (TypeError, ValueError):
        return None


def _optional_str(value: Any) -> str | None:
    return None if value is None else str(value)


class _Handler(BaseHTTPRequestHandler):
    def _reply(self, code: int, payload: dict[str, Any]) -> None:
        body = json.dumps(payload, ensure_ascii=False).encode("utf-8")
        self.send_response(code)
        self.send_header("Content-Type", "application/json; charset=utf-8")
        self.send_header("Content-Length", str(len(body)))
        self.send_header("Cache-Control", "no-store")
        self.end_headers()
        self.wfile.write(body)

    def _read_body(self) -> dict[str, Any] | None:
        try:
            length = int(self.headers.get("Content-Length", "0"))
        except ValueError:
            self._reply(400, {"error": "bad length"})
            return None
        if length <= 0 or length > 64 * 1024:
            self._reply(400, {"error": "bad body"})
            return None
        try:
            payload = json.loads(self.rfile.read(length).decode("utf-8"))
        except (UnicodeDecodeError, json.JSONDecodeError):
            self._reply(400, {"error": "bad json"})
            return None
        if not isinstance(payload, dict):
            self._reply(400, {"error": "object required"})
            return None
        return payload

    def _store_pattern(self, payload: dict[str, Any]) -> None:
        try:
            pattern_id = int(payload.get("pattern_id", -1))
        except (TypeError, ValueError):
            self._reply(400, {"error": "bad pattern_id"})
            return
        extra = payload.get("extra", [])
        if not isinstance(extra, list):
            extra = []
        stored = {
            "schema": int(payload.get("schema", 1)),
            "pattern_id": pattern_id,
            "valid": bool(payload.get("valid", pattern_id >= 0)),
            "source": str(payload.get("source", "unknown")),
            "updated_at": int(payload.get("updated_at", time.time())),
            "extra": extra,
            "received_at": time.time(),
        }
        with _lock:
            global _pattern
            _pattern = stored
        log.debug("pattern bridge pattern: %s", stored)
        self._reply(200, {"ok": True})

    def _store_game(self, payload: dict[str, Any]) -> None:
        stored = {
            "schema": int(payload.get("schema", 1)),
            "available": bool(payload.get("available", False)),
            "source": str(payload.get("source", "damage-meter-log")),
            "ring_paused": _optional_bool(payload.get("ring_paused")),
            "ring_seconds": _optional_int(payload.get("ring_seconds")),
            "game_paused": _optional_bool(payload.get("game_paused")),
            "game_seconds": _optional_int(payload.get("game_seconds")),
            "session": _optional_str(payload.get("session")),
            "log_path": _optional_str(payload.get("log_path")),
            "updated_at": int(payload.get("updated_at", time.time())),
            "received_at": time.time(),
        }
        with _lock:
            global _game
            _game = stored
        log.debug("pattern bridge game: %s", stored)
        self._reply(200, {"ok": True})

    def do_GET(self) -> None:
        if self.path == "/api/pattern":
            with _lock:
                payload = dict(_pattern) if _pattern is not None else _empty_pattern()
            self._reply(200, payload)
            return
        if self.path == "/api/game":
            with _lock:
                payload = dict(_game) if _game is not None else _empty_game()
            self._reply(200, payload)
            return
        self._reply(404, {"error": "not found"})

    def do_POST(self) -> None:
        if self.path not in ("/api/pattern", "/api/game"):
            self._reply(404, {"error": "not found"})
            return
        if _token and self.headers.get("X-Bridge-Token", "") != _token:
            self._reply(403, {"error": "bad token"})
            return
        payload = self._read_body()
        if payload is None:
            return
        if self.path == "/api/pattern":
            self._store_pattern(payload)
        else:
            self._store_game(payload)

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
    """Latest pattern payload, kept for compatibility."""
    with _lock:
        return dict(_pattern) if _pattern is not None else None


def latest_extra() -> dict[str, str]:
    """Flatten the latest pattern ``extra`` array into a key/value mapping."""
    with _lock:
        payload = dict(_pattern) if _pattern is not None else None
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


def latest_game() -> dict[str, Any] | None:
    with _lock:
        return dict(_game) if _game is not None else None


def game_state(max_age: float = GAME_FRESH_SECONDS) -> dict[str, Any] | None:
    """Current pause state, or ``None`` when unavailable/stale.

    Callers must treat ``None`` as unknown and leave their timers unchanged.
    """
    with _lock:
        payload = _game
    if payload is None or not payload.get("available"):
        return None
    if time.time() - float(payload.get("received_at", 0.0)) > max_age:
        return None
    return {
        "ring_paused": payload.get("ring_paused"),
        "ring_seconds": payload.get("ring_seconds"),
        "game_paused": payload.get("game_paused"),
        "game_seconds": payload.get("game_seconds"),
        "session": payload.get("session"),
        "received_at": payload.get("received_at"),
    }


def latest_pattern(max_age: float = 10.0) -> int | None:
    with _lock:
        payload = _pattern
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
