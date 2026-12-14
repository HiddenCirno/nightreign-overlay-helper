# Kimi / MMV219 pattern source

## Where

The Kimi pack's `nrallinone.dll` writes per-run text logs under:

```text
<HajimiMod>/Launcher/App/Data/Runtime/Native/MMV219/*.txt
```

The plugin auto-detects this from its payload location; otherwise set
`log_dir` in `PatternBridge.ini`.

## What to parse

The log contains lines such as:

```text
pattern_id=3318
[SETUP_MAP #1] pattern_before=3318
```

The plugin:

1. reads the newest `.txt` by mtime;
2. takes the **last** valid `pattern_id=...`;
3. if absent, falls back to the last `pattern_before=...`;
4. treats `-1` as `valid=false`.

## Version compatibility

- Kimi 2.8.0 uses the same MMV 2.19 data the overlay labels "Kimi 2.8.1".
- Validation: 4,450 patterns × 7 active gaols, compared with
  `nrcombo_pattern_gaols.csv` and the overlay's `mmv_2_19` constructs:
  **0 mismatches** in tile, variation, grid and position.
- The pattern id space is the overlay's MAP id (0–5249); examples:
  105, 621, 2720, 3236, 3318, 4207.

If a future Kimi pack changes the log path or key, only `pattern.rs` /
`PatternBridge.ini` need updating; the bridge protocol stays the same.

## Pause state source

The "pause game" and "pause ring shrink" features belong to Kimi's
`DamageMeter` plugin, not `nrallinone`. DamageMeter writes the authoritative
state to:

```text
<HajimiMod>/Launcher/App/Data/Runtime/Native/DamageMeter/DamageMeter.log
```

Relevant lines:

```text
SHRINK_SHOWN on=1 ...     # ring pause started
SHRINK_HELD seconds=450 ... applied=1
SHRINK_SHOWN on=0 ...     # ring pause resumed
PAUSE_HOLD on=1 ...       # whole game pause started
PAUSE_HELD seconds=10 gf=1
PAUSE_HOLD on=0 ...       # whole game resumed
```

`pause.rs` reads the newest 1 MiB of this log and publishes the isolated
`/api/game` channel:

```json
{ "available": true, "ring_paused": true, "ring_seconds": 450,
  "game_paused": false, "game_seconds": null, "session": "24332@…" }
```

A `SESSION_START` line clears the previous session's pause state. The log is
refreshed every 10–30 s while paused, so tailing it is enough. No game memory
is read.
