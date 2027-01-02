use anyhow::{Context, Result, ensure};
use std::time::Duration;

const MAX_INTERVAL_SECONDS: u64 = 15_552_000;

pub(super) fn parse_interval(input: &str) -> Result<Duration> {
    let trimmed_input = input.trim();
    ensure!(!trimmed_input.is_empty(), "interval is empty");
    let digits_end = match trimmed_input.find(|character: char| !character.is_ascii_digit()) {
        Some(digits_end) => digits_end,
        None => trimmed_input.len(),
    };
    ensure!(digits_end != 0, "interval must start with a number");
    let (value, unit) = trimmed_input.split_at(digits_end);
    ensure!(!unit.is_empty(), "interval must have a unit");

    let numeric = value
        .parse::<u64>()
        .with_context(|| format!("interval value '{value}' is not a number"))?;
    let multiplier = match unit {
        "s" => 1,
        "m" => 60,
        "h" => 3_600,
        "d" => 86_400,
        _ => anyhow::bail!("unknown interval unit '{unit}'"),
    };
    let total_seconds = numeric
        .checked_mul(multiplier)
        .context("interval exceeds u64 range")?;
    ensure!(total_seconds != 0, "interval must be at least one second");
    ensure!(
        total_seconds <= MAX_INTERVAL_SECONDS,
        "interval must be at most 180 days"
    );
    Ok(Duration::from_secs(total_seconds))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn interval_accepts_every_supported_unit_and_both_bounds() -> Result<()> {
        for (input, seconds) in [
            (" 1s ", 1),
            ("5m", 300),
            ("2h", 7_200),
            ("1d", 86_400),
            ("180d", 15_552_000),
            ("15552000s", 15_552_000),
        ] {
            assert_eq!(
                parse_interval(input)?,
                Duration::from_secs(seconds),
                "{input}"
            );
        }
        Ok(())
    }

    #[test]
    fn invalid_intervals_return_specific_diagnostics() {
        for (input, message) in [
            (" ", "interval is empty"),
            ("é", "interval must start with a number"),
            ("5", "interval must have a unit"),
            ("5é", "unknown interval unit 'é'"),
            ("5w", "unknown interval unit 'w'"),
            ("0m", "interval must be at least one second"),
            ("181d", "interval must be at most 180 days"),
            ("15552001s", "interval must be at most 180 days"),
            ("18446744073709551615d", "interval exceeds u64 range"),
        ] {
            assert_eq!(
                parse_interval(input)
                    .err()
                    .map(|error| error.to_string())
                    .as_deref(),
                Some(message),
                "{input}"
            );
        }
    }
}
