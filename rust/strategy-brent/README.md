# strategy-brent (private, local)

Приватные Rust-стратегии (`brent_hc_v2`, `silv_sweep_trend`, `silv_sweep_trend_v2`,
`gold_vwap_ema_htf`) на открытых `strategy-core` / `strategy-optimizer`.

Движок — открытый код в соседнем `tradingbot/backtest/rust/crates`; `Cargo.toml`
ссылается на него через `../../../tradingbot/...`. Собирать при checkout
`tradingbot` рядом с этим репозиторием.

## Запуск

```sh
cargo build --release --bin optimize
cargo run --release --bin optimize -- --workers 8
```

По умолчанию берёт `backtest/out/moex_bars_brent_15m.csv` (относительно манифеста
крейта), диапазон `2025-11-17..2026-03-01`, сетку `bb_len=[20,24]`, фиксированные
параметры из `_REAL_FIXED` и сплит 70/30. На stdout печатается JSON-отчёт
оптимизатора, на stderr — короткая сводка и время.

```sh
cargo run --release --bin optimize -- --csv /path/to/dump.csv --workers 1
```

## Studio

Studio запускает бинарь в режиме `--json`: нормализованный запрос приходит на
stdin, отчёт уходит на stdout. В UI есть переключатель движка `Python` / `Rust`;
Rust пока поддерживает только `brent_hc_v2`.

```sh
TVBT_RUST_OPTIMIZER=/path/to/optimize .venv/bin/python -m backtest serve
```

По умолчанию Studio ищет `rust_proto/strategy-brent/target/release/optimize`.

## Паритет

`tests/real_moex.rs` сверяет простой split с Python-эталоном
`test_real_moex_optimizer_snapshot`:

- 5041 бар, selection 3529 / validation 1512, `best bb_len=20`;
- net `3.166999925081633` / `2.540010802559223`;
- PF `1.6036077998406328` / `2.056943675197743`;
- DSR `0.4870775...` (расхождение ~`3e-8` из-за аппроксимации inverse CDF).

`compare_wf.py` сверяет walk-forward JSON серверного пути с Python
`run_walkforward` на том же дампе.

## Структура

- `src/lib.rs` — `BrentV2` (`Strategy`), `BrentFactory`, `param_specs`.
- `src/params.rs` — Pine-параметры и `Params::from_map`.
- `src/indicators.rs` — Bollinger/ATR/ADX/DMI/ER/washout.
- `src/signals.rs` — фильтры, стопы/трейл, вход/реверс.
- `src/bin/optimize.rs` — CLI под реальный MOEX.
