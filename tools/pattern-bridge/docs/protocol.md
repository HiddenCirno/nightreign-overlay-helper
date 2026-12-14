# Bridge protocol

The overlay tool starts one local HTTP bridge with two **isolated** state
channels. The plugin is a client.

## Endpoints

```http
POST /api/pattern      # map pattern, change + 5 s keepalive
GET  /api/pattern
POST /api/game         # pause state, 1 s
GET  /api/game
```

Default address:

```text
http://127.0.0.1:38999
```

Bind loopback only. `X-Bridge-Token` is optional; when configured, the plugin
sends it and the bridge should reject requests with a different value.

The two channels must keep separate stores, timestamps and freshness rules.
A `/api/game` packet never carries or overwrites `pattern_id`; a
`/api/pattern` keepalive never overwrites pause state.

## `/api/pattern`

```json
{
  "schema": 1,
  "pattern_id": 3318,
  "valid": true,
  "source": "kimi-log",
  "updated_at": 1797169904,
  "extra": [
    { "key": "log_path", "value": "…/MMV219/0987.txt" },
    { "key": "pattern_before", "value": "3318" }
  ]
}
```

| field | type | meaning |
|---|---|---|
| `schema` | int | protocol schema; currently `1` |
| `pattern_id` | int | last valid `pattern_id`; `-1` means none |
| `valid` | bool | `pattern_id >= 0` (or manual override) |
| `source` | string | `kimi-log`, `manual`, or `none` |
| `updated_at` | int | Unix seconds |
| `extra` | array | extensible `{key,value}` pairs; unknown keys are ignored |

Pattern channel freshness: ~10 s. Stale/invalid data falls back to vision or
manual map selection.

## `/api/game`

Kimi's DamageMeter plugin owns the "pause game" / "pause ring shrink"
features and writes their state to
`Runtime/Native/DamageMeter/DamageMeter.log`. The bridge parses that log; it
does not read game memory. This channel is independent of the map pattern.

```json
{
  "schema": 1,
  "available": true,
  "source": "damage-meter-log",
  "ring_paused": true,
  "ring_seconds": 450,
  "game_paused": false,
  "game_seconds": null,
  "session": "24332@2026-12-14T11:55:05",
  "log_path": "…/DamageMeter/DamageMeter.log",
  "updated_at": 1797220206
}
```

| field | type | meaning |
|---|---|---|
| `available` | bool | `false` when the log is missing/unreadable |
| `ring_paused` | bool/null | ring shrink and night timer paused |
| `ring_seconds` | int/null | seconds the current ring pause has been held |
| `game_paused` | bool/null | whole game paused for the party |
| `game_seconds` | int/null | seconds the current game pause has been held |
| `session` | string/null | current DamageMeter `SESSION_START` identity |
| `log_path` | string/null | source log |
| `updated_at` | int | Unix seconds |

Rules:

- `null` means "unknown"; never treat it as `false`.
- Duration fields are present only while the matching pause is active.
- `SESSION_START` clears the previous session's pause state.
- The overlay freezes its countdown when
  `game_paused == true || ring_paused == true`.
- Game-pause freshness should be 2–3 s. If it goes stale, the overlay must
  mark pause state unknown instead of assuming the game resumed.
- `ring_seconds` / `game_seconds` are for display and initial alignment, not
  for per-second countdown correction.

The plugin sends this channel every `game_poll_ms` (default 1000 ms), so a
2–3 s freshness window tolerates a couple of missed packets.

## Freshness summary

| channel | update | freshness | fallback |
|---|---|---|---|
| `/api/pattern` | change + 5 s | ~10 s | vision / manual |
| `/api/game` | 1 s | 2–3 s | unknown, no pause gating |

## Source priority (overlay map)

```text
manual > bridge pattern > vision
```

- bridge fresh and `valid=true` → use it;
- bridge stale/invalid/disconnected → existing screenshot recognition;
- vision fails → manual map selection.

If bridge and vision disagree, log both but prefer the bridge, because it is
the actual Kimi pattern record. Pause state never participates in this
priority.
