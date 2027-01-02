use anyhow::Result;
use serde_json::Value;
use std::{io::Write, process::ExitCode};

pub(super) enum CommandOutput {
    Report(Value),
    Native(ExitCode),
    Text(String),
    TextWithExitCode(String, ExitCode),
}

pub(super) fn execute(
    command: impl Future<Output = Result<CommandOutput>>,
) -> Result<CommandOutput> {
    tracing_subscriber::fmt()
        .with_writer(std::io::stderr)
        .with_env_filter(
            match tracing_subscriber::EnvFilter::try_from_default_env() {
                Ok(filter) => filter,
                Err(_) => "warn".into(),
            },
        )
        .try_init()
        .map_err(|error| anyhow::anyhow!("logging initialization: {error}"))?;
    let runtime = tokio::runtime::Builder::new_multi_thread()
        .enable_all()
        .build()?;
    runtime.block_on(command)
}

pub(super) fn settle<T, E: std::fmt::Display>(
    result: Result<T, E>,
    cleanup: Result<(), E>,
) -> Result<T, E> {
    match (result, cleanup) {
        (Ok(value), Ok(())) => Ok(value),
        (Ok(_), Err(error)) => Err(error),
        (Err(primary), Ok(())) => Err(primary),
        (Err(primary), Err(error)) => {
            tracing::warn!(%error, "cleanup also failed");
            Err(primary)
        }
    }
}

pub(super) fn write_report(value: &impl serde::Serialize) -> Result<()> {
    let mut output = std::io::BufWriter::new(std::io::stdout().lock());
    ciborium::into_writer(value, &mut output)?;
    output.flush()?;
    Ok(())
}

pub(super) fn output(result: CommandOutput) -> ExitCode {
    let value = match result {
        CommandOutput::Report(value) => value,
        CommandOutput::Native(code) => return code,
        CommandOutput::Text(text) => return output_text(&text),
        CommandOutput::TextWithExitCode(text, code) => return output_text_with_code(&text, code),
    };
    if let Err(error) = write_report(&value) {
        return diagnostic(format_args!("output error: {error}"), ExitCode::FAILURE);
    }
    match value.get("status").and_then(Value::as_str) {
        Some(status @ ("partial" | "cancelled")) => diagnostic(
            format_args!("status is {status}: the report on standard output lists what failed"),
            ExitCode::from(2),
        ),
        _ => ExitCode::SUCCESS,
    }
}

fn diagnostic(arguments: std::fmt::Arguments<'_>, code: ExitCode) -> ExitCode {
    match writeln!(std::io::stderr().lock(), "{arguments}") {
        Ok(()) => code,
        Err(_) => ExitCode::FAILURE,
    }
}

fn output_text_with_code(text: &str, code: ExitCode) -> ExitCode {
    match std::io::stdout().lock().write_all(text.as_bytes()) {
        Ok(()) => code,
        Err(error) => diagnostic(format_args!("output error: {error}"), ExitCode::FAILURE),
    }
}

fn output_text(text: &str) -> ExitCode {
    match std::io::stdout().lock().write_all(text.as_bytes()) {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) => diagnostic(format_args!("output error: {error}"), ExitCode::FAILURE),
    }
}
#[cfg(feature = "sweep")]
pub(crate) fn write_aws_throttling(
    output: &mut impl Write,
    limits: &[inventory_sweep::BucketLimit],
) -> Result<()> {
    writeln!(output, "AWS throttling observed")?;
    writeln!(
        output,
        "bucket | requests | throttles | peak in-flight | in-flight at first throttle | adaptive target"
    )?;
    limits
        .iter()
        .filter(|limit| limit.throttles > 0)
        .try_for_each(|limit| write_bucket(output, limit))?;
    for limit in limits {
        if limit.cooldown_remaining_ms != 0 || limit.longest_retry_chain_ms != 0 {
            writeln!(
                output,
                "bucket={} cooldown_remaining_ms={} longest_retry_chain_ms={}",
                limit.bucket, limit.cooldown_remaining_ms, limit.longest_retry_chain_ms
            )?;
        }
    }
    let never_throttled = limits.iter().filter(|limit| limit.throttles == 0).count();
    writeln!(output, "Never-throttled buckets: {never_throttled}")?;
    writeln!(
        output,
        "Observed thresholds; AWS does not publish most read-API rate quotas."
    )?;
    Ok(())
}

#[cfg(feature = "sweep")]
fn write_bucket(output: &mut impl Write, limit: &inventory_sweep::BucketLimit) -> Result<()> {
    writeln!(
        output,
        "{} | {} | {} | {} | {} | {}",
        limit.bucket,
        limit.requests,
        limit.throttles,
        limit.peak_in_flight,
        limit
            .in_flight_at_first_throttle
            .map_or_else(|| "unknown".to_owned(), |value| value.to_string()),
        limit
            .concurrency_target
            .map_or_else(|| "unlimited".to_owned(), |value| value.to_string())
    )?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::settle;

    #[test]
    fn a_failed_cleanup_never_hides_the_first_error() {
        assert_eq!(settle(Ok(7), Ok::<(), &str>(())), Ok(7));
        assert_eq!(settle(Ok(7), Err("cleanup")), Err("cleanup"));
        assert_eq!(settle(Err::<(), _>("work"), Ok(())), Err("work"));
        assert_eq!(settle(Err::<(), _>("work"), Err("cleanup")), Err("work"));
    }
}
