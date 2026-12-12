"""Port of the Pine ``BB Horn Catcher v5.3`` strategy.

The port keeps the Pine signal logic and the stop/trailing-stop levels, but
fills orders the way the local engine does (next bar open) and uses a fixed
position size.  Intrabar stop fills and risk-based sizing are approximated.
"""

from __future__ import annotations

from datetime import tzinfo

from backtest.engine import Context
from backtest.model import Bar
from backtest.ta import (
    dmi,
    rma,
    rolling_max,
    rolling_min,
    sma,
    stdev,
    true_ranges,
)


class BrentHornCatcher:
    """Bollinger horns + washout capitulation reversal."""

    name = "brent_horn_catcher"

    def __init__(
        self,
        bb_len: int = 20,
        bb_mult: float = 2.0,
        memory_bars: int = 15,
        near_band_pct: float = 3.0,
        use_wave_filter: bool = True,
        wave_mode: str = "ATR",
        min_wave_atr: float = 1.6,
        min_wave_bb_pct: float = 40.0,
        min_wave_pips: float = 0.0,
        use_recent_range_filter: bool = True,
        recent_range_len: int = 10,
        recent_range_mode: str = "ATR",
        min_recent_range_atr: float = 2.6,
        min_recent_range_pips: float = 0.0,
        min_recent_range_pct: float = 0.3,
        use_adx_filter: bool = True,
        adx_len: int = 14,
        adx_threshold: float = 22.0,
        use_midpoint_filter: bool = True,
        reversal_body_atr: float = 0.10,
        atr_len: int = 14,
        use_volume: bool = True,
        vol_period: int = 19,
        vol_mult: float = 1.2,
        use_pump_filter: bool = True,
        basis_slope_len: int = 3,
        use_regime_filter: bool = False,
        use_er: bool = True,
        er_len: int = 5,
        min_er: float = 0.65,
        use_washout: bool = True,
        washout_bars: int = 3,
        washout_min_drop_atr: float = 2.2,
        washout_vol_mult: float = 1.4,
        washout_require_recovery: bool = True,
        use_washout_entry: bool = True,
        risk_pct: float = 1.0,
        stop_pips: float = 700.0,
        pip_size: float = 0.0,
        max_notional_pct: float = 90.0,
        allow_reverse: bool = True,
        mintick: float = 0.01,
        vwap_tz: tzinfo | None = None,
    ) -> None:
        """Store the Pine inputs; defaults match the live alert."""
        self.bb_len = bb_len
        self.bb_mult = bb_mult
        self.memory_bars = memory_bars
        self.near_band_pct = near_band_pct
        self.use_wave_filter = use_wave_filter
        self.wave_mode = wave_mode
        self.min_wave_atr = min_wave_atr
        self.min_wave_bb_pct = min_wave_bb_pct
        self.min_wave_pips = min_wave_pips
        self.use_recent_range_filter = use_recent_range_filter
        self.recent_range_len = recent_range_len
        self.recent_range_mode = recent_range_mode
        self.min_recent_range_atr = min_recent_range_atr
        self.min_recent_range_pips = min_recent_range_pips
        self.min_recent_range_pct = min_recent_range_pct
        self.use_adx_filter = use_adx_filter
        self.adx_len = adx_len
        self.adx_threshold = adx_threshold
        self.use_midpoint_filter = use_midpoint_filter
        self.reversal_body_atr = reversal_body_atr
        self.atr_len = atr_len
        self.use_volume = use_volume
        self.vol_period = vol_period
        self.vol_mult = vol_mult
        self.use_pump_filter = use_pump_filter
        self.basis_slope_len = basis_slope_len
        self.use_regime_filter = use_regime_filter
        self.use_er = use_er
        self.er_len = er_len
        self.min_er = min_er
        self.use_washout = use_washout
        self.washout_bars = washout_bars
        self.washout_min_drop_atr = washout_min_drop_atr
        self.washout_vol_mult = washout_vol_mult
        self.washout_require_recovery = washout_require_recovery
        self.use_washout_entry = use_washout_entry
        self.risk_pct = risk_pct
        self.stop_pips = stop_pips
        self.pip_size = pip_size
        self.max_notional_pct = max_notional_pct
        self.allow_reverse = allow_reverse
        self.mintick = mintick
        self.vwap_tz = vwap_tz

        self._closes: list[float] = []
        self._highs: list[float] = []
        self._lows: list[float] = []
        self._volumes: list[float] = []
        self._basis: list[float | None] = []
        self._upper: list[float | None] = []
        self._lower: list[float | None] = []
        self._atr: list[float | None] = []
        self._adx: list[float | None] = []
        self._vol_ma: list[float | None] = []
        self._recent_high: list[float | None] = []
        self._recent_low: list[float | None] = []
        self._washout_high: list[float | None] = []
        self._washout_low: list[float | None] = []
        self._washout_vol: list[float | None] = []
        self._er: list[float | None] = []
        self.stop_plot: list[float | None] = []

        self.state = 0
        self.extreme_bar: int | None = None
        self.extreme_high: float | None = None
        self.extreme_low: float | None = None
        self.stop: float | None = None
        self.pending_stop: float | None = None
        self.signal_index: int | None = None
        self.entry_index: int | None = None

    # ------------------------------------------------------------------ #
    # Indicators
    # ------------------------------------------------------------------ #
    def prepare(self, bars: list[Bar]) -> None:
        """Precompute Bollinger, ATR/ADX, range and washout series."""
        closes = [bar.close for bar in bars]
        highs = [bar.high for bar in bars]
        lows = [bar.low for bar in bars]
        volumes = [bar.volume for bar in bars]
        self._closes = closes
        self._highs = highs
        self._lows = lows
        self._volumes = volumes
        self._basis = sma(closes, self.bb_len)
        deviation = stdev(closes, self.bb_len)
        self._upper = [
            None if basis is None or dev is None else basis + self.bb_mult * dev
            for basis, dev in zip(self._basis, deviation, strict=True)
        ]
        self._lower = [
            None if basis is None or dev is None else basis - self.bb_mult * dev
            for basis, dev in zip(self._basis, deviation, strict=True)
        ]
        self._atr = rma(true_ranges(bars), self.atr_len)
        _, _, self._adx = dmi(bars, self.adx_len, self.adx_len)
        self._vol_ma = sma(volumes, self.vol_period)
        self._recent_high = rolling_max(highs, self.recent_range_len)
        self._recent_low = rolling_min(lows, self.recent_range_len)
        self._washout_high = rolling_max(highs, self.washout_bars)
        self._washout_low = rolling_min(lows, self.washout_bars)
        self._washout_vol = sma(volumes, self.washout_bars)
        self._er = self._efficiency_ratio(closes)
        self.stop_plot = [None] * len(bars)
        self.state = 0
        self.extreme_bar = None
        self.extreme_high = None
        self.extreme_low = None
        self.stop = None
        self.pending_stop = None
        self.signal_index = None
        self.entry_index = None

    def _efficiency_ratio(self, closes: list[float]) -> list[float | None]:
        out: list[float | None] = [None] * len(closes)
        for index in range(self.er_len, len(closes)):
            direction = abs(closes[index] - closes[index - self.er_len])
            volatility = sum(
                abs(closes[step] - closes[step - 1])
                for step in range(index - self.er_len + 1, index + 1)
            )
            out[index] = direction / volatility if volatility > 0 else 0.0
        return out

    def plot(self) -> dict[str, list[float | None]]:
        """Expose the trailing stop for the report."""
        return {"stop": self.stop_plot}

    # ------------------------------------------------------------------ #
    # Trading
    # ------------------------------------------------------------------ #
    def on_bar(self, ctx: Context, bar: Bar) -> None:
        """Update the candidate, manage the open trade or look for a signal."""
        index = ctx.i
        self._update_candidate(index, bar)
        if ctx.position != 0:
            self._manage(ctx, index, bar)
        if ctx.position == 0 and self.entry_index is not None:
            self._reset_trade()
        entry = self._signal(index, bar)
        if (
            entry is not None
            and ctx.position != 0
            and (entry[0] == ctx.position or not self.allow_reverse)
        ):
            entry = None
        if entry is not None:
            side, stop = entry
            if ctx.position != 0:
                ctx.reverse(side, stop)
            else:
                ctx.enter(side, stop)
            self.pending_stop = stop
            self.signal_index = index
            self.stop = None
            self.entry_index = None
            self._reset_candidate()
        self.stop_plot[index] = self.stop

    def _update_candidate(self, index: int, bar: Bar) -> None:
        upper = self._upper[index]
        lower = self._lower[index]
        if upper is None or lower is None:
            return
        width = upper - lower
        zone = width * self.near_band_pct / 100.0
        if bar.high >= upper - zone:
            self.state = 1
            self.extreme_bar = index
            self.extreme_high = (
                bar.high if self.extreme_high is None else max(self.extreme_high, bar.high)
            )
            self.extreme_low = None
        if bar.low <= lower + zone:
            self.state = -1
            self.extreme_bar = index
            self.extreme_low = (
                bar.low if self.extreme_low is None else min(self.extreme_low, bar.low)
            )
            self.extreme_high = None
        if self.state == 1:
            self.extreme_high = (
                bar.high if self.extreme_high is None else max(self.extreme_high, bar.high)
            )
        if self.state == -1:
            self.extreme_low = (
                bar.low if self.extreme_low is None else min(self.extreme_low, bar.low)
            )
        if (
            self.state != 0
            and self.extreme_bar is not None
            and index - self.extreme_bar > self.memory_bars
        ):
            self._reset_candidate()

    def _manage(self, ctx: Context, index: int, bar: Bar) -> None:
        if self.entry_index is None:
            self.entry_index = self.signal_index
            self.stop = self.pending_stop
            self.pending_stop = None
        if self.stop is None:
            return
        # Pine's strategy.exit stop is live intrabar; a gap fills at the open.
        if ctx.position > 0:
            if bar.open <= self.stop:
                ctx.exit_at(bar.open, "Stop")
            elif bar.low <= self.stop:
                ctx.exit_at(self.stop, "Stop")
        elif ctx.position < 0:
            if bar.open >= self.stop:
                ctx.exit_at(bar.open, "Stop")
            elif bar.high >= self.stop:
                ctx.exit_at(self.stop, "Stop")
        if ctx.position == 0:
            self._reset_trade()
            return
        if self.entry_index is not None and index - self.entry_index >= 1:
            if ctx.position > 0:
                self.stop = max(self.stop, bar.low - self.stop_offset)
            else:
                self.stop = min(self.stop, bar.high + self.stop_offset)

    @property
    def stop_offset(self) -> float:
        """Stop/trail distance in price units."""
        return self.stop_pips * (self.pip_size or self.mintick)

    def _signal(self, index: int, bar: Bar) -> tuple[int, float] | None:
        basis = self._basis[index]
        atr = self._atr[index]
        if basis is None or atr is None or atr <= 0 or index < 1:
            return None
        previous_close = self._closes[index - 1]

        body_atr = abs(bar.close - bar.open) / atr
        previous_midpoint = (self._highs[index - 1] + self._lows[index - 1]) / 2.0
        short_basic = bar.close < bar.open and bar.close < previous_close
        long_basic = bar.close > bar.open and bar.close > previous_close
        short_mid = bar.close < previous_midpoint
        long_mid = bar.close > previous_midpoint
        body_ok = body_atr >= self.reversal_body_atr
        short_reversal = short_basic and body_ok and (not self.use_midpoint_filter or short_mid)
        long_reversal = long_basic and body_ok and (not self.use_midpoint_filter or long_mid)

        vol_ma = self._vol_ma[index]
        volume_ok = not self.use_volume or (
            vol_ma is not None and self._volumes[index] > vol_ma * self.vol_mult
        )
        range_ok = self._range_ok(index, bar, atr)
        adx = self._adx[index]
        adx_ok = not self.use_adx_filter or (adx is not None and adx >= self.adx_threshold)

        bb_width = (self._upper[index] or 0.0) - (self._lower[index] or 0.0)
        wave_short = self.extreme_high - basis if self.extreme_high is not None else 0.0
        wave_long = basis - self.extreme_low if self.extreme_low is not None else 0.0
        wave_threshold_atr = atr * self.min_wave_atr
        wave_threshold_bb = bb_width * self.min_wave_bb_pct / 100.0
        wave_threshold_pips = self.min_wave_pips * (self.pip_size or self.mintick)
        short_wave_ok = not self.use_wave_filter or self._wave_ok(
            wave_short, wave_threshold_atr, wave_threshold_bb, wave_threshold_pips
        )
        long_wave_ok = not self.use_wave_filter or self._wave_ok(
            wave_long, wave_threshold_atr, wave_threshold_bb, wave_threshold_pips
        )
        washout_short_wave = self._wave_ok(
            bar.high - basis, wave_threshold_atr, wave_threshold_bb, wave_threshold_pips
        )
        washout_long_wave = self._wave_ok(
            basis - bar.low, wave_threshold_atr, wave_threshold_bb, wave_threshold_pips
        )

        er = self._er[index]
        er_ok = not self.use_er or (er is not None and er >= self.min_er)
        is_washout_long, is_washout_short = self._washout(index, bar, atr, vol_ma)
        regime_long = not self.use_regime_filter or er_ok or is_washout_long
        regime_short = not self.use_regime_filter or er_ok or is_washout_short

        slope = 0.0
        if index >= self.basis_slope_len:
            previous_basis = self._basis[index - self.basis_slope_len]
            if previous_basis is not None:
                slope = basis - previous_basis
        pump_short_ok = not self.use_pump_filter or slope <= 0 or short_mid
        pump_long_ok = not self.use_pump_filter or slope >= 0 or long_mid

        age = index - self.extreme_bar if self.extreme_bar is not None else None
        short_signal = (
            self.state == 1
            and age is not None
            and age > 0
            and short_reversal
            and self.extreme_high is not None
            and bar.close < self.extreme_high
            and volume_ok
        )
        long_signal = (
            self.state == -1
            and age is not None
            and age > 0
            and long_reversal
            and self.extreme_low is not None
            and bar.close > self.extreme_low
            and volume_ok
        )
        short_final = (
            short_signal
            and pump_short_ok
            and range_ok
            and adx_ok
            and short_wave_ok
            and regime_short
        )
        long_final = (
            long_signal and pump_long_ok and range_ok and adx_ok and long_wave_ok and regime_long
        )
        washout_long = (
            self.use_washout_entry
            and is_washout_long
            and long_reversal
            and volume_ok
            and range_ok
            and adx_ok
            and (not self.use_wave_filter or washout_long_wave)
            and regime_long
            and (not self.washout_require_recovery or long_mid)
        )
        washout_short = (
            self.use_washout_entry
            and is_washout_short
            and short_reversal
            and volume_ok
            and range_ok
            and adx_ok
            and (not self.use_wave_filter or washout_short_wave)
            and regime_short
            and (not self.washout_require_recovery or short_mid)
        )

        if long_final or washout_long:
            return 1, bar.low - self.stop_offset
        if short_final or washout_short:
            return -1, bar.high + self.stop_offset
        return None

    def _range_ok(self, index: int, bar: Bar, atr: float) -> bool:
        if not self.use_recent_range_filter:
            return True
        upper = self._recent_high[index]
        lower = self._recent_low[index]
        if upper is None or lower is None:
            return False
        span = upper - lower
        if self.recent_range_mode == "ATR":
            return span >= atr * self.min_recent_range_atr
        if self.recent_range_mode == "Pips":
            pip = self.pip_size or self.mintick
            return self.min_recent_range_pips == 0 or span / pip >= self.min_recent_range_pips
        if bar.close == 0:
            return False
        return (
            self.min_recent_range_pct == 0 or span / bar.close * 100.0 >= self.min_recent_range_pct
        )

    def _wave_ok(
        self, height: float, threshold_atr: float, threshold_bb: float, threshold_pips: float
    ) -> bool:
        if self.wave_mode == "ATR":
            return height >= threshold_atr
        if self.wave_mode == "BB Width %":
            return height >= threshold_bb
        return height >= threshold_pips

    def _washout(self, index: int, bar: Bar, atr: float, vol_ma: float | None) -> tuple[bool, bool]:
        high = self._washout_high[index]
        low = self._washout_low[index]
        average = self._washout_vol[index]
        if high is None or low is None or average is None:
            return False, False
        ratio = average / vol_ma if vol_ma is not None and vol_ma > 0 else 1.0
        volume_ok = ratio >= self.washout_vol_mult
        long_drop = (high - bar.low) / atr
        short_rally = (bar.high - low) / atr
        return (
            self.use_washout and long_drop >= self.washout_min_drop_atr and volume_ok,
            self.use_washout and short_rally >= self.washout_min_drop_atr and volume_ok,
        )

    def _reset_candidate(self) -> None:
        self.state = 0
        self.extreme_bar = None
        self.extreme_high = None
        self.extreme_low = None

    def _reset_trade(self) -> None:
        self.stop = None
        self.pending_stop = None
        self.signal_index = None
        self.entry_index = None
