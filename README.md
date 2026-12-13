# tradingstrategies

Стратегии в двух видах: Pine (TradingView) и Python-порты для локального
бэктестера из репозитория `tradingbot` (`backtest/`).

## Pine (`pine/`)

| файл | что это | ТФ / актив |
|---|---|---|
| `brent_horn_catcher_washout_v5.4.pine` | рабочая версия BB Horn Catcher: v5.3 + фильтры тренда и режима волатильности, тайм-стоп, пауза после серии убытков | 15m, Brent |
| `bot_brent_horn_catcher_washout.pine` | копия для бота (алерты + webhook) | 15m, Brent |
| `brent_horn_catcher_washout_v5.3.pine` | исходная версия (эталон, с ней сверяется порт) | 15m, Brent |
| `brent_horn_catcher_v4.pine` | архивная версия v4 | 15m, Brent |
| `brent_ma_cross.pine`, `bot_brent_ma_cross.pine` | трендовая кросс-стратегия | 15m, Brent |
| `gold_vwap_trend.pine`, `gold_vwap_trend_ema_htf.pine`, `bot_gold_vwap_trend.pine` | VWAP-тренд по золоту (с HTF/ER) | 30m, Gold |
| `silver_*`, `bot_silver_*` | серебро: FVG, sweep, MA momentum, candle probe | 30m, Silver |
| `bot_gold_vwap_trend_htf_smooth_balanced.pine` | gold HTF+ER с пресетом smooth balanced, алерты бота (id `bot_gold_vwap_trend_htf_smooth_balanced`) | 30m, Gold |
| `bot_silv_sweep_trend_v2_b.pine` | Silver Sweep v2 B (smooth) + алерты бота (id `bot_silv_sweep_trend_v2`) | 1h, Silver |
| `bot_silver_fvg_trend_continuation_ultrasearch.pine` | FVG с пресетом ultrasearch best, алерты бота (id `bot_silver_fvg_trend_continuation_ultrasearch`) | 30m, Silver |
| `smoke_corner_cases.pine` | смоук-тест угловых случаев движка | — |

## Python (`python/`)

| файл | что это |
|---|---|
| `brent_hc_washout.py` | порт v5.3 (эталон для сверки с TV, без новых фильтров) |
| `brent_hc_washout_v2.py` | настраиваемая копия: тренд, ATR-режим, DI, «нож», тайм-стоп, серия убытков, адаптивный стоп |
| `vwap_base.py`, `gold_vwap_trend.py`, `gold_vwap_ema_htf.py` | VWAP-стратегии по золоту |
| `manifest.py` | каталог стратегий для бэктестера (id, подписи, параметры) |
| `example_manifest.py` | пример плагина |

Порты рассчитаны на движок `tradingbot/backtest`: заливка по open следующего
бара, интрабар-стоп по цене стопа, реверс на противоположном сигнале,
риск-сайзинг `qty = equity * risk% / стоп`.

## Пресеты Brent (v5.4)

Файл Pine содержит дефолты под фид TradingView; для MOEX значения другие.
Оба набора — в `presets/brent_presets.json`; бэктестер берёт их оттуда (`--preset tv|moex`).

| параметр | TV (дефолт в .pine) | MOEX |
|---|---|---|
| `stop_pips` | 700 | 900 |
| `Stop in ATR` | 0 | 5 |
| `Max bars in trade` | 120 | 240 |
| `Washout lookback` | 3 | 3 |
| `Extreme memory` | 10 | 8 |
| `Near BB zone %` | 4 | 4 |
| `Min Efficiency Ratio` | 0.5 | 0.5 |
| `Min ADX` | 22 | 20 |
| `Min recent range (ATR)` | 2.6 | 2.25 |

Общее: риск 1% на сделку, пауза после 2 убытков в день, фильтры тренда и
режима волатильности включены, `washout 2.2/1.4`.

Результаты при риске 1%: TV — 56 сделок, +31.8%, PF 2.58, DD 5.4%;
MOEX — 98 сделок, +28.1%, PF 2.16, DD 3.9%.

## Silver Sweep Trend v2 (Rust + Pine)

| файл | что это |
|---|---|
| `pine/silv_sweep_trend_v2_a.pine` | v2 A: max net, DD 5.6% |
| `pine/silv_sweep_trend_v2_b.pine` | v2 B: smooth, DD 5.6% |

Параметры и результаты: `presets/README.md`. Rust id: `silv_sweep_trend_v2`; исходная — `silv_sweep_trend`.

## Presets (Studio favorites)

Пресеты = только избранное Studio (`tradingbot/backtest/ui/static/favorites.json`).
Консолидированный список: `presets/favorites.json` (Brent HC, Gold VWAP HTF smooth,
Silver Sweep; всё на Rust-движке). Серебро с метриками — `presets/silver_sweep_v*.json`.
Gold «full best» не включаем.

## Rust (`rust/`)

`rust/strategies/` — библиотека Rust-портов стратегий (`brent_hc_v2`,
`gold_vwap_ema_htf`, `silv_sweep_trend`, `silv_sweep_trend_v2`, `silv_fvg_trend`). Реализаций
бинаря здесь нет: CLI `optimize` — хост в `tradingbot/rust_proto/optimizer`,
который подключает этот крейт path-зависимостью. Движок
(`strategy-core` / `strategy-optimizer`) — в `tradingbot/backtest/rust/crates`.
