"""Shared VWAP slope + pullback + ATR trailing stop logic.

Both gold strategies are the same engine with different entry filters, so the
common part lives here and subclasses only answer "may I go long/short now?".
"""

from __future__ import annotations

from datetime import tzinfo

from backtest.engine import Context
from backtest.model import Bar
from backtest.ta import rma, rolling_max, rolling_min, true_ranges


class VwapPullbackStrategy:
    """Pine's session VWAP pullback with an ATR ratcheting stop."""

    name = "vwap_pullback"

    def __init__(
        self,
        slope_bars: int = 8,
        slope_threshold: float = 3.9,
        pullback_bars: int = 4,
        pullback_pct: float = 0.5,
        atr_length: int = 14,
        atr_multiplier: float = 2.5,
        vwap_tz: tzinfo | None = None,
    ) -> None:
        """Store the Pine inputs shared by the VWAP strategies."""
        self.slope_bars = slope_bars
        self.slope_threshold = slope_threshold
        self.pullback_bars = pullback_bars
        self.pullback_pct = pullback_pct
        self.atr_length = atr_length
        self.atr_multiplier = atr_multiplier
        self.vwap_tz = vwap_tz

        self.vwap: list[float | None] = []
        self.atr: list[float | None] = []
        self.highest: list[float | None] = []
        self.lowest: list[float | None] = []
        self.stop_plot: list[float | None] = []
        self.trailing_long: float | None = None
        self.trailing_short: float | None = None

    # ------------------------------------------------------------------ #
    # Indicator series, computed once per run
    # ------------------------------------------------------------------ #
    def prepare(self, bars: list[Bar]) -> None:
        """Build session VWAP, ATR and the pullback windows."""
        vwap: list[float | None] = []
        cumulative_pv = 0.0
        cumulative_volume = 0.0
        session = None
        for bar in bars:
            day = bar.ts.astimezone(self.vwap_tz).date() if self.vwap_tz else bar.ts.date()
            if day != session:
                session = day
                cumulative_pv = 0.0
                cumulative_volume = 0.0
            cumulative_pv += bar.close * bar.volume
            cumulative_volume += bar.volume
            vwap.append(cumulative_pv / cumulative_volume if cumulative_volume > 0 else None)
        self.vwap = vwap
        self.atr = rma(true_ranges(bars), self.atr_length)
        self.highest = rolling_max([bar.high for bar in bars], self.pullback_bars)
        self.lowest = rolling_min([bar.low for bar in bars], self.pullback_bars)
        self.stop_plot = []
        self.trailing_long = None
        self.trailing_short = None
        self.prepare_filters(bars)

    def prepare_filters(self, bars: list[Bar]) -> None:
        """Subclass hook for extra series (HTF EMA, efficiency ratio, ...)."""

    def long_ok(self, _index: int) -> bool:
        """Return whether the extra filters allow a long entry."""
        return True

    def short_ok(self, _index: int) -> bool:
        """Return whether the extra filters allow a short entry."""
        return True

    # ------------------------------------------------------------------ #
    # Per-bar logic, statement order kept close to the Pine files
    # ------------------------------------------------------------------ #
    def on_bar(self, ctx: Context, bar: Bar) -> None:
        """Evaluate the strategy and queue orders for the next open."""
        i = ctx.i
        vwap = self.vwap[i]
        atr = self.atr[i]
        slope = None
        previous = i - self.slope_bars
        if vwap is not None and previous >= 0 and self.vwap[previous] is not None:
            slope = vwap - self.vwap[previous]  # type: ignore[operator]

        up = slope is not None and slope > self.slope_threshold
        down = slope is not None and slope < -self.slope_threshold

        band = self.pullback_pct / 100.0
        high_above = (
            vwap is not None and self.highest[i] is not None and self.highest[i] > vwap * (1 + band)  # type: ignore[operator]
        )
        low_below = (
            vwap is not None and self.lowest[i] is not None and self.lowest[i] < vwap * (1 - band)  # type: ignore[operator]
        )
        near_vwap = vwap is not None and vwap * (1 - band) <= bar.close <= vwap * (1 + band)
        pullback_long = near_vwap and high_above
        pullback_short = near_vwap and low_below
        long_condition = up and pullback_long and self.long_ok(i)
        short_condition = down and pullback_short and self.short_ok(i)

        position = ctx.position
        if position > 0:
            if atr is None:
                self.trailing_long = None
            else:
                candidate = bar.close - self.atr_multiplier * atr
                self.trailing_long = (
                    candidate if self.trailing_long is None else max(self.trailing_long, candidate)
                )
        else:
            self.trailing_long = None

        if position < 0:
            if atr is None:
                self.trailing_short = None
            else:
                candidate = bar.close + self.atr_multiplier * atr
                self.trailing_short = (
                    candidate
                    if self.trailing_short is None
                    else min(self.trailing_short, candidate)
                )
        else:
            self.trailing_short = None

        exit_long = (
            position > 0 and self.trailing_long is not None and bar.close <= self.trailing_long
        )
        exit_short = (
            position < 0 and self.trailing_short is not None and bar.close >= self.trailing_short
        )

        if long_condition and position == 0 and atr is not None:
            ctx.enter(1)
            self.trailing_long = bar.close - self.atr_multiplier * atr
            ctx.set_stop(self.trailing_long)

        if short_condition and position == 0 and atr is not None:
            ctx.enter(-1)
            self.trailing_short = bar.close + self.atr_multiplier * atr
            ctx.set_stop(self.trailing_short)

        if exit_long:
            ctx.close("Trailing Stop")
            self.trailing_long = None
        elif exit_short:
            ctx.close("Trailing Stop")
            self.trailing_short = None

        if position > 0:
            self.stop_plot.append(self.trailing_long)
        elif position < 0:
            self.stop_plot.append(self.trailing_short)
        else:
            self.stop_plot.append(None)

    def plot(self) -> dict[str, list[float | None]]:
        """Series the report draws on top of the candles."""
        return {"vwap": self.vwap, "stop": self.stop_plot}
