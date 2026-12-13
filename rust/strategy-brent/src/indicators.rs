use crate::params::Params;
use strategy_core::Bar;

type DiSeries = (Vec<Option<f64>>, Vec<Option<f64>>, Vec<Option<f64>>);

#[derive(Default)]
pub(crate) struct Indicators {
    pub(crate) basis: Vec<Option<f64>>,
    pub(crate) upper: Vec<Option<f64>>,
    pub(crate) lower: Vec<Option<f64>>,
    pub(crate) atr: Vec<Option<f64>>,
    pub(crate) plus_di: Vec<Option<f64>>,
    pub(crate) minus_di: Vec<Option<f64>>,
    pub(crate) adx: Vec<Option<f64>>,
    pub(crate) vol_ma: Vec<Option<f64>>,
    pub(crate) trend: Vec<Option<f64>>,
    pub(crate) knife_high: Vec<Option<f64>>,
    pub(crate) knife_low: Vec<Option<f64>>,
    pub(crate) atr_ma: Vec<Option<f64>>,
    pub(crate) recent_high: Vec<Option<f64>>,
    pub(crate) recent_low: Vec<Option<f64>>,
    pub(crate) washout_high: Vec<Option<f64>>,
    pub(crate) washout_low: Vec<Option<f64>>,
    pub(crate) washout_vol: Vec<Option<f64>>,
    pub(crate) er: Vec<Option<f64>>,
}
fn sma(values: &[f64], length: usize) -> Vec<Option<f64>> {
    let mut out = vec![None; values.len()];
    if length == 0 {
        return out;
    }
    let mut acc = 0.0;
    for (index, &value) in values.iter().enumerate() {
        acc += value;
        if index >= length {
            acc -= values[index - length];
        }
        if index + 1 >= length {
            out[index] = Some(acc / length as f64);
        }
    }
    out
}

fn rma(values: &[f64], length: usize) -> Vec<Option<f64>> {
    let mut out = vec![None; values.len()];
    if length == 0 {
        return out;
    }
    let mut acc = 0.0;
    for (index, &value) in values.iter().enumerate() {
        if index < length {
            acc += value;
            if index + 1 == length {
                out[index] = Some(acc / length as f64);
            }
            continue;
        }
        let previous = out[index - 1].expect("rma was not seeded");
        out[index] = Some((previous * (length as f64 - 1.0) + value) / length as f64);
    }
    out
}

fn rolling_max(values: &[f64], length: usize) -> Vec<Option<f64>> {
    let mut out = vec![None; values.len()];
    if length == 0 {
        return out;
    }
    for index in 0..values.len() {
        let start = index.saturating_sub(length - 1);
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

fn rolling_min(values: &[f64], length: usize) -> Vec<Option<f64>> {
    let mut out = vec![None; values.len()];
    if length == 0 {
        return out;
    }
    for index in 0..values.len() {
        let start = index.saturating_sub(length - 1);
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

fn true_ranges(bars: &[Bar]) -> Vec<f64> {
    let mut out = Vec::with_capacity(bars.len());
    let mut previous_close: Option<f64> = None;
    for bar in bars {
        let range = match previous_close {
            None => bar.high - bar.low,
            Some(close) => (bar.high - bar.low)
                .max((bar.high - close).abs())
                .max((bar.low - close).abs()),
        };
        out.push(range);
        previous_close = Some(bar.close);
    }
    out
}

fn stdev(values: &[f64], length: usize) -> Vec<Option<f64>> {
    let means = sma(values, length);
    let mut out = vec![None; values.len()];
    if length == 0 || length > values.len() {
        return out;
    }
    for index in (length - 1)..values.len() {
        let Some(mean) = means[index] else {
            continue;
        };
        let window = &values[index + 1 - length..=index];
        let sum: f64 = window
            .iter()
            .map(|value| (value - mean) * (value - mean))
            .sum();
        out[index] = Some((sum / length as f64).sqrt());
    }
    out
}

fn dmi(bars: &[Bar], di_length: usize, adx_length: usize) -> DiSeries {
    let count = bars.len();
    let mut plus_di = vec![None; count];
    let mut minus_di = vec![None; count];
    let mut adx = vec![None; count];
    if di_length == 0 || adx_length == 0 || count == 0 {
        return (plus_di, minus_di, adx);
    }
    let ranges = true_ranges(bars);
    let mut plus_dm = vec![0.0; count];
    let mut minus_dm = vec![0.0; count];
    for index in 1..count {
        let up = bars[index].high - bars[index - 1].high;
        let down = bars[index - 1].low - bars[index].low;
        plus_dm[index] = if up > down && up > 0.0 { up } else { 0.0 };
        minus_dm[index] = if down > up && down > 0.0 { down } else { 0.0 };
    }
    let tr_rma = rma(&ranges, di_length);
    let plus_rma = rma(&plus_dm, di_length);
    let minus_rma = rma(&minus_dm, di_length);
    let mut dx = vec![0.0; count];
    for index in 0..count {
        let (Some(tr), Some(plus_value), Some(minus_value)) =
            (tr_rma[index], plus_rma[index], minus_rma[index])
        else {
            continue;
        };
        if tr <= 0.0 {
            continue;
        }
        let plus = 100.0 * plus_value / tr;
        let minus = 100.0 * minus_value / tr;
        plus_di[index] = Some(plus);
        minus_di[index] = Some(minus);
        let total = plus + minus;
        dx[index] = if total > 0.0 {
            100.0 * (plus - minus).abs() / total
        } else {
            0.0
        };
    }
    let mut acc = 0.0;
    let mut seen = 0usize;
    let mut previous: Option<f64> = None;
    for index in di_length - 1..count {
        if previous.is_none() {
            acc += dx[index];
            seen += 1;
            if seen == adx_length {
                previous = Some(acc / adx_length as f64);
                adx[index] = previous;
            }
            continue;
        }
        let value = previous.expect("adx seeded");
        let next = (value * (adx_length as f64 - 1.0) + dx[index]) / adx_length as f64;
        previous = Some(next);
        adx[index] = Some(next);
    }
    (plus_di, minus_di, adx)
}

fn efficiency_ratio(closes: &[f64], er_len: usize) -> Vec<Option<f64>> {
    let mut out = vec![None; closes.len()];
    if er_len == 0 {
        return out;
    }
    for index in er_len..closes.len() {
        let direction = (closes[index] - closes[index - er_len]).abs();
        let mut volatility = 0.0;
        for step in index - er_len + 1..=index {
            volatility += (closes[step] - closes[step - 1]).abs();
        }
        out[index] = Some(if volatility > 0.0 {
            direction / volatility
        } else {
            0.0
        });
    }
    out
}

pub(crate) fn compute_indicators(bars: &[Bar], params: &Params) -> Indicators {
    let closes: Vec<f64> = bars.iter().map(|bar| bar.close).collect();
    let highs: Vec<f64> = bars.iter().map(|bar| bar.high).collect();
    let lows: Vec<f64> = bars.iter().map(|bar| bar.low).collect();
    let volumes: Vec<f64> = bars.iter().map(|bar| bar.volume).collect();
    let basis = sma(&closes, params.bb_len);
    let deviation = stdev(&closes, params.bb_len);
    let upper = basis
        .iter()
        .zip(&deviation)
        .map(|(center, dev)| match (center, dev) {
            (Some(center), Some(dev)) => Some(center + params.bb_mult * dev),
            _ => None,
        })
        .collect();
    let lower = basis
        .iter()
        .zip(&deviation)
        .map(|(center, dev)| match (center, dev) {
            (Some(center), Some(dev)) => Some(center - params.bb_mult * dev),
            _ => None,
        })
        .collect();
    let atr = rma(&true_ranges(bars), params.atr_len);
    let (plus_di, minus_di, adx) = dmi(bars, params.adx_len, params.adx_len);
    let vol_ma = sma(&volumes, params.vol_period);
    let trend = sma(&closes, params.trend_len);
    let knife_high = rolling_max(&highs, params.knife_bars);
    let knife_low = rolling_min(&lows, params.knife_bars);
    let atr_values: Vec<f64> = atr.iter().map(|value| value.unwrap_or(0.0)).collect();
    let atr_ma = sma(&atr_values, params.vol_regime_len);
    let recent_high = rolling_max(&highs, params.recent_range_len);
    let recent_low = rolling_min(&lows, params.recent_range_len);
    let washout_high = rolling_max(&highs, params.washout_bars);
    let washout_low = rolling_min(&lows, params.washout_bars);
    let washout_vol = sma(&volumes, params.washout_bars);
    let er = efficiency_ratio(&closes, params.er_len);
    Indicators {
        basis,
        upper,
        lower,
        atr,
        plus_di,
        minus_di,
        adx,
        vol_ma,
        trend,
        knife_high,
        knife_low,
        atr_ma,
        recent_high,
        recent_low,
        washout_high,
        washout_low,
        washout_vol,
        er,
    }
}
