# Gold VWAP EMA HTF — пресеты (Rust 1M search)

Стратегия: `gold_vwap_ema_htf`, движок `rust`.
Данные: `TVC:GOLD`, 30m, Pine Logs. Комиссия 0.05%.
Сессия обязана совпадать с live/Studio: `vwapOffsetHours=2`, `htfAnchorMinutes=60`
(иначе тот же конфиг даёт другие сделки и «лучший» превращается в убыточный).

| вариант | full net | сделок | PF | DD% | R² нед | +нед % | OOS net |
|---|---:|---:|---:|---:|---:|---:|---:|
| текущий дефолт | +14 045 | 38 | 2.33 | 4.3 | — | — | +1 886 |
| smooth linear | +15 990 | 29 | 3.83 | 2.5 | 0.921 | 81 | +5 849 |
| **smooth balanced** | **+18 139** | 39 | 2.83 | 3.5 | 0.825 | 74 | **+11 124** |
| smooth net | +19 614 | 35 | 2.76 | 5.7 | 0.772 | 63 | +13 083 |

Файлы:
- `gold_vwap_ema_htf_variants.json` — 4 варианта выше: полные `params` + `full`/`smooth`/`oos`/`oos_smooth`.
- `gold_full_rank.json` — baseline + top-30 по полному net из 1M random-grid.
- `gold_smooth.json` — 82 варианта с недельной статистикой (R², +нед %, worst).

Параметры в файлах — Rust-side (`htf_minutes`, `htf_shift` и т.д.).
Отчёт: `tradingbot/backtest/ui/static/gold_vwap_htf_{full_rank,smooth}_report.html`.
