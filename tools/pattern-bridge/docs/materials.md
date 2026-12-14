# Materials and validation

## Inputs

- Kimi `nrallinone` MMV219 log:
  `Runtime/Native/MMV219/*.txt` — current `pattern_id`.
- `gaol-hint/data/nrcombo_pattern_gaols.csv` — 27,100 rows / 4,450 patterns,
  active gaol location, boss, grid and local position.
- `data/combo_to_boss.csv` — 17 `(tile, variationId) → boss` entries.
- Overlay helper `data/csv/mmv_2_19/constructs.csv`, `positions.csv` —
  `MAP`, `type`, `is_display`, `coord_index`, `picX/picY`.

## Validation performed

- 4,450 patterns, active gaols (`is_display=1`, type 46000..47000) compared
  against overlay `mmv_2_19` constructs and `nrcombo_pattern_gaols.csv`:
  - patterns common: 4,450
  - overlay-only: 0
  - table-only: 0
  - mismatches in tile/variation/grid/position: 0
- Kimi 2.8.0 vs the overlay's "Kimi 2.8.1" label: same MMV 2.19 data.
- Pattern ids match the overlay MAP ids for sampled runs:
  105, 621, 2720, 3236, 3318, 4207.

## Not used

The Active-container / ActionButtonRegionSystem memory probe is archived in
`gaol-hint` but is not part of this bridge. The bridge deliberately uses the
already-exposed Kimi log instead of reverse-engineering the action button
table.

## References

- `fromsoftware-rs` Nightreign `param.rs`:
  `ACTIONBUTTON_PARAM_ST` (`category`, `text_id`) for the param-side evidence.
- EldenringVR `action_button_update.h` / `pass2_interact.cpp`:
  ER-only structural analysis of the 15-slot region table; useful if the
  Active-container path is ever revisited, but not required here.
- `nightreign-overlay-helper` v1.1.0 `main`: MMV-2.19 map data and POI
  recognition.
