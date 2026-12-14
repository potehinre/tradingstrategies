"""Local private strategy manifest (not committed)."""

from __future__ import annotations

from dataclasses import replace

from brent_hc_washout import BrentHornCatcher
from brent_hc_washout_v2 import BrentHornCatcherV2
from gold_vwap_ema_htf import GoldVwapEmaHtf
from gold_vwap_trend import GoldVwapTrend
from backtest.strategy import ParamSpec, StrategySpec

_VWAP_PARAMS = (
    ParamSpec("slope_bars", "Окно наклона VWAP", "int", 8, 1, 200, 1),
    ParamSpec("slope_threshold", "Порог наклона", "float", 3.9, 0.0, 100.0, 0.1),
    ParamSpec("pullback_bars", "Окно отката", "int", 4, 1, 100, 1),
    ParamSpec("pullback_pct", "Откат к VWAP, %", "float", 0.5, 0.0, 10.0, 0.1),
    ParamSpec("atr_length", "ATR, баров", "int", 14, 1, 200, 1),
    ParamSpec("atr_multiplier", "ATR-множитель стопа", "float", 2.5, 0.1, 20.0, 0.1),
)

STRATEGIES: list[StrategySpec] = [
    StrategySpec(
        id="gold_vwap_trend",
        label="VWAP Trend",
        cls=GoldVwapTrend,
        params=_VWAP_PARAMS,
    ),
    StrategySpec(
        id="gold_vwap_ema_htf",
        label="VWAP Trend + HTF + ER",
        cls=GoldVwapEmaHtf,
        params=(
            *_VWAP_PARAMS,
            ParamSpec("use_htf_filter", "Фильтр старшего ТФ", "bool", True),
            ParamSpec("htf_minutes", "Старший ТФ, минут", "int", 240, 1, 1440, 1),
            ParamSpec("htf_ema_length", "EMA старшего ТФ", "int", 50, 1, 200, 1),
            ParamSpec("htf_shift", "Сдвиг старшего ТФ, баров", "int", 0, 0, 10, 1),
            ParamSpec("use_er_filter", "Фильтр Efficiency Ratio", "bool", True),
            ParamSpec("er_length", "Окно ER", "int", 10, 1, 200, 1),
            ParamSpec("min_er", "Минимальный ER", "float", 0.4, 0.0, 1.0, 0.05),
        ),
        supports_htf_anchor=True,
        default_vwap_offset_hours=2,
        default_htf_anchor_minutes=60,
    ),
]

_BRENT_PARAMS = (
    ParamSpec("bb_len", "BB период", "int", 20, 2, 100, 1),
    ParamSpec("bb_mult", "BB множитель", "float", 2.0, 0.5, 5.0, 0.1),
    ParamSpec("memory_bars", "Память экстремума", "int", 15, 1, 15, 1),
    ParamSpec("near_band_pct", "Близость к полосе, %", "float", 3.0, 0.0, 100.0, 1.0),
    ParamSpec("min_wave_atr", "Мин. волна (ATR)", "float", 1.6, 0.1, 10.0, 0.1),
    ParamSpec("min_recent_range_atr", "Мин. диапазон (ATR)", "float", 2.6, 0.1, 10.0, 0.1),
    ParamSpec("adx_threshold", "Мин. ADX", "float", 22.0, 0.0, 60.0, 1.0),
    ParamSpec("reversal_body_atr", "Тело разворота / ATR", "float", 0.10, 0.0, 2.0, 0.05),
    ParamSpec("atr_len", "ATR период", "int", 14, 2, 100, 1),
    ParamSpec("vol_period", "Средний объём", "int", 19, 2, 100, 1),
    ParamSpec("vol_mult", "Множитель объёма", "float", 1.2, 0.1, 5.0, 0.1),
    ParamSpec("basis_slope_len", "Наклон basis", "int", 3, 1, 10, 1),
    ParamSpec("er_len", "ER период", "int", 5, 3, 50, 1),
    ParamSpec("min_er", "Мин. ER", "float", 0.65, 0.0, 1.0, 0.05),
    ParamSpec("use_regime_filter", "Фильтр режима (мастер)", "bool", True),
    ParamSpec("washout_bars", "Washout баров", "int", 3, 2, 5, 1),
    ParamSpec("washout_min_drop_atr", "Washout пролив (ATR)", "float", 2.2, 1.0, 10.0, 0.1),
    ParamSpec("washout_vol_mult", "Washout объём", "float", 1.4, 1.0, 5.0, 0.1),
    ParamSpec("stop_pips", "Стоп / трейл, пункты", "float", 700.0, 0.0, 5000.0, 1.0),
    ParamSpec("pip_size", "Размер пункта (0 = тик)", "float", 0.0, 0.0, 1.0, 0.0001),
    ParamSpec("mintick", "Мин. шаг цены", "float", 0.001, 0.00001, 1.0, 0.001),
)

STRATEGIES.append(
    StrategySpec(
        id="brent_hc",
        label="Brent Horn Catcher v5.3",
        cls=BrentHornCatcher,
        params=_BRENT_PARAMS,
    )
)

STRATEGIES.append(
    StrategySpec(
        id="brent_hc_v2",
        label="Brent Horn Catcher v5.3 + фильтры",
        cls=BrentHornCatcherV2,
        params=(
            *(
                replace(
                    param,
                    default={
                        "stop_pips": 700.0,
                        "min_er": 0.5,
                        "washout_bars": 3,
                        "memory_bars": 10,
                        "near_band_pct": 4.0,
                        "min_recent_range_atr": 2.6,
                        "adx_threshold": 22.0,
                    }[param.name],
                )
                if param.name
                in {
                    "stop_pips",
                    "min_er",
                    "washout_bars",
                    "memory_bars",
                    "near_band_pct",
                    "min_recent_range_atr",
                    "adx_threshold",
                }
                else param
                for param in _BRENT_PARAMS
            ),
            ParamSpec("use_trend_filter", "Фильтр тренда", "bool", True),
            ParamSpec("trend_len", "Окно тренда, баров", "int", 96, 24, 500, 12),
            ParamSpec("trend_buffer_atr", "Запас к тренду (ATR)", "float", 1.0, 0.0, 5.0, 0.25),
            ParamSpec("use_di_filter", "Фильтр DI", "bool", False),
            ParamSpec("di_spread_min", "Мин. разрыв DI", "float", 0.0, 0.0, 20.0, 1.0),
            ParamSpec("use_vol_regime", "Фильтр волатильности", "bool", True),
            ParamSpec("vol_regime_len", "Окно ATR-режима", "int", 96, 24, 500, 12),
            ParamSpec("min_atr_ratio", "Мин. ATR / средний", "float", 0.6, 0.0, 2.0, 0.05),
            ParamSpec("stop_atr_mult", "Стоп в ATR (0 = off)", "float", 0.0, 0.0, 10.0, 0.5),
            ParamSpec("max_hold_bars", "Макс. удержание, баров", "int", 120, 0, 960, 12),
            ParamSpec("cooldown_bars", "Пауза после убытка, баров", "int", 0, 0, 96, 1),
            ParamSpec("max_streak_losses", "Стоп после N убытков в день", "int", 2, 0, 10, 1),
            ParamSpec("adx_rising_bars", "Требовать рост ADX, баров", "int", 0, 0, 12, 1),
            ParamSpec("trend_slope_bars", "Наклон тренда, баров", "int", 0, 0, 96, 1),
            ParamSpec("knife_bars", "Окно ножа, баров", "int", 10, 2, 96, 1),
            ParamSpec("knife_atr", "Блок ножа (ATR, 0 = off)", "float", 0.0, 0.0, 10.0, 0.5),
        ),
    )
)


class SilverRustOnly:
    """Placeholder for Rust-only silver strategies."""

    name = "silver_rust_only"

    def __init__(self, *_args: object, **kwargs: object) -> None:
        """Accept engine parameters; the Python engine is not supported."""
        self.params = dict(kwargs)

    def prepare(self, _bars: object) -> None:
        """Raise; these silver strategies run only in the Rust engine."""
        raise RuntimeError("эта серебряная стратегия доступна только в Rust-движке")

    def on_bar(self, _ctx: object, _bar: object) -> None:
        """Raise; these silver strategies run only in the Rust engine."""
        raise RuntimeError("эта серебряная стратегия доступна только в Rust-движке")

    def plot(self) -> dict[str, list[float | None]]:
        """Return no extra series."""
        return {}


_SILVER_V2_PARAMS = (
    ParamSpec("adx_length", "ADX период", "int", 14, 1, 200, 1),
    ParamSpec("adx_trend_enter", "ADX вход в тренд", "float", 21.0, 0.0, 100.0, 0.5),
    ParamSpec("adx_trend_exit", "ADX выход из тренда", "float", 17.0, 0.0, 100.0, 0.5),
    ParamSpec("obv_sma_length", "OBV SMA период", "int", 74, 1, 400, 1),
    ParamSpec("use_ema_filter", "Фильтр EMA", "bool", False),
    ParamSpec("ema_length", "EMA период", "int", 50, 1, 400, 1),
    ParamSpec("atr_length", "ATR период", "int", 14, 1, 200, 1),
    ParamSpec("use_trend_mode", "Трендовый режим", "bool", True),
    ParamSpec("trend_sl_atr_mult", "Trend SL (ATR)", "float", 2.0, 0.1, 20.0, 0.1),
    ParamSpec("trend_tp_rr", "Trend TP (R/R)", "float", 4.5, 0.1, 30.0, 0.1),
    ParamSpec("trend_adx_rising", "Требовать рост ADX", "bool", False),
    ParamSpec("min_di_spread", "Мин. разрыв DI", "float", 10.0, 0.0, 50.0, 0.5),
    ParamSpec("use_range_mode", "Боковой режим", "bool", True),
    ParamSpec("pivot_left", "Pivot Left", "int", 14, 1, 200, 1),
    ParamSpec("pivot_right", "Pivot Right", "int", 3, 1, 100, 1),
    ParamSpec("use_sweep_confirm", "Подтверждение свипа", "bool", True),
    ParamSpec("min_sweep_atr", "Мин. дистанция свипа (ATR)", "float", 0.0, 0.0, 20.0, 0.1),
    ParamSpec(
        "max_sweep_atr", "Макс. дистанция свипа (ATR, 0 = off)", "float", 0.0, 0.0, 20.0, 0.1
    ),
    ParamSpec("range_sl_atr_mult", "Range SL (ATR)", "float", 1.5, 0.1, 20.0, 0.1),
    ParamSpec("range_tp_atr_mult", "Range TP (ATR, 0 = off)", "float", 4.0, 0.0, 30.0, 0.1),
    ParamSpec("range_trail_start_atr", "Range trail start (ATR)", "float", 0.0, 0.0, 30.0, 0.1),
    ParamSpec("range_trail_atr_mult", "Range trail (ATR)", "float", 0.0, 0.0, 30.0, 0.1),
    ParamSpec(
        "breakeven_trigger_r", "Breakeven trigger (R, 0 = off)", "float", 0.0, 0.0, 10.0, 0.1
    ),
    ParamSpec(
        "trend_trail_start_r", "Trend trail start (R, 0 = off)", "float", 0.0, 0.0, 10.0, 0.1
    ),
    ParamSpec("trend_trail_atr_mult", "Trend trail (ATR)", "float", 0.0, 0.0, 30.0, 0.1),
    ParamSpec("max_hold_bars", "Макс. удержание, баров (0 = off)", "int", 0, 0, 1000, 1),
    ParamSpec("max_hold_min_mfe_r", "Time stop только при MFE < (R)", "float", 1.0, 0.0, 10.0, 0.1),
    ParamSpec("cooldown_bars", "Пауза после убытка/разворота", "int", 0, 0, 200, 1),
    ParamSpec("min_atr_pct", "Мин. ATR / цена", "float", 0.0, 0.0, 0.05, 0.0005),
    ParamSpec("allow_reverse", "Разрешить разворот", "bool", True),
)

_SILVER_V1_PARAMS = (
    ParamSpec("adx_length", "ADX период", "int", 14, 1, 200, 1),
    ParamSpec("adx_threshold", "ADX порог", "float", 19.0, 0.0, 100.0, 0.5),
    ParamSpec("obv_sma_length", "OBV SMA период", "int", 74, 1, 400, 1),
    ParamSpec("use_ema_filter", "Фильтр EMA", "bool", False),
    ParamSpec("ema_length", "EMA период", "int", 50, 1, 400, 1),
    ParamSpec("atr_length", "ATR период", "int", 14, 1, 200, 1),
    ParamSpec("use_trend_mode", "Трендовый режим", "bool", True),
    ParamSpec("trend_sl_atr_mult", "Trend SL (ATR)", "float", 2.0, 0.1, 20.0, 0.1),
    ParamSpec("trend_tp_rr", "Trend TP (R/R)", "float", 4.5, 0.1, 30.0, 0.1),
    ParamSpec("use_range_mode", "Боковой режим", "bool", True),
    ParamSpec("pivot_left", "Pivot Left", "int", 14, 1, 200, 1),
    ParamSpec("pivot_right", "Pivot Right", "int", 3, 1, 100, 1),
    ParamSpec("use_sweep_confirm", "Подтверждение свипа", "bool", True),
    ParamSpec("range_sl_atr_mult", "Range SL (ATR)", "float", 1.5, 0.1, 20.0, 0.1),
    ParamSpec("range_tp_atr_mult", "Range TP (ATR)", "float", 4.0, 0.0, 30.0, 0.1),
    ParamSpec("range_trail_atr_mult", "Range trail (ATR)", "float", 4.0, 0.0, 30.0, 0.1),
)

STRATEGIES.append(
    StrategySpec(
        id="silv_sweep_trend",
        label="Silver Sweep Trend (original)",
        cls=SilverRustOnly,
        params=_SILVER_V1_PARAMS,
        rust_only=True,
    )
)

STRATEGIES.append(
    StrategySpec(
        id="silv_sweep_trend_v2",
        label="Silver Sweep Trend v2",
        cls=SilverRustOnly,
        params=_SILVER_V2_PARAMS,
        rust_only=True,
    )
)

_SILVER_FVG_PARAMS = (
    ParamSpec("threshold_pct", "FVG порог, %", "float", 0.05, 0.0, 5.0, 0.05),
    ParamSpec("auto_threshold", "Авто-порог FVG", "bool", False),
    ParamSpec("req_stream", "Требовать пролив", "bool", True),
    ParamSpec("stream_bars", "Свечей в проливе", "int", 2, 2, 10, 1),
    ParamSpec("stream_min_atr", "Мин. пролив (ATR)", "float", 1.0, 1.0, 10.0, 0.5),
    ParamSpec("req_volume", "Повышенный объём", "bool", True),
    ParamSpec("volume_mult", "Объём > N × SMA", "float", 1.3, 1.0, 10.0, 0.1),
    ParamSpec("use_trend_filter", "Фильтр тренда (EMA)", "bool", True),
    ParamSpec("trend_ema_len", "EMA тренда", "int", 200, 50, 500, 10),
    ParamSpec("ema_slope_bars", "Баров для наклона EMA", "int", 5, 2, 20, 1),
    ParamSpec("ema_slope_min", "Мин. наклон EMA, %", "float", 0.1, 0.0, 5.0, 0.1),
    ParamSpec("min_bars_after_fvg", "Мин. баров до ретеста", "int", 2, 1, 20, 1),
    ParamSpec("max_age_bars", "Макс. возраст FVG", "int", 60, 5, 300, 5),
    ParamSpec("one_trade_per_fvg", "Одна сделка на FVG", "bool", True),
    ParamSpec("confirm_mode", "Подтверждение (0/1/2)", "int", 1, 0, 2, 1),
    ParamSpec("sl_buffer_atr", "Буфер стопа (ATR)", "float", 0.5, 0.0, 10.0, 0.5),
    ParamSpec("tp_rr", "Тейк-профит (R:R)", "float", 3.0, 0.0, 20.0, 0.5),
    ParamSpec("use_trailing", "Трейлинг стоп", "bool", True),
    ParamSpec("trail_atr_mult", "Трейл от экстремума (ATR)", "float", 2.0, 0.5, 20.0, 0.5),
    ParamSpec("trail_start_r", "Активация трейла (R)", "float", 1.0, 0.5, 10.0, 0.5),
    ParamSpec("atr_len", "ATR период", "int", 14, 2, 100, 1),
    ParamSpec("vol_period", "Объём SMA период", "int", 20, 2, 100, 1),
)

STRATEGIES.append(
    StrategySpec(
        id="silv_fvg_trend",
        label="Silver FVG Trend Continuation",
        cls=SilverRustOnly,
        params=_SILVER_FVG_PARAMS,
        rust_only=True,
    )
)


class BrentMaCrossRustOnly:
    """Placeholder for the Rust-only Brent MA crossover strategy."""

    name = "brent_ma_cross_rust_only"

    def __init__(self, *_args: object, **kwargs: object) -> None:
        """Accept engine parameters; the Python engine is not supported."""
        self.params = dict(kwargs)

    def prepare(self, _bars: object) -> None:
        """Raise; this strategy runs only in the Rust engine."""
        raise RuntimeError("эта стратегия доступна только в Rust-движке")

    def on_bar(self, _ctx: object, _bar: object) -> None:
        """Raise; this strategy runs only in the Rust engine."""
        raise RuntimeError("эта стратегия доступна только в Rust-движке")

    def plot(self) -> dict[str, list[float | None]]:
        """Return no extra series."""
        return {}


_BRENT_MA_CROSS_PARAMS = (
    ParamSpec("ma_type", "Тип MA (0 SMA, 1 EMA, 2 HMA)", "int", 1, 0, 2, 1),
    ParamSpec("ma_fast_length", "Быстрая MA", "int", 13, 1, 200, 1),
    ParamSpec("ma_slow_length", "Медленная MA", "int", 21, 1, 200, 1),
    ParamSpec("use_trend_filter", "Фильтр тренда (3-я MA)", "bool", True),
    ParamSpec("ma_trend_length", "Трендовая MA", "int", 40, 1, 400, 1),
    ParamSpec("use_chop_filter", "Фильтр CHOP", "bool", True),
    ParamSpec("chop_length", "Длина CHOP", "int", 11, 2, 100, 1),
    ParamSpec("chop_threshold", "Порог CHOP", "float", 51.0, 0.0, 100.0, 1.0),
    ParamSpec("use_slope_filter", "Фильтр наклона MA", "bool", False),
    ParamSpec("slope_lookback", "Окно наклона", "int", 5, 1, 100, 1),
    ParamSpec("slope_threshold", "Порог наклона, %", "float", 0.05, 0.0, 5.0, 0.01),
    ParamSpec("atr_length", "ATR период", "int", 3, 1, 100, 1),
    ParamSpec("sl_atr_multiplier", "Стоп (ATR)", "float", 2.6, 0.1, 20.0, 0.1),
    ParamSpec("rr_ratio", "R:R тейк-профита", "float", 3.0, 0.0, 20.0, 0.1),
    ParamSpec("use_trailing_stop", "ATR трейлинг", "bool", False),
    ParamSpec("trail_atr_multiplier", "Трейл (ATR)", "float", 1.5, 0.1, 20.0, 0.1),
    ParamSpec("use_kishka_filter", "Фильтр Kishka", "bool", True),
    ParamSpec("kishka_lookback", "Kishka lookback", "int", 25, 5, 200, 1),
    ParamSpec("kishka_min_crosses", "Kishka мин. пересечений", "float", 2.0, 1.0, 20.0, 1.0),
    ParamSpec("kishka_max_range", "Kishka макс. диапазон", "float", 2.8, 0.1, 100.0, 0.1),
    ParamSpec("kishka_max_drift", "Kishka макс. дрейф", "float", 0.5, 0.05, 50.0, 0.05),
    ParamSpec("kishka_release_range", "Kishka диапазон выхода", "float", 2.5, 0.1, 100.0, 0.1),
    ParamSpec("kishka_release_drift", "Kishka дрейф выхода", "float", 0.75, 0.05, 50.0, 0.05),
    ParamSpec("kishka_release_bars", "Kishka баров выхода", "int", 3, 1, 20, 1),
    ParamSpec("allow_longs", "Разрешить лонги", "bool", True),
    ParamSpec("allow_shorts", "Разрешить шорты", "bool", True),
    ParamSpec("max_hold_bars", "Макс. удержание, баров", "int", 0, 0, 2000, 1),
    ParamSpec("cooldown_bars", "Пауза после убытка, баров", "int", 0, 0, 200, 1),
    ParamSpec("breakeven_trigger_r", "Безубыток при (R, 0 = off)", "float", 0.0, 0.0, 10.0, 0.1),
    ParamSpec("max_stop_pct", "Макс. стоп, % цены (0 = off)", "float", 0.0, 0.0, 10.0, 0.1),
)

STRATEGIES.append(
    StrategySpec(
        id="brent_ma_cross",
        label="Brent MA Crossover + CHOP + Kishka",
        cls=BrentMaCrossRustOnly,
        params=_BRENT_MA_CROSS_PARAMS,
        rust_only=True,
    )
)


_BRENT_MA_TREND_PARAMS = (
    ParamSpec("ma_type", "Тип MA (0 SMA, 1 EMA, 2 HMA)", "int", 2, 0, 2, 1),
    ParamSpec("ma_fast_length", "Быстрая MA", "int", 16, 1, 200, 1),
    ParamSpec("ma_slow_length", "Медленная MA", "int", 34, 1, 300, 1),
    ParamSpec("use_trend_filter", "Фильтр тренда (3-я MA)", "bool", False),
    ParamSpec("ma_trend_length", "Трендовая MA", "int", 200, 1, 600, 1),
    ParamSpec("use_slope_filter", "Фильтр наклона MA", "bool", True),
    ParamSpec("slope_lookback", "Окно наклона", "int", 13, 1, 100, 1),
    ParamSpec("slope_threshold", "Порог наклона, %", "float", 0.05, 0.0, 5.0, 0.01),
    ParamSpec("use_adx_filter", "Фильтр ADX", "bool", False),
    ParamSpec("adx_length", "ADX период", "int", 7, 2, 100, 1),
    ParamSpec("adx_threshold", "Мин. ADX", "float", 15.0, 0.0, 80.0, 1.0),
    ParamSpec("use_di_filter", "Фильтр DI по направлению", "bool", True),
    ParamSpec("min_di_spread", "Мин. разрыв DI", "float", 10.0, 0.0, 50.0, 0.5),
    ParamSpec("use_er_filter", "Фильтр Efficiency Ratio", "bool", True),
    ParamSpec("er_length", "Окно ER", "int", 5, 2, 100, 1),
    ParamSpec("min_er", "Минимальный ER", "float", 0.3, 0.0, 1.0, 0.05),
    ParamSpec("use_chop_filter", "Фильтр CHOP", "bool", True),
    ParamSpec("chop_length", "Длина CHOP", "int", 14, 2, 100, 1),
    ParamSpec("chop_threshold", "Порог CHOP", "float", 45.0, 0.0, 100.0, 1.0),
    ParamSpec("use_htf_filter", "HTF-фильтр", "bool", True),
    ParamSpec("htf_ema_length", "HTF EMA, баров", "int", 300, 2, 2000, 10),
    ParamSpec("htf_slope_bars", "HTF наклон, баров", "int", 32, 1, 500, 1),
    ParamSpec("htf_min_slope", "HTF мин. наклон, %", "float", 0.01, 0.0, 5.0, 0.01),
    ParamSpec("use_kishka_filter", "Фильтр Kishka (в ATR)", "bool", True),
    ParamSpec("kishka_lookback", "Kishka lookback", "int", 60, 5, 200, 1),
    ParamSpec("kishka_min_crosses", "Kishka мин. пересечений", "float", 4.0, 1.0, 20.0, 1.0),
    ParamSpec("kishka_max_range_atr", "Kishka макс. диапазон (ATR)", "float", 2.5, 0.1, 20.0, 0.1),
    ParamSpec("kishka_max_drift_atr", "Kishka макс. дрейф (ATR)", "float", 2.0, 0.05, 10.0, 0.05),
    ParamSpec("kishka_release_range_atr", "Kishka диапазон выхода (ATR)", "float", 3.0, 0.1, 20.0, 0.1),
    ParamSpec("kishka_release_drift_atr", "Kishka дрейф выхода (ATR)", "float", 0.75, 0.05, 10.0, 0.05),
    ParamSpec("kishka_release_bars", "Kishka баров выхода", "int", 3, 1, 20, 1),
    ParamSpec("atr_length", "ATR период", "int", 21, 1, 100, 1),
    ParamSpec("sl_atr_multiplier", "Стоп (ATR)", "float", 3.5, 0.2, 15.0, 0.1),
    ParamSpec("max_stop_pct", "Макс. стоп, % цены (0 = off)", "float", 2.0, 0.0, 10.0, 0.1),
    ParamSpec("rr_ratio", "R:R тейк-профита (0 = off)", "float", 2.5, 0.0, 20.0, 0.1),
    ParamSpec("use_trailing_stop", "ATR трейлинг", "bool", False),
    ParamSpec("trail_start_r", "Старт трейла (R)", "float", 1.0, 0.0, 10.0, 0.1),
    ParamSpec("trail_atr_multiplier", "Трейл (ATR)", "float", 3.0, 0.2, 15.0, 0.1),
    ParamSpec("breakeven_trigger_r", "Безубыток при (R, 0 = off)", "float", 0.0, 0.0, 10.0, 0.1),
    ParamSpec("max_hold_bars", "Макс. удержание, баров (0 = off)", "int", 0, 0, 2000, 1),
    ParamSpec("max_hold_min_mfe_r", "Time stop только при MFE < (R)", "float", 1.0, 0.0, 10.0, 0.1),
    ParamSpec("cooldown_bars", "Пауза после убытка, баров", "int", 16, 0, 200, 1),
    ParamSpec("allow_longs", "Разрешить лонги", "bool", True),
    ParamSpec("allow_shorts", "Разрешить шорты", "bool", True),
    ParamSpec("allow_reverse", "Разворот на обратном сигнале", "bool", True),
)

STRATEGIES.append(
    StrategySpec(
        id="brent_ma_trend",
        label="Brent MA Trend (ADX/ER/HTF)",
        cls=BrentMaCrossRustOnly,
        params=_BRENT_MA_TREND_PARAMS,
        rust_only=True,
    )
)

_BRENT_DONCHIAN_PARAMS = (
    ParamSpec("entry_length", "Пробой: баров", "int", 96, 5, 1000, 1),
    ParamSpec("exit_length", "Выход по каналу: баров", "int", 48, 2, 500, 1),
    ParamSpec("atr_length", "ATR период", "int", 14, 1, 200, 1),
    ParamSpec("stop_atr", "Нач. стоп (ATR)", "float", 2.0, 0.2, 15.0, 0.1),
    ParamSpec("trail_atr", "Трейлинг (ATR, 0 = off)", "float", 3.0, 0.0, 20.0, 0.1),
    ParamSpec("max_stop_pct", "Макс. стоп, % цены (0 = off)", "float", 2.0, 0.0, 10.0, 0.1),
    ParamSpec("use_exit_channel", "Выход по каналу", "bool", True),
    ParamSpec("allow_reverse", "Разворот на обратном пробое", "bool", True),
    ParamSpec("cooldown_bars", "Пауза после убытка, баров", "int", 0, 0, 500, 1),
    ParamSpec("allow_longs", "Разрешить лонги", "bool", True),
    ParamSpec("allow_shorts", "Разрешить шорты", "bool", True),
)

STRATEGIES.append(
    StrategySpec(
        id="brent_donchian",
        label="Brent Donchian Trend (dumb)",
        cls=BrentMaCrossRustOnly,
        params=_BRENT_DONCHIAN_PARAMS,
        rust_only=True,
    )
)
