# Система `prod-combo-ma-profit`

Комбо из 4 рабочих ног + Brent MA Trend (max profit). JSON для импорта в
`/admin` бота (`app/services/systems.py`): `system.json`.

| файл | нога бота | ТФ / актив |
|---|---|---|
| `bot_silv_sweep_trend.pine` | `bot_silv_sweep_trend` | 1h, TVC:SILVER |
| `bot_brent_horn_catcher_washout.pine` | `bot_brent_horn_catcher_washout` | 15m, BRENT |
| `bot_gold_vwap_trend_ema_htf.pine` | `bot_gold_vwap_trend_ema_htf` | 30m, TVC:GOLD |
| `bot_silver_fvg_trend_continuation.pine` | `bot_silver_fvg_trend_continuation` | 30m, TVC:SILVER |
| `bot_brent_ma_trend.pine` | `bot_brent_ma_trend` | 15m, BRENT |

Параметры Pine приведены к пресету `prod-combo-ma-profit` из
`presets/system_presets.json`, в алертах прописан id ноги бота.

**Внимание:** в live две стратегии на одном тикере Brent
(`bot_brent_horn_catcher_washout` и `bot_brent_ma_trend`) конфликтуют:
бот держит одну позицию на тикер.

Откат: импортировать `../prod-current/system.json` и нажать
«Активировать / откатить» в `/admin`.
