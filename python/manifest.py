"""Local private strategy manifest (not committed)."""

from __future__ import annotations

from dataclasses import replace

from backtest.strategies.brent_hc_washout import BrentHornCatcher
from backtest.strategies.brent_hc_washout_v2 import BrentHornCatcherV2
from backtest.strategies.gold_vwap_ema_htf import GoldVwapEmaHtf
from backtest.strategies.gold_vwap_trend import GoldVwapTrend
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
