use strategy_optimizer::ParamMap;

#[derive(Clone, Copy, PartialEq)]
#[allow(dead_code)]
pub enum WaveMode {
    Atr,
    Bb,
    Pips,
}

#[derive(Clone, Copy, PartialEq)]
#[allow(dead_code)]
pub enum RangeMode {
    Atr,
    Pips,
    Pct,
}

#[derive(Clone, Copy)]
pub struct Params {
    pub(crate) bb_len: usize,
    pub(crate) bb_mult: f64,
    pub(crate) memory_bars: usize,
    pub(crate) near_band_pct: f64,
    pub(crate) use_wave_filter: bool,
    pub(crate) wave_mode: WaveMode,
    pub(crate) min_wave_atr: f64,
    pub(crate) min_wave_bb_pct: f64,
    pub(crate) min_wave_pips: f64,
    pub(crate) use_recent_range_filter: bool,
    pub(crate) recent_range_len: usize,
    pub(crate) recent_range_mode: RangeMode,
    pub(crate) min_recent_range_atr: f64,
    pub(crate) min_recent_range_pips: f64,
    pub(crate) min_recent_range_pct: f64,
    pub(crate) use_adx_filter: bool,
    pub(crate) adx_len: usize,
    pub(crate) adx_threshold: f64,
    pub(crate) use_midpoint_filter: bool,
    pub(crate) reversal_body_atr: f64,
    pub(crate) atr_len: usize,
    pub(crate) use_volume: bool,
    pub(crate) vol_period: usize,
    pub(crate) vol_mult: f64,
    pub(crate) use_pump_filter: bool,
    pub(crate) basis_slope_len: usize,
    pub(crate) use_regime_filter: bool,
    pub(crate) use_er: bool,
    pub(crate) er_len: usize,
    pub(crate) min_er: f64,
    pub(crate) use_washout: bool,
    pub(crate) washout_bars: usize,
    pub(crate) washout_min_drop_atr: f64,
    pub(crate) washout_vol_mult: f64,
    pub(crate) washout_require_recovery: bool,
    pub(crate) use_washout_entry: bool,
    pub(crate) stop_pips: f64,
    pub(crate) pip_size: f64,
    pub(crate) mintick: f64,
    pub(crate) allow_reverse: bool,
    pub(crate) use_trend_filter: bool,
    pub(crate) trend_len: usize,
    pub(crate) trend_buffer_atr: f64,
    pub(crate) use_di_filter: bool,
    pub(crate) di_spread_min: f64,
    pub(crate) use_vol_regime: bool,
    pub(crate) vol_regime_len: usize,
    pub(crate) min_atr_ratio: f64,
    pub(crate) stop_atr_mult: f64,
    pub(crate) cooldown_bars: i64,
    pub(crate) max_streak_losses: i32,
    pub(crate) adx_rising_bars: usize,
    pub(crate) trend_slope_bars: usize,
    pub(crate) knife_bars: usize,
    pub(crate) knife_atr: f64,
    pub(crate) max_hold_bars: i64,
    pub(crate) allow_longs: bool,
    pub(crate) allow_shorts: bool,
}

impl Params {
    pub fn moex() -> Self {
        Self {
            bb_len: 20,
            bb_mult: 2.0,
            memory_bars: 8,
            near_band_pct: 4.0,
            use_wave_filter: true,
            wave_mode: WaveMode::Atr,
            min_wave_atr: 1.6,
            min_wave_bb_pct: 40.0,
            min_wave_pips: 0.0,
            use_recent_range_filter: true,
            recent_range_len: 10,
            recent_range_mode: RangeMode::Atr,
            min_recent_range_atr: 2.25,
            min_recent_range_pips: 0.0,
            min_recent_range_pct: 0.3,
            use_adx_filter: true,
            adx_len: 14,
            adx_threshold: 20.0,
            use_midpoint_filter: true,
            reversal_body_atr: 0.1,
            atr_len: 14,
            use_volume: true,
            vol_period: 19,
            vol_mult: 1.2,
            use_pump_filter: true,
            basis_slope_len: 3,
            use_regime_filter: true,
            use_er: true,
            er_len: 5,
            min_er: 0.5,
            use_washout: true,
            washout_bars: 3,
            washout_min_drop_atr: 2.2,
            washout_vol_mult: 1.4,
            washout_require_recovery: true,
            use_washout_entry: true,
            stop_pips: 900.0,
            pip_size: 0.0,
            mintick: 0.001,
            allow_reverse: true,
            use_trend_filter: true,
            trend_len: 96,
            trend_buffer_atr: 1.0,
            use_di_filter: false,
            di_spread_min: 0.0,
            use_vol_regime: true,
            vol_regime_len: 96,
            min_atr_ratio: 0.6,
            stop_atr_mult: 5.0,
            cooldown_bars: 0,
            max_streak_losses: 2,
            adx_rising_bars: 0,
            trend_slope_bars: 0,
            knife_bars: 10,
            knife_atr: 0.0,
            max_hold_bars: 240,
            allow_longs: true,
            allow_shorts: true,
        }
    }

    /// Build the Pine inputs from an optimiser parameter map.
    ///
    /// Unknown keys are ignored; missing keys fall back to the `brent_hc_v2`
    /// manifest defaults, so the optimiser can pass its full combo map.
    pub fn from_map(map: &ParamMap) -> Self {
        Self {
            bb_len: integer(map, "bb_len", 20),
            bb_mult: number(map, "bb_mult", 2.0),
            memory_bars: integer(map, "memory_bars", 10),
            near_band_pct: number(map, "near_band_pct", 4.0),
            use_wave_filter: true,
            wave_mode: WaveMode::Atr,
            min_wave_atr: number(map, "min_wave_atr", 1.6),
            min_wave_bb_pct: 40.0,
            min_wave_pips: 0.0,
            use_recent_range_filter: true,
            recent_range_len: 10,
            recent_range_mode: RangeMode::Atr,
            min_recent_range_atr: number(map, "min_recent_range_atr", 2.6),
            min_recent_range_pips: 0.0,
            min_recent_range_pct: 0.3,
            use_adx_filter: true,
            adx_len: 14,
            adx_threshold: number(map, "adx_threshold", 22.0),
            use_midpoint_filter: true,
            reversal_body_atr: number(map, "reversal_body_atr", 0.10),
            atr_len: integer(map, "atr_len", 14),
            use_volume: true,
            vol_period: integer(map, "vol_period", 19),
            vol_mult: number(map, "vol_mult", 1.2),
            use_pump_filter: true,
            basis_slope_len: integer(map, "basis_slope_len", 3),
            use_regime_filter: flag(map, "use_regime_filter", true),
            use_er: true,
            er_len: integer(map, "er_len", 5),
            min_er: number(map, "min_er", 0.5),
            use_washout: true,
            washout_bars: integer(map, "washout_bars", 3),
            washout_min_drop_atr: number(map, "washout_min_drop_atr", 2.2),
            washout_vol_mult: number(map, "washout_vol_mult", 1.4),
            washout_require_recovery: true,
            use_washout_entry: true,
            stop_pips: number(map, "stop_pips", 700.0),
            pip_size: number(map, "pip_size", 0.0),
            mintick: number(map, "mintick", 0.001),
            allow_reverse: true,
            use_trend_filter: flag(map, "use_trend_filter", true),
            trend_len: integer(map, "trend_len", 96),
            trend_buffer_atr: number(map, "trend_buffer_atr", 1.0),
            use_di_filter: flag(map, "use_di_filter", false),
            di_spread_min: number(map, "di_spread_min", 0.0),
            use_vol_regime: flag(map, "use_vol_regime", true),
            vol_regime_len: integer(map, "vol_regime_len", 96),
            min_atr_ratio: number(map, "min_atr_ratio", 0.6),
            stop_atr_mult: number(map, "stop_atr_mult", 0.0),
            cooldown_bars: integer(map, "cooldown_bars", 0) as i64,
            max_streak_losses: integer(map, "max_streak_losses", 2) as i32,
            adx_rising_bars: integer(map, "adx_rising_bars", 0),
            trend_slope_bars: integer(map, "trend_slope_bars", 0),
            knife_bars: integer(map, "knife_bars", 10),
            knife_atr: number(map, "knife_atr", 0.0),
            max_hold_bars: integer(map, "max_hold_bars", 120) as i64,
            allow_longs: true,
            allow_shorts: true,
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
