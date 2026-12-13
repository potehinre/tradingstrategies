//! CSV loader shared by the CLI and the parity test.
//!
//! The MOEX dump is `ts,open,high,low,close,volume`; the date is filtered the
//! same way as `backtest/runner.py`, and only the calendar day is kept because
//! the strategy and metrics use `Bar::day`.

use std::fs::File;
use std::io::{BufRead, BufReader};

use strategy_core::Bar;

pub fn load_csv(path: &str, date_from: i32, date_to: i32) -> Result<Vec<Bar>, String> {
    let file = File::open(path).map_err(|error| format!("open {path}: {error}"))?;
    let reader = BufReader::new(file);
    let mut bars = Vec::new();
    for (line_no, line) in reader.lines().enumerate() {
        let line = line.map_err(|error| format!("read {path}: {error}"))?;
        let line = line.trim();
        if line.is_empty() {
            continue;
        }
        let mut fields = line.split(',');
        let first = fields.next().unwrap_or("");
        if first == "ts" || first == "Date" {
            continue;
        }
        let (day, timestamp) =
            parse_stamp(first).ok_or_else(|| format!("line {}: bad timestamp", line_no + 1))?;
        let open = parse_field(fields.next(), line_no)?;
        let high = parse_field(fields.next(), line_no)?;
        let low = parse_field(fields.next(), line_no)?;
        let close = parse_field(fields.next(), line_no)?;
        let volume = parse_field(fields.next(), line_no)?;
        if day < date_from || day > date_to {
            continue;
        }
        bars.push(Bar {
            ts: timestamp,
            day,
            open,
            high,
            low,
            close,
            volume,
        });
    }
    if bars.len() < 2 {
        return Err(format!("not enough bars: {}", bars.len()));
    }
    Ok(bars)
}

fn parse_stamp(raw: &str) -> Option<(i32, i64)> {
    let year: i64 = raw.get(0..4)?.parse().ok()?;
    let month: i64 = raw.get(5..7)?.parse().ok()?;
    let day: i64 = raw.get(8..10)?.parse().ok()?;
    let hour: i64 = raw.get(11..13)?.parse().ok()?;
    let minute: i64 = raw.get(14..16)?.parse().ok()?;
    let second: i64 = raw.get(17..19)?.parse().ok()?;
    let day_key = (year * 10_000 + month * 100 + day) as i32;
    let local_seconds =
        days_from_civil(year, month, day) * 86_400 + hour * 3_600 + minute * 60 + second;
    Some((day_key, local_seconds))
}

fn days_from_civil(year: i64, month: i64, day: i64) -> i64 {
    let year = if month <= 2 { year - 1 } else { year };
    let era = if year >= 0 { year } else { year - 399 } / 400;
    let yoe = year - era * 400;
    let shifted_month = if month > 2 { month - 3 } else { month + 9 };
    let doy = (153 * shifted_month + 2) / 5 + day - 1;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    era * 146_097 + doe - 719_468
}

fn parse_field(field: Option<&str>, line_no: usize) -> Result<f64, String> {
    let raw = field.ok_or_else(|| format!("line {}: missing field", line_no + 1))?;
    raw.trim()
        .parse::<f64>()
        .map_err(|error| format!("line {}: {error}", line_no + 1))
}
