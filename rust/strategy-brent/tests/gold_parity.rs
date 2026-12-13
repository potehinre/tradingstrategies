//! Parity between the Rust `gold_vwap_ema_htf` port and the Python strategy.
//!
//! Skipped when the private Pine dump is not checked out. The expected numbers
//! come from `backtest.runner.run_backtest` with the manifest defaults:
//! qty=25, initial cash 100k, commission 0.05%, VWAP offset 2h, HTF anchor 60m.

use std::path::PathBuf;

use strategy_brent::{data, gold_param_specs, GoldFactory};
use strategy_core::{compute_metrics, Engine, Instrument};
use strategy_optimizer::{ParamMap, StrategyFactory};

fn csv_path() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../backtest/out/pine_bars_tvc_gold_plain.csv")
}

fn instrument() -> Instrument {
    Instrument {
        secid: "GOLD".to_string(),
        asset: "GOLD".to_string(),
        short_name: "Gold (CSV)".to_string(),
        min_step: 0.001,
        step_price: 0.001,
        initial_margin: 0.0,
        last_trade_date: String::new(),
        commission: 0.0,
        slippage_ticks: 0,
        currency: "$".to_string(),
        lot_volume: 1.0,
        quote_currency: "USD".to_string(),
        slippage_pct: 0.0,
        commission_pct: 0.05,
    }
}

fn close(got: f64, want: f64, tolerance: f64, label: &str) {
    let scale = got.abs().max(want.abs()).max(1.0);
    assert!(
        (got - want).abs() <= tolerance * scale,
        "{label}: got {got:.12}, want {want:.12}"
    );
}

#[test]
fn gold_default_matches_python() {
    let path = csv_path();
    if !path.is_file() {
        eprintln!("skipping: {} is not present", path.display());
        return;
    }
    let bars =
        data::load_csv(path.to_str().expect("UTF-8 path"), 20260803, 20261212).expect("gold bars");
    assert_eq!(bars.len(), 4356);

    let params: ParamMap = gold_param_specs()
        .into_iter()
        .map(|spec| (spec.name, spec.default))
        .collect();
    let instrument = instrument();
    let mut strategy = GoldFactory.create(&params);
    let mut engine = Engine::new(&instrument, &bars, 25, 100_000.0, 0.0, 90.0);
    let result = engine.run(strategy.as_mut(), None);
    let metrics = compute_metrics(&result);

    assert_eq!(metrics.trades, 38, "trades");
    close(metrics.net, 14_044.544_637_500_021, 1e-6, "net");
    close(metrics.net_pct, 0.140_445_446_375_000_2, 1e-6, "net_pct");
    close(metrics.win_rate, 0.552_631_578_947_368_5, 1e-6, "win_rate");
    close(
        metrics.profit_factor,
        2.330_966_551_445_366_4,
        1e-6,
        "profit_factor",
    );
    close(metrics.sharpe, 2.773_125_540_195_812_4, 1e-6, "sharpe");
    close(metrics.fees, 3_911.480_362_499_999_5, 1e-6, "fees");
    close(
        metrics.max_drawdown,
        5_157.413_025_000_016,
        1e-6,
        "max_drawdown",
    );
}
