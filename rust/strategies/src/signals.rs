use crate::indicators::Indicators;
use crate::params::{Params, RangeMode, WaveMode};
use crate::state::StrategyState;
use strategy_core::{Bar, Engine};

fn wave_ok(
    height: f64,
    threshold_atr: f64,
    threshold_bb: f64,
    threshold_pips: f64,
    mode: WaveMode,
) -> bool {
    match mode {
        WaveMode::Atr => height >= threshold_atr,
        WaveMode::Bb => height >= threshold_bb,
        WaveMode::Pips => height >= threshold_pips,
    }
}

fn range_ok(index: usize, bar: &Bar, atr: f64, indicators: &Indicators, params: &Params) -> bool {
    if !params.use_recent_range_filter {
        return true;
    }
    let (Some(upper), Some(lower)) = (indicators.recent_high[index], indicators.recent_low[index])
    else {
        return false;
    };
    let span = upper - lower;
    match params.recent_range_mode {
        RangeMode::Atr => span >= atr * params.min_recent_range_atr,
        RangeMode::Pips => {
            let pip = if params.pip_size > 0.0 {
                params.pip_size
            } else {
                params.mintick
            };
            params.min_recent_range_pips == 0.0 || span / pip >= params.min_recent_range_pips
        }
        RangeMode::Pct => {
            if bar.close == 0.0 {
                false
            } else {
                params.min_recent_range_pct == 0.0
                    || span / bar.close * 100.0 >= params.min_recent_range_pct
            }
        }
    }
}

fn washout(
    index: usize,
    bar: &Bar,
    atr: f64,
    vol_ma: Option<f64>,
    indicators: &Indicators,
    params: &Params,
) -> (bool, bool) {
    let (Some(high), Some(low), Some(average)) = (
        indicators.washout_high[index],
        indicators.washout_low[index],
        indicators.washout_vol[index],
    ) else {
        return (false, false);
    };
    let ratio = match vol_ma {
        Some(value) if value > 0.0 => average / value,
        _ => 1.0,
    };
    let volume_ok = ratio >= params.washout_vol_mult;
    let long_drop = (high - bar.low) / atr;
    let short_rally = (bar.high - low) / atr;
    (
        params.use_washout && long_drop >= params.washout_min_drop_atr && volume_ok,
        params.use_washout && short_rally >= params.washout_min_drop_atr && volume_ok,
    )
}
pub(crate) fn book_exit(
    strategy: &mut StrategyState,
    engine: &Engine<'_>,
    bar: &Bar,
    index: usize,
    params: &Params,
) {
    let Some(trade) = engine.last_trade() else {
        return;
    };
    let trade_index = engine.trades.len() - 1;
    if trade.exit_index != index || strategy.booked_trade == Some(trade_index) {
        return;
    }
    strategy.booked_trade = Some(trade_index);
    if trade.pnl() < 0.0 {
        strategy.cooldown_until = index as i64 + params.cooldown_bars;
        strategy.streak += 1;
        if params.max_streak_losses != 0 && strategy.streak >= params.max_streak_losses {
            strategy.block_day = Some(bar.day);
        }
    } else {
        strategy.streak = 0;
    }
}

pub(crate) fn update_candidate(
    strategy: &mut StrategyState,
    index: usize,
    bar: &Bar,
    indicators: &Indicators,
    params: &Params,
) {
    let (Some(upper), Some(lower)) = (indicators.upper[index], indicators.lower[index]) else {
        return;
    };
    let width = upper - lower;
    let zone = width * params.near_band_pct / 100.0;
    if bar.high >= upper - zone {
        strategy.candidate = 1;
        strategy.extreme_bar = Some(index);
        strategy.extreme_high = Some(match strategy.extreme_high {
            Some(value) => value.max(bar.high),
            None => bar.high,
        });
        strategy.extreme_low = None;
    }
    if bar.low <= lower + zone {
        strategy.candidate = -1;
        strategy.extreme_bar = Some(index);
        strategy.extreme_low = Some(match strategy.extreme_low {
            Some(value) => value.min(bar.low),
            None => bar.low,
        });
        strategy.extreme_high = None;
    }
    if strategy.candidate == 1 {
        strategy.extreme_high = Some(match strategy.extreme_high {
            Some(value) => value.max(bar.high),
            None => bar.high,
        });
    }
    if strategy.candidate == -1 {
        strategy.extreme_low = Some(match strategy.extreme_low {
            Some(value) => value.min(bar.low),
            None => bar.low,
        });
    }
    if strategy.candidate != 0 {
        if let Some(extreme) = strategy.extreme_bar {
            if index - extreme > params.memory_bars {
                strategy.reset_candidate();
            }
        }
    }
}

pub(crate) fn manage(
    strategy: &mut StrategyState,
    engine: &mut Engine<'_>,
    index: usize,
    bar: &Bar,
    offset: f64,
    params: &Params,
) {
    if strategy.entry_index.is_none() {
        strategy.entry_index = strategy.signal_index;
        strategy.stop = strategy.pending_stop;
        strategy.pending_stop = None;
    }
    let Some(stop) = strategy.stop else {
        return;
    };
    if engine.position > 0 {
        if bar.open <= stop {
            engine.exit_at(bar.open, "Stop");
        } else if bar.low <= stop {
            engine.exit_at(stop, "Stop");
        }
    } else if engine.position < 0 {
        if bar.open >= stop {
            engine.exit_at(bar.open, "Stop");
        } else if bar.high >= stop {
            engine.exit_at(stop, "Stop");
        }
    }
    if engine.position == 0 {
        strategy.reset_trade();
        return;
    }
    if params.max_hold_bars > 0 {
        if let Some(entry) = strategy.entry_index {
            if index as i64 - entry as i64 >= params.max_hold_bars {
                engine.exit_at(bar.close, "Time");
                strategy.reset_trade();
                return;
            }
        }
    }
    if let Some(entry) = strategy.entry_index {
        if index - entry >= 1 {
            if engine.position > 0 {
                strategy.stop = Some(stop.max(bar.low - offset));
            } else {
                strategy.stop = Some(stop.min(bar.high + offset));
            }
        }
    }
    if let Some(current) = strategy.stop {
        engine.set_active_levels(Some(current), None);
    }
}
pub(crate) fn signal(
    strategy: &mut StrategyState,
    index: usize,
    bar: &Bar,
    bars: &[Bar],
    indicators: &Indicators,
    offset: f64,
    params: &Params,
) -> Option<(i32, f64)> {
    let basis = indicators.basis[index]?;
    let atr = indicators.atr[index]?;
    if atr <= 0.0 || index < 1 {
        return None;
    }
    if (index as i64) < strategy.cooldown_until {
        return None;
    }
    if strategy.block_day == Some(bar.day) {
        return None;
    }
    if params.adx_rising_bars > 0 && index >= params.adx_rising_bars {
        let previous = indicators.adx[index - params.adx_rising_bars];
        let current = indicators.adx[index];
        if let (Some(previous), Some(current)) = (previous, current) {
            if current <= previous {
                return None;
            }
        }
    }
    let previous_close = bars[index - 1].close;
    let body_atr = (bar.close - bar.open).abs() / atr;
    let previous_midpoint = (bars[index - 1].high + bars[index - 1].low) / 2.0;
    let short_basic = bar.close < bar.open && bar.close < previous_close;
    let long_basic = bar.close > bar.open && bar.close > previous_close;
    let short_mid = bar.close < previous_midpoint;
    let long_mid = bar.close > previous_midpoint;
    let body_ok = body_atr >= params.reversal_body_atr;
    let short_reversal = short_basic && body_ok && (!params.use_midpoint_filter || short_mid);
    let long_reversal = long_basic && body_ok && (!params.use_midpoint_filter || long_mid);

    let vol_ma = indicators.vol_ma[index];
    let volume_ok =
        !params.use_volume || matches!(vol_ma, Some(value) if bar.volume > value * params.vol_mult);
    let range_ok = range_ok(index, bar, atr, indicators, params);
    let adx = indicators.adx[index];
    let adx_ok =
        !params.use_adx_filter || matches!(adx, Some(value) if value >= params.adx_threshold);

    let bb_width = indicators.upper[index].unwrap_or(0.0) - indicators.lower[index].unwrap_or(0.0);
    let wave_short = match strategy.extreme_high {
        Some(value) => value - basis,
        None => 0.0,
    };
    let wave_long = match strategy.extreme_low {
        Some(value) => basis - value,
        None => 0.0,
    };
    let wave_threshold_atr = atr * params.min_wave_atr;
    let wave_threshold_bb = bb_width * params.min_wave_bb_pct / 100.0;
    let wave_threshold_pips = params.min_wave_pips
        * if params.pip_size > 0.0 {
            params.pip_size
        } else {
            params.mintick
        };
    let short_wave_ok = !params.use_wave_filter
        || wave_ok(
            wave_short,
            wave_threshold_atr,
            wave_threshold_bb,
            wave_threshold_pips,
            params.wave_mode,
        );
    let long_wave_ok = !params.use_wave_filter
        || wave_ok(
            wave_long,
            wave_threshold_atr,
            wave_threshold_bb,
            wave_threshold_pips,
            params.wave_mode,
        );
    let washout_short_wave = wave_ok(
        bar.high - basis,
        wave_threshold_atr,
        wave_threshold_bb,
        wave_threshold_pips,
        params.wave_mode,
    );
    let washout_long_wave = wave_ok(
        basis - bar.low,
        wave_threshold_atr,
        wave_threshold_bb,
        wave_threshold_pips,
        params.wave_mode,
    );

    let er = indicators.er[index];
    let er_ok = !params.use_er || matches!(er, Some(value) if value >= params.min_er);
    let (is_washout_long, is_washout_short) = washout(index, bar, atr, vol_ma, indicators, params);
    let regime_long = !params.use_regime_filter || er_ok || is_washout_long;
    let regime_short = !params.use_regime_filter || er_ok || is_washout_short;

    let mut slope = 0.0;
    if index >= params.basis_slope_len {
        if let Some(previous_basis) = indicators.basis[index - params.basis_slope_len] {
            slope = basis - previous_basis;
        }
    }
    let pump_short_ok = !params.use_pump_filter || slope <= 0.0 || short_mid;
    let pump_long_ok = !params.use_pump_filter || slope >= 0.0 || long_mid;

    let trend = indicators.trend[index];
    let mut trend_long_ok = !params.use_trend_filter
        || trend.is_none()
        || bar.close >= trend.unwrap_or(0.0) - params.trend_buffer_atr * atr;
    let mut trend_short_ok = !params.use_trend_filter
        || trend.is_none()
        || bar.close <= trend.unwrap_or(0.0) + params.trend_buffer_atr * atr;
    if params.trend_slope_bars > 0 && index >= params.trend_slope_bars {
        if let (Some(trend), Some(previous_trend)) =
            (trend, indicators.trend[index - params.trend_slope_bars])
        {
            if trend < previous_trend {
                trend_long_ok = false;
            }
            if trend > previous_trend {
                trend_short_ok = false;
            }
        }
    }
    let plus_di = indicators.plus_di[index];
    let minus_di = indicators.minus_di[index];
    let di_known = plus_di.is_some() && minus_di.is_some();
    let di_long_ok = !params.use_di_filter
        || (di_known && plus_di.unwrap_or(0.0) > minus_di.unwrap_or(0.0) + params.di_spread_min);
    let di_short_ok = !params.use_di_filter
        || (di_known && minus_di.unwrap_or(0.0) > plus_di.unwrap_or(0.0) + params.di_spread_min);
    let atr_ma = indicators.atr_ma[index];
    let vol_regime_ok = !params.use_vol_regime
        || atr_ma.is_none()
        || atr >= params.min_atr_ratio * atr_ma.unwrap_or(0.0);
    let knife_high = indicators.knife_high[index];
    let knife_low = indicators.knife_low[index];
    if params.knife_atr > 0.0 {
        if let Some(high) = knife_high {
            if (high - bar.close) / atr >= params.knife_atr {
                trend_long_ok = false;
            }
        }
        if let Some(low) = knife_low {
            if (bar.close - low) / atr >= params.knife_atr {
                trend_short_ok = false;
            }
        }
    }

    let age = strategy.extreme_bar.map(|extreme| index - extreme);
    let short_signal = strategy.candidate == 1
        && age.is_some_and(|value| value > 0)
        && short_reversal
        && strategy.extreme_high.is_some()
        && bar.close < strategy.extreme_high.unwrap_or(0.0)
        && volume_ok;
    let long_signal = strategy.candidate == -1
        && age.is_some_and(|value| value > 0)
        && long_reversal
        && strategy.extreme_low.is_some()
        && bar.close > strategy.extreme_low.unwrap_or(0.0)
        && volume_ok;
    let short_final = short_signal
        && pump_short_ok
        && range_ok
        && adx_ok
        && short_wave_ok
        && regime_short
        && trend_short_ok
        && di_short_ok
        && vol_regime_ok;
    let long_final = long_signal
        && pump_long_ok
        && range_ok
        && adx_ok
        && long_wave_ok
        && regime_long
        && trend_long_ok
        && di_long_ok
        && vol_regime_ok;
    let washout_long = params.use_washout_entry
        && is_washout_long
        && long_reversal
        && volume_ok
        && range_ok
        && adx_ok
        && (!params.use_wave_filter || washout_long_wave)
        && regime_long
        && (!params.washout_require_recovery || long_mid)
        && trend_long_ok
        && di_long_ok
        && vol_regime_ok;
    let washout_short = params.use_washout_entry
        && is_washout_short
        && short_reversal
        && volume_ok
        && range_ok
        && adx_ok
        && (!params.use_wave_filter || washout_short_wave)
        && regime_short
        && (!params.washout_require_recovery || short_mid)
        && trend_short_ok
        && di_short_ok
        && vol_regime_ok;

    if long_final || washout_long {
        return Some((1, bar.low - offset));
    }
    if short_final || washout_short {
        return Some((-1, bar.high + offset));
    }
    None
}


#[cfg(test)]
mod tests {
    use super::*;
    use crate::params::Params;
    use strategy_core::{Bar, Engine, Instrument, Strategy};
    use strategy_optimizer::ParamMap;

    struct Managing {
        state: StrategyState,
        params: Params,
    }

    impl Strategy for Managing {
        fn name(&self) -> &str {
            "managing"
        }

        fn prepare(&mut self, _bars: &[Bar]) {}

        fn on_bar(&mut self, engine: &mut Engine<'_>, bar: &Bar) {
            let index = engine.index;
            if index == 0 && engine.position == 0 {
                engine.submit_entry(1, Some(95.0));
                self.state.signal_index = Some(index);
                self.state.pending_stop = Some(95.0);
                return;
            }
            if engine.position != 0 {
                manage(&mut self.state, engine, index, bar, 1.0, &self.params);
            }
        }
    }

    fn bar(ts: i64, open: f64, high: f64, low: f64, close: f64) -> Bar {
        Bar {
            ts,
            day: 1,
            open,
            high,
            low,
            close,
            volume: 1.0,
        }
    }

    #[test]
    fn manage_publishes_the_ratcheted_stop_for_the_live_evaluator() {
        let bars = vec![
            bar(1, 100.0, 101.0, 99.0, 100.0),
            bar(2, 100.0, 102.0, 99.0, 101.0),
            bar(3, 101.0, 101.5, 99.5, 100.0),
        ];
        let instrument = Instrument {
            secid: "TEST".to_string(),
            asset: "TEST".to_string(),
            short_name: "TEST".to_string(),
            min_step: 1.0,
            step_price: 1.0,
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
        let mut engine = Engine::new(&instrument, &bars, 1, 100_000.0, 0.0, 100.0);
        let mut strategy = Managing {
            state: StrategyState::new(),
            params: Params::from_map(&ParamMap::new()),
        };
        strategy.prepare(&bars);
        for index in 0..bars.len() {
            engine.fill_bar(index);
            engine.signal_bar(&mut strategy, index, true, 0.0);
        }

        assert_eq!(engine.position, 1);
        assert_eq!(engine.active_stop(), Some(98.5));
    }
}
