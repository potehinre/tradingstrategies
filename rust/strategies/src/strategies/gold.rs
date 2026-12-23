//! Private port of `gold_vwap_ema_htf` (VWAP pullback + HTF EMA + ER).
//!
//! Mirrors `backtest/strategies/gold_vwap_ema_htf.py`: session VWAP, ATR
//! ratcheting stop, previous completed HTF candle vs its EMA and the Kaufman
//! efficiency ratio. Orders fill at the next bar open, like the Python engine.

use std::collections::HashMap;

use strategy_core::ta::{efficiency_ratio, rma, rolling_max, rolling_min, true_ranges};
use strategy_core::{Bar, Engine, Strategy};
use strategy_optimizer::{ParamKind, ParamMap, ParamSpec, ParamValue, StrategyFactory};

const HTF_ANCHOR_MINUTES: i64 = 60;

#[derive(Clone, Copy)]
pub(crate) struct GoldParams {
    slope_bars: usize,
    slope_threshold: f64,
    pullback_bars: usize,
    pullback_pct: f64,
    atr_length: usize,
    atr_multiplier: f64,
    use_htf_filter: bool,
    htf_minutes: usize,
    htf_ema_length: usize,
    htf_shift: usize,
    use_er_filter: bool,
    er_length: usize,
    min_er: f64,
    htf_anchor_minutes: i64,
    /// Session VWAP timezone offset in hours (Pine's `default_vwap_offset_hours`).
    vwap_offset_hours: i64,
    /// Timezone of the CSV timestamps; the BlackBull/TV dump is +07.
    data_offset_hours: i64,
}

impl GoldParams {
    fn from_map(map: &ParamMap) -> Self {
        Self {
            slope_bars: integer(map, "slope_bars", 8),
            slope_threshold: number(map, "slope_threshold", 3.9),
            pullback_bars: integer(map, "pullback_bars", 4),
            pullback_pct: number(map, "pullback_pct", 0.5),
            atr_length: integer(map, "atr_length", 14),
            atr_multiplier: number(map, "atr_multiplier", 2.5),
            use_htf_filter: flag(map, "use_htf_filter", true),
            htf_minutes: integer(map, "htf_minutes", 240),
            htf_ema_length: integer(map, "htf_ema_length", 50),
            htf_shift: integer(map, "htf_shift", 0),
            use_er_filter: flag(map, "use_er_filter", true),
            er_length: integer(map, "er_length", 10),
            min_er: number(map, "min_er", 0.40),
            htf_anchor_minutes: HTF_ANCHOR_MINUTES,
            vwap_offset_hours: 2,
            data_offset_hours: 7,
        }
    }
}

pub fn gold_param_specs() -> Vec<ParamSpec> {
    vec![
        int("slope_bars", 8.0, 1.0, 200.0, 1.0),
        float("slope_threshold", 3.9, 0.0, 100.0, 0.1),
        int("pullback_bars", 4.0, 1.0, 100.0, 1.0),
        float("pullback_pct", 0.5, 0.0, 10.0, 0.1),
        int("atr_length", 14.0, 1.0, 200.0, 1.0),
        float("atr_multiplier", 2.5, 0.1, 20.0, 0.1),
        boolean("use_htf_filter", true),
        int("htf_minutes", 240.0, 1.0, 1440.0, 1.0),
        int("htf_ema_length", 50.0, 1.0, 200.0, 1.0),
        int("htf_shift", 0.0, 0.0, 10.0, 1.0),
        boolean("use_er_filter", true),
        int("er_length", 10.0, 1.0, 200.0, 1.0),
        float("min_er", 0.40, 0.0, 1.0, 0.05),
    ]
}

pub struct GoldFactory;

impl StrategyFactory for GoldFactory {
    fn strategy_id(&self) -> &str {
        "gold_vwap_ema_htf"
    }

    fn create(&self, params: &ParamMap) -> Box<dyn Strategy> {
        Box::new(GoldVwapEmaHtf::new(GoldParams::from_map(params)))
    }
}

struct GoldVwapEmaHtf {
    params: GoldParams,
    vwap: Vec<Option<f64>>,
    atr: Vec<Option<f64>>,
    highest: Vec<Option<f64>>,
    lowest: Vec<Option<f64>>,
    htf_close: Vec<Option<f64>>,
    htf_ema: Vec<Option<f64>>,
    efficiency: Vec<Option<f64>>,
    trailing_long: Option<f64>,
    trailing_short: Option<f64>,
}

impl GoldVwapEmaHtf {
    fn new(params: GoldParams) -> Self {
        Self {
            params,
            vwap: Vec::new(),
            atr: Vec::new(),
            highest: Vec::new(),
            lowest: Vec::new(),
            htf_close: Vec::new(),
            htf_ema: Vec::new(),
            efficiency: Vec::new(),
            trailing_long: None,
            trailing_short: None,
        }
    }

    fn long_ok(&self, index: usize) -> bool {
        if self.params.use_htf_filter {
            match (self.htf_close[index], self.htf_ema[index]) {
                (Some(close), Some(ema)) if close > ema => {}
                _ => return false,
            }
        }
        if self.params.use_er_filter {
            match self.efficiency[index] {
                Some(value) if value >= self.params.min_er => {}
                _ => return false,
            }
        }
        true
    }

    fn short_ok(&self, index: usize) -> bool {
        if self.params.use_htf_filter {
            match (self.htf_close[index], self.htf_ema[index]) {
                (Some(close), Some(ema)) if close < ema => {}
                _ => return false,
            }
        }
        if self.params.use_er_filter {
            match self.efficiency[index] {
                Some(value) if value >= self.params.min_er => {}
                _ => return false,
            }
        }
        true
    }

    fn build_session_vwap(&mut self, bars: &[Bar]) {
        let mut vwap = vec![None; bars.len()];
        let mut cumulative_pv = 0.0;
        let mut cumulative_volume = 0.0;
        let mut session: Option<i32> = None;
        let shift = (self.params.vwap_offset_hours - self.params.data_offset_hours) * 3_600;
        for (index, bar) in bars.iter().enumerate() {
            let session_day = day_key_from_local_seconds(bar.ts + shift);
            if session != Some(session_day) {
                session = Some(session_day);
                cumulative_pv = 0.0;
                cumulative_volume = 0.0;
            }
            cumulative_pv += bar.close * bar.volume;
            cumulative_volume += bar.volume;
            if cumulative_volume > 0.0 {
                vwap[index] = Some(cumulative_pv / cumulative_volume);
            }
        }
        self.vwap = vwap;
    }

    fn build_htf(&mut self, bars: &[Bar]) {
        let (htf_bars, htf_index) = aggregate_htf(
            bars,
            self.params.htf_minutes,
            self.params.htf_anchor_minutes,
        );
        let closes: Vec<f64> = htf_bars.iter().map(|bar| bar.close).collect();
        let ema = ema_series(&closes, self.params.htf_ema_length);
        let mut htf_close = vec![None; bars.len()];
        let mut htf_ema = vec![None; bars.len()];
        for (index, bar) in bars.iter().enumerate() {
            let key = bucket_start(
                bar.ts,
                self.params.htf_minutes,
                self.params.htf_anchor_minutes,
            );
            let Some(&bucket) = htf_index.get(&key) else {
                continue;
            };
            let source = bucket as i64 - 1 - self.params.htf_shift as i64;
            if source >= 0 {
                let source = source as usize;
                htf_close[index] = Some(htf_bars[source].close);
                htf_ema[index] = ema[source];
            }
        }
        self.htf_close = htf_close;
        self.htf_ema = htf_ema;
    }
}

impl Strategy for GoldVwapEmaHtf {
    fn name(&self) -> &str {
        "gold_vwap_ema_htf"
    }

    fn prepare(&mut self, bars: &[Bar]) {
        self.build_session_vwap(bars);
        self.atr = rma(&true_ranges(bars), self.params.atr_length);
        let highs: Vec<f64> = bars.iter().map(|bar| bar.high).collect();
        let lows: Vec<f64> = bars.iter().map(|bar| bar.low).collect();
        self.highest = rolling_max(&highs, self.params.pullback_bars);
        self.lowest = rolling_min(&lows, self.params.pullback_bars);
        self.build_htf(bars);
        let closes: Vec<f64> = bars.iter().map(|bar| bar.close).collect();
        self.efficiency = efficiency_ratio(&closes, self.params.er_length);
        self.trailing_long = None;
        self.trailing_short = None;
    }

    fn seed_trade(&mut self, engine: &mut Engine<'_>, bar: &Bar, side: i32) {
        let index = engine.index;
        let ref_index = index.saturating_sub(1);
        let ref_bar = engine.bars().get(ref_index).copied().unwrap_or(*bar);
        let atr = self.atr.get(ref_index).copied().flatten();
        let fallback = atr.map(|value| {
            if side > 0 {
                ref_bar.close - self.params.atr_multiplier * value
            } else {
                ref_bar.close + self.params.atr_multiplier * value
            }
        });
        let stop = engine.seed_stop().or(fallback);
        if let Some(stop) = stop {
            if side > 0 {
                self.trailing_long = Some(stop);
            } else {
                self.trailing_short = Some(stop);
            }
            let take = engine.seed_take();
            engine.set_stop(Some(stop));
            engine.set_take(take);
            engine.set_active_levels(Some(stop), take);
        }
    }

    fn on_bar(&mut self, engine: &mut Engine<'_>, bar: &Bar) {
        let index = engine.index;
        let vwap = self.vwap[index];
        let atr = self.atr[index];

        let slope = index
            .checked_sub(self.params.slope_bars)
            .and_then(|previous| match (vwap, self.vwap[previous]) {
                (Some(current), Some(previous)) => Some(current - previous),
                _ => None,
            });
        let up = slope.is_some_and(|value| value > self.params.slope_threshold);
        let down = slope.is_some_and(|value| value < -self.params.slope_threshold);

        let band = self.params.pullback_pct / 100.0;
        let high_above = match (vwap, self.highest[index]) {
            (Some(basis), Some(high)) => high > basis * (1.0 + band),
            _ => false,
        };
        let low_below = match (vwap, self.lowest[index]) {
            (Some(basis), Some(low)) => low < basis * (1.0 - band),
            _ => false,
        };
        let near_vwap = match vwap {
            Some(basis) => basis * (1.0 - band) <= bar.close && bar.close <= basis * (1.0 + band),
            None => false,
        };
        let pullback_long = near_vwap && high_above;
        let pullback_short = near_vwap && low_below;
        let long_condition = up && pullback_long && self.long_ok(index);
        let short_condition = down && pullback_short && self.short_ok(index);

        let position = engine.position;
        if position > 0 {
            match atr {
                Some(value) => {
                    let candidate = bar.close - self.params.atr_multiplier * value;
                    self.trailing_long = Some(
                        self.trailing_long
                            .map_or(candidate, |current| current.max(candidate)),
                    );
                }
                None => self.trailing_long = None,
            }
        } else {
            self.trailing_long = None;
        }
        if position < 0 {
            match atr {
                Some(value) => {
                    let candidate = bar.close + self.params.atr_multiplier * value;
                    self.trailing_short = Some(
                        self.trailing_short
                            .map_or(candidate, |current| current.min(candidate)),
                    );
                }
                None => self.trailing_short = None,
            }
        } else {
            self.trailing_short = None;
        }

        let seeded_take = if engine.manage_only() {
            engine.seed_take()
        } else {
            None
        };
        if position > 0 {
            engine.set_active_levels(self.trailing_long, seeded_take);
        } else if position < 0 {
            engine.set_active_levels(self.trailing_short, seeded_take);
        }

        let exit_long = position > 0 && self.trailing_long.is_some_and(|stop| bar.close <= stop);
        let exit_short = position < 0 && self.trailing_short.is_some_and(|stop| bar.close >= stop);

        if !engine.manage_only() {
            if long_condition && position == 0 {
                if let Some(value) = atr {
                    let stop = bar.close - self.params.atr_multiplier * value;
                    engine.set_stop(Some(stop));
                    engine.submit_entry(1, None);
                    self.trailing_long = Some(stop);
                }
            }
            if short_condition && position == 0 {
                if let Some(value) = atr {
                    let stop = bar.close + self.params.atr_multiplier * value;
                    engine.set_stop(Some(stop));
                    engine.submit_entry(-1, None);
                    self.trailing_short = Some(stop);
                }
            }
        }

        if exit_long {
            engine.submit_exit("Trailing Stop");
            self.trailing_long = None;
        } else if exit_short {
            engine.submit_exit("Trailing Stop");
            self.trailing_short = None;
        }
    }
}

fn day_key_from_local_seconds(ts: i64) -> i32 {
    let days = ts.div_euclid(86_400);
    let (year, month, day) = civil_from_days(days);
    (year * 10_000 + month * 100 + day) as i32
}

fn civil_from_days(days: i64) -> (i64, i64, i64) {
    let z = days + 719_468;
    let era = if z >= 0 { z } else { z - 146_096 } / 146_097;
    let doe = z - era * 146_097;
    let yoe = (doe - doe / 1_460 + doe / 36_524 - doe / 146_096) / 365;
    let year = yoe + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let day = doy - (153 * mp + 2) / 5 + 1;
    let month = if mp < 10 { mp + 3 } else { mp - 9 };
    let year = if month <= 2 { year + 1 } else { year };
    (year, month, day)
}

fn bucket_start(ts: i64, minutes: usize, anchor_minutes: i64) -> i64 {
    let step = (minutes.max(1) as i64) * 60;
    let base = ts.div_euclid(86_400) * 86_400 + anchor_minutes * 60;
    base + (ts - base).div_euclid(step) * step
}

fn aggregate_htf(
    bars: &[Bar],
    minutes: usize,
    anchor_minutes: i64,
) -> (Vec<Bar>, HashMap<i64, usize>) {
    let mut out: Vec<Bar> = Vec::new();
    let mut index: HashMap<i64, usize> = HashMap::new();
    let mut current: Option<i64> = None;
    let mut open = 0.0;
    let mut high = 0.0;
    let mut low = 0.0;
    let mut close = 0.0;
    let mut volume = 0.0;
    for bar in bars {
        let key = bucket_start(bar.ts, minutes, anchor_minutes);
        if current != Some(key) {
            if let Some(previous) = current {
                index.insert(previous, out.len());
                out.push(Bar {
                    ts: previous,
                    day: 0,
                    open,
                    high,
                    low,
                    close,
                    volume,
                });
            }
            current = Some(key);
            open = bar.open;
            high = bar.high;
            low = bar.low;
            close = bar.close;
            volume = bar.volume;
        } else {
            high = high.max(bar.high);
            low = low.min(bar.low);
            close = bar.close;
            volume += bar.volume;
        }
    }
    if let Some(previous) = current {
        index.insert(previous, out.len());
        out.push(Bar {
            ts: previous,
            day: 0,
            open,
            high,
            low,
            close,
            volume,
        });
    }
    (out, index)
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
