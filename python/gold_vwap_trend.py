"""Port of ``strategies/gold_vwap_trend.pine``.

Session VWAP slope + pullback to VWAP, ATR trailing stop, close-based exits.
The Pine original places orders at the next bar open, which the engine does for
us; the only deliberate change is skipping entries while ATR is ``na`` (Pine
would enter with a ``na`` stop, which is not tradeable).
"""

from __future__ import annotations

from backtest.strategies.vwap_base import VwapPullbackStrategy


class GoldVwapTrend(VwapPullbackStrategy):
    """``VWAP Trend Strategy`` from ``gold_vwap_trend.pine``."""

    name = "gold_vwap_trend"
