"""Pattern bridge + gaol boss label tests."""

from __future__ import annotations

import http.client
import json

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
    assert gaol_boss_name(bosses, 46603, "zh_CN") == "石肤领主"
    assert gaol_boss_name(bosses, 46603, "en_US") == "Stoneskin Lords"
    assert gaol_boss_name(bosses, 46606, "zh_CN") == "猎犬骑士"


def test_detector_loads_gaol_bosses() -> None:
    detector = MapDetector(language="zh_CN", game_version="mmv_2_19")
    assert detector._gaol_bosses[(4660, 3)] == ("Stoneskin Lords", "石肤领主")
    assert detector.language == "zh_CN"


def test_pattern_bridge_roundtrip() -> None:
    bridge.stop()
    bridge._token = ""
    status = bridge.start(0)
    assert status.startswith("listening on")
    port = bridge.port()
    assert port is not None

    body = json.dumps(
        {
            "schema": 1,
            "pattern_id": 3318,
            "valid": True,
            "source": "kimi-log",
            "updated_at": 1,
            "extra": [
                {"key": "log_path", "value": "x"},
                {"key": "game.ring_paused", "value": "1"},
                {"key": "game.ring_pause_seconds", "value": "450"},
                {"key": "game.paused", "value": "0"},
            ],
        }
    )
    connection = http.client.HTTPConnection("127.0.0.1", port, timeout=2)
    connection.request(
        "POST",
        "/api/pattern",
        body,
        {"Content-Type": "application/json"},
    )
    response = connection.getresponse()
    assert response.status == 200
    response.read()

    connection.request("GET", "/api/pattern")
    response = connection.getresponse()
    assert response.status == 200
    payload = json.loads(response.read())
    assert payload["pattern_id"] == 3318
    assert payload["extra"][0]["key"] == "log_path"
    assert bridge.latest_pattern() == 3318
    assert bridge.latest_extra()["game.ring_paused"] == "1"
    assert bridge.game_state() == {
        "ring_paused": True,
        "ring_seconds": 450,
        "game_paused": False,
        "game_seconds": None,
    }

    connection.close()
    bridge.stop()
