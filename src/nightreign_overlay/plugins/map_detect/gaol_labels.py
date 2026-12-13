"""Active gaol boss names for the map overlay."""

from __future__ import annotations

import csv

from nightreign_overlay.plugins.map_detect.resources import get_data_path

GAOL_TILES = (4650, 4660, 4670, 4680)


def is_gaol_type(ctype: int) -> bool:
    return ctype // 10 in GAOL_TILES


def load_gaol_bosses(game_version: str) -> dict[tuple[int, int], tuple[str, str]]:
    path = get_data_path(f"csv/{game_version}/gaol_bosses.csv")
    bosses: dict[tuple[int, int], tuple[str, str]] = {}
    try:
        with open(path, encoding="utf-8-sig", newline="") as stream:
            for row in csv.DictReader(stream):
                try:
                    key = (int(row["tile"]), int(row["variation"]))
                except (KeyError, TypeError, ValueError):
                    continue
                bosses[key] = (row.get("boss_en", ""), row.get("boss_zh", ""))
    except OSError:
        return {}
    return bosses


def gaol_boss_name(
    bosses: dict[tuple[int, int], tuple[str, str]],
    ctype: int,
    language: str | None,
) -> str | None:
    pair = bosses.get((ctype // 10, ctype % 10))
    if not pair:
        return None
    english, chinese = pair
    if language and language.lower().startswith("zh"):
        return chinese or english or None
    return english or chinese or None
