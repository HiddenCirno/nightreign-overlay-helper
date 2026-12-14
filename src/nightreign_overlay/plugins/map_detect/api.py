"""Public map recognition and bridge pause state for optional consumers."""

from __future__ import annotations

from dataclasses import dataclass


class MapRecognitionApi:
    """Read readiness without depending on map detector or overlay internals."""

    def ready(self) -> bool:
        raise NotImplementedError


@dataclass(frozen=True)
class GamePauseState:
    """Snapshot of the bridge ``/api/game`` channel."""

    ring_paused: bool | None
    ring_seconds: int | None
    game_paused: bool | None
    game_seconds: int | None
    session: str | None

    @property
    def frozen(self) -> bool:
        return bool(self.game_paused or self.ring_paused)


class PauseStateApi:
    """Latest fresh pause state, or ``None`` when the bridge is unavailable."""

    def pause_state(self) -> GamePauseState | None:
        raise NotImplementedError
