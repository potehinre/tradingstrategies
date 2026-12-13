# strategies (Rust)

Rust-порты стратегий для бэктестера `tradingbot`. Открытый движок
(`strategy-core` / `strategy-optimizer`) живёт в `tradingbot/backtest/rust/crates`;
`Cargo.toml` ссылается на него через `../../../tradingbot/...`, поэтому собирать
нужно при checkout `tradingbot` рядом с этим репозиторием.

## Стратегии (`src/strategies/`)

| id | файл | описание |
|---|---|---|
| `brent_hc_v2` | `src/strategies/brent.rs` | Bollinger horns + washout reversal; фильтры ADX / тренд (EMA slope) / DI / режим волатильности; ATR или pip-стоп, фикс./серийный тайм-стоп, кулдаун после убытков, реверс по противоположному сигналу |
| `gold_vwap_ema_htf` | `src/strategies/gold.rs` | Session VWAP pullback + HTF EMA + Kaufman efficiency ratio; ATR- ratcheting стоп, вход по open следующего бара |
| `silv_sweep_trend` | `src/strategies/silver.rs` | ADX-режимы (DMI cross) и ликвидностные sweep подтверждённых пивотов; фикс. ATR-стоп / R:R для тренда и ATR стоп/тейк/трейлинг для ренжа |
| `silv_sweep_trend_v2` | `src/strategies/silver_v2.rs` | Те же входы, что у v1, но устойчивые выходы: гистерезис ADX, выход фиксируется типом входа, безубыток и ATR-трейлинг, тайм-стоп, кулдаун, фильтры sweep/ADX/DI |

Общая часть движка (`params`, `indicators`, `signals`, `state`, `data`) — приватная
для крейта; каждая стратегия в своём файле начинается с `//!`-описания.

## Сборка и запуск

```sh
cargo build --release --manifest-path rust/strategies/Cargo.toml
```

Бинарь `optimize`: режимы `simple` / `walk_forward` / `single`, плюс режим `--json`
для Studio. CSV берётся через `--csv /path/to/dump.csv` (например, дампы из
`tradingbot/backtest/out`).

```sh
cargo run --release --bin optimize -- --csv ../tradingbot/backtest/out/moex_bars_brent_15m.csv --workers 8
```

## Studio

Studio запускает бинарь в режиме `--json`: запрос на stdin, отчёт на stdout.
Путь к бинарю задаётся `TVBT_RUST_OPTIMIZER`; по умолчанию Studio ищет
`rust_proto/strategy-brent/target/release/optimize` внутри `tradingbot`.
Rust поддерживает `brent_hc_v2`, `gold_vwap_ema_htf`, `silv_sweep_trend`,
`silv_sweep_trend_v2`.

## Паритет

`tests/real_moex.rs` сверяет простой split с Python-эталоном
`test_real_moex_optimizer_snapshot`; `tests/gold_parity.rs` — с портом
`gold_vwap_ema_htf`.
