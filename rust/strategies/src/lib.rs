//! Rust ports of the trading strategies on top of the open `strategy-core`.
//!
//! This crate owns strategy ids, parameters and implementations while the
//! engine and optimiser (`strategy-core` / `strategy-optimizer`) stay open.
//! Each strategy lives in its own file under [`strategies`] with a
//! module-level description; the engine glue (`params`, `indicators`,
//! `signals`, `state`, `data`) is shared and private to the crate.

pub mod data;
pub mod strategies;

mod indicators;
mod params;
mod signals;
mod state;

pub use params::{Params, RangeMode, WaveMode};
pub use strategies::{
    brent_donchian_param_specs, brent_ma_cross_param_specs, brent_ma_trend_param_specs,
    gold_param_specs, param_specs, silver_fvg_param_specs, silver_param_specs,
    silver_v2_param_specs, BrentDonchianFactory, BrentFactory, BrentMaCrossFactory,
    BrentMaTrendFactory, GoldFactory, SilverFactory, SilverFvgFactory, SilverV2Factory,
};
