//! Strategy implementations (Rust ports of the Pine/Python strategies).
//!
//! Each submodule is one strategy and starts with a short description:
//!
//! - [`brent`] — `brent_hc_v2`: Bollinger horns + washout reversal with
//!   ADX / trend / DI / volatility gates.
//! - [`brent_ma_cross`] — `brent_ma_cross`: MA cross with CHOP, slope and
//!   EMA-braid (kishka) filters and ATR stop/take.
//! - [`brent_ma_trend`] — `brent_ma_trend`: smoother MA cross with trend
//!   regime filters (ADX/DI, ER, slope, HTF), ATR-normalised kishka and
//!   trailing exits.
//! - [`brent_donchian`] — `brent_donchian`: minimal Donchian breakout trend
//!   follower with ATR trailing stop.
//! - [`gold`] — `gold_vwap_ema_htf`: session VWAP pullback with HTF EMA and
//!   Kaufman efficiency-ratio filter.
//! - [`silver`] — `silv_sweep_trend`: ADX regimes (DMI cross) and liquidity
//!   sweeps of confirmed pivots.
//! - [`silver_fvg`] — `silv_fvg_trend`: LuxAlgo FVG retest inside a one-way
//!   candle stream with an EMA trend filter and ATR trailing exits.
//! - [`silver_v2`] — `silv_sweep_trend_v2`: same entries, robust exits
//!   (ADX hysteresis, fixed-by-entry exits, breakeven, range/trend trailing).

pub mod brent;
pub mod brent_ma_cross;
pub mod brent_ma_trend;
pub mod brent_donchian;
pub mod gold;
pub mod silver;
pub mod silver_fvg;
pub mod silver_v2;

pub use brent::{param_specs, BrentFactory, BrentV2};
pub use brent_ma_cross::{brent_ma_cross_param_specs, BrentMaCrossFactory};
pub use brent_ma_trend::{brent_ma_trend_param_specs, BrentMaTrendFactory};
pub use brent_donchian::{brent_donchian_param_specs, BrentDonchianFactory};
pub use gold::{gold_param_specs, GoldFactory};
pub use silver::{silver_param_specs, SilverFactory};
pub use silver_fvg::{silver_fvg_param_specs, SilverFvgFactory};
pub use silver_v2::{silver_v2_param_specs, SilverV2Factory};
