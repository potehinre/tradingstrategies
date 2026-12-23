//! `brent_hc_v2` — Bollinger "horns" + washout reversal with trend/vol gates.
//!
//! Ported from the and washout Pine/Python family (`brent_hc_washout_v2`).
//! Enters on a reversal after a washout at the Bollinger band, gated by ADX,
//! trend (EMA slope), DI and volatility-regime filters. Uses an ATR or pip
//! stop, a fixed / serial time stop, cooldown after losses and optional
//! reversal on the opposite signal.

use strategy_core::{Bar, Engine, Strategy};
use strategy_optimizer::{ParamKind, ParamMap, ParamSpec, ParamValue, StrategyFactory};

use crate::indicators::{compute_indicators, Indicators};
use crate::params::Params;
use crate::signals;
use crate::state::StrategyState;

/// `brent_hc_v2`: Bollinger horns + washout reversal with trend/vol gates.
pub struct BrentV2 {
    params: Params,
    indicators: Indicators,
    state: StrategyState,
}

impl BrentV2 {
    pub fn new(params: Params) -> Self {
        Self {
            params,
            indicators: Indicators::default(),
            state: StrategyState::new(),
        }
    }
}

impl Strategy for BrentV2 {
    fn name(&self) -> &str {
        "brent_hc_v2"
    }

    fn prepare(&mut self, bars: &[Bar]) {
        self.indicators = compute_indicators(bars, &self.params);
    }

    fn seed_trade(&mut self, engine: &mut Engine<'_>, bar: &Bar, side: i32) {
        let index = engine.index;
        let ref_index = index.saturating_sub(1);
        let ref_bar = engine.bars().get(ref_index).copied().unwrap_or(*bar);
        let mut offset = self.params.stop_pips
            * if self.params.pip_size > 0.0 {
                self.params.pip_size
            } else {
                self.params.mintick
            };
        if self.params.stop_atr_mult > 0.0 {
            if let Some(atr) = self.indicators.atr.get(ref_index).copied().flatten() {
                offset = offset.max(self.params.stop_atr_mult * atr);
            }
        }
        let fallback_stop = if side > 0 {
            ref_bar.low - offset
        } else {
            ref_bar.high + offset
        };
        let stop = engine.seed_stop().unwrap_or(fallback_stop);
        self.state.stop = Some(stop);
        self.state.pending_stop = None;
        self.state.signal_index = Some(ref_index);
        self.state.entry_index = Some(ref_index);
        engine.set_active_levels(Some(stop), None);
    }

    fn on_bar(&mut self, engine: &mut Engine<'_>, bar: &Bar) {
        let index = engine.index;
        signals::book_exit(&mut self.state, engine, bar, index, &self.params);

        let mut offset = self.params.stop_pips
            * if self.params.pip_size > 0.0 {
                self.params.pip_size
            } else {
                self.params.mintick
            };
        if self.params.stop_atr_mult > 0.0 {
            if let Some(atr) = self.indicators.atr[index] {
                offset = offset.max(self.params.stop_atr_mult * atr);
            }
        }

        if engine.manage_only() {
            if engine.position != 0 {
                signals::manage(&mut self.state, engine, index, bar, offset, &self.params);
            }
            return;
        }

        signals::update_candidate(&mut self.state, index, bar, &self.indicators, &self.params);
        if engine.position != 0 {
            signals::manage(&mut self.state, engine, index, bar, offset, &self.params);
            signals::book_exit(&mut self.state, engine, bar, index, &self.params);
        }
        if engine.position == 0 && self.state.entry_index.is_some() {
            self.state.reset_trade();
        }

        let mut entry = signals::signal(
            &mut self.state,
            index,
            bar,
            engine.bars(),
            &self.indicators,
            offset,
            &self.params,
        );
        if let Some((side, _)) = entry {
            if engine.position != 0 && (side == engine.position || !self.params.allow_reverse) {
                entry = None;
            }
        }
        if let Some((side, _)) = entry {
            if (side > 0 && !self.params.allow_longs) || (side < 0 && !self.params.allow_shorts) {
                entry = None;
            }
        }
        if let Some((side, stop)) = entry {
            if engine.position != 0 {
                engine.submit_reversal(side, Some(stop));
            } else {
                engine.submit_entry(side, Some(stop));
            }
            self.state.pending_stop = Some(stop);
            self.state.signal_index = Some(index);
            self.state.stop = None;
            self.state.entry_index = None;
            self.state.reset_candidate();
        }
    }
}

/// Factory for the generic optimiser.
pub struct BrentFactory;

impl StrategyFactory for BrentFactory {
    fn strategy_id(&self) -> &str {
        "brent_hc_v2"
    }

    fn create(&self, params: &ParamMap) -> Box<dyn Strategy> {
        Box::new(BrentV2::new(Params::from_map(params)))
    }
}

/// Manifest parameters of `brent_hc_v2`, in display order.
pub fn param_specs() -> Vec<ParamSpec> {
    vec![
        int("bb_len", 20.0, 2.0, 100.0, 1.0),
        float("bb_mult", 2.0, 0.5, 5.0, 0.1),
        int("memory_bars", 10.0, 1.0, 15.0, 1.0),
        float("near_band_pct", 4.0, 0.0, 100.0, 1.0),
        float("min_wave_atr", 1.6, 0.1, 10.0, 0.1),
        float("min_recent_range_atr", 2.6, 0.1, 10.0, 0.1),
        float("adx_threshold", 22.0, 0.0, 60.0, 1.0),
        float("reversal_body_atr", 0.10, 0.0, 2.0, 0.05),
        int("atr_len", 14.0, 2.0, 100.0, 1.0),
        int("vol_period", 19.0, 2.0, 100.0, 1.0),
        float("vol_mult", 1.2, 0.1, 5.0, 0.1),
        int("basis_slope_len", 3.0, 1.0, 10.0, 1.0),
        int("er_len", 5.0, 3.0, 50.0, 1.0),
        float("min_er", 0.5, 0.0, 1.0, 0.05),
        boolean("use_regime_filter", true),
        int("washout_bars", 3.0, 2.0, 5.0, 1.0),
        float("washout_min_drop_atr", 2.2, 1.0, 10.0, 0.1),
        float("washout_vol_mult", 1.4, 1.0, 5.0, 0.1),
        float("stop_pips", 700.0, 0.0, 5000.0, 1.0),
        float("pip_size", 0.0, 0.0, 1.0, 0.0001),
        float("mintick", 0.001, 0.00001, 1.0, 0.001),
        boolean("use_trend_filter", true),
        int("trend_len", 96.0, 24.0, 500.0, 12.0),
        float("trend_buffer_atr", 1.0, 0.0, 5.0, 0.25),
        boolean("use_di_filter", false),
        float("di_spread_min", 0.0, 0.0, 20.0, 1.0),
        boolean("use_vol_regime", true),
        int("vol_regime_len", 96.0, 24.0, 500.0, 12.0),
        float("min_atr_ratio", 0.6, 0.0, 2.0, 0.05),
        float("stop_atr_mult", 0.0, 0.0, 10.0, 0.5),
        int("max_hold_bars", 120.0, 0.0, 960.0, 12.0),
        int("cooldown_bars", 0.0, 0.0, 96.0, 1.0),
        int("max_streak_losses", 2.0, 0.0, 10.0, 1.0),
        int("adx_rising_bars", 0.0, 0.0, 12.0, 1.0),
        int("trend_slope_bars", 0.0, 0.0, 96.0, 1.0),
        int("knife_bars", 10.0, 2.0, 96.0, 1.0),
        float("knife_atr", 0.0, 0.0, 10.0, 0.5),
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
