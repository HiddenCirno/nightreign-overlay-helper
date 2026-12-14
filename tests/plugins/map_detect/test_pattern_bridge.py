"""Pattern bridge + gaol boss label tests."""

from __future__ import annotations

import http.client
import json
import time

from nightreign_overlay.plugins.map_detect import bridge
from nightreign_overlay.plugins.map_detect.detector import MapDetector
from nightreign_overlay.plugins.map_detect.gaol_labels import (
    gaol_boss_name,
    is_gaol_type,
    load_gaol_bosses,
)


def test_gaol_boss_mapping() -> None:
    bosses = load_gaol_bosses("mmv_2_19")
    assert is_gaol_type(46603)
    assert gaol_boss_name(bosses, 46603, "zh_CN") == "石肤众王"
    assert gaol_boss_name(bosses, 46603, "en_US") == "Stoneskin Lords"
    assert gaol_boss_name(bosses, 46604, "zh_CN") == "失乡骑士们"
    assert gaol_boss_name(bosses, 46606, "zh_CN") == "猎犬骑士"


def test_detector_loads_gaol_bosses() -> None:
    detector = MapDetector(language="zh_CN", game_version="mmv_2_19")
    assert detector._gaol_bosses[(4660, 3)] == ("Stoneskin Lords", "石肤众王")
    assert detector.language == "zh_CN"


def test_pattern_and_game_channels_stay_isolated() -> None:
    bridge.stop()
    bridge._token = ""
    bridge._pattern = None
    bridge._game = None
    status = bridge.start(0)
    assert status.startswith("listening on")
    port = bridge.port()
    assert port is not None

    connection = http.client.HTTPConnection("127.0.0.1", port, timeout=2)

    connection.request(
        "POST",
        "/api/pattern",
        json.dumps(
            {
                "schema": 1,
                "pattern_id": 3318,
                "valid": True,
                "source": "kimi-log",
                "updated_at": 1,
                "extra": [{"key": "log_path", "value": "x"}],
            }
        ),
        {"Content-Type": "application/json"},
    )
    response = connection.getresponse()
    assert response.status == 200
    response.read()

    connection.request(
        "POST",
        "/api/game",
        json.dumps(
            {
                "schema": 1,
                "available": True,
                "ring_paused": True,
                "ring_seconds": 450,
                "game_paused": False,
                "game_seconds": None,
                "session": "1@t",
                "updated_at": 2,
            }
        ),
        {"Content-Type": "application/json"},
    )
    response = connection.getresponse()
    assert response.status == 200
    response.read()

    connection.request("GET", "/api/pattern")
    pattern = json.loads(connection.getresponse().read())
    assert pattern["pattern_id"] == 3318
    assert pattern["extra"][0]["key"] == "log_path"
    assert bridge.latest_pattern() == 3318

    connection.request("GET", "/api/game")
    game = json.loads(connection.getresponse().read())
    assert game["ring_paused"] is True
    assert game["session"] == "1@t"
    assert bridge.game_state() == {
        "ring_paused": True,
        "ring_seconds": 450,
        "game_paused": False,
        "game_seconds": None,
        "session": "1@t",
        "received_at": bridge.latest_game()["received_at"],
    }

    # A game packet must not disturb the pattern channel.
    assert bridge.latest_pattern() == 3318
    connection.close()
    bridge.stop()


def test_game_state_is_unknown_when_unavailable_or_stale() -> None:
    bridge.stop()
    bridge._game = None
    assert bridge.game_state() is None

    bridge._game = {
        "available": False,
        "ring_paused": None,
        "ring_seconds": None,
        "game_paused": None,
        "game_seconds": None,
        "session": None,
        "received_at": time.time(),
    }
    assert bridge.game_state() is None

    bridge._game = {
        "available": True,
        "ring_paused": True,
        "ring_seconds": 10,
        "game_paused": False,
        "game_seconds": None,
        "session": "1@t",
        "received_at": time.time() - 10,
    }
    assert bridge.game_state(max_age=2.5) is None
