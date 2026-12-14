# Overlay integration

This belongs in `HiddenCirno/nightreign-overlay-helper` (AGPL), not in this
plugin folder.

## 1. Pattern source

Add a source interface with three implementations:

```text
ManualPatternSource   # user selects MAP id
BridgePatternSource   # GET /api/pattern
VisionPatternSource   # existing screenshot recognition
```

Priority:

```text
manual > bridge > vision
```

The bridge is fresh if `valid=true` and `now - updated_at <= 10s`.

## 2. Gaol labels

For the selected `pattern_id`:

1. load `constructs.csv` rows with `MAP == pattern_id`;
2. keep `type in 46000..47000` and `is_display == 1`;
3. `tile = type // 10`, `variation = type % 10`;
4. map `(tile, variation)` via `combo_to_boss.csv` from this repo;
5. resolve `coord_index` in `positions.csv` (`picX`, `picY`);
6. draw the boss/location label next to the existing `prison.png` icon.

`is_display == 0` gaols are unused map constructs; do not label them.

Example for pattern 2720:

```text
4660/3 → Stoneskin Lords   (Northwest of Lake)
4660/6 → Bloodhound Knight (Highroad)
4670/1 → Godskin Apostle   (Northeast Tunnel Entrance)
4680/2 → Godskin Duo       (Mistwood)
```

## 3. Vision fallback

Keep the existing map detector unchanged. Vision is still needed to:

- locate the in-game map on screen;
- align `picX/picY` markers;
- fill in `pattern_id` if the bridge is unavailable.

It no longer needs to solve the pattern as the primary path.

## 4. Bridge server

A minimal server (Python, `http.server` or aiohttp) needs:

```text
POST /api/pattern  -> replace latest JSON
GET  /api/pattern  -> return latest JSON
```

Bind `127.0.0.1`; optional `X-Bridge-Token` check; start it when the overlay
starts.
