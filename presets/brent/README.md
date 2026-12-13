# Brent Horn Catcher (`brent_hc_v2`) — намайненное

Данные: Brent 15m (TVC / MOEX). Это walk-forward и grid-search артефакты
оптимизатора, а не единый full-period конфиг. В `best` лежат `params` +
`train`/`oos`/`foldNets`.

- `opt_v2_tv.json`, `opt_v2_tv_b.json` — TV фид, walk-forward.
- `opt_v2_moex.json`, `opt_v2_moex_b.json`, `opt_v2_moex_final.json` — MOEX, walk-forward (`_final` — итоговый прогон).
- `horncatcher_search.json` — grid/random search: `best`, `default`, `points`, `filters`.
- `horncatcher_wf.json` — walk-forward: `best`, `default`, `folds`, `full`, `holdout`.

Правила выбора (AGENTS): `stop≤800`, `hold≤36h` (144 бара), `stop_pips=0`,
`max_stop_pips=800`; рейтинг по полному net, ≥20 сделок. Не отбирать по
validation-only/OOS.
