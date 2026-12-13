use anyhow::Result;
use serde_json::Value;
use std::{io::Write, process::ExitCode};

pub(super) enum CommandOutput {
    Json(Value),
    Native(ExitCode),
    Text(String),
}

pub(super) fn execute(
    command: impl Future<Output = Result<CommandOutput>>,
) -> Result<CommandOutput> {
    tracing_subscriber::fmt()
        .with_writer(std::io::stderr)
        .with_env_filter(
            tracing_subscriber::EnvFilter::try_from_default_env().unwrap_or_else(|_| "warn".into()),
        )
        .try_init()
        .map_err(|error| anyhow::anyhow!("logging initialization: {error}"))?;
    let runtime = tokio::runtime::Builder::new_multi_thread()
        .enable_all()
        .build()?;
    runtime.block_on(command)
}

pub(super) fn output(result: CommandOutput) -> ExitCode {
    let value = match result {
        CommandOutput::Json(value) => value,
        CommandOutput::Native(code) => return code,
        CommandOutput::Text(text) => return output_text(&text),
    };
    let mut stdout = std::io::stdout().lock();
    let result = serde_json::to_writer_pretty(&mut stdout, &value)
        .map_err(std::io::Error::other)
        .and_then(|()| stdout.write_all(b"\n"));
    if let Err(error) = result {
        eprintln!("output error: {error}");
        return ExitCode::FAILURE;
    }
    match value.get("status").and_then(Value::as_str) {
        Some(status @ ("partial" | "cancelled")) => {
            eprintln!("status is {status}: the report on standard output lists what failed");
            ExitCode::from(2)
        }
        _ => ExitCode::SUCCESS,
    }
}

fn output_text(text: &str) -> ExitCode {
    match std::io::stdout().lock().write_all(text.as_bytes()) {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) => {
            eprintln!("output error: {error}");
            ExitCode::FAILURE
        }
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
