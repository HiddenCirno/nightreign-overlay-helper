# Data

`combo_to_boss.csv` — 17 rows:

```text
tile,variationId,boss
4650,2,Omen
...
```

Used by the overlay side to turn an active gaol `constructs.csv` type code into
a boss name:

```text
tile = type // 10
variationId = type % 10
```

Only label rows with `is_display == 1`. The overlay's runtime label table is
`src/nightreign_overlay/plugins/map_detect/data/csv/<version>/gaol_bosses.csv`;
this CSV documents the Kimi combo mapping used to generate it. The full gaol
table with locations, grids and positions remains in the NRTools repository at
`gaol-hint/data/nrcombo_pattern_gaols.csv`.
