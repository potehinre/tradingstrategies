# Presets — проиндексированные результаты оптимизатора

- Серебро (`silver_sweep_*`, этот каталог) — Silver Sweep Trend v1/v2, см. ниже.
- `gold/` — Gold VWAP EMA HTF: см. `gold/README.md`.
- `brent/` — Brent Horn Catcher: см. `brent/README.md`.

---

# Silver Sweep Trend v2 — пресеты

Pine-версии: `../pine/silv_sweep_trend_v2_a.pine`, `../pine/silv_sweep_trend_v2_b.pine`.

- Рынок: `TVC:SILVER`, 1h, данные Pine Logs, комиссия 0.05%.
- Период: 2025-04-04..2026-12-12; OOS: 2026-10-16..2026-12-12.
- Прогон: `qty=1000`, `initial_cash=100000`.
- Rust id: `silv_sweep_trend_v2`; исходная — `silv_sweep_trend`.

| пресет | full net | сделок | DD% | PF | Sharpe | R² нед | +нед % | OOS net | сен–дек |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| `silver-sweep-v1` (исходная) | +96 519 | 230 | 11.3 | 1.88 | 2.41 | 0.928 | 60 | −852 | −1 220 |
| `silver-sweep-v2-a` (max net) | **+106 365** | 136 | **5.6** | 2.45 | 2.38 | 0.893 | 53 | +9 707 | +8 533 |
| `silver-sweep-v2-b` (smooth) | +95 737 | 154 | **5.6** | 2.12 | 2.08 | 0.904 | 58 | +4 624 | +5 037 |

`silver_sweep_v2_a.json` / `_b.json` — готовые параметры + метрики.
`silver_sweep_v1.json` — параметры исходной стратегии для сравнения.
`silver_sweep_v2_dd46.json` — 19 отобранных вариантов с DD 4–6%.
`silver_sweep_v2_smooth.json` — варианты с R² ≥ 0.70 и ≥55% прибыльных недель.
`silver_sweep_v2_full_rank.json` — top-300 по полному net из 1M random-grid.
