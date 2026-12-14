//! `brent_ma_cross` — BRENT MA Crossover + CHOP & Slope + Kishka filter.
//!
//! Port of the Pine strategy
//! `BRENT MA Crossover + CHOP & Slope + Kishka Filter (ATR Risk)`.
//! Enters on fast/slow MA cross with optional trend MA, CHOP, slope and
//! "kishka" (EMA braid) filters. Exits use an ATR stop, fixed R:R take and
//! optional ATR trailing. Extra research switches: long/short sides, time
//! stop, cooldown after a loss, breakeven trigger.

use strategy_core::ta::{rma, sma, true_ranges};
use strategy_core::{Bar, Engine, Strategy};
use strategy_optimizer::{ParamKind, ParamMap, ParamSpec, ParamValue, StrategyFactory};

#[derive(Clone, Copy)]
struct BrentMaCrossParams {
    ma_type: usize,
    ma_fast_length: usize,
    ma_slow_length: usize,
    use_trend_filter: bool,
    ma_trend_length: usize,
    use_chop_filter: bool,
    chop_length: usize,
    chop_threshold: f64,
    use_slope_filter: bool,
    slope_lookback: usize,
    slope_threshold: f64,
    atr_length: usize,
    sl_atr_multiplier: f64,
    rr_ratio: f64,
    use_trailing_stop: bool,
    trail_atr_multiplier: f64,
    use_kishka_filter: bool,
    kishka_lookback: usize,
    kishka_min_crosses: f64,
    kishka_max_range: f64,
    kishka_max_drift: f64,
    kishka_release_range: f64,
    kishka_release_drift: f64,
    kishka_release_bars: usize,
    allow_longs: bool,
    allow_shorts: bool,
    max_hold_bars: usize,
    cooldown_bars: usize,
    breakeven_trigger_r: f64,
    max_stop_pct: f64,
}

impl BrentMaCrossParams {
    fn from_map(map: &ParamMap) -> Self {
        Self {
            ma_type: integer(map, "ma_type", 1),
            ma_fast_length: integer(map, "ma_fast_length", 13).max(1),
            ma_slow_length: integer(map, "ma_slow_length", 21).max(1),
            use_trend_filter: flag(map, "use_trend_filter", true),
            ma_trend_length: integer(map, "ma_trend_length", 40).max(1),
            use_chop_filter: flag(map, "use_chop_filter", true),
            chop_length: integer(map, "chop_length", 11).max(1),
            chop_threshold: number(map, "chop_threshold", 51.0),
            use_slope_filter: flag(map, "use_slope_filter", false),
            slope_lookback: integer(map, "slope_lookback", 5).max(1),
            slope_threshold: number(map, "slope_threshold", 0.05),
            atr_length: integer(map, "atr_length", 3).max(1),
            sl_atr_multiplier: number(map, "sl_atr_multiplier", 2.6),
            rr_ratio: number(map, "rr_ratio", 3.0),
            use_trailing_stop: flag(map, "use_trailing_stop", false),
            trail_atr_multiplier: number(map, "trail_atr_multiplier", 1.5),
            use_kishka_filter: flag(map, "use_kishka_filter", true),
            kishka_lookback: integer(map, "kishka_lookback", 25).max(1),
            kishka_min_crosses: number(map, "kishka_min_crosses", 2.0),
            kishka_max_range: number(map, "kishka_max_range", 2.8),
            kishka_max_drift: number(map, "kishka_max_drift", 0.5),
            kishka_release_range: number(map, "kishka_release_range", 2.5),
            kishka_release_drift: number(map, "kishka_release_drift", 0.75),
            kishka_release_bars: integer(map, "kishka_release_bars", 3).max(1),
            allow_longs: flag(map, "allow_longs", true),
            allow_shorts: flag(map, "allow_shorts", true),
            max_hold_bars: integer(map, "max_hold_bars", 0),
            cooldown_bars: integer(map, "cooldown_bars", 0),
            breakeven_trigger_r: number(map, "breakeven_trigger_r", 0.0),
            max_stop_pct: number(map, "max_stop_pct", 0.0),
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

pub fn brent_ma_cross_param_specs() -> Vec<ParamSpec> {
    vec![
        int("ma_type", 1.0, 0.0, 2.0, 1.0),
        int("ma_fast_length", 13.0, 1.0, 200.0, 1.0),
        int("ma_slow_length", 21.0, 1.0, 200.0, 1.0),
        boolean("use_trend_filter", true),
        int("ma_trend_length", 40.0, 1.0, 400.0, 1.0),
        boolean("use_chop_filter", true),
        int("chop_length", 11.0, 2.0, 100.0, 1.0),
        float("chop_threshold", 51.0, 0.0, 100.0, 1.0),
        boolean("use_slope_filter", false),
        int("slope_lookback", 5.0, 1.0, 100.0, 1.0),
        float("slope_threshold", 0.05, 0.0, 5.0, 0.01),
        int("atr_length", 3.0, 1.0, 100.0, 1.0),
        float("sl_atr_multiplier", 2.6, 0.1, 20.0, 0.1),
        float("rr_ratio", 3.0, 0.0, 20.0, 0.1),
        boolean("use_trailing_stop", false),
        float("trail_atr_multiplier", 1.5, 0.1, 20.0, 0.1),
        boolean("use_kishka_filter", true),
        int("kishka_lookback", 25.0, 5.0, 200.0, 1.0),
        float("kishka_min_crosses", 2.0, 1.0, 20.0, 1.0),
        float("kishka_max_range", 2.8, 0.1, 100.0, 0.1),
        float("kishka_max_drift", 0.5, 0.05, 50.0, 0.05),
        float("kishka_release_range", 2.5, 0.1, 100.0, 0.1),
        float("kishka_release_drift", 0.75, 0.05, 50.0, 0.05),
        int("kishka_release_bars", 3.0, 1.0, 20.0, 1.0),
        boolean("allow_longs", true),
        boolean("allow_shorts", true),
        int("max_hold_bars", 0.0, 0.0, 2000.0, 1.0),
        int("cooldown_bars", 0.0, 0.0, 200.0, 1.0),
        float("breakeven_trigger_r", 0.0, 0.0, 10.0, 0.1),
        float("max_stop_pct", 0.0, 0.0, 10.0, 0.1),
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

pub struct BrentMaCrossFactory;

impl StrategyFactory for BrentMaCrossFactory {
    fn strategy_id(&self) -> &str {
        "brent_ma_cross"
    }

    fn create(&self, params: &ParamMap) -> Box<dyn Strategy> {
        Box::new(BrentMaCross::new(BrentMaCrossParams::from_map(params)))
    }
}

/// Moving-average kind: 0 = SMA, 1 = EMA, 2 = HMA (Pine `maType`).
pub(crate) fn moving_average(values: &[f64], length: usize, kind: usize) -> Vec<Option<f64>> {
    match kind {
        0 => sma(values, length),
        2 => hma(values, length),
        _ => ema(values, length),
    }
}

pub(crate) fn ema(values: &[f64], length: usize) -> Vec<Option<f64>> {
    let mut out = vec![None; values.len()];
    if length == 0 || values.len() < length {
        return out;
    }
    let alpha = 2.0 / (length as f64 + 1.0);
    let seed: f64 = values[..length].iter().sum::<f64>() / length as f64;
    out[length - 1] = Some(seed);
    let mut previous = seed;
    for (index, &value) in values.iter().enumerate().skip(length) {
        previous = alpha * value + (1.0 - alpha) * previous;
        out[index] = Some(previous);
    }
    out
}

fn wma_option(values: &[Option<f64>], length: usize) -> Vec<Option<f64>> {
    let mut out = vec![None; values.len()];
    if length == 0 || values.len() < length {
        return out;
    }
    let denominator = (length * (length + 1)) as f64 / 2.0;
    for index in (length - 1)..values.len() {
        let window = &values[index + 1 - length..=index];
        if window.iter().any(Option::is_none) {
            continue;
        }
        let mut acc = 0.0;
        for (offset, value) in window.iter().enumerate() {
            acc += (offset + 1) as f64 * value.expect("wma window checked");
        }
        out[index] = Some(acc / denominator);
    }
    out
}

fn hma(values: &[f64], length: usize) -> Vec<Option<f64>> {
    let source: Vec<Option<f64>> = values.iter().map(|value| Some(*value)).collect();
    if length < 2 {
        return wma_option(&source, length.max(1));
    }
    let half = (length / 2).max(1);
    let root = (length as f64).sqrt().floor() as usize;
    let root = root.max(1);
    let wma_half = wma_option(&source, half);
    let wma_full = wma_option(&source, length);
    let mut combined = vec![None; values.len()];
    for index in 0..values.len() {
        if let (Some(fast), Some(slow)) = (wma_half[index], wma_full[index]) {
            combined[index] = Some(2.0 * fast - slow);
        }
    }
    wma_option(&combined, root)
}

pub(crate) fn rolling_max_option(values: &[f64], length: usize) -> Vec<Option<f64>> {
    let mut out = vec![None; values.len()];
    if length == 0 || values.len() < length {
        return out;
    }
    for index in (length - 1)..values.len() {
        let start = index + 1 - length;
        let mut best = values[start];
        for &value in &values[start + 1..=index] {
            if value > best {
                best = value;
            }
        }
        out[index] = Some(best);
    }
    out
}

pub(crate) fn rolling_min_option(values: &[f64], length: usize) -> Vec<Option<f64>> {
    let mut out = vec![None; values.len()];
    if length == 0 || values.len() < length {
        return out;
    }
    for index in (length - 1)..values.len() {
        let start = index + 1 - length;
        let mut best = values[start];
        for &value in &values[start + 1..=index] {
            if value < best {
                best = value;
            }
        }
        out[index] = Some(best);
    }
    out
}

/// Pine `ta.linreg(source, length, offset)`: OLS value on the last `length`
/// bars evaluated `offset` bars back.
pub(crate) fn linreg_option(values: &[Option<f64>], length: usize, offset: usize) -> Vec<Option<f64>> {
    let mut out = vec![None; values.len()];
    if length == 0 || offset >= length || values.len() < length {
        return out;
    }
    let x_sum = (length * (length - 1)) as f64 / 2.0;
    let x_sq_sum = ((length - 1) * length * (2 * length - 1)) as f64 / 6.0;
    let denominator = length as f64 * x_sq_sum - x_sum * x_sum;
    for index in (length - 1)..values.len() {
        let window = &values[index + 1 - length..=index];
        if window.iter().any(Option::is_none) {
            continue;
        }
        let mut y_sum = 0.0;
        let mut xy_sum = 0.0;
        for (x, value) in window.iter().enumerate() {
            let y = value.expect("linreg window checked");
            y_sum += y;
            xy_sum += x as f64 * y;
        }
        let slope = if denominator.abs() > 0.0 {
            (length as f64 * xy_sum - x_sum * y_sum) / denominator
        } else {
            0.0
        };
        let intercept = (y_sum - slope * x_sum) / length as f64;
        let position = (length - 1 - offset) as f64;
        out[index] = Some(intercept + slope * position);
    }
    out
}

pub(crate) fn cross_series(a: &[Option<f64>], b: &[Option<f64>]) -> Vec<f64> {
    let mut out = vec![0.0; a.len()];
    for index in 1..a.len() {
        let (Some(a_now), Some(b_now)) = (a[index], b[index]) else {
            continue;
        };
        let (Some(a_prev), Some(b_prev)) = (a[index - 1], b[index - 1]) else {
            continue;
        };
        let crossed = (a_prev <= b_prev && a_now > b_now) || (a_prev >= b_prev && a_now < b_now);
        if crossed {
            out[index] = 1.0;
        }
    }
    out
}

struct Indicators {
    ma_fast: Vec<Option<f64>>,
    ma_slow: Vec<Option<f64>>,
    ma_trend: Vec<Option<f64>>,
    chop: Vec<Option<f64>>,
    slope: Vec<Option<f64>>,
    atr: Vec<Option<f64>>,
    cross_count: Vec<Option<f64>>,
    price_range: Vec<Option<f64>>,
    slow_drift: Vec<Option<f64>>,
}

fn compute_indicators(bars: &[Bar], params: &BrentMaCrossParams) -> Indicators {
    let count = bars.len();
    let closes: Vec<f64> = bars.iter().map(|bar| bar.close).collect();
    let highs: Vec<f64> = bars.iter().map(|bar| bar.high).collect();
    let lows: Vec<f64> = bars.iter().map(|bar| bar.low).collect();

    let ma_fast = moving_average(&closes, params.ma_fast_length, params.ma_type);
    let ma_slow = moving_average(&closes, params.ma_slow_length, params.ma_type);
    let ma_trend = moving_average(&closes, params.ma_trend_length, params.ma_type);
    let ema_fast = ema(&closes, params.ma_fast_length);
    let ema_slow = ema(&closes, params.ma_slow_length);

    let ranges = true_ranges(bars);
    let chop = {
        let tr_sma = sma(&ranges, params.chop_length);
        let hh = rolling_max_option(&highs, params.chop_length);
        let ll = rolling_min_option(&lows, params.chop_length);
        let log_length = (params.chop_length as f64).log10();
        let mut out = vec![None; count];
        if log_length.abs() > 0.0 {
            for index in 0..count {
                if let (Some(tr), Some(hh), Some(ll)) = (tr_sma[index], hh[index], ll[index]) {
                    let atr_sum = tr * params.chop_length as f64;
                    let chop_range = (hh - ll).max(1e-9);
                    if atr_sum > 0.0 {
                        out[index] = Some(100.0 * (atr_sum / chop_range).log10() / log_length);
                    }
                }
            }
        }
        out
    };

    let slope = {
        let mut out = vec![None; count];
        let lookback = params.slope_lookback;
        for index in lookback..count {
            if let (Some(now), Some(previous)) = (ma_trend[index], ma_trend[index - lookback]) {
                if previous != 0.0 {
                    out[index] = Some((now - previous) / previous * 100.0);
                }
            }
        }
        out
    };

    let atr = rma(&ranges, params.atr_length);

    let cross_events = cross_series(&ema_fast, &ema_slow);
    let cross_count = sma(&cross_events, params.kishka_lookback)
        .into_iter()
        .map(|value| value.map(|average| average * params.kishka_lookback as f64))
        .collect();
    let highest_price = rolling_max_option(&highs, params.kishka_lookback);
    let lowest_price = rolling_min_option(&lows, params.kishka_lookback);
    let price_range: Vec<Option<f64>> = highest_price
        .iter()
        .zip(&lowest_price)
        .map(|(high, low)| match (high, low) {
            (Some(high), Some(low)) => Some(high - low),
            _ => None,
        })
        .collect();
    let reg_now = linreg_option(&ema_slow, params.kishka_lookback, 0);
    let reg_prev = linreg_option(&ema_slow, params.kishka_lookback, 1);
    let slow_drift: Vec<Option<f64>> = reg_now
        .iter()
        .zip(&reg_prev)
        .map(|(now, prev)| match (now, prev) {
            (Some(now), Some(prev)) => Some((now - prev).abs() * params.kishka_lookback as f64),
            _ => None,
        })
        .collect();

    Indicators {
        ma_fast,
        ma_slow,
        ma_trend,
        chop,
        slope,
        atr,
        cross_count,
        price_range,
        slow_drift,
    }
}

struct BrentMaCross {
    params: BrentMaCrossParams,
    indicators: Indicators,
    is_kishka: bool,
    exit_streak: usize,
    stop: Option<f64>,
    limit: Option<f64>,
    entry_index: usize,
    initial_risk: f64,
    last_position: i32,
    cooldown_until: usize,
    noted_trades: usize,
}

impl BrentMaCross {
    fn new(params: BrentMaCrossParams) -> Self {
        Self {
            params,
            indicators: Indicators {
                ma_fast: Vec::new(),
                ma_slow: Vec::new(),
                ma_trend: Vec::new(),
                chop: Vec::new(),
                slope: Vec::new(),
                atr: Vec::new(),
                cross_count: Vec::new(),
                price_range: Vec::new(),
                slow_drift: Vec::new(),
            },
            is_kishka: false,
            exit_streak: 0,
            stop: None,
            limit: None,
            entry_index: 0,
            initial_risk: 0.0,
            last_position: 0,
            cooldown_until: 0,
            noted_trades: 0,
        }
    }

    fn clear_levels(&mut self) {
        self.stop = None;
        self.limit = None;
        self.initial_risk = 0.0;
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
            if self.params.cooldown_bars > 0 && (trade.pnl() <= 0.0 || trade.reason == "Reverse") {
                self.cooldown_until = self.cooldown_until.max(index + self.params.cooldown_bars);
            }
        }
        self.noted_trades = engine.trades.len();
    }

    fn update_kishka(&mut self, index: usize) {
        let Some(cross_count) = self.indicators.cross_count[index] else {
            return;
        };
        let Some(price_range) = self.indicators.price_range[index] else {
            return;
        };
        let Some(slow_drift) = self.indicators.slow_drift[index] else {
            return;
        };
        let kishka_condition = cross_count >= self.params.kishka_min_crosses
            && price_range <= self.params.kishka_max_range
            && slow_drift <= self.params.kishka_max_drift;
        let release_condition = price_range >= self.params.kishka_release_range
            && slow_drift >= self.params.kishka_release_drift;
        if !self.is_kishka {
            if kishka_condition {
                self.is_kishka = true;
                self.exit_streak = 0;
            }
        } else if release_condition {
            self.exit_streak += 1;
            if self.exit_streak >= self.params.kishka_release_bars {
                self.is_kishka = false;
                self.exit_streak = 0;
            }
        } else {
            self.exit_streak = 0;
        }
    }

    /// Track trailing stop / breakeven using this bar's close and extremes.
    /// Levels are applied from the next bar, matching Pine order placement.
    fn update_orders(&mut self, engine: &Engine<'_>, bar: &Bar, index: usize, just_opened: bool) {
        let side = engine.position;
        if side == 0 {
            return;
        }
        if just_opened {
            self.entry_index = index;
            self.initial_risk = self
                .stop
                .map(|stop| (engine.entry_price - stop).abs())
                .unwrap_or(0.0);
        }
        if self.params.breakeven_trigger_r > 0.0 && self.initial_risk > 0.0 {
            if let Some(stop) = self.stop {
                let favorable = if side > 0 {
                    bar.high - engine.entry_price
                } else {
                    engine.entry_price - bar.low
                };
                if favorable >= self.params.breakeven_trigger_r * self.initial_risk {
                    self.stop = Some(if side > 0 {
                        stop.max(engine.entry_price)
                    } else {
                        stop.min(engine.entry_price)
                    });
                }
            }
        }
        if self.params.use_trailing_stop {
            if let Some(atr) = self.indicators.atr[index] {
                let distance = atr * self.params.trail_atr_multiplier;
                if distance > 0.0 {
                    if side > 0 {
                        let candidate = bar.close - distance;
                        self.stop = Some(match self.stop {
                            Some(stop) => stop.max(candidate),
                            None => candidate,
                        });
                    } else {
                        let candidate = bar.close + distance;
                        self.stop = Some(match self.stop {
                            Some(stop) => stop.min(candidate),
                            None => candidate,
                        });
                    }
                }
            }
        }
    }

    fn crossed_up(
        fast: Option<f64>,
        slow: Option<f64>,
        prev_fast: Option<f64>,
        prev_slow: Option<f64>,
    ) -> bool {
        match (fast, slow, prev_fast, prev_slow) {
            (Some(fast), Some(slow), Some(prev_fast), Some(prev_slow)) => {
                prev_fast <= prev_slow && fast > slow
            }
            _ => false,
        }
    }

    fn crossed_down(
        fast: Option<f64>,
        slow: Option<f64>,
        prev_fast: Option<f64>,
        prev_slow: Option<f64>,
    ) -> bool {
        match (fast, slow, prev_fast, prev_slow) {
            (Some(fast), Some(slow), Some(prev_fast), Some(prev_slow)) => {
                prev_fast >= prev_slow && fast < slow
            }
            _ => false,
        }
    }

    fn set_levels(&mut self, close: f64, atr: Option<f64>, side: i32) {
        let mut sl_distance = atr.unwrap_or(0.0) * self.params.sl_atr_multiplier;
        if self.params.max_stop_pct > 0.0 && close > 0.0 {
            sl_distance = sl_distance.min(close * self.params.max_stop_pct / 100.0);
        }
        if sl_distance <= 0.0 {
            return;
        }
        self.stop = Some(close - side as f64 * sl_distance);
        self.limit = if self.params.rr_ratio > 0.0 {
            Some(close + side as f64 * sl_distance * self.params.rr_ratio)
        } else {
            None
        };
        self.initial_risk = sl_distance;
    }
}

impl Strategy for BrentMaCross {
    fn name(&self) -> &str {
        "brent_ma_cross"
    }

    fn prepare(&mut self, bars: &[Bar]) {
        self.indicators = compute_indicators(bars, &self.params);
        self.is_kishka = false;
        self.exit_streak = 0;
        self.clear_levels();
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
            self.clear_levels();
            self.note_closed_trades(engine, index);
        }
        if engine.position != 0
            && !just_opened
            && self.params.max_hold_bars > 0
            && index.saturating_sub(self.entry_index) >= self.params.max_hold_bars
        {
            engine.exit_at(bar.close, "Time stop");
            self.clear_levels();
            self.note_closed_trades(engine, index);
        }
        self.update_orders(engine, bar, index, just_opened);
        self.update_kishka(index);

        let fast = self.indicators.ma_fast[index];
        let slow = self.indicators.ma_slow[index];
        let prev_fast = index
            .checked_sub(1)
            .and_then(|i| self.indicators.ma_fast[i]);
        let prev_slow = index
            .checked_sub(1)
            .and_then(|i| self.indicators.ma_slow[i]);
        let close = bar.close;

        let base_long = Self::crossed_up(fast, slow, prev_fast, prev_slow)
            && matches!((fast, slow), (Some(f), Some(s)) if close > f.max(s));
        let base_short = Self::crossed_down(fast, slow, prev_fast, prev_slow)
            && matches!((fast, slow), (Some(f), Some(s)) if close < f.min(s));

        let trend_long = !self.params.use_trend_filter
            || self.indicators.ma_trend[index].is_some_and(|trend| close > trend);
        let trend_short = !self.params.use_trend_filter
            || self.indicators.ma_trend[index].is_some_and(|trend| close < trend);

        let chop_ok = !self.params.use_chop_filter
            || self.indicators.chop[index].is_some_and(|chop| chop < self.params.chop_threshold);

        let slope_long = !self.params.use_slope_filter
            || self.indicators.slope[index]
                .is_some_and(|slope| slope > self.params.slope_threshold);
        let slope_short = !self.params.use_slope_filter
            || self.indicators.slope[index]
                .is_some_and(|slope| slope < -self.params.slope_threshold);

        let no_trade = self.params.use_kishka_filter && self.is_kishka;
        let cooling = index < self.cooldown_until;

        let long_condition = base_long && trend_long && chop_ok && slope_long && !no_trade;
        let short_condition = base_short && trend_short && chop_ok && slope_short && !no_trade;

        let atr = self.indicators.atr[index];

        let entered_long =
            long_condition && self.params.allow_longs && engine.position <= 0 && !cooling;
        let entered_short =
            short_condition && self.params.allow_shorts && engine.position >= 0 && !cooling;

        if entered_long {
            self.set_levels(close, atr, 1);
            if let Some(stop) = self.stop {
                if engine.position < 0 {
                    engine.submit_reversal(1, Some(stop));
                } else {
                    engine.submit_entry(1, Some(stop));
                }
            }
        }

        if entered_short {
            self.set_levels(close, atr, -1);
            if let Some(stop) = self.stop {
                if engine.position > 0 {
                    engine.submit_reversal(-1, Some(stop));
                } else {
                    engine.submit_entry(-1, Some(stop));
                }
            }
        }

        self.last_position = engine.position;
    }
}
