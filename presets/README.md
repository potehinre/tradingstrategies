# Presets

Пресеты = только то, что в избранном Studio (`tradingbot/backtest/ui/static/favorites.json`).
Сырые дампы оптимизатора здесь не храним.

- `favorites.json` — консолидированный список: Brent HC (4), Gold VWAP HTF smooth (3), Silver Sweep (3).
  Все — Rust-движок (`engine: rust`), gold добавлен rust-движком.
- `silver_sweep_v1.json`, `silver_sweep_v2_a.json`, `silver_sweep_v2_b.json` — серебро с полными метриками.

Gold «full best» (`gold-vwap-htf-full-*`) не включаем по просьбе владельца.

## Silver Sweep Trend v2

Pine: `../pine/silv_sweep_trend_v2_a.pine`, `../pine/silv_sweep_trend_v2_b.pine`.
Рынок `TVC:SILVER`, 1h, комиссия 0.05%; период 2025-04-04..2026-12-12;
OOS 2026-10-16..2026-12-12; `qty=1000`, `initial_cash=100000`.

| пресет | full net | сделок | DD% | PF | Sharpe | R² нед | +нед % | OOS net | сен–дек |
|---|---:|---:|---:|---:|---:|---:|---:|---:|---:|
| `silver-sweep-v1` (исходная) | +96 519 | 230 | 11.3 | 1.88 | 2.41 | 0.928 | 60 | −852 | −1 220 |
| `silver-sweep-v2-a` (max net) | **+106 365** | 136 | **5.6** | 2.45 | 2.38 | 0.893 | 53 | +9 707 | +8 533 |
| `silver-sweep-v2-b` (smooth) | +95 737 | 154 | **5.6** | 2.12 | 2.08 | 0.904 | 58 | +4 624 | +5 037 |
