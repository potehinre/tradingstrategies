//! `brent_hc_v2` optimiser CLI.
//!
//! Two modes:
//! - `--json` reads a normalised request from stdin and writes the report JSON
//!   to stdout (used by the Studio).
//! - no arguments keeps the manual real-MOEX run with `bb_len=[20,24]`.

use std::collections::BTreeMap;
use std::env;
use std::io::Read;
use std::path::PathBuf;
use std::process::ExitCode;
use std::time::Instant;

use serde::Deserialize;
use serde_json::{json, Value};

use strategy_brent::{
    data, gold_param_specs, param_specs, silver_param_specs, silver_v2_param_specs, BrentFactory,
    GoldFactory, SilverFactory, SilverV2Factory,
};
use strategy_core::{compute_metrics, Instrument, Metrics};
use strategy_optimizer::{
    report_to_string, run_optimization, run_walkforward, run_window_with, wf_report_to_string,
    OptimizeRequest, ParamMap, ParamSpec, ParamValue, RunSettings, StrategyFactory,
    WalkForwardRequest,
};

const DATE_FROM: i32 = 20251117;
const DATE_TO: i32 = 20260301;

fn main() -> ExitCode {
    match run() {
        Ok(json) => {
            println!("{json}");
            ExitCode::SUCCESS
        }
        Err(error) => {
            eprintln!("optimize: {error}");
            ExitCode::FAILURE
        }
    }
}

fn run() -> Result<String, String> {
    let args: Vec<String> = env::args().skip(1).collect();
    let mut payload: Option<RequestPayload> = None;
    let mut legacy_csv: Option<String> = None;
    let mut legacy_workers: Option<usize> = None;
    let mut index = 0usize;
    while index < args.len() {
        match args[index].as_str() {
            "--json" => {
                let mut text = String::new();
                std::io::stdin()
                    .read_to_string(&mut text)
                    .map_err(|error| format!("read stdin: {error}"))?;
                payload = Some(
                    serde_json::from_str(&text)
                        .map_err(|error| format!("bad request JSON: {error}"))?,
                );
                index += 1;
            }
            "--request" => {
                let path = args
                    .get(index + 1)
                    .ok_or_else(|| "--request needs a path".to_string())?;
                let text = std::fs::read_to_string(path)
                    .map_err(|error| format!("read {path}: {error}"))?;
                payload = Some(
                    serde_json::from_str(&text)
                        .map_err(|error| format!("bad request JSON: {error}"))?,
                );
                index += 2;
            }
            "--csv" => {
                legacy_csv = Some(
                    args.get(index + 1)
                        .ok_or_else(|| "--csv needs a path".to_string())?
                        .clone(),
                );
                index += 2;
            }
            "--workers" => {
                legacy_workers = Some(
                    args.get(index + 1)
                        .ok_or_else(|| "--workers needs a number".to_string())?
                        .parse()
                        .map_err(|error| format!("bad --workers: {error}"))?,
                );
                index += 2;
            }
            other => return Err(format!("unknown argument: {other}")),
        }
    }

    let payload = payload.unwrap_or_else(|| legacy_payload(legacy_csv, legacy_workers));
    execute(&payload)
}

fn execute(payload: &RequestPayload) -> Result<String, String> {
    let (factory, specs): (&dyn StrategyFactory, Vec<ParamSpec>) = match payload.strategy.as_str() {
        "brent_hc_v2" => (&BrentFactory, param_specs()),
        "gold_vwap_ema_htf" => (&GoldFactory, gold_param_specs()),
        "silv_sweep_trend" | "bot_silv_sweep_trend" => (&SilverFactory, silver_param_specs()),
        "silv_sweep_trend_v2" => (&SilverV2Factory, silver_v2_param_specs()),
        other => return Err(format!("Rust-оптимизатор не знает стратегию {other}")),
    };
    let bars = data::load_csv(&payload.csv_path, payload.date_from, payload.date_to)?;
    let instrument = payload.instrument.build();
    if instrument.min_step <= 0.0 || instrument.step_price <= 0.0 {
        return Err("instrument min_step/step_price must be positive".to_string());
    }
    let run = RunSettings {
        qty: payload.run.qty,
        initial_cash: payload.run.initial_cash,
        risk_pct: payload.run.risk_pct,
        max_notional_pct: payload.run.max_notional_pct,
    };
    let grid = to_grid(&payload.grid)?;
    let fixed = to_map(&payload.fixed)?;
    let current = payload.current.as_ref().map(to_map).transpose()?;
    let started = Instant::now();

    let json = match payload.mode.as_str() {
        "single" => {
            let mut params = fixed.clone();
            for (name, axis) in &grid {
                if axis.len() != 1 {
                    return Err(format!("single mode: {name} needs exactly one value"));
                }
                params.insert(name.clone(), axis[0]);
            }
            let result = run_window_with(&bars, &instrument, &run, factory, &params, None);
            let metrics = compute_metrics(&result);
            let summary = metrics_json(&metrics);
            let trades: Vec<Value> = result
                .trades
                .iter()
                .map(|trade| {
                    json!({
                        "side": trade.side,
                        "entry_ts": trade.entry_ts,
                        "entry_price": trade.entry_price,
                        "exit_ts": trade.exit_ts,
                        "exit_price": trade.exit_price,
                        "qty": trade.qty,
                        "gross": trade.gross,
                        "fees": trade.fees,
                        "reason": trade.reason,
                    })
                })
                .collect();
            serde_json::to_string(&json!({
                "bars": bars.len(),
                "best": {"selection": summary, "validation": summary},
                "trades": trades,
                "equity": result.equity,
                "positions": result.positions,
                "initial_cash": result.initial_cash,
                "qty": result.qty,
            }))
            .map_err(|error| error.to_string())?
        }
        "simple" => {
            let request = OptimizeRequest {
                grid,
                fixed,
                max_trials: payload.max_trials,
                seed: payload.seed,
                validation_ratio: payload.validation_ratio,
                min_trades: payload.min_trades,
                min_sharpe: payload.min_sharpe,
                min_profit_factor: payload.min_profit_factor,
                max_drawdown_pct: payload.max_drawdown_pct,
                workers: payload.workers,
                current,
                run,
            };
            let report = run_optimization(factory, &specs, &bars, &instrument, &request)
                .map_err(|error| error.to_string())?;
            eprintln!(
                "mode=simple bars={} selection={} validation={} trials={} workers={} elapsed={:.3}s",
                report.bars,
                report.selection_bars,
                report.validation_bars,
                report.diagnostics.trials,
                report.workers,
                started.elapsed().as_secs_f64()
            );
            report_to_string(&report)
        }
        "walk_forward" => {
            let request = WalkForwardRequest {
                grid,
                fixed,
                folds: payload.folds,
                purge_bars: payload.purge_bars,
                max_trials: payload.max_trials,
                seed: payload.seed,
                holdout_ratio: payload.holdout_ratio,
                min_trades: payload.min_trades,
                min_sharpe: payload.min_sharpe,
                min_profit_factor: payload.min_profit_factor,
                max_drawdown_pct: payload.max_drawdown_pct,
                workers: payload.workers,
                current,
                run,
            };
            let report = run_walkforward(factory, &specs, &bars, &instrument, &request)
                .map_err(|error| error.to_string())?;
            eprintln!(
                "mode=walk_forward bars={} optimization={} holdout={} folds={} workers={} elapsed={:.3}s",
                report.bars,
                report.optimization_bars,
                report.holdout_bars,
                report.folds.len(),
                report.workers,
                started.elapsed().as_secs_f64()
            );
            wf_report_to_string(&report)
        }
        other => return Err(format!("unknown mode: {other}")),
    };
    Ok(json)
}

fn metrics_json(metrics: &Metrics) -> Value {
    json!({
        "net": metrics.net,
        "net_pct": metrics.net_pct,
        "trades": metrics.trades,
        "wins": metrics.wins,
        "win_rate": metrics.win_rate,
        "profit_factor": metrics.profit_factor,
        "avg_trade": metrics.avg_trade,
        "best": metrics.best,
        "worst": metrics.worst,
        "max_drawdown": metrics.max_drawdown,
        "max_drawdown_pct": metrics.max_drawdown_pct,
        "sharpe": metrics.sharpe,
        "fees": metrics.fees,
        "exposure": metrics.exposure,
        "buy_hold": metrics.buy_hold,
        "final_equity": metrics.final_equity,
    })
}

fn to_param(value: &Value) -> Result<ParamValue, String> {
    if let Some(flag) = value.as_bool() {
        Ok(ParamValue::Bool(flag))
    } else if let Some(number) = value.as_f64() {
        Ok(ParamValue::Number(number))
    } else {
        Err(format!("parameter must be a number or bool: {value}"))
    }
}

fn to_map(values: &BTreeMap<String, Value>) -> Result<ParamMap, String> {
    values
        .iter()
        .map(|(name, value)| Ok((name.clone(), to_param(value)?)))
        .collect()
}

fn to_grid(
    values: &BTreeMap<String, Vec<Value>>,
) -> Result<BTreeMap<String, Vec<ParamValue>>, String> {
    values
        .iter()
        .map(|(name, axis)| {
            let axis = axis.iter().map(to_param).collect::<Result<Vec<_>, _>>()?;
            Ok((name.clone(), axis))
        })
        .collect()
}

fn legacy_payload(csv: Option<String>, workers: Option<usize>) -> RequestPayload {
    let mut grid = BTreeMap::new();
    grid.insert(
        "bb_len".to_string(),
        vec![Value::from(20.0), Value::from(24.0)],
    );
    let fixed = [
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
    .map(|(name, value)| (name.to_string(), Value::from(value)))
    .collect();

    RequestPayload {
        mode: "simple".to_string(),
        strategy: "brent_hc_v2".to_string(),
        csv_path: csv.unwrap_or_else(|| default_csv().to_str().unwrap_or_default().to_string()),
        date_from: DATE_FROM,
        date_to: DATE_TO,
        grid,
        fixed,
        current: None,
        seed: 7,
        max_trials: 200,
        min_trades: 1,
        min_sharpe: None,
        min_profit_factor: None,
        max_drawdown_pct: None,
        workers: workers.unwrap_or(1),
        run: RunPayload {
            qty: 1,
            initial_cash: 10_000.0,
            risk_pct: 0.0,
            max_notional_pct: 90.0,
        },
        validation_ratio: 0.3,
        folds: 4,
        purge_bars: 1,
        holdout_ratio: 0.2,
        instrument: InstrumentPayload {
            secid: "BRENT".to_string(),
            asset: "BRENT".to_string(),
            short_name: "Brent (CSV)".to_string(),
            min_step: 1.0,
            step_price: 1.0,
            ..InstrumentPayload::default()
        },
    }
}

fn default_csv() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../backtest/out/moex_bars_brent_15m.csv")
}

#[derive(Deserialize)]
struct RequestPayload {
    #[serde(default = "default_mode")]
    mode: String,
    strategy: String,
    csv_path: String,
    #[serde(default)]
    date_from: i32,
    #[serde(default = "default_date_to")]
    date_to: i32,
    #[serde(default)]
    grid: BTreeMap<String, Vec<Value>>,
    #[serde(default)]
    fixed: BTreeMap<String, Value>,
    #[serde(default)]
    current: Option<BTreeMap<String, Value>>,
    #[serde(default = "default_seed")]
    seed: u64,
    #[serde(default = "default_max_trials")]
    max_trials: usize,
    #[serde(default = "default_min_trades")]
    min_trades: usize,
    #[serde(default)]
    min_sharpe: Option<f64>,
    #[serde(default)]
    min_profit_factor: Option<f64>,
    #[serde(default)]
    max_drawdown_pct: Option<f64>,
    #[serde(default)]
    workers: usize,
    #[serde(default)]
    run: RunPayload,
    #[serde(default = "default_validation_ratio")]
    validation_ratio: f64,
    #[serde(default = "default_folds")]
    folds: usize,
    #[serde(default = "default_purge_bars")]
    purge_bars: usize,
    #[serde(default = "default_holdout_ratio")]
    holdout_ratio: f64,
    #[serde(default)]
    instrument: InstrumentPayload,
}

#[derive(Deserialize)]
struct RunPayload {
    #[serde(default = "default_qty")]
    qty: i64,
    #[serde(default = "default_cash")]
    initial_cash: f64,
    #[serde(default)]
    risk_pct: f64,
    #[serde(default = "default_max_notional")]
    max_notional_pct: f64,
}

impl Default for RunPayload {
    fn default() -> Self {
        Self {
            qty: default_qty(),
            initial_cash: default_cash(),
            risk_pct: 0.0,
            max_notional_pct: default_max_notional(),
        }
    }
}

#[derive(Deserialize)]
struct InstrumentPayload {
    #[serde(default)]
    secid: String,
    #[serde(default)]
    asset: String,
    #[serde(default)]
    short_name: String,
    #[serde(default = "default_step")]
    min_step: f64,
    #[serde(default = "default_step")]
    step_price: f64,
    #[serde(default)]
    initial_margin: f64,
    #[serde(default)]
    last_trade_date: String,
    #[serde(default)]
    commission: f64,
    #[serde(default)]
    slippage_ticks: i64,
    #[serde(default)]
    currency: String,
    #[serde(default = "default_lot")]
    lot_volume: f64,
    #[serde(default)]
    quote_currency: String,
    #[serde(default)]
    slippage_pct: f64,
    #[serde(default)]
    commission_pct: f64,
}

impl Default for InstrumentPayload {
    fn default() -> Self {
        Self {
            secid: "CSV".to_string(),
            asset: String::new(),
            short_name: String::new(),
            min_step: default_step(),
            step_price: default_step(),
            initial_margin: 0.0,
            last_trade_date: String::new(),
            commission: 0.0,
            slippage_ticks: 0,
            currency: String::new(),
            lot_volume: default_lot(),
            quote_currency: String::new(),
            slippage_pct: 0.0,
            commission_pct: 0.0,
        }
    }
}

impl InstrumentPayload {
    fn build(&self) -> Instrument {
        Instrument {
            secid: self.secid.clone(),
            asset: self.asset.clone(),
            short_name: self.short_name.clone(),
            min_step: self.min_step,
            step_price: self.step_price,
            initial_margin: self.initial_margin,
            last_trade_date: self.last_trade_date.clone(),
            commission: self.commission,
            slippage_ticks: self.slippage_ticks,
            currency: self.currency.clone(),
            lot_volume: self.lot_volume,
            quote_currency: self.quote_currency.clone(),
            slippage_pct: self.slippage_pct,
            commission_pct: self.commission_pct,
        }
    }
}

fn default_mode() -> String {
    "simple".to_string()
}

fn default_date_to() -> i32 {
    99_999_999
}

fn default_seed() -> u64 {
    7
}

fn default_max_trials() -> usize {
    200
}

fn default_min_trades() -> usize {
    1
}

fn default_validation_ratio() -> f64 {
    0.3
}

fn default_folds() -> usize {
    4
}

fn default_purge_bars() -> usize {
    1
}

fn default_holdout_ratio() -> f64 {
    0.2
}

fn default_qty() -> i64 {
    1
}

fn default_cash() -> f64 {
    100_000.0
}

fn default_max_notional() -> f64 {
    90.0
}

fn default_step() -> f64 {
    1.0
}

fn default_lot() -> f64 {
    1.0
}
