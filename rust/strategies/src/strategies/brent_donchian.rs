//! `brent_donchian` — deliberately simple trend follower for Brent.
//!
//! Entry: close breaks the previous N-bar high/low (Donchian channel).
//! Exit: opposite shorter channel break and/or ATR trailing stop; optional
//! initial stop capped by percent of price. No MA/oscillator soup: only
//! channel breakout, ATR trailing and optional cooldown.

use std::collections::VecDeque;

use strategy_core::ta::{rma, true_ranges};
use strategy_core::{Bar, Engine, Strategy};
use strategy_optimizer::{ParamKind, ParamMap, ParamSpec, ParamValue, StrategyFactory};

#[derive(Clone, Copy)]
struct DonchianParams {
    entry_length: usize,
    exit_length: usize,
    atr_length: usize,
    stop_atr: f64,
    trail_atr: f64,
    max_stop_pct: f64,
    use_exit_channel: bool,
    allow_reverse: bool,
    cooldown_bars: usize,
    allow_longs: bool,
    allow_shorts: bool,
}

impl DonchianParams {
    fn from_map(map: &ParamMap) -> Self {
        Self {
            entry_length: integer(map, "entry_length", 96).max(2),
            exit_length: integer(map, "exit_length", 48).max(2),
            atr_length: integer(map, "atr_length", 14).max(1),
            stop_atr: number(map, "stop_atr", 2.0),
            trail_atr: number(map, "trail_atr", 3.0),
            max_stop_pct: number(map, "max_stop_pct", 2.0),
            use_exit_channel: flag(map, "use_exit_channel", true),
            allow_reverse: flag(map, "allow_reverse", true),
            cooldown_bars: integer(map, "cooldown_bars", 0),
            allow_longs: flag(map, "allow_longs", true),
            allow_shorts: flag(map, "allow_shorts", true),
        }
    }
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

pub fn brent_donchian_param_specs() -> Vec<ParamSpec> {
    vec![
        int("entry_length", 96.0, 5.0, 1000.0, 1.0),
        int("exit_length", 48.0, 2.0, 500.0, 1.0),
        int("atr_length", 14.0, 1.0, 200.0, 1.0),
        float("stop_atr", 2.0, 0.2, 15.0, 0.1),
        float("trail_atr", 3.0, 0.0, 20.0, 0.1),
        float("max_stop_pct", 2.0, 0.0, 10.0, 0.1),
        boolean("use_exit_channel", true),
        boolean("allow_reverse", true),
        int("cooldown_bars", 0.0, 0.0, 500.0, 1.0),
        boolean("allow_longs", true),
        boolean("allow_shorts", true),
    ]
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

pub struct BrentDonchianFactory;

impl StrategyFactory for BrentDonchianFactory {
    fn strategy_id(&self) -> &str {
        "brent_donchian"
    }

    fn create(&self, params: &ParamMap) -> Box<dyn Strategy> {
        Box::new(Donchian::new(DonchianParams::from_map(params)))
    }
}

/// Rolling max over the previous `length` values, excluding the current bar.
fn rolling_max_previous(values: &[f64], length: usize) -> Vec<Option<f64>> {
    let mut out = vec![None; values.len()];
    if length == 0 || values.len() < length {
        return out;
    }
    let mut deque: VecDeque<usize> = VecDeque::new();
    for index in 0..values.len() {
        while deque.front().is_some_and(|&front| front + length < index) {
            deque.pop_front();
        }
        if index >= length {
            out[index] = deque.front().map(|&front| values[front]);
        }
        while deque
            .back()
            .is_some_and(|&back| values[back] <= values[index])
        {
            deque.pop_back();
        }
        deque.push_back(index);
    }
    out
}

fn rolling_min_previous(values: &[f64], length: usize) -> Vec<Option<f64>> {
    let mut out = vec![None; values.len()];
    if length == 0 || values.len() < length {
        return out;
    }
    let mut deque: VecDeque<usize> = VecDeque::new();
    for index in 0..values.len() {
        while deque.front().is_some_and(|&front| front + length < index) {
            deque.pop_front();
        }
        if index >= length {
            out[index] = deque.front().map(|&front| values[front]);
        }
        while deque
            .back()
            .is_some_and(|&back| values[back] >= values[index])
        {
            deque.pop_back();
        }
        deque.push_back(index);
    }
    out
}

struct Donchian {
    params: DonchianParams,
    atr: Vec<Option<f64>>,
    entry_high: Vec<Option<f64>>,
    entry_low: Vec<Option<f64>>,
    exit_high: Vec<Option<f64>>,
    exit_low: Vec<Option<f64>>,
    stop: Option<f64>,
    trail_high: f64,
    trail_low: f64,
    entry_index: usize,
    last_position: i32,
    cooldown_until: usize,
    noted_trades: usize,
}

impl Donchian {
    fn new(params: DonchianParams) -> Self {
        Self {
            params,
            atr: Vec::new(),
            entry_high: Vec::new(),
            entry_low: Vec::new(),
            exit_high: Vec::new(),
            exit_low: Vec::new(),
            stop: None,
            trail_high: 0.0,
            trail_low: 0.0,
            entry_index: 0,
            last_position: 0,
            cooldown_until: 0,
            noted_trades: 0,
        }
    }

    fn check_exits(&mut self, engine: &mut Engine<'_>, bar: &Bar) -> bool {
        let side = engine.position;
        if side == 0 {
            return false;
        }
        let Some(stop) = self.stop else {
            return false;
        };
        if side > 0 {
            if bar.open <= stop {
                engine.exit_at(bar.open, "SL");
                return true;
            }
            if bar.low <= stop {
                engine.exit_at(stop, "SL");
                return true;
            }
        } else {
            if bar.open >= stop {
                engine.exit_at(bar.open, "SL");
                return true;
            }
            if bar.high >= stop {
                engine.exit_at(stop, "SL");
                return true;
            }
        }
        false
    }

    fn note_closed_trades(&mut self, engine: &Engine<'_>, index: usize) {
        if engine.trades.len() <= self.noted_trades {
            return;
        }
        for trade in &engine.trades[self.noted_trades..] {
            if self.params.cooldown_bars > 0 && (trade.pnl() <= 0.0 || trade.reason == "Reverse") {
                self.cooldown_until = self.cooldown_until.max(index + self.params.cooldown_bars);
            }
        }
        self.noted_trades = engine.trades.len();
    }

    fn update_stop(&mut self, engine: &Engine<'_>, bar: &Bar, index: usize, just_opened: bool) {
        let side = engine.position;
        if side == 0 {
            return;
        }
        if just_opened {
            self.entry_index = index;
            self.trail_high = engine.entry_price;
            self.trail_low = engine.entry_price;
        }
        if side > 0 {
            self.trail_high = self.trail_high.max(bar.high);
        } else {
            self.trail_low = self.trail_low.min(bar.low);
        }
        if self.params.trail_atr <= 0.0 {
            return;
        }
        let Some(atr) = self.atr[index] else {
            return;
        };
        let distance = atr * self.params.trail_atr;
        if distance <= 0.0 {
            return;
        }
        if side > 0 {
            let candidate = self.trail_high - distance;
            self.stop = Some(match self.stop {
                Some(stop) => stop.max(candidate),
                None => candidate,
            });
        } else {
            let candidate = self.trail_low + distance;
            self.stop = Some(match self.stop {
                Some(stop) => stop.min(candidate),
                None => candidate,
            });
        }
    }

    fn initial_stop(&self, close: f64, atr: Option<f64>, side: i32) -> Option<f64> {
        let mut distance = atr.unwrap_or(0.0) * self.params.stop_atr;
        if self.params.max_stop_pct > 0.0 && close > 0.0 {
            distance = distance.min(close * self.params.max_stop_pct / 100.0);
        }
        if distance <= 0.0 {
            return None;
        }
        Some(close - side as f64 * distance)
    }
}

impl Strategy for Donchian {
    fn name(&self) -> &str {
        "brent_donchian"
    }

    fn prepare(&mut self, bars: &[Bar]) {
        let highs: Vec<f64> = bars.iter().map(|bar| bar.high).collect();
        let lows: Vec<f64> = bars.iter().map(|bar| bar.low).collect();
        self.atr = rma(&true_ranges(bars), self.params.atr_length);
        self.entry_high = rolling_max_previous(&highs, self.params.entry_length);
        self.entry_low = rolling_min_previous(&lows, self.params.entry_length);
        self.exit_high = rolling_max_previous(&highs, self.params.exit_length);
        self.exit_low = rolling_min_previous(&lows, self.params.exit_length);
        self.stop = None;
        self.trail_high = 0.0;
        self.trail_low = 0.0;
        self.entry_index = 0;
        self.last_position = 0;
        self.cooldown_until = 0;
        self.noted_trades = 0;
    }

    fn on_bar(&mut self, engine: &mut Engine<'_>, bar: &Bar) {
        let index = engine.index;
        self.note_closed_trades(engine, index);
        let just_opened = self.last_position != engine.position;
        if engine.position != 0 && !just_opened && self.check_exits(engine, bar) {
            self.stop = None;
            self.note_closed_trades(engine, index);
        }
        self.update_stop(engine, bar, index, just_opened);

        let close = bar.close;
        let prev_close = index.checked_sub(1).map(|i| engine.bars()[i].close);
        let prev_entry_high = index.checked_sub(1).and_then(|i| self.entry_high[i]);
        let prev_entry_low = index.checked_sub(1).and_then(|i| self.entry_low[i]);

        let long_breakout = match (self.entry_high[index], prev_close, prev_entry_high) {
            (Some(high), Some(prev), Some(prev_high)) => close > high && prev <= prev_high,
            _ => false,
        };
        let short_breakout = match (self.entry_low[index], prev_close, prev_entry_low) {
            (Some(low), Some(prev), Some(prev_low)) => close < low && prev >= prev_low,
            _ => false,
        };

        let cooling = index < self.cooldown_until;
        let atr = self.atr[index];
        let long_entry =
            long_breakout && self.params.allow_longs && engine.position <= 0 && !cooling;
        let short_entry =
            short_breakout && self.params.allow_shorts && engine.position >= 0 && !cooling;

        if long_entry {
            if let Some(stop) = self.initial_stop(close, atr, 1) {
                self.stop = Some(stop);
                if engine.position < 0 {
                    if self.params.allow_reverse {
                        engine.submit_reversal(1, Some(stop));
                    } else {
                        engine.submit_exit("Signal");
                    }
                } else {
                    engine.submit_entry(1, Some(stop));
                }
            }
        }
        if short_entry {
            if let Some(stop) = self.initial_stop(close, atr, -1) {
                self.stop = Some(stop);
                if engine.position > 0 {
                    if self.params.allow_reverse {
                        engine.submit_reversal(-1, Some(stop));
                    } else {
                        engine.submit_exit("Signal");
                    }
                } else {
                    engine.submit_entry(-1, Some(stop));
                }
            }
        }

        if self.params.use_exit_channel && engine.position != 0 {
            if engine.position > 0 {
                if let Some(low) = self.exit_low[index] {
                    if close < low {
                        engine.submit_exit("Channel");
                    }
                }
            } else if let Some(high) = self.exit_high[index] {
                if close > high {
                    engine.submit_exit("Channel");
                }
            }
        }

        self.last_position = engine.position;
    }
}
