//! Rust port of the Pine strategy `silver_fvg_trend_continuation_30m`.
//!
//! Entry: LuxAlgo-style fair-value gap (FVG) that appears inside a multi-bar
//! "stream" of one-direction candles (optionally with above-average volume)
//! and is retested after `min_bars_after_fvg` bars. The retest needs a reversal
//! confirmation (`simple`, `close_ce` or `engulfing`) and, optionally, an EMA
//! trend filter (price and EMA must agree on direction).
//!
//! Exit: hard stop beyond the FVG edge plus an ATR buffer, an R:R take profit
//! and an optional ATR trailing stop that activates only after the trade earns
//! `trail_start_r` of the initial risk. The take profit never moves.

use strategy_core::ta::{rma, sma, true_ranges};
use strategy_core::{Bar, Engine, Strategy};
use strategy_optimizer::{ParamKind, ParamMap, ParamSpec, ParamValue, StrategyFactory};

#[derive(Clone, Copy, Debug, PartialEq)]
enum ConfirmMode {
    Simple,
    CloseCe,
    Engulfing,
}

impl ConfirmMode {
    fn from_int(value: i64) -> Self {
        match value {
            0 => Self::Simple,
            2 => Self::Engulfing,
            _ => Self::CloseCe,
        }
    }
}

#[derive(Clone, Copy)]
struct FvgRecord {
    max: f64,
    min: f64,
    is_bull: bool,
    bar_idx: usize,
    used: bool,
}

#[derive(Clone, Copy)]
pub(crate) struct SilverFvgParams {
    threshold_pct: f64,
    auto_threshold: bool,
    req_stream: bool,
    stream_bars: usize,
    stream_min_atr: f64,
    req_volume: bool,
    volume_mult: f64,
    use_trend_filter: bool,
    trend_ema_len: usize,
    ema_slope_bars: usize,
    ema_slope_min: f64,
    min_bars_after_fvg: usize,
    max_age_bars: usize,
    one_trade_per_fvg: bool,
    confirm_mode: ConfirmMode,
    sl_buffer_atr: f64,
    tp_rr: f64,
    use_trailing: bool,
    trail_atr_mult: f64,
    trail_start_r: f64,
    atr_len: usize,
    vol_period: usize,
}

impl SilverFvgParams {
    fn from_map(map: &ParamMap) -> Self {
        Self {
            threshold_pct: number(map, "threshold_pct", 0.05),
            auto_threshold: flag(map, "auto_threshold", false),
            req_stream: flag(map, "req_stream", true),
            stream_bars: integer(map, "stream_bars", 2).max(1),
            stream_min_atr: number(map, "stream_min_atr", 1.0),
            req_volume: flag(map, "req_volume", true),
            volume_mult: number(map, "volume_mult", 1.3),
            use_trend_filter: flag(map, "use_trend_filter", true),
            trend_ema_len: integer(map, "trend_ema_len", 200).max(1),
            ema_slope_bars: integer(map, "ema_slope_bars", 5).max(1),
            ema_slope_min: number(map, "ema_slope_min", 0.1),
            min_bars_after_fvg: integer(map, "min_bars_after_fvg", 2),
            max_age_bars: integer(map, "max_age_bars", 60),
            one_trade_per_fvg: flag(map, "one_trade_per_fvg", true),
            confirm_mode: ConfirmMode::from_int(integer(map, "confirm_mode", 1) as i64),
            sl_buffer_atr: number(map, "sl_buffer_atr", 0.5),
            tp_rr: number(map, "tp_rr", 3.0),
            use_trailing: flag(map, "use_trailing", true),
            trail_atr_mult: number(map, "trail_atr_mult", 2.0),
            trail_start_r: number(map, "trail_start_r", 1.0),
            atr_len: integer(map, "atr_len", 14).max(1),
            vol_period: integer(map, "vol_period", 20).max(1),
        }
    }
}

pub fn silver_fvg_param_specs() -> Vec<ParamSpec> {
    vec![
        float("threshold_pct", 0.05, 0.0, 5.0, 0.05),
        boolean("auto_threshold", false),
        boolean("req_stream", true),
        int("stream_bars", 2.0, 2.0, 10.0, 1.0),
        float("stream_min_atr", 1.0, 1.0, 10.0, 0.5),
        boolean("req_volume", true),
        float("volume_mult", 1.3, 1.0, 10.0, 0.1),
        boolean("use_trend_filter", true),
        int("trend_ema_len", 200.0, 50.0, 500.0, 10.0),
        int("ema_slope_bars", 5.0, 2.0, 20.0, 1.0),
        float("ema_slope_min", 0.1, 0.0, 5.0, 0.1),
        int("min_bars_after_fvg", 2.0, 1.0, 20.0, 1.0),
        int("max_age_bars", 60.0, 5.0, 300.0, 5.0),
        boolean("one_trade_per_fvg", true),
        int("confirm_mode", 1.0, 0.0, 2.0, 1.0),
        float("sl_buffer_atr", 0.5, 0.0, 10.0, 0.5),
        float("tp_rr", 3.0, 0.0, 20.0, 0.5),
        boolean("use_trailing", true),
        float("trail_atr_mult", 2.0, 0.5, 20.0, 0.5),
        float("trail_start_r", 1.0, 0.5, 10.0, 0.5),
        int("atr_len", 14.0, 2.0, 100.0, 1.0),
        int("vol_period", 20.0, 2.0, 100.0, 1.0),
    ]
}

pub struct SilverFvgFactory;

impl StrategyFactory for SilverFvgFactory {
    fn strategy_id(&self) -> &str {
        "silv_fvg_trend"
    }

    fn create(&self, params: &ParamMap) -> Box<dyn Strategy> {
        Box::new(SilvFvgTrend::new(SilverFvgParams::from_map(params)))
    }
}

struct SilvFvgTrend {
    params: SilverFvgParams,
    opens: Vec<f64>,
    highs: Vec<f64>,
    lows: Vec<f64>,
    closes: Vec<f64>,
    volumes: Vec<f64>,
    atr: Vec<Option<f64>>,
    vol_sma: Vec<Option<f64>>,
    ema: Vec<Option<f64>>,
    cum_ratio: Vec<f64>,
    records: Vec<FvgRecord>,

    entry_ref: f64,
    init_risk: f64,
    tp: Option<f64>,
    trail: f64,
    hh: Option<f64>,
    ll: Option<f64>,
}

impl SilvFvgTrend {
    fn new(params: SilverFvgParams) -> Self {
        Self {
            params,
            opens: Vec::new(),
            highs: Vec::new(),
            lows: Vec::new(),
            closes: Vec::new(),
            volumes: Vec::new(),
            atr: Vec::new(),
            vol_sma: Vec::new(),
            ema: Vec::new(),
            cum_ratio: Vec::new(),
            records: Vec::new(),
            entry_ref: 0.0,
            init_risk: 0.0,
            tp: None,
            trail: 0.0,
            hh: None,
            ll: None,
        }
    }

    fn clear_trade_state(&mut self) {
        self.entry_ref = 0.0;
        self.init_risk = 0.0;
        self.tp = None;
        self.trail = 0.0;
        self.hh = None;
        self.ll = None;
    }

    fn stream_flags(&self, index: usize, atr: Option<f64>) -> (bool, bool) {
        let Some(atr) = atr else {
            return (false, false);
        };
        let bars = self.params.stream_bars;
        if bars == 0 || index < bars {
            return (false, false);
        }
        let mut bull = true;
        let mut bear = true;
        for step in 0..bars {
            let position = index - step;
            if self.closes[position] <= self.opens[position] {
                bull = false;
            }
            if self.closes[position] >= self.opens[position] {
                bear = false;
            }
        }
        let bull_size = self.closes[index] - self.closes[index - bars];
        let bear_size = self.closes[index - bars] - self.closes[index];
        let bull_valid = bull && bull_size > atr * self.params.stream_min_atr;
        let bear_valid = bear && bear_size > atr * self.params.stream_min_atr;
        if !self.params.req_stream {
            return (bull_valid, bear_valid);
        }
        let average = (0..bars)
            .map(|step| self.volumes[index - step])
            .sum::<f64>()
            / bars as f64;
        let high_volume = self
            .vol_sma
            .get(index)
            .copied()
            .flatten()
            .is_some_and(|average_volume| {
                average_volume > 0.0 && average > average_volume * self.params.volume_mult
            });
        let volume_ok = !self.params.req_volume || high_volume;
        (bull_valid && volume_ok, bear_valid && volume_ok)
    }

    fn threshold(&self, index: usize) -> f64 {
        if self.params.auto_threshold {
            self.cum_ratio
                .get(index)
                .copied()
                .map(|cumulative| cumulative / index.max(1) as f64)
                .unwrap_or(0.0)
        } else {
            self.params.threshold_pct / 100.0
        }
    }

    fn detect_fvg(
        &self,
        index: usize,
        bar: &Bar,
        bull_stream: bool,
        bear_stream: bool,
    ) -> Option<FvgRecord> {
        if index < 2 {
            return None;
        }
        let high_two = self.highs[index - 2];
        let low_two = self.lows[index - 2];
        let close_previous = self.closes[index - 1];
        let threshold = self.threshold(index);
        let bull_fvg = bull_stream
            && high_two > 0.0
            && bar.low > high_two
            && close_previous > high_two
            && (bar.low - high_two) / high_two > threshold;
        let bear_fvg = bear_stream
            && bar.high > 0.0
            && bar.high < low_two
            && close_previous < low_two
            && (low_two - bar.high) / bar.high > threshold;
        if bull_fvg {
            return Some(FvgRecord {
                max: bar.low,
                min: high_two,
                is_bull: true,
                bar_idx: index,
                used: false,
            });
        }
        if bear_fvg {
            return Some(FvgRecord {
                max: low_two,
                min: bar.high,
                is_bull: false,
                bar_idx: index,
                used: false,
            });
        }
        None
    }

    fn prune_records(&mut self, close: f64) {
        let mut index = self.records.len();
        while index > 0 {
            index -= 1;
            let record = self.records[index];
            let dead = if record.is_bull {
                close < record.min
            } else {
                close > record.max
            };
            if dead {
                self.records.remove(index);
            }
        }
    }

    fn find_touch(
        &self,
        index: usize,
        bar: &Bar,
    ) -> (Option<f64>, Option<f64>, bool, bool) {
        let mut touch_min = None;
        let mut touch_max = None;
        let mut bull_touch = false;
        let mut bear_touch = false;
        for record in &self.records {
            if self.params.one_trade_per_fvg && record.used {
                continue;
            }
            let age = index.saturating_sub(record.bar_idx);
            if age < self.params.min_bars_after_fvg || age > self.params.max_age_bars {
                continue;
            }
            if record.is_bull && bar.low <= record.max && bar.high >= record.min {
                bull_touch = true;
                touch_min = Some(record.min);
                touch_max = Some(record.max);
            }
            if !record.is_bull && bar.high >= record.min && bar.low <= record.max {
                bear_touch = true;
                touch_min = Some(record.min);
                touch_max = Some(record.max);
            }
        }
        (touch_min, touch_max, bull_touch, bear_touch)
    }

    fn confirmation(
        &self,
        index: usize,
        bar: &Bar,
        touch_min: Option<f64>,
        touch_max: Option<f64>,
    ) -> (bool, bool) {
        let (Some(minimum), Some(maximum)) = (touch_min, touch_max) else {
            return (false, false);
        };
        let center = (minimum + maximum) / 2.0;
        let previous_close = index.checked_sub(1).map(|position| self.closes[position]);
        let previous_high = index.checked_sub(1).map(|position| self.highs[position]);
        let previous_low = index.checked_sub(1).map(|position| self.lows[position]);
        match self.params.confirm_mode {
            ConfirmMode::Simple => (
                bar.close > bar.open && previous_close.is_some_and(|value| bar.close > value),
                bar.close < bar.open && previous_close.is_some_and(|value| bar.close < value),
            ),
            ConfirmMode::CloseCe => (
                bar.close > bar.open && bar.close > center,
                bar.close < bar.open && bar.close < center,
            ),
            ConfirmMode::Engulfing => (
                bar.close > bar.open
                    && previous_high.is_some_and(|value| bar.close > value)
                    && previous_close.is_some_and(|value| bar.open < value),
                bar.close < bar.open
                    && previous_low.is_some_and(|value| bar.close < value)
                    && previous_close.is_some_and(|value| bar.open > value),
            ),
        }
    }

    fn trend_allows(&self, index: usize, bar: &Bar) -> (bool, bool) {
        if !self.params.use_trend_filter {
            return (true, true);
        }
        let Some(current) = self.ema.get(index).copied().flatten() else {
            return (false, false);
        };
        let Some(previous) = index
            .checked_sub(self.params.ema_slope_bars)
            .and_then(|position| self.ema.get(position).copied().flatten())
        else {
            return (false, false);
        };
        if previous == 0.0 {
            return (false, false);
        }
        let slope = (current - previous) / previous * 100.0;
        let up = current > previous && slope > self.params.ema_slope_min;
        let down = current < previous && slope < -self.params.ema_slope_min;
        (up && bar.close > current, down && bar.close < current)
    }

    fn mark_used(&mut self, touch_min: f64, touch_max: f64) {
        for record in &mut self.records {
            if record.min == touch_min && record.max == touch_max {
                record.used = true;
                break;
            }
        }
    }

    fn set_long_levels(&mut self, close: f64, atr: f64, fvg_min: f64, high: f64) {
        self.entry_ref = close;
        let hard_stop = fvg_min - atr * self.params.sl_buffer_atr;
        self.init_risk = close - hard_stop;
        self.tp = Some(close + self.init_risk * self.params.tp_rr);
        self.trail = hard_stop;
        self.hh = Some(high);
        self.ll = None;
    }

    fn set_short_levels(&mut self, close: f64, atr: f64, fvg_max: f64, low: f64) {
        self.entry_ref = close;
        let hard_stop = fvg_max + atr * self.params.sl_buffer_atr;
        self.init_risk = hard_stop - close;
        self.tp = Some(close - self.init_risk * self.params.tp_rr);
        self.trail = hard_stop;
        self.ll = Some(low);
        self.hh = None;
    }

    /// Book the active stop/take on this bar. On the fill bar the stop comes
    /// from the signal bar, so an intrabar hit is honoured like in Pine.
    fn check_exits(&self, engine: &mut Engine<'_>, bar: &Bar) -> bool {
        let side = engine.position;
        if side == 0 {
            return false;
        }
        let stop = self.trail;
        let limit = self.tp;
        if side > 0 {
            if bar.open <= stop {
                engine.exit_at(bar.open, "SL");
                return true;
            }
            if let Some(limit) = limit {
                if bar.open >= limit {
                    engine.exit_at(bar.open, "TP");
                    return true;
                }
            }
            if bar.low <= stop {
                engine.exit_at(stop, "SL");
                return true;
            }
            if let Some(limit) = limit {
                if bar.high >= limit {
                    engine.exit_at(limit, "TP");
                    return true;
                }
            }
        } else {
            if bar.open >= stop {
                engine.exit_at(bar.open, "SL");
                return true;
            }
            if let Some(limit) = limit {
                if bar.open <= limit {
                    engine.exit_at(bar.open, "TP");
                    return true;
                }
            }
            if bar.high >= stop {
                engine.exit_at(stop, "SL");
                return true;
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

    fn update_trailing(&mut self, engine: &mut Engine<'_>, bar: &Bar) {
        let side = engine.position;
        if side == 0 {
            return;
        }
        let atr = self.atr.get(engine.index).copied().flatten();
        if side > 0 {
            self.hh = Some(self.hh.map_or(bar.high, |value| value.max(bar.high)));
            if self.params.use_trailing
                && bar.close - self.entry_ref >= self.params.trail_start_r * self.init_risk
            {
                if let (Some(high), Some(atr)) = (self.hh, atr) {
                    self.trail = self.trail.max(high - atr * self.params.trail_atr_mult);
                }
            }
        } else {
            self.ll = Some(self.ll.map_or(bar.low, |value| value.min(bar.low)));
            if self.params.use_trailing
                && self.entry_ref - bar.close >= self.params.trail_start_r * self.init_risk
            {
                if let (Some(low), Some(atr)) = (self.ll, atr) {
                    self.trail = self.trail.min(low + atr * self.params.trail_atr_mult);
                }
            }
        }
        engine.set_active_levels(Some(self.trail), self.tp);
    }
}

impl Strategy for SilvFvgTrend {
    fn name(&self) -> &str {
        "silv_fvg_trend"
    }

    fn prepare(&mut self, bars: &[Bar]) {
        self.opens = bars.iter().map(|bar| bar.open).collect();
        self.highs = bars.iter().map(|bar| bar.high).collect();
        self.lows = bars.iter().map(|bar| bar.low).collect();
        self.closes = bars.iter().map(|bar| bar.close).collect();
        self.volumes = bars.iter().map(|bar| bar.volume).collect();
        self.atr = rma(&true_ranges(bars), self.params.atr_len);
        self.vol_sma = sma(&self.volumes, self.params.vol_period);
        self.ema = ema_series(&self.closes, self.params.trend_ema_len);
        let mut cumulative = 0.0;
        self.cum_ratio = bars
            .iter()
            .map(|bar| {
                if bar.low > 0.0 {
                    cumulative += (bar.high - bar.low) / bar.low;
                }
                cumulative
            })
            .collect();
        self.records.clear();
        self.clear_trade_state();
    }

    fn seed_trade(&mut self, engine: &mut Engine<'_>, bar: &Bar, side: i32) {
        let entry = engine.entry_price;
        let index = engine.index;
        let atr = self.atr.get(index).copied().flatten().unwrap_or(0.0);
        let stop = engine.seed_stop().unwrap_or_else(|| {
            let risk = if atr > 0.0 { atr } else { entry * 0.01 };
            entry - side as f64 * risk
        });
        self.entry_ref = entry;
        self.init_risk = (entry - stop).abs();
        self.trail = stop;
        self.tp = engine.seed_take().or_else(|| {
            (self.init_risk > 0.0).then(|| entry + side as f64 * self.init_risk * self.params.tp_rr)
        });
        self.hh = if side > 0 { Some(bar.high) } else { None };
        self.ll = if side < 0 { Some(bar.low) } else { None };
        engine.set_active_levels(Some(self.trail), self.tp);
    }

    fn on_bar(&mut self, engine: &mut Engine<'_>, bar: &Bar) {
        let index = engine.index;
        let atr = self.atr.get(index).copied().flatten();

        if engine.position != 0 {
            if self.check_exits(engine, bar) {
                self.clear_trade_state();
            } else {
                self.update_trailing(engine, bar);
            }
        }
        if engine.manage_only() {
            return;
        }

        let (bull_stream, bear_stream) = self.stream_flags(index, atr);
        if let Some(record) = self.detect_fvg(index, bar, bull_stream, bear_stream) {
            self.records.insert(0, record);
        }
        self.prune_records(bar.close);

        let (touch_min, touch_max, bull_touch, bear_touch) = self.find_touch(index, bar);
        let (bull_reversal, bear_reversal) =
            self.confirmation(index, bar, touch_min, touch_max);
        let (allow_long, allow_short) = self.trend_allows(index, bar);

        let long_condition = bull_touch && bull_reversal && allow_long && engine.position <= 0;
        let short_condition = bear_touch && bear_reversal && allow_short && engine.position >= 0;

        if long_condition {
            if let (Some(minimum), Some(maximum)) = (touch_min, touch_max) {
                self.mark_used(minimum, maximum);
            }
            if let (Some(atr), Some(minimum)) = (atr, touch_min) {
                self.set_long_levels(bar.close, atr, minimum, bar.high);
                engine.set_stop(Some(self.trail));
                engine.set_take(self.tp);
                match engine.position {
                    0 => engine.submit_entry(1, None),
                    -1 => engine.submit_reversal(1, None),
                    _ => {}
                }
            }
        } else if short_condition {
            if let (Some(minimum), Some(maximum)) = (touch_min, touch_max) {
                self.mark_used(minimum, maximum);
            }
            if let (Some(atr), Some(maximum)) = (atr, touch_max) {
                self.set_short_levels(bar.close, atr, maximum, bar.low);
                engine.set_stop(Some(self.trail));
                engine.set_take(self.tp);
                match engine.position {
                    0 => engine.submit_entry(-1, None),
                    1 => engine.submit_reversal(-1, None),
                    _ => {}
                }
            }
        }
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
    fn ema_is_seeded_with_sma() {
        let values = [1.0, 2.0, 3.0, 4.0, 5.0];
        let ema = ema_series(&values, 3);
        assert_eq!(ema[1], None);
        assert_eq!(ema[2], Some(2.0));
        assert!(ema[3].is_some());
    }

    #[test]
    fn confirm_mode_maps_ints() {
        assert_eq!(ConfirmMode::from_int(0), ConfirmMode::Simple);
        assert_eq!(ConfirmMode::from_int(1), ConfirmMode::CloseCe);
        assert_eq!(ConfirmMode::from_int(2), ConfirmMode::Engulfing);
        assert_eq!(ConfirmMode::from_int(9), ConfirmMode::CloseCe);
    }

    #[test]
    fn stream_requires_one_direction_candles() {
        let params = SilverFvgParams::from_map(&ParamMap::new());
        let mut strategy = SilvFvgTrend::new(params);
        strategy.params.req_volume = false;
        strategy.opens = vec![1.0, 1.0, 1.0];
        strategy.closes = vec![1.5, 1.6, 1.7];
        strategy.volumes = vec![1.0, 1.0, 1.0];
        strategy.vol_sma = vec![None, None, Some(1.0)];
        let (bull, bear) = strategy.stream_flags(2, Some(0.05));
        assert!(bull);
        assert!(!bear);

        strategy.closes[1] = 0.9;
        let (bull, bear) = strategy.stream_flags(2, Some(0.05));
        assert!(!bull);
        assert!(!bear);
    }

    #[test]
    fn record_is_pruned_when_price_leaves_the_gap() {
        let params = SilverFvgParams::from_map(&ParamMap::new());
        let mut strategy = SilvFvgTrend::new(params);
        strategy.records = vec![
            FvgRecord {
                max: 100.0,
                min: 99.0,
                is_bull: true,
                bar_idx: 0,
                used: false,
            },
            FvgRecord {
                max: 110.0,
                min: 109.0,
                is_bull: false,
                bar_idx: 0,
                used: false,
            },
        ];
        strategy.prune_records(98.5);
        assert_eq!(strategy.records.len(), 1);
        assert!(!strategy.records[0].is_bull);
        let _ = bar(1.0, 1.0, 1.0, 1.0);
    }
}
