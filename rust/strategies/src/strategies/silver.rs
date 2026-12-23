//! Private port of `silv_sweep_trend` (ADX regimes: trend DMI cross and
//! liquidity sweeps of confirmed pivots).
//!
//! Mirrors `strategies/silv_sweep_trend.pine`: signals are evaluated on the
//! closed bar, entries/reversals fill at the next bar open. Trend trades use
//! fixed ATR stop / R:R target; range trades use ATR stop, ATR target and an
//! ATR trailing stop. Intrabar stops and targets are booked through
//! [`Engine::exit_at`], stop first when a bar touches both.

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
pub(crate) struct SilverParams {
    adx_length: usize,
    adx_threshold: f64,
    obv_sma_length: usize,
    use_ema_filter: bool,
    ema_length: usize,
    atr_length: usize,
    use_trend_mode: bool,
    trend_sl_atr_mult: f64,
    trend_tp_rr: f64,
    use_range_mode: bool,
    pivot_left: usize,
    pivot_right: usize,
    use_sweep_confirm: bool,
    range_sl_atr_mult: f64,
    range_tp_atr_mult: f64,
    range_trail_atr_mult: f64,
}

impl SilverParams {
    fn from_map(map: &ParamMap) -> Self {
        Self {
            adx_length: integer(map, "adx_length", 14),
            adx_threshold: number(map, "adx_threshold", 19.0),
            obv_sma_length: integer(map, "obv_sma_length", 74),
            use_ema_filter: flag(map, "use_ema_filter", false),
            ema_length: integer(map, "ema_length", 50),
            atr_length: integer(map, "atr_length", 14),
            use_trend_mode: flag(map, "use_trend_mode", true),
            trend_sl_atr_mult: number(map, "trend_sl_atr_mult", 2.0),
            trend_tp_rr: number(map, "trend_tp_rr", 4.5),
            use_range_mode: flag(map, "use_range_mode", true),
            pivot_left: integer(map, "pivot_left", 14),
            pivot_right: integer(map, "pivot_right", 3),
            use_sweep_confirm: flag(map, "use_sweep_confirm", true),
            range_sl_atr_mult: number(map, "range_sl_atr_mult", 1.5),
            range_tp_atr_mult: number(map, "range_tp_atr_mult", 4.0),
            range_trail_atr_mult: number(map, "range_trail_atr_mult", 4.0),
        }
    }
}

pub fn silver_param_specs() -> Vec<ParamSpec> {
    vec![
        int("adx_length", 14.0, 1.0, 200.0, 1.0),
        float("adx_threshold", 19.0, 0.0, 100.0, 0.5),
        int("obv_sma_length", 74.0, 1.0, 400.0, 1.0),
        boolean("use_ema_filter", false),
        int("ema_length", 50.0, 1.0, 400.0, 1.0),
        int("atr_length", 14.0, 1.0, 200.0, 1.0),
        boolean("use_trend_mode", true),
        float("trend_sl_atr_mult", 2.0, 0.1, 20.0, 0.1),
        float("trend_tp_rr", 4.5, 0.1, 30.0, 0.1),
        boolean("use_range_mode", true),
        int("pivot_left", 14.0, 1.0, 200.0, 1.0),
        int("pivot_right", 3.0, 1.0, 100.0, 1.0),
        boolean("use_sweep_confirm", true),
        float("range_sl_atr_mult", 1.5, 0.1, 20.0, 0.1),
        float("range_tp_atr_mult", 4.0, 0.1, 30.0, 0.1),
        float("range_trail_atr_mult", 4.0, 0.0, 30.0, 0.1),
    ]
}

pub struct SilverFactory;

impl StrategyFactory for SilverFactory {
    fn strategy_id(&self) -> &str {
        "silv_sweep_trend"
    }

    fn create(&self, params: &ParamMap) -> Box<dyn Strategy> {
        Box::new(SilvSweepTrend::new(SilverParams::from_map(params)))
    }
}

struct SilvSweepTrend {
    params: SilverParams,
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
    trail: Option<f64>,
    last_position: i32,
}

impl SilvSweepTrend {
    fn new(params: SilverParams) -> Self {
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
            trail: None,
            last_position: 0,
        }
    }

    fn clear_trade_state(&mut self) {
        self.entry_kind = EntryKind::None;
        self.stop = None;
        self.limit = None;
        self.trail = None;
    }

    fn set_trend_levels(&mut self, close: f64, atr: f64, side: i32) {
        let risk = self.params.trend_sl_atr_mult * atr;
        self.stop = Some(close - side as f64 * risk);
        self.limit = Some(close + side as f64 * self.params.trend_tp_rr * risk);
        self.trail = None;
        self.entry_kind = EntryKind::Trend;
    }

    fn set_range_levels(&mut self, close: f64, atr: f64, side: i32) {
        self.stop = Some(close - side as f64 * self.params.range_sl_atr_mult * atr);
        self.limit = Some(close + side as f64 * self.params.range_tp_atr_mult * atr);
        self.trail = None;
        self.entry_kind = EntryKind::Range;
    }

    /// Returns true when the position was closed on this bar.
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

    /// Refresh the orders that will be active on the next bar.
    ///
    /// Mirrors `silver_sweep_trend.pine`: in range mode the exit stop is an
    /// ATR trail anchored to the bar close (`close -/+ trail_mult * ATR`),
    /// seeded from the initial range stop so it starts no wider than it, and
    /// ratcheted in the position's favour on every bar. The stop never widens.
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
            self.trail = if engine.manage_only() {
                self.stop
            } else {
                None
            };
        }

        let is_range = self.adx[index].is_some_and(|value| value < self.params.adx_threshold);
        if !is_range {
            self.trail = None;
            engine.set_active_levels(self.stop, self.limit);
            return;
        }
        let Some(atr) = self.atr[index] else {
            engine.set_active_levels(self.stop, self.limit);
            return;
        };
        let long = side > 0;
        let fallback_initial =
            engine.entry_price - side as f64 * self.params.range_sl_atr_mult * atr;
        let initial = if engine.manage_only() {
            engine.seed_stop().unwrap_or(fallback_initial)
        } else {
            fallback_initial
        };
        let raw = bar.close - side as f64 * self.params.range_trail_atr_mult * atr;
        let trail = ratchet_trail(self.trail, raw, initial, long);
        self.trail = Some(trail);
        self.stop = Some(trail);
        let fallback_limit = engine.entry_price + side as f64 * self.params.range_tp_atr_mult * atr;
        self.limit = Some(if engine.manage_only() {
            engine.seed_take().unwrap_or(fallback_limit)
        } else {
            fallback_limit
        });
        self.entry_kind = EntryKind::Range;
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
}

impl Strategy for SilvSweepTrend {
    fn name(&self) -> &str {
        "silv_sweep_trend"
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
        self.clear_trade_state();
        self.last_position = 0;
    }

    fn seed_trade(&mut self, engine: &mut Engine<'_>, bar: &Bar, side: i32) {
        let index = engine.index;
        let ref_index = index.saturating_sub(1);
        let ref_bar = engine.bars().get(ref_index).copied().unwrap_or(*bar);
        let atr = self.atr.get(ref_index).copied().flatten();
        let is_range = self
            .adx
            .get(ref_index)
            .copied()
            .flatten()
            .is_some_and(|value| value < self.params.adx_threshold);
        match atr {
            Some(value) if is_range => self.set_range_levels(ref_bar.close, value, side),
            Some(value) => self.set_trend_levels(ref_bar.close, value, side),
            None => {
                self.entry_kind = if is_range {
                    EntryKind::Range
                } else {
                    EntryKind::Trend
                };
                self.trail = None;
            }
        }
        if let Some(stop) = engine.seed_stop() {
            self.stop = Some(stop);
        }
        if let Some(take) = engine.seed_take() {
            self.limit = Some(take);
        }
        self.trail = None;
        if self.stop.is_some() || self.limit.is_some() {
            engine.set_stop(self.stop);
            engine.set_take(self.limit);
            engine.set_active_levels(self.stop, self.limit);
        }
    }

    fn on_bar(&mut self, engine: &mut Engine<'_>, bar: &Bar) {
        let index = engine.index;
        let just_opened = self.last_position != engine.position;
        if engine.position != 0 && !just_opened && self.check_exits(engine, bar) {
            self.clear_trade_state();
        }
        if engine.manage_only() {
            self.update_orders(engine, bar, index, just_opened);
            self.last_position = engine.position;
            return;
        }
        self.update_orders(engine, bar, index, just_opened);

        self.update_pivots(index);

        let atr = self.atr[index];
        let is_trend = self
            .adx
            .get(index)
            .copied()
            .flatten()
            .is_some_and(|value| value > self.params.adx_threshold);
        let is_range = self
            .adx
            .get(index)
            .copied()
            .flatten()
            .is_some_and(|value| value < self.params.adx_threshold);

        let confirm = self.params.use_sweep_confirm;
        let long_sweep = self.pl_btm.is_some_and(|level| {
            bar.low < level && bar.close > level && (!confirm || bar.close > bar.open)
        });
        let short_sweep = self.ph_top.is_some_and(|level| {
            bar.high > level && bar.close < level && (!confirm || bar.close < bar.open)
        });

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

        let trend_long =
            self.params.use_trend_mode && is_trend && cross_up && obv_long && ema_ok_long;
        let trend_short =
            self.params.use_trend_mode && is_trend && cross_down && obv_short && ema_ok_short;

        if trend_long {
            if let Some(atr) = atr {
                self.set_trend_levels(bar.close, atr, 1);
                engine.set_stop(self.stop);
                engine.set_take(self.limit);
                match engine.position {
                    1 => {}
                    -1 => engine.submit_reversal(1, None),
                    _ => engine.submit_entry(1, None),
                }
            }
        } else if trend_short {
            if let Some(atr) = atr {
                self.set_trend_levels(bar.close, atr, -1);
                engine.set_stop(self.stop);
                engine.set_take(self.limit);
                match engine.position {
                    -1 => {}
                    1 => engine.submit_reversal(-1, None),
                    _ => engine.submit_entry(-1, None),
                }
            }
        }

        let range_long = self.params.use_range_mode
            && is_range
            && long_sweep
            && engine.position <= 0
            && !self.pl_swept;
        let range_short = self.params.use_range_mode
            && is_range
            && short_sweep
            && engine.position >= 0
            && !self.ph_swept;

        if range_long {
            if let Some(atr) = atr {
                self.pl_swept = true;
                self.set_range_levels(bar.close, atr, 1);
                engine.set_stop(self.stop);
                engine.set_take(self.limit);
                match engine.position {
                    -1 => engine.submit_reversal(1, None),
                    _ => engine.submit_entry(1, None),
                }
            }
        } else if range_short {
            if let Some(atr) = atr {
                self.ph_swept = true;
                self.set_range_levels(bar.close, atr, -1);
                engine.set_stop(self.stop);
                engine.set_take(self.limit);
                match engine.position {
                    1 => engine.submit_reversal(-1, None),
                    _ => engine.submit_entry(-1, None),
                }
            }
        }

        self.last_position = engine.position;
    }
}

/// Seed or ratchet the range trailing stop in the position's favour.
fn ratchet_trail(previous: Option<f64>, raw: f64, initial: f64, long: bool) -> f64 {
    match previous {
        Some(current) if long => current.max(raw),
        Some(current) => current.min(raw),
        None if long => raw.max(initial),
        None => raw.min(initial),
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

/// Levels are stored at the bar where the pivot is confirmed (right bars
/// after the pivot itself), like `ta.pivothigh` / `ta.pivotlow`.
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
    fn range_trail_only_tightens_like_pine() {
        assert_eq!(ratchet_trail(Some(44.48), 44.51, 44.48, false), 44.48);
        assert_eq!(ratchet_trail(None, 45.0, 44.48, false), 44.48);
        assert_eq!(ratchet_trail(Some(44.48), 44.10, 44.48, false), 44.10);
        assert_eq!(ratchet_trail(Some(100.5), 100.2, 100.5, true), 100.5);
        assert_eq!(ratchet_trail(None, 99.0, 100.5, true), 100.5);
        assert_eq!(ratchet_trail(Some(100.5), 101.0, 100.5, true), 101.0);
    }

    #[test]
    fn crossover_requires_previous_values() {
        assert!(crosses(Some(2.0), Some(1.0), Some(1.0), Some(1.5), true));
        assert!(!crosses(Some(2.0), Some(1.0), None, Some(1.5), true));
        assert!(crosses(Some(1.0), Some(2.0), Some(1.5), Some(1.0), false));
    }

    #[test]
    fn seeded_levels_survive_the_replay_entry() {
        use strategy_core::Instrument;
        use strategy_optimizer::live::run_live_seeded;
        use strategy_optimizer::{ParamMap, RunSettings};

        let bars = vec![
            Bar {
                ts: 1,
                day: 1,
                open: 100.0,
                high: 101.0,
                low: 99.0,
                close: 100.0,
                volume: 1.0,
            },
            Bar {
                ts: 3600,
                day: 1,
                open: 100.0,
                high: 100.5,
                low: 99.5,
                close: 100.0,
                volume: 1.0,
            },
            Bar {
                ts: 7200,
                day: 1,
                open: 100.0,
                high: 100.5,
                low: 97.5,
                close: 99.0,
                volume: 1.0,
            },
        ];
        let instrument = Instrument {
            secid: "TEST".to_string(),
            asset: "TEST".to_string(),
            short_name: "TEST".to_string(),
            min_step: 0.01,
            step_price: 0.01,
            initial_margin: 0.0,
            last_trade_date: String::new(),
            commission: 0.0,
            slippage_ticks: 0,
            currency: "RUB".to_string(),
            lot_volume: 1.0,
            quote_currency: "RUB".to_string(),
            slippage_pct: 0.0,
            commission_pct: 0.0,
        };
        let settings = RunSettings {
            qty: 1,
            initial_cash: 100_000.0,
            risk_pct: 0.0,
            max_notional_pct: 100.0,
            record_levels: true,
        };
        let result = run_live_seeded(
            &bars,
            &instrument,
            &settings,
            &SilverFactory,
            &ParamMap::new(),
            1,
            1,
            100.0,
            Some(98.0),
            Some(103.0),
        );
        let trade = result.trades.last().expect("one replay trade");
        assert_eq!(trade.exit_price, 98.0);
        assert_eq!(trade.stop_price, Some(98.0));
        assert_eq!(trade.take_price, Some(103.0));
    }
}
