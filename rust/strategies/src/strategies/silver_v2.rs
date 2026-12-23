//! Separate rewritten strategy `silv_sweep_trend_v2`.
//!
//! Entry logic follows `silv_sweep_trend` (ADX regimes, confirmed pivots,
//! liquidity sweeps, DMI/OBV/EMA trend filter), but exits are made robust:
//! - ADX hysteresis instead of a single threshold;
//! - exits are fixed by the entry type (trend/range) and never switched by a
//!   later regime change;
//! - breakeven and ATR trailing for trend trades;
//! - range trailing activates before the take profit, so it actually works;
//! - optional stall time stop, cooldown after a loss/reversal, sweep-distance
//!   filter and ADX-rising/DI-spread trend filter.

use strategy_core::ta::{dmi, rma, sma, true_ranges};
use strategy_core::{Bar, Engine, Strategy};
use strategy_optimizer::{ParamKind, ParamMap, ParamSpec, ParamValue, StrategyFactory};

#[derive(Clone, Copy, PartialEq)]
enum EntryKind {
    None,
    Trend,
    Range,
}

#[derive(Clone, Copy)]
pub(crate) struct SilverV2Params {
    adx_length: usize,
    adx_trend_enter: f64,
    adx_trend_exit: f64,
    obv_sma_length: usize,
    use_ema_filter: bool,
    ema_length: usize,
    atr_length: usize,
    use_trend_mode: bool,
    trend_sl_atr_mult: f64,
    trend_tp_rr: f64,
    trend_adx_rising: bool,
    min_di_spread: f64,
    use_range_mode: bool,
    pivot_left: usize,
    pivot_right: usize,
    use_sweep_confirm: bool,
    min_sweep_atr: f64,
    max_sweep_atr: f64,
    range_sl_atr_mult: f64,
    range_tp_atr_mult: f64,
    range_trail_start_atr: f64,
    range_trail_atr_mult: f64,
    breakeven_trigger_r: f64,
    trend_trail_start_r: f64,
    trend_trail_atr_mult: f64,
    max_hold_bars: usize,
    max_hold_min_mfe_r: f64,
    cooldown_bars: usize,
    min_atr_pct: f64,
    allow_reverse: bool,
}

impl SilverV2Params {
    fn from_map(map: &ParamMap) -> Self {
        let adx_trend_enter = number(map, "adx_trend_enter", 21.0);
        let adx_trend_exit = number(map, "adx_trend_exit", 17.0).min(adx_trend_enter);
        Self {
            adx_length: integer(map, "adx_length", 14),
            adx_trend_enter,
            adx_trend_exit,
            obv_sma_length: integer(map, "obv_sma_length", 74),
            use_ema_filter: flag(map, "use_ema_filter", false),
            ema_length: integer(map, "ema_length", 50),
            atr_length: integer(map, "atr_length", 14),
            use_trend_mode: flag(map, "use_trend_mode", true),
            trend_sl_atr_mult: number(map, "trend_sl_atr_mult", 2.0),
            trend_tp_rr: number(map, "trend_tp_rr", 4.5),
            trend_adx_rising: flag(map, "trend_adx_rising", true),
            min_di_spread: number(map, "min_di_spread", 0.0),
            use_range_mode: flag(map, "use_range_mode", true),
            pivot_left: integer(map, "pivot_left", 14),
            pivot_right: integer(map, "pivot_right", 3),
            use_sweep_confirm: flag(map, "use_sweep_confirm", true),
            min_sweep_atr: number(map, "min_sweep_atr", 0.1),
            max_sweep_atr: number(map, "max_sweep_atr", 2.5),
            range_sl_atr_mult: number(map, "range_sl_atr_mult", 1.5),
            range_tp_atr_mult: number(map, "range_tp_atr_mult", 4.0),
            range_trail_start_atr: number(map, "range_trail_start_atr", 1.5),
            range_trail_atr_mult: number(map, "range_trail_atr_mult", 2.0),
            breakeven_trigger_r: number(map, "breakeven_trigger_r", 1.0),
            trend_trail_start_r: number(map, "trend_trail_start_r", 1.5),
            trend_trail_atr_mult: number(map, "trend_trail_atr_mult", 2.0),
            max_hold_bars: integer(map, "max_hold_bars", 72),
            max_hold_min_mfe_r: number(map, "max_hold_min_mfe_r", 1.0),
            cooldown_bars: integer(map, "cooldown_bars", 3),
            min_atr_pct: number(map, "min_atr_pct", 0.0),
            allow_reverse: flag(map, "allow_reverse", true),
        }
    }
}

pub fn silver_v2_param_specs() -> Vec<ParamSpec> {
    vec![
        int("adx_length", 14.0, 1.0, 200.0, 1.0),
        float("adx_trend_enter", 21.0, 0.0, 100.0, 0.5),
        float("adx_trend_exit", 17.0, 0.0, 100.0, 0.5),
        int("obv_sma_length", 74.0, 1.0, 400.0, 1.0),
        boolean("use_ema_filter", false),
        int("ema_length", 50.0, 1.0, 400.0, 1.0),
        int("atr_length", 14.0, 1.0, 200.0, 1.0),
        boolean("use_trend_mode", true),
        float("trend_sl_atr_mult", 2.0, 0.1, 20.0, 0.1),
        float("trend_tp_rr", 4.5, 0.1, 30.0, 0.1),
        boolean("trend_adx_rising", true),
        float("min_di_spread", 0.0, 0.0, 50.0, 0.5),
        boolean("use_range_mode", true),
        int("pivot_left", 14.0, 1.0, 200.0, 1.0),
        int("pivot_right", 3.0, 1.0, 100.0, 1.0),
        boolean("use_sweep_confirm", true),
        float("min_sweep_atr", 0.1, 0.0, 20.0, 0.1),
        float("max_sweep_atr", 2.5, 0.0, 20.0, 0.1),
        float("range_sl_atr_mult", 1.5, 0.1, 20.0, 0.1),
        float("range_tp_atr_mult", 4.0, 0.0, 30.0, 0.1),
        float("range_trail_start_atr", 1.5, 0.0, 30.0, 0.1),
        float("range_trail_atr_mult", 2.0, 0.0, 30.0, 0.1),
        float("breakeven_trigger_r", 1.0, 0.0, 10.0, 0.1),
        float("trend_trail_start_r", 1.5, 0.0, 10.0, 0.1),
        float("trend_trail_atr_mult", 2.0, 0.0, 30.0, 0.1),
        int("max_hold_bars", 72.0, 0.0, 1000.0, 1.0),
        float("max_hold_min_mfe_r", 1.0, 0.0, 10.0, 0.1),
        int("cooldown_bars", 3.0, 0.0, 200.0, 1.0),
        float("min_atr_pct", 0.0, 0.0, 0.05, 0.0005),
        boolean("allow_reverse", true),
    ]
}

pub struct SilverV2Factory;

impl StrategyFactory for SilverV2Factory {
    fn strategy_id(&self) -> &str {
        "silv_sweep_trend_v2"
    }

    fn create(&self, params: &ParamMap) -> Box<dyn Strategy> {
        Box::new(SilvSweepTrendV2::new(SilverV2Params::from_map(params)))
    }
}

struct SilvSweepTrendV2 {
    params: SilverV2Params,
    atr: Vec<Option<f64>>,
    di_plus: Vec<Option<f64>>,
    di_minus: Vec<Option<f64>>,
    adx: Vec<Option<f64>>,
    obv: Vec<f64>,
    obv_sma: Vec<Option<f64>>,
    ema: Vec<Option<f64>>,
    pivot_high: Vec<Option<f64>>,
    pivot_low: Vec<Option<f64>>,
    ph_top: Option<f64>,
    pl_btm: Option<f64>,
    ph_swept: bool,
    pl_swept: bool,
    entry_kind: EntryKind,
    stop: Option<f64>,
    limit: Option<f64>,
    trail_high: f64,
    trail_low: f64,
    entry_atr: f64,
    initial_risk: f64,
    entry_index: usize,
    last_position: i32,
    trend_regime: bool,
    cooldown_until: usize,
    noted_trades: usize,
}

impl SilvSweepTrendV2 {
    fn new(params: SilverV2Params) -> Self {
        Self {
            params,
            atr: Vec::new(),
            di_plus: Vec::new(),
            di_minus: Vec::new(),
            adx: Vec::new(),
            obv: Vec::new(),
            obv_sma: Vec::new(),
            ema: Vec::new(),
            pivot_high: Vec::new(),
            pivot_low: Vec::new(),
            ph_top: None,
            pl_btm: None,
            ph_swept: false,
            pl_swept: false,
            entry_kind: EntryKind::None,
            stop: None,
            limit: None,
            trail_high: 0.0,
            trail_low: 0.0,
            entry_atr: 0.0,
            initial_risk: 0.0,
            entry_index: 0,
            last_position: 0,
            trend_regime: false,
            cooldown_until: 0,
            noted_trades: 0,
        }
    }

    fn clear_trade_state(&mut self) {
        self.entry_kind = EntryKind::None;
        self.stop = None;
        self.limit = None;
        self.trail_high = 0.0;
        self.trail_low = 0.0;
        self.entry_atr = 0.0;
        self.initial_risk = 0.0;
        self.entry_index = 0;
    }

    fn set_trend_levels(&mut self, close: f64, atr: f64, side: i32) {
        let risk = self.params.trend_sl_atr_mult * atr;
        self.stop = Some(close - side as f64 * risk);
        self.limit = Some(close + side as f64 * self.params.trend_tp_rr * risk);
        self.entry_kind = EntryKind::Trend;
    }

    fn set_range_levels(&mut self, close: f64, atr: f64, side: i32) {
        self.stop = Some(close - side as f64 * self.params.range_sl_atr_mult * atr);
        self.limit = if self.params.range_tp_atr_mult > 0.0 {
            Some(close + side as f64 * self.params.range_tp_atr_mult * atr)
        } else {
            None
        };
        self.entry_kind = EntryKind::Range;
    }

    /// Book the active stop/take on this bar. Orders were placed on a previous
    /// bar close, so the entry bar never exits on its own open.
    fn check_exits(&mut self, engine: &mut Engine<'_>, bar: &Bar) -> bool {
        let side = engine.position;
        if side == 0 {
            return false;
        }
        let (stop, limit) = (self.stop, self.limit);
        if side > 0 {
            if let Some(stop) = stop {
                if bar.open <= stop {
                    engine.exit_at(bar.open, "SL");
                    return true;
                }
            }
            if let Some(limit) = limit {
                if bar.open >= limit {
                    engine.exit_at(bar.open, "TP");
                    return true;
                }
            }
            if let Some(stop) = stop {
                if bar.low <= stop {
                    engine.exit_at(stop, "SL");
                    return true;
                }
            }
            if let Some(limit) = limit {
                if bar.high >= limit {
                    engine.exit_at(limit, "TP");
                    return true;
                }
            }
        } else {
            if let Some(stop) = stop {
                if bar.open >= stop {
                    engine.exit_at(bar.open, "SL");
                    return true;
                }
            }
            if let Some(limit) = limit {
                if bar.open <= limit {
                    engine.exit_at(bar.open, "TP");
                    return true;
                }
            }
            if let Some(stop) = stop {
                if bar.high >= stop {
                    engine.exit_at(stop, "SL");
                    return true;
                }
            }
            if let Some(limit) = limit {
                if bar.low <= limit {
                    engine.exit_at(limit, "TP");
                    return true;
                }
            }
        }
        false
    }

    fn note_closed_trades(&mut self, engine: &Engine<'_>, index: usize) {
        if engine.trades.len() <= self.noted_trades {
            return;
        }
        for trade in &engine.trades[self.noted_trades..] {
            if trade.pnl() <= 0.0 || trade.reason == "Reverse" {
                self.cooldown_until = self.cooldown_until.max(index + self.params.cooldown_bars);
            }
        }
        self.noted_trades = engine.trades.len();
    }

    fn mfe_distance(&self, side: i32, entry: f64, bar: &Bar) -> f64 {
        if side > 0 {
            self.trail_high.max(bar.high) - entry
        } else {
            entry - self.trail_low.min(bar.low)
        }
    }

    fn stall_time_stop(&mut self, engine: &mut Engine<'_>, bar: &Bar, index: usize) -> bool {
        if engine.position == 0 || self.params.max_hold_bars == 0 || self.initial_risk <= 0.0 {
            return false;
        }
        if index.saturating_sub(self.entry_index) < self.params.max_hold_bars {
            return false;
        }
        let mfe_r = self.mfe_distance(engine.position, engine.entry_price, bar) / self.initial_risk;
        if mfe_r >= self.params.max_hold_min_mfe_r {
            return false;
        }
        engine.exit_at(bar.close, "Time stop");
        true
    }

    /// Set levels once on the fill bar, then only tighten them (breakeven and
    /// trailing). Regime changes do not swap the exit scheme anymore.
    fn update_orders(
        &mut self,
        engine: &mut Engine<'_>,
        bar: &Bar,
        index: usize,
        just_opened: bool,
    ) {
        let side = engine.position;
        if side == 0 {
            return;
        }
        if just_opened {
            self.entry_index = index;
            self.trail_high = engine.entry_price;
            self.trail_low = engine.entry_price;
            self.entry_atr = self.atr[index].unwrap_or(0.0);
            if self.entry_kind == EntryKind::Range {
                if let Some(atr) = self.atr[index] {
                    let fallback_stop =
                        engine.entry_price - side as f64 * self.params.range_sl_atr_mult * atr;
                    self.stop = Some(if engine.manage_only() {
                        engine.seed_stop().unwrap_or(fallback_stop)
                    } else {
                        fallback_stop
                    });
                    let fallback_limit = (self.params.range_tp_atr_mult > 0.0).then(|| {
                        engine.entry_price + side as f64 * self.params.range_tp_atr_mult * atr
                    });
                    self.limit = if engine.manage_only() {
                        engine.seed_take().or(fallback_limit)
                    } else {
                        fallback_limit
                    };
                }
            }
            self.initial_risk = self
                .stop
                .map(|stop| (engine.entry_price - stop).abs())
                .unwrap_or(0.0);
        }

        if side > 0 {
            self.trail_high = self.trail_high.max(bar.high);
        } else {
            self.trail_low = self.trail_low.min(bar.low);
        }

        let mfe = self.mfe_distance(side, engine.entry_price, bar);
        let tighten = |current: Option<f64>, candidate: f64, side: i32| match current {
            Some(value) if side > 0 => Some(value.max(candidate)),
            Some(value) => Some(value.min(candidate)),
            None => Some(candidate),
        };

        if self.initial_risk > 0.0
            && self.params.breakeven_trigger_r > 0.0
            && mfe >= self.params.breakeven_trigger_r * self.initial_risk
        {
            self.stop = tighten(self.stop, engine.entry_price, side);
        }

        let (start, distance) = match self.entry_kind {
            EntryKind::Trend => (
                self.params.trend_trail_start_r * self.initial_risk,
                self.params.trend_trail_atr_mult * self.entry_atr,
            ),
            EntryKind::Range => (
                self.params.range_trail_start_atr * self.entry_atr,
                self.params.range_trail_atr_mult * self.entry_atr,
            ),
            EntryKind::None => (0.0, 0.0),
        };
        if start > 0.0 && distance > 0.0 && mfe >= start {
            let candidate = if side > 0 {
                self.trail_high - distance
            } else {
                self.trail_low + distance
            };
            self.stop = tighten(self.stop, candidate, side);
        }
        engine.set_active_levels(self.stop, self.limit);
    }

    fn update_pivots(&mut self, index: usize) {
        if let Some(level) = self.pivot_high[index] {
            self.ph_top = Some(level);
            self.ph_swept = false;
        }
        if let Some(level) = self.pivot_low[index] {
            self.pl_btm = Some(level);
            self.pl_swept = false;
        }
    }

    fn update_regime(&mut self, index: usize) {
        let Some(adx) = self.adx[index] else {
            return;
        };
        if adx >= self.params.adx_trend_enter {
            self.trend_regime = true;
        } else if adx <= self.params.adx_trend_exit {
            self.trend_regime = false;
        }
    }

    fn sweep_ok(&self, distance: f64, atr: f64) -> bool {
        let minimum = self.params.min_sweep_atr * atr;
        let maximum = self.params.max_sweep_atr * atr;
        distance >= minimum && (self.params.max_sweep_atr <= 0.0 || distance <= maximum)
    }
}

impl Strategy for SilvSweepTrendV2 {
    fn name(&self) -> &str {
        "silv_sweep_trend_v2"
    }

    fn prepare(&mut self, bars: &[Bar]) {
        self.atr = rma(&true_ranges(bars), self.params.atr_length);
        let (di_plus, di_minus, adx) = dmi(bars, self.params.adx_length, self.params.adx_length);
        self.di_plus = di_plus;
        self.di_minus = di_minus;
        self.adx = adx;

        let mut obv = Vec::with_capacity(bars.len());
        let mut running = 0.0;
        for (index, bar) in bars.iter().enumerate() {
            if index > 0 {
                if bar.close > bars[index - 1].close {
                    running += bar.volume;
                } else if bar.close < bars[index - 1].close {
                    running -= bar.volume;
                }
            }
            obv.push(running);
        }
        self.obv_sma = sma(&obv, self.params.obv_sma_length);
        self.obv = obv;

        let closes: Vec<f64> = bars.iter().map(|bar| bar.close).collect();
        self.ema = ema_series(&closes, self.params.ema_length);
        (self.pivot_high, self.pivot_low) =
            pivot_levels(bars, self.params.pivot_left, self.params.pivot_right);

        self.ph_top = None;
        self.pl_btm = None;
        self.ph_swept = false;
        self.pl_swept = false;
        self.trend_regime = false;
        self.cooldown_until = 0;
        self.noted_trades = 0;
        self.last_position = 0;
        self.clear_trade_state();
    }

    fn seed_trade(&mut self, engine: &mut Engine<'_>, bar: &Bar, side: i32) {
        let index = engine.index;
        let ref_index = index.saturating_sub(1);
        let ref_bar = engine.bars().get(ref_index).copied().unwrap_or(*bar);
        self.trend_regime = false;
        for step in 0..=ref_index.min(self.adx.len().saturating_sub(1)) {
            self.update_regime(step);
        }
        let atr = self.atr.get(ref_index).copied().flatten();
        if let Some(atr) = atr {
            if self.trend_regime {
                self.set_trend_levels(ref_bar.close, atr, side);
            } else {
                self.set_range_levels(ref_bar.close, atr, side);
            }
        }
        if let Some(stop) = engine.seed_stop() {
            self.stop = Some(stop);
        }
        if let Some(take) = engine.seed_take() {
            self.limit = Some(take);
        }
        if self.stop.is_some() || self.limit.is_some() {
            engine.set_stop(self.stop);
            engine.set_take(self.limit);
            engine.set_active_levels(self.stop, self.limit);
        }
    }

    fn on_bar(&mut self, engine: &mut Engine<'_>, bar: &Bar) {
        let index = engine.index;
        self.note_closed_trades(engine, index);

        let just_opened = self.last_position != engine.position;
        if engine.position != 0 && !just_opened && self.check_exits(engine, bar) {
            self.clear_trade_state();
            self.note_closed_trades(engine, index);
        }
        if engine.position != 0 && !just_opened && self.stall_time_stop(engine, bar, index) {
            self.clear_trade_state();
            self.note_closed_trades(engine, index);
        }
        if engine.manage_only() {
            self.update_orders(engine, bar, index, just_opened);
            self.last_position = engine.position;
            return;
        }
        self.update_orders(engine, bar, index, just_opened);
        self.update_pivots(index);
        self.update_regime(index);

        let atr = self.atr[index];
        let adx_ready = self.adx[index].is_some();
        let is_trend = adx_ready && self.trend_regime;
        let is_range = adx_ready && !self.trend_regime;
        let cooling = index < self.cooldown_until;

        let atr_ok = match atr {
            Some(value) => {
                self.params.min_atr_pct <= 0.0
                    || (bar.close > 0.0 && value / bar.close >= self.params.min_atr_pct)
            }
            None => false,
        };

        let confirm = self.params.use_sweep_confirm;
        let long_sweep = self.pl_btm.is_some_and(|level| {
            bar.low < level && bar.close > level && (!confirm || bar.close > bar.open)
        });
        let short_sweep = self.ph_top.is_some_and(|level| {
            bar.high > level && bar.close < level && (!confirm || bar.close < bar.open)
        });
        let sweep_long_ok = match (self.pl_btm, atr) {
            (Some(level), Some(atr)) => self.sweep_ok(bar.close - level, atr),
            _ => false,
        };
        let sweep_short_ok = match (self.ph_top, atr) {
            (Some(level), Some(atr)) => self.sweep_ok(level - bar.close, atr),
            _ => false,
        };

        let cross_up = crosses(
            self.di_plus.get(index).copied().flatten(),
            self.di_minus.get(index).copied().flatten(),
            self.di_plus.get(index.wrapping_sub(1)).copied().flatten(),
            self.di_minus.get(index.wrapping_sub(1)).copied().flatten(),
            true,
        );
        let cross_down = crosses(
            self.di_plus.get(index).copied().flatten(),
            self.di_minus.get(index).copied().flatten(),
            self.di_plus.get(index.wrapping_sub(1)).copied().flatten(),
            self.di_minus.get(index.wrapping_sub(1)).copied().flatten(),
            false,
        );

        let ema_ok_long =
            !self.params.use_ema_filter || self.ema[index].is_some_and(|ema| bar.close > ema);
        let ema_ok_short =
            !self.params.use_ema_filter || self.ema[index].is_some_and(|ema| bar.close < ema);
        let obv_long = self.obv_sma[index].is_some_and(|average| self.obv[index] > average);
        let obv_short = self.obv_sma[index].is_some_and(|average| self.obv[index] < average);

        let adx_rising = if !self.params.trend_adx_rising {
            true
        } else {
            match (
                self.adx[index],
                index.checked_sub(1).and_then(|i| self.adx[i]),
            ) {
                (Some(current), Some(previous)) => current > previous,
                _ => false,
            }
        };
        let di_spread_ok = match (self.di_plus[index], self.di_minus[index]) {
            (Some(plus), Some(minus)) => (plus - minus).abs() >= self.params.min_di_spread,
            _ => false,
        };

        let trend_long = self.params.use_trend_mode
            && is_trend
            && cross_up
            && obv_long
            && ema_ok_long
            && adx_rising
            && di_spread_ok
            && atr_ok
            && !cooling;
        let trend_short = self.params.use_trend_mode
            && is_trend
            && cross_down
            && obv_short
            && ema_ok_short
            && adx_rising
            && di_spread_ok
            && atr_ok
            && !cooling;

        if trend_long {
            if let Some(atr) = atr {
                match engine.position {
                    0 => {
                        self.set_trend_levels(bar.close, atr, 1);
                        engine.set_stop(self.stop);
                        engine.set_take(self.limit);
                        engine.submit_entry(1, None);
                    }
                    1 => self.set_trend_levels(bar.close, atr, 1),
                    -1 if self.params.allow_reverse => {
                        self.set_trend_levels(bar.close, atr, 1);
                        engine.set_stop(self.stop);
                        engine.set_take(self.limit);
                        engine.submit_reversal(1, None);
                    }
                    _ => {}
                }
            }
        } else if trend_short {
            if let Some(atr) = atr {
                match engine.position {
                    0 => {
                        self.set_trend_levels(bar.close, atr, -1);
                        engine.set_stop(self.stop);
                        engine.set_take(self.limit);
                        engine.submit_entry(-1, None);
                    }
                    -1 => self.set_trend_levels(bar.close, atr, -1),
                    1 if self.params.allow_reverse => {
                        self.set_trend_levels(bar.close, atr, -1);
                        engine.set_stop(self.stop);
                        engine.set_take(self.limit);
                        engine.submit_reversal(-1, None);
                    }
                    _ => {}
                }
            }
        }

        let range_long = self.params.use_range_mode
            && is_range
            && long_sweep
            && sweep_long_ok
            && engine.position <= 0
            && !self.pl_swept
            && atr_ok
            && !cooling;
        let range_short = self.params.use_range_mode
            && is_range
            && short_sweep
            && sweep_short_ok
            && engine.position >= 0
            && !self.ph_swept
            && atr_ok
            && !cooling;

        if range_long {
            if let Some(atr) = atr {
                match engine.position {
                    0 => {
                        self.pl_swept = true;
                        self.set_range_levels(bar.close, atr, 1);
                        engine.set_stop(self.stop);
                        engine.set_take(self.limit);
                        engine.submit_entry(1, None);
                    }
                    -1 if self.params.allow_reverse => {
                        self.pl_swept = true;
                        self.set_range_levels(bar.close, atr, 1);
                        engine.set_stop(self.stop);
                        engine.set_take(self.limit);
                        engine.submit_reversal(1, None);
                    }
                    _ => {}
                }
            }
        } else if range_short {
            if let Some(atr) = atr {
                match engine.position {
                    0 => {
                        self.ph_swept = true;
                        self.set_range_levels(bar.close, atr, -1);
                        engine.set_stop(self.stop);
                        engine.set_take(self.limit);
                        engine.submit_entry(-1, None);
                    }
                    1 if self.params.allow_reverse => {
                        self.ph_swept = true;
                        self.set_range_levels(bar.close, atr, -1);
                        engine.set_stop(self.stop);
                        engine.set_take(self.limit);
                        engine.submit_reversal(-1, None);
                    }
                    _ => {}
                }
            }
        }

        self.last_position = engine.position;
    }
}

fn crosses(
    current_left: Option<f64>,
    current_right: Option<f64>,
    previous_left: Option<f64>,
    previous_right: Option<f64>,
    up: bool,
) -> bool {
    let (Some(left), Some(right), Some(previous_left), Some(previous_right)) =
        (current_left, current_right, previous_left, previous_right)
    else {
        return false;
    };
    if up {
        previous_left <= previous_right && left > right
    } else {
        previous_left >= previous_right && left < right
    }
}

fn ema_series(values: &[f64], length: usize) -> Vec<Option<f64>> {
    let mut out = vec![None; values.len()];
    if length == 0 || values.len() < length {
        return out;
    }
    let seed = values[..length].iter().sum::<f64>() / length as f64;
    out[length - 1] = Some(seed);
    let alpha = 2.0 / (length as f64 + 1.0);
    for index in length..values.len() {
        let previous = out[index - 1].expect("ema was seeded");
        out[index] = Some(values[index] * alpha + previous * (1.0 - alpha));
    }
    out
}

fn pivot_levels(bars: &[Bar], left: usize, right: usize) -> (Vec<Option<f64>>, Vec<Option<f64>>) {
    let mut highs = vec![None; bars.len()];
    let mut lows = vec![None; bars.len()];
    if right == 0 || bars.len() <= right {
        return (highs, lows);
    }
    for index in right..bars.len() {
        let pivot = index - right;
        if pivot < left {
            continue;
        }
        let start = pivot - left;
        let end = pivot + right;
        let mut is_high = true;
        let mut is_low = true;
        for neighbor in start..=end {
            if neighbor == pivot {
                continue;
            }
            if bars[neighbor].high >= bars[pivot].high {
                is_high = false;
            }
            if bars[neighbor].low <= bars[pivot].low {
                is_low = false;
            }
        }
        if is_high {
            highs[index] = Some(bars[pivot].high);
        }
        if is_low {
            lows[index] = Some(bars[pivot].low);
        }
    }
    (highs, lows)
}

fn number(map: &ParamMap, name: &str, default: f64) -> f64 {
    map.get(name).map(|value| value.as_f64()).unwrap_or(default)
}

fn integer(map: &ParamMap, name: &str, default: usize) -> usize {
    map.get(name)
        .map(|value| value.as_i64().max(0) as usize)
        .unwrap_or(default)
}

fn flag(map: &ParamMap, name: &str, default: bool) -> bool {
    map.get(name)
        .map(|value| value.as_bool())
        .unwrap_or(default)
}

fn int(name: &str, default: f64, minimum: f64, maximum: f64, step: f64) -> ParamSpec {
    ParamSpec {
        name: name.to_string(),
        kind: ParamKind::Int,
        default: ParamValue::Number(default),
        minimum: Some(minimum),
        maximum: Some(maximum),
        step: Some(step),
    }
}

fn float(name: &str, default: f64, minimum: f64, maximum: f64, step: f64) -> ParamSpec {
    ParamSpec {
        name: name.to_string(),
        kind: ParamKind::Float,
        default: ParamValue::Number(default),
        minimum: Some(minimum),
        maximum: Some(maximum),
        step: Some(step),
    }
}

fn boolean(name: &str, default: bool) -> ParamSpec {
    ParamSpec {
        name: name.to_string(),
        kind: ParamKind::Bool,
        default: ParamValue::Bool(default),
        minimum: None,
        maximum: None,
        step: None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn bar(open: f64, high: f64, low: f64, close: f64) -> Bar {
        Bar {
            ts: 0,
            day: 0,
            open,
            high,
            low,
            close,
            volume: 1.0,
        }
    }

    #[test]
    fn pivot_is_confirmed_right_bars_later() {
        let bars = vec![
            bar(1.0, 1.0, 0.5, 0.6),
            bar(1.0, 2.0, 0.9, 1.5),
            bar(1.5, 5.0, 0.5, 4.0),
            bar(4.0, 4.5, 3.0, 3.5),
            bar(3.5, 4.0, 2.0, 2.5),
        ];
        let (highs, lows) = pivot_levels(&bars, 1, 1);
        assert_eq!(highs[3], Some(5.0));
        assert_eq!(highs[2], None);
        assert_eq!(lows[3], Some(0.5));
    }

    #[test]
    fn crossover_requires_previous_values() {
        assert!(crosses(Some(2.0), Some(1.0), Some(1.0), Some(1.5), true));
        assert!(!crosses(Some(2.0), Some(1.0), None, Some(1.5), true));
        assert!(crosses(Some(1.0), Some(2.0), Some(1.5), Some(1.0), false));
    }
}
