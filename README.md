# tradingstrategies

Стратегии в двух видах: Pine (TradingView) и Python-порты для локального
бэктестера из репозитория `tradingbot` (`backtest/`).

## Pine (`pine/`)

| файл | что это | ТФ / актив |
|---|---|---|
| `brent_horn_catcher_washout_v5.4.pine` | рабочая версия BB Horn Catcher: v5.3 + фильтры тренда и режима волатильности, тайм-стоп, пауза после серии убытков | 15m, Brent |
| `bot_brent_horn_catcher_washout.pine` | копия для бота (алерты + webhook) | 15m, Brent |
| `brent_horn_catcher_washout_v5.3.pine` | исходная версия (эталон, с ней сверяется порт) | 15m, Brent |
| `brent_horn_catcher_v4.pine`, `brent_hc_washout53.txt`, `brent_horn_catcher_v4.txt` | архив ранних версий | 15m, Brent |
| `brent_ma_cross.pine`, `bot_brent_ma_cross.pine` | трендовая кросс-стратегия | 15m, Brent |
| `gold_vwap_trend.pine`, `gold_vwap_trend_ema_htf.pine`, `bot_gold_vwap_trend.pine` | VWAP-тренд по золоту (с HTF/ER) | 30m, Gold |
| `silver_*`, `bot_silver_*`, `silv_sweep_trend.pine` | серебро: FVG, sweep, MA momentum, candle probe | 30m, Silver |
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

## Текущие дефолты Brent (v5.4, вариант B)

`stop 700`, `stop_atr_mult 0`, `max_hold_bars 120` (30 часов), `washout 3`,
`memory 10`, `near_band 4`, `ER 0.5`, `ADX 22`, `range 2.6`, пауза после
2 убытков в день, риск 1% на сделку.
