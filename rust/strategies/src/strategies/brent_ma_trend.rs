//! `brent_ma_trend` — smooth trend-following variant of BRENT MA crossover.
//!
//! MA cross is only a trigger. Entries require a confirmed trend regime:
//! optional trend MA, slope, ADX/DI, Kaufman efficiency ratio, higher-timeframe
//! EMA slope and ATR-normalised "kishka" (EMA braid) filter. Exits use an ATR
//! stop capped by percent of price, optional breakeven/trailing (activated by
//! MFE in R) and a stall time stop. Fixed take profit is optional (off by
//! default, since it cuts trends).

use strategy_core::ta::{dmi, efficiency_ratio, rma, sma, true_ranges};
use strategy_core::{Bar, Engine, Strategy};
use strategy_optimizer::{ParamKind, ParamMap, ParamSpec, ParamValue, StrategyFactory};

#[derive(Clone, Copy)]
struct BrentMaTrendParams {
    ma_type: usize,
    ma_fast_length: usize,
    ma_slow_length: usize,
    use_trend_filter: bool,
    ma_trend_length: usize,
    use_slope_filter: bool,
    slope_lookback: usize,
    slope_threshold: f64,
    use_adx_filter: bool,
    adx_length: usize,
    adx_threshold: f64,
    use_di_filter: bool,
    min_di_spread: f64,
    use_er_filter: bool,
    er_length: usize,
    min_er: f64,
    use_chop_filter: bool,
    chop_length: usize,
    chop_threshold: f64,
    use_htf_filter: bool,
    htf_ema_length: usize,
    htf_slope_bars: usize,
    htf_min_slope: f64,
    use_kishka_filter: bool,
    kishka_lookback: usize,
    kishka_min_crosses: f64,
    kishka_max_range_atr: f64,
    kishka_max_drift_atr: f64,
    kishka_release_range_atr: f64,
    kishka_release_drift_atr: f64,
    kishka_release_bars: usize,
    atr_length: usize,
    sl_atr_multiplier: f64,
    max_stop_pct: f64,
    rr_ratio: f64,
    use_trailing_stop: bool,
    trail_start_r: f64,
    trail_atr_multiplier: f64,
    breakeven_trigger_r: f64,
    max_hold_bars: usize,
    max_hold_min_mfe_r: f64,
    cooldown_bars: usize,
    allow_longs: bool,
    allow_shorts: bool,
    allow_reverse: bool,
}

impl BrentMaTrendParams {
    fn from_map(map: &ParamMap) -> Self {
        Self {
            ma_type: integer(map, "ma_type", 2),
            ma_fast_length: integer(map, "ma_fast_length", 16).max(1),
            ma_slow_length: integer(map, "ma_slow_length", 34).max(1),
            use_trend_filter: flag(map, "use_trend_filter", false),
            ma_trend_length: integer(map, "ma_trend_length", 200).max(1),
            use_slope_filter: flag(map, "use_slope_filter", true),
            slope_lookback: integer(map, "slope_lookback", 13).max(1),
            slope_threshold: number(map, "slope_threshold", 0.05),
            use_adx_filter: flag(map, "use_adx_filter", false),
            adx_length: integer(map, "adx_length", 7).max(2),
            adx_threshold: number(map, "adx_threshold", 15.0),
            use_di_filter: flag(map, "use_di_filter", true),
            min_di_spread: number(map, "min_di_spread", 10.0),
            use_er_filter: flag(map, "use_er_filter", true),
            er_length: integer(map, "er_length", 5).max(2),
            min_er: number(map, "min_er", 0.3),
            use_chop_filter: flag(map, "use_chop_filter", true),
            chop_length: integer(map, "chop_length", 14).max(2),
            chop_threshold: number(map, "chop_threshold", 45.0),
            use_htf_filter: flag(map, "use_htf_filter", true),
            htf_ema_length: integer(map, "htf_ema_length", 300).max(2),
            htf_slope_bars: integer(map, "htf_slope_bars", 32).max(1),
            htf_min_slope: number(map, "htf_min_slope", 0.01),
            use_kishka_filter: flag(map, "use_kishka_filter", true),
            kishka_lookback: integer(map, "kishka_lookback", 60).max(2),
            kishka_min_crosses: number(map, "kishka_min_crosses", 4.0),
            kishka_max_range_atr: number(map, "kishka_max_range_atr", 2.5),
            kishka_max_drift_atr: number(map, "kishka_max_drift_atr", 2.0),
            kishka_release_range_atr: number(map, "kishka_release_range_atr", 3.0),
            kishka_release_drift_atr: number(map, "kishka_release_drift_atr", 0.75),
            kishka_release_bars: integer(map, "kishka_release_bars", 3).max(1),
            atr_length: integer(map, "atr_length", 21).max(1),
            sl_atr_multiplier: number(map, "sl_atr_multiplier", 3.5),
            max_stop_pct: number(map, "max_stop_pct", 2.0),
            rr_ratio: number(map, "rr_ratio", 2.5),
            use_trailing_stop: flag(map, "use_trailing_stop", false),
            trail_start_r: number(map, "trail_start_r", 1.0),
            trail_atr_multiplier: number(map, "trail_atr_multiplier", 3.0),
            breakeven_trigger_r: number(map, "breakeven_trigger_r", 0.0),
            max_hold_bars: integer(map, "max_hold_bars", 0),
            max_hold_min_mfe_r: number(map, "max_hold_min_mfe_r", 1.0),
            cooldown_bars: integer(map, "cooldown_bars", 16),
            allow_longs: flag(map, "allow_longs", true),
            allow_shorts: flag(map, "allow_shorts", true),
            allow_reverse: flag(map, "allow_reverse", true),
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

pub fn brent_ma_trend_param_specs() -> Vec<ParamSpec> {
    vec![
        int("ma_type", 2.0, 0.0, 2.0, 1.0),
        int("ma_fast_length", 16.0, 1.0, 200.0, 1.0),
        int("ma_slow_length", 34.0, 1.0, 300.0, 1.0),
        boolean("use_trend_filter", false),
        int("ma_trend_length", 200.0, 1.0, 600.0, 1.0),
        boolean("use_slope_filter", true),
        int("slope_lookback", 13.0, 1.0, 100.0, 1.0),
        float("slope_threshold", 0.05, 0.0, 5.0, 0.01),
        boolean("use_adx_filter", false),
        int("adx_length", 7.0, 2.0, 100.0, 1.0),
        float("adx_threshold", 15.0, 0.0, 80.0, 1.0),
        boolean("use_di_filter", true),
        float("min_di_spread", 10.0, 0.0, 50.0, 0.5),
        boolean("use_er_filter", true),
        int("er_length", 5.0, 2.0, 100.0, 1.0),
        float("min_er", 0.3, 0.0, 1.0, 0.05),
        boolean("use_chop_filter", true),
        int("chop_length", 14.0, 2.0, 100.0, 1.0),
        float("chop_threshold", 45.0, 0.0, 100.0, 1.0),
        boolean("use_htf_filter", true),
        int("htf_ema_length", 300.0, 2.0, 2000.0, 10.0),
        int("htf_slope_bars", 32.0, 1.0, 500.0, 1.0),
        float("htf_min_slope", 0.01, 0.0, 5.0, 0.01),
        boolean("use_kishka_filter", true),
        int("kishka_lookback", 60.0, 5.0, 200.0, 1.0),
        float("kishka_min_crosses", 4.0, 1.0, 20.0, 1.0),
        float("kishka_max_range_atr", 2.5, 0.1, 20.0, 0.1),
        float("kishka_max_drift_atr", 2.0, 0.05, 10.0, 0.05),
        float("kishka_release_range_atr", 3.0, 0.1, 20.0, 0.1),
        float("kishka_release_drift_atr", 0.75, 0.05, 10.0, 0.05),
        int("kishka_release_bars", 3.0, 1.0, 20.0, 1.0),
        int("atr_length", 21.0, 1.0, 100.0, 1.0),
        float("sl_atr_multiplier", 3.5, 0.2, 15.0, 0.1),
        float("max_stop_pct", 2.0, 0.0, 10.0, 0.1),
        float("rr_ratio", 2.5, 0.0, 20.0, 0.1),
        boolean("use_trailing_stop", false),
        float("trail_start_r", 1.0, 0.0, 10.0, 0.1),
        float("trail_atr_multiplier", 3.0, 0.2, 15.0, 0.1),
        float("breakeven_trigger_r", 0.0, 0.0, 10.0, 0.1),
        int("max_hold_bars", 0.0, 0.0, 2000.0, 1.0),
        float("max_hold_min_mfe_r", 1.0, 0.0, 10.0, 0.1),
        int("cooldown_bars", 16.0, 0.0, 200.0, 1.0),
        boolean("allow_longs", true),
        boolean("allow_shorts", true),
        boolean("allow_reverse", true),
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

pub struct BrentMaTrendFactory;

impl StrategyFactory for BrentMaTrendFactory {
    fn strategy_id(&self) -> &str {
        "brent_ma_trend"
    }

    fn create(&self, params: &ParamMap) -> Box<dyn Strategy> {
        Box::new(BrentMaTrend::new(BrentMaTrendParams::from_map(params)))
    }
}

struct Indicators {
    ma_fast: Vec<Option<f64>>,
    ma_slow: Vec<Option<f64>>,
    ma_trend: Vec<Option<f64>>,
    htf_ema: Vec<Option<f64>>,
    slope: Vec<Option<f64>>,
    htf_slope: Vec<Option<f64>>,
    chop: Vec<Option<f64>>,
    atr: Vec<Option<f64>>,
    adx: Vec<Option<f64>>,
    plus_di: Vec<Option<f64>>,
    minus_di: Vec<Option<f64>>,
    er: Vec<Option<f64>>,
    cross_count: Vec<Option<f64>>,
    price_range: Vec<Option<f64>>,
    slow_drift: Vec<Option<f64>>,
}

fn compute_indicators(bars: &[Bar], params: &BrentMaTrendParams) -> Indicators {
    let count = bars.len();
    let closes: Vec<f64> = bars.iter().map(|bar| bar.close).collect();
    let highs: Vec<f64> = bars.iter().map(|bar| bar.high).collect();
    let lows: Vec<f64> = bars.iter().map(|bar| bar.low).collect();

    let ma_fast = moving_average(&closes, params.ma_fast_length, params.ma_type);
    let ma_slow = moving_average(&closes, params.ma_slow_length, params.ma_type);
    let ma_trend = moving_average(&closes, params.ma_trend_length, params.ma_type);
    let htf_ema = ema(&closes, params.htf_ema_length);
    let ema_fast = ema(&closes, params.ma_fast_length);
    let ema_slow = ema(&closes, params.ma_slow_length);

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
    let htf_slope = {
        let mut out = vec![None; count];
        let lookback = params.htf_slope_bars;
        for index in lookback..count {
            if let (Some(now), Some(previous)) = (htf_ema[index], htf_ema[index - lookback]) {
                if previous != 0.0 {
                    out[index] = Some((now - previous) / previous * 100.0);
                }
            }
        }
        out
    };

    let ranges = true_ranges(bars);
    let atr = rma(&ranges, params.atr_length);
    let (plus_di, minus_di, adx) = dmi(bars, params.adx_length, params.adx_length);
    let er = efficiency_ratio(&closes, params.er_length);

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
        htf_ema,
        slope,
        htf_slope,
        chop,
        atr,
        adx,
        plus_di,
        minus_di,
        er,
        cross_count,
        price_range,
        slow_drift,
    }
}

struct BrentMaTrend {
    params: BrentMaTrendParams,
    indicators: Indicators,
    is_kishka: bool,
    exit_streak: usize,
    stop: Option<f64>,
    limit: Option<f64>,
    entry_index: usize,
    initial_risk: f64,
    trail_high: f64,
    trail_low: f64,
    last_position: i32,
    cooldown_until: usize,
    noted_trades: usize,
}

impl BrentMaTrend {
    fn new(params: BrentMaTrendParams) -> Self {
        Self {
            params,
            indicators: Indicators {
                ma_fast: Vec::new(),
                ma_slow: Vec::new(),
                ma_trend: Vec::new(),
                htf_ema: Vec::new(),
                slope: Vec::new(),
                htf_slope: Vec::new(),
                chop: Vec::new(),
                atr: Vec::new(),
                adx: Vec::new(),
                plus_di: Vec::new(),
                minus_di: Vec::new(),
                er: Vec::new(),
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
            trail_high: 0.0,
            trail_low: 0.0,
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
        let Some(atr) = self.indicators.atr[index] else {
            return;
        };
        if atr <= 0.0 {
            return;
        }
        let normalized_range = price_range / atr;
        let normalized_drift = slow_drift / atr;
        let kishka_condition = cross_count >= self.params.kishka_min_crosses
            && normalized_range <= self.params.kishka_max_range_atr
            && normalized_drift <= self.params.kishka_max_drift_atr;
        let release_condition = normalized_range >= self.params.kishka_release_range_atr
            && normalized_drift >= self.params.kishka_release_drift_atr;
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

    fn mfe_distance(&self, side: i32, entry: f64, bar: &Bar) -> f64 {
        if side > 0 {
            self.trail_high.max(bar.high) - entry
        } else {
            entry - self.trail_low.min(bar.low)
        }
    }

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
        if self.params.breakeven_trigger_r > 0.0
            && self.initial_risk > 0.0
            && mfe >= self.params.breakeven_trigger_r * self.initial_risk
        {
            self.stop = tighten(self.stop, engine.entry_price, side);
        }
        if self.params.use_trailing_stop && self.params.trail_atr_multiplier > 0.0 {
            let start = self.params.trail_start_r * self.initial_risk;
            if mfe >= start {
                if let Some(atr) = self.indicators.atr[index] {
                    let distance = atr * self.params.trail_atr_multiplier;
                    if distance > 0.0 {
                        let candidate = if side > 0 {
                            self.trail_high - distance
                        } else {
                            self.trail_low + distance
                        };
                        self.stop = tighten(self.stop, candidate, side);
                    }
                }
            }
        }
        engine.set_active_levels(self.stop, self.limit);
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

impl Strategy for BrentMaTrend {
    fn name(&self) -> &str {
        "brent_ma_trend"
    }

    fn prepare(&mut self, bars: &[Bar]) {
        self.indicators = compute_indicators(bars, &self.params);
        self.is_kishka = false;
        self.exit_streak = 0;
        self.clear_levels();
        self.entry_index = 0;
        self.trail_high = 0.0;
        self.trail_low = 0.0;
        self.last_position = 0;
        self.cooldown_until = 0;
        self.noted_trades = 0;
    }

    fn seed_trade(&mut self, engine: &mut Engine<'_>, bar: &Bar, side: i32) {
        let index = engine.index;
        let ref_index = index.saturating_sub(1);
        let ref_bar = engine.bars().get(ref_index).copied().unwrap_or(*bar);
        let atr = self.indicators.atr.get(ref_index).copied().flatten();
        self.set_levels(ref_bar.close, atr, side);
        if let Some(stop) = engine.seed_stop() {
            self.stop = Some(stop);
            self.initial_risk = (engine.entry_price - stop).abs();
        }
        if let Some(take) = engine.seed_take() {
            self.limit = Some(take);
        }
        engine.set_stop(self.stop);
        engine.set_take(self.limit);
        engine.set_active_levels(self.stop, self.limit);
    }

    fn on_bar(&mut self, engine: &mut Engine<'_>, bar: &Bar) {
        let index = engine.index;
        self.note_closed_trades(engine, index);

        let just_opened = self.last_position != engine.position;
        if engine.manage_only() {
            if engine.position != 0 && !just_opened && self.check_exits(engine, bar) {
                self.clear_levels();
            }
            if engine.position != 0
                && !just_opened
                && self.params.max_hold_bars > 0
                && index.saturating_sub(self.entry_index) >= self.params.max_hold_bars
            {
                let mfe = self.mfe_distance(engine.position, engine.entry_price, bar);
                let enough = self.initial_risk > 0.0
                    && mfe >= self.params.max_hold_min_mfe_r * self.initial_risk;
                if !enough {
                    engine.exit_at(bar.close, "Time stop");
                    self.clear_levels();
                }
            }
            self.update_orders(engine, bar, index, just_opened);
            self.last_position = engine.position;
            return;
        }
        if engine.position != 0 && !just_opened && self.check_exits(engine, bar) {
            self.clear_levels();
            self.note_closed_trades(engine, index);
        }
        if engine.position != 0
            && !just_opened
            && self.params.max_hold_bars > 0
            && index.saturating_sub(self.entry_index) >= self.params.max_hold_bars
        {
            let mfe = self.mfe_distance(engine.position, engine.entry_price, bar);
            let enough = self.initial_risk > 0.0
                && mfe >= self.params.max_hold_min_mfe_r * self.initial_risk;
            if !enough {
                engine.exit_at(bar.close, "Time stop");
                self.clear_levels();
                self.note_closed_trades(engine, index);
            }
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

        let slope_long = !self.params.use_slope_filter
            || self.indicators.slope[index]
                .is_some_and(|slope| slope > self.params.slope_threshold);
        let slope_short = !self.params.use_slope_filter
            || self.indicators.slope[index]
                .is_some_and(|slope| slope < -self.params.slope_threshold);

        let adx_long = !self.params.use_adx_filter
            || self.indicators.adx[index].is_some_and(|adx| adx >= self.params.adx_threshold);
        let adx_short = adx_long;

        let di_long = !self.params.use_di_filter
            || matches!(
                (self.indicators.plus_di[index], self.indicators.minus_di[index]),
                (Some(plus), Some(minus))
                    if plus > minus && plus - minus >= self.params.min_di_spread
            );
        let di_short = !self.params.use_di_filter
            || matches!(
                (self.indicators.plus_di[index], self.indicators.minus_di[index]),
                (Some(plus), Some(minus))
                    if minus > plus && minus - plus >= self.params.min_di_spread
            );

        let er_ok = !self.params.use_er_filter
            || self.indicators.er[index].is_some_and(|er| er >= self.params.min_er);

        let chop_ok = !self.params.use_chop_filter
            || self.indicators.chop[index].is_some_and(|chop| chop < self.params.chop_threshold);

        let htf_long = !self.params.use_htf_filter
            || (self.indicators.htf_ema[index].is_some_and(|htf| close > htf)
                && self.indicators.htf_slope[index]
                    .is_some_and(|slope| slope >= self.params.htf_min_slope));
        let htf_short = !self.params.use_htf_filter
            || (self.indicators.htf_ema[index].is_some_and(|htf| close < htf)
                && self.indicators.htf_slope[index]
                    .is_some_and(|slope| slope <= -self.params.htf_min_slope));

        let no_trade = self.params.use_kishka_filter && self.is_kishka;
        let cooling = index < self.cooldown_until;

        let long_condition = base_long
            && trend_long
            && slope_long
            && adx_long
            && di_long
            && er_ok
            && chop_ok
            && htf_long
            && !no_trade;
        let short_condition = base_short
            && trend_short
            && slope_short
            && adx_short
            && di_short
            && er_ok
            && chop_ok
            && htf_short
            && !no_trade;

        let atr = self.indicators.atr[index];
        let entered_long =
            long_condition && self.params.allow_longs && engine.position <= 0 && !cooling;
        let entered_short =
            short_condition && self.params.allow_shorts && engine.position >= 0 && !cooling;

        if entered_long {
            self.set_levels(close, atr, 1);
            engine.set_take(self.limit);
            if let Some(stop) = self.stop {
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
        if entered_short {
            self.set_levels(close, atr, -1);
            engine.set_take(self.limit);
            if let Some(stop) = self.stop {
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

        self.last_position = engine.position;
    }
}

fn moving_average(values: &[f64], length: usize, kind: usize) -> Vec<Option<f64>> {
    match kind {
        0 => sma(values, length),
        2 => hma(values, length),
        _ => ema(values, length),
    }
}

fn ema(values: &[f64], length: usize) -> Vec<Option<f64>> {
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

fn rolling_max_option(values: &[f64], length: usize) -> Vec<Option<f64>> {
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

fn rolling_min_option(values: &[f64], length: usize) -> Vec<Option<f64>> {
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
fn linreg_option(values: &[Option<f64>], length: usize, offset: usize) -> Vec<Option<f64>> {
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

fn cross_series(a: &[Option<f64>], b: &[Option<f64>]) -> Vec<f64> {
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
