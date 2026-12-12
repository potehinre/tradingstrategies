"""Port of ``strategies/gold_vwap_trend_ema_htf.pine``.

The VWAP pullback core plus two filters:

* HTF direction: the previous completed higher-timeframe candle's close must be
  above/below its EMA, which is Pine's non-repainting
  ``request.security(..., close[1], lookahead_on, gaps_off)`` idiom;
* Efficiency Ratio: net move over the window divided by the total path length.

The higher-timeframe bars are built from the strategy bars and anchored at the
session open, which is the closest reproducible match to TradingView.
"""

from __future__ import annotations

from datetime import tzinfo

from backtest.feed import aggregate, bucket_start
from backtest.model import Bar
from backtest.strategies.vwap_base import VwapPullbackStrategy


def _ema(values: list[float], length: int) -> list[float | None]:
    """Pine's ``ta.ema``: an SMA seed, then ``alpha = 2 / (length + 1)``."""
    out: list[float | None] = [None] * len(values)
    if length < 1 or len(values) < length:
        return out
    seed = sum(values[:length]) / length
    out[length - 1] = seed
    alpha = 2.0 / (length + 1)
    for i in range(length, len(values)):
        previous = out[i - 1]
        if previous is None:
            raise RuntimeError("ema was not seeded")
        out[i] = values[i] * alpha + previous * (1 - alpha)
    return out


class GoldVwapEmaHtf(VwapPullbackStrategy):
    """``VWAP Trend — HTF + ER`` from ``gold_vwap_trend_ema_htf.pine``."""

    name = "gold_vwap_ema_htf"

    def __init__(
        self,
        slope_bars: int = 8,
        slope_threshold: float = 3.9,
        pullback_bars: int = 4,
        pullback_pct: float = 0.5,
        atr_length: int = 14,
        atr_multiplier: float = 2.5,
        use_htf_filter: bool = True,
        htf_minutes: int = 240,
        htf_ema_length: int = 50,
        use_er_filter: bool = True,
        er_length: int = 10,
        min_er: float = 0.40,
        vwap_tz: tzinfo | None = None,
        htf_anchor_minutes: int | None = None,
        htf_shift: int = 0,
    ) -> None:
        """Store the VWAP inputs and the HTF/ER filter settings."""
        super().__init__(
            slope_bars=slope_bars,
            slope_threshold=slope_threshold,
            pullback_bars=pullback_bars,
            pullback_pct=pullback_pct,
            atr_length=atr_length,
            atr_multiplier=atr_multiplier,
            vwap_tz=vwap_tz,
        )
        self.use_htf_filter = use_htf_filter
        self.htf_minutes = htf_minutes
        self.htf_ema_length = htf_ema_length
        self.use_er_filter = use_er_filter
        self.er_length = er_length
        self.min_er = min_er
        self.htf_anchor_minutes = htf_anchor_minutes
        self.htf_shift = htf_shift

        self.htf_close: list[float | None] = []
        self.htf_ema: list[float | None] = []
        self.efficiency: list[float | None] = []

    def prepare_filters(self, bars: list[Bar]) -> None:
        """Build the previous-completed-HTF series and the efficiency ratio."""
        self._prepare_htf(bars)
        self._prepare_efficiency(bars)

    def _prepare_htf(self, bars: list[Bar]) -> None:
        if not bars:
            self.htf_close = []
            self.htf_ema = []
            return
        anchor = (
            self.htf_anchor_minutes
            if self.htf_anchor_minutes is not None
            else min(bar.ts.hour * 60 + bar.ts.minute for bar in bars)
        )
        htf = aggregate(bars, self.htf_minutes, anchor_minutes=anchor)
        starts = {
            bucket_start(bar.ts, self.htf_minutes, anchor): index for index, bar in enumerate(htf)
        }
        ema = _ema([bar.close for bar in htf], self.htf_ema_length)
        close_series: list[float | None] = []
        ema_series: list[float | None] = []
        for bar in bars:
            index = starts[bucket_start(bar.ts, self.htf_minutes, anchor)]
            source = index - 1 - self.htf_shift
            if source >= 0:
                close_series.append(htf[source].close)
                ema_series.append(ema[source])
            else:
                close_series.append(None)
                ema_series.append(None)
        self.htf_close = close_series
        self.htf_ema = ema_series

    def _prepare_efficiency(self, bars: list[Bar]) -> None:
        closes = [bar.close for bar in bars]
        changes = [abs(closes[i] - closes[i - 1]) if i >= 1 else None for i in range(len(closes))]
        values: list[float | None] = [None] * len(closes)
        for i in range(self.er_length, len(closes)):
            window = changes[i - self.er_length + 1 : i + 1]
            path = sum(change for change in window if change is not None)
            net = abs(closes[i] - closes[i - self.er_length])
            values[i] = net / path if path > 0 else 0.0
        self.efficiency = values

    def long_ok(self, index: int) -> bool:
        """HTF close above its EMA and a high enough efficiency ratio."""
        if self.use_htf_filter:
            close = self.htf_close[index]
            ema = self.htf_ema[index]
            if close is None or ema is None or not close > ema:
                return False
        if self.use_er_filter:
            value = self.efficiency[index]
            if value is None or value < self.min_er:
                return False
        return True

    def short_ok(self, index: int) -> bool:
        """HTF close below its EMA and a high enough efficiency ratio."""
        if self.use_htf_filter:
            close = self.htf_close[index]
            ema = self.htf_ema[index]
            if close is None or ema is None or not close < ema:
                return False
        if self.use_er_filter:
            value = self.efficiency[index]
            if value is None or value < self.min_er:
                return False
        return True
