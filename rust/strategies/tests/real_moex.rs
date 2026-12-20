//! Parity with `test_real_moex_optimizer_snapshot` in the Python suite.
//!
//! Skipped when the private MOEX dump is not checked out.

use std::collections::BTreeMap;
use std::path::PathBuf;

use strategies::{data, param_specs, BrentFactory};
use strategy_core::Instrument;
use strategy_optimizer::{run_optimization, OptimizeRequest, ParamMap, ParamValue, RunSettings};

fn csv_path() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../backtest/out/moex_bars_brent_15m.csv")
}

fn instrument() -> Instrument {
    Instrument {
        secid: "BRENT".to_string(),
        asset: "BRENT".to_string(),
        short_name: "Brent (CSV)".to_string(),
        min_step: 1.0,
        step_price: 1.0,
        initial_margin: 0.0,
        last_trade_date: String::new(),
        commission: 0.0,
        slippage_ticks: 0,
        currency: "$".to_string(),
        lot_volume: 1.0,
        quote_currency: "USD".to_string(),
        slippage_pct: 0.0,
        commission_pct: 0.0,
    }
}

fn request() -> OptimizeRequest {
    let mut grid = BTreeMap::new();
    grid.insert(
        "bb_len".to_string(),
        vec![ParamValue::Number(20.0), ParamValue::Number(24.0)],
    );
    let fixed: ParamMap = [
        ("stop_pips", 900.0),
        ("stop_atr_mult", 5.0),
        ("max_hold_bars", 240.0),
        ("washout_bars", 3.0),
        ("min_er", 0.5),
        ("adx_threshold", 20.0),
        ("min_recent_range_atr", 2.25),
        ("memory_bars", 8.0),
        ("near_band_pct", 4.0),
        ("max_streak_losses", 2.0),
    ]
    .into_iter()
    .map(|(name, value)| (name.to_string(), ParamValue::Number(value)))
    .collect();

    OptimizeRequest {
        grid,
        fixed,
        max_trials: 200,
        seed: 7,
        validation_ratio: 0.3,
        min_trades: 1,
        workers: 1,
        run: RunSettings {
            qty: 1,
            initial_cash: 10_000.0,
            risk_pct: 0.0,
            max_notional_pct: 90.0,
            record_levels: false,
        },
        ..OptimizeRequest::default()
    }
}

fn close(got: f64, want: f64, tolerance: f64, label: &str) {
    let scale = got.abs().max(want.abs()).max(1.0);
    assert!(
        (got - want).abs() <= tolerance * scale,
        "{label}: got {got:.17}, want {want:.17}"
    );
}

#[test]
fn real_moex_optimizer_matches_python_golden() {
    let path = csv_path();
    if !path.is_file() {
        eprintln!("skipping: {} is not present", path.display());
        return;
    }
    let path = path.to_str().expect("UTF-8 path");
    let bars = data::load_csv(path, 20251117, 20260301).expect("MOEX bars");
    assert_eq!(bars.len(), 5041);

    let report = run_optimization(
        &BrentFactory,
        &param_specs(),
        &bars,
        &instrument(),
        &request(),
    )
    .expect("optimizer");

    assert_eq!(report.bars, 5041);
    assert_eq!(report.selection_bars, 3529);
    assert_eq!(report.validation_bars, 1512);
    assert_eq!(report.results.len(), 2);
    assert_eq!(report.diagnostics.trials, 2);
    assert_eq!(report.diagnostics.skipped, 0);
    assert_eq!(report.diagnostics.filtered, 0);

    let best = report.best();
    assert_eq!(best.params["bb_len"].as_i64(), 20);
    assert_eq!(best.selection.trades, 19);
    assert_eq!(best.validation.trades, 7);
    close(
        best.selection.net,
        3.166_999_925_081_633,
        1e-6,
        "selection net",
    );
    close(
        best.selection.net_pct,
        0.000_316_699_992_508_163_3,
        1e-6,
        "selection net_pct",
    );
    close(
        best.selection.profit_factor,
        1.603_607_799_840_632_8,
        1e-6,
        "selection PF",
    );
    close(
        best.selection.sharpe,
        1.346_805_019_543_263,
        1e-6,
        "selection sharpe",
    );
    close(
        best.selection.win_rate,
        0.526_315_789_473_684_2,
        1e-6,
        "selection win rate",
    );
    close(
        best.selection.max_drawdown,
        3.272_758_317_112_675_3,
        1e-6,
        "selection DD",
    );

    close(
        best.validation.net,
        2.540_010_802_559_223,
        1e-6,
        "validation net",
    );
    close(
        best.validation.net_pct,
        0.000_254_001_080_255_922_3,
        1e-6,
        "validation net_pct",
    );
    close(
        best.validation.profit_factor,
        2.056_943_675_197_743,
        1e-6,
        "validation PF",
    );
    close(
        best.validation.sharpe,
        0.853_047_659_381_048_3,
        1e-6,
        "validation sharpe",
    );
    close(
        best.validation.win_rate,
        0.428_571_428_571_428_55,
        1e-6,
        "validation win rate",
    );

    close(
        report.diagnostics.validation_efficiency,
        0.802_024_269_859_669,
        1e-6,
        "validation efficiency",
    );
    close(
        report.diagnostics.deflated_sharpe,
        0.487_077_554_461_565_03,
        1e-6,
        "deflated sharpe",
    );
}
