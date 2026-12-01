use anyhow::Result;
use inventory_sweep::{SweepMetrics, SweepSummary};
use std::io::Write;

pub(super) fn print_summary(summary: SweepSummary) -> Result<()> {
    write_summary(&mut std::io::stdout().lock(), summary)
}

fn write_summary(output: &mut impl Write, summary: SweepSummary) -> Result<()> {
    let outcomes = summary.outcomes;
    writeln!(
        output,
        "resource_writes_scope=invocation resource_writes={} rows={} scopes={} complete={} partial={} inaccessible={} unsupported={} failed={} unobserved={} graph_pending={} work_remaining={}",
        summary.resource_writes,
        summary.rows,
        summary.scopes,
        outcomes.complete,
        outcomes.partial,
        outcomes.inaccessible,
        outcomes.unsupported,
        outcomes.failed,
        outcomes.unobserved,
        summary.graph_pending,
        summary.work_remaining
    )?;
    write_metrics(output, &summary.metrics)?;
    write_aws_throttling(output, &summary.aws_limits)
}

fn write_aws_throttling(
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
    let never_throttled = limits.iter().filter(|limit| limit.throttles == 0).count();
    writeln!(output, "Never-throttled buckets: {never_throttled}")?;
    writeln!(
        output,
        "Observed thresholds; AWS does not publish most read-API rate quotas."
    )?;
    Ok(())
}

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

fn write_metrics(output: &mut impl Write, metrics: &SweepMetrics) -> Result<()> {
    write!(
        output,
        "metrics bootstrap_ms={} seed_ms={} drain_ms={}",
        metrics.bootstrap_ms, metrics.seed_ms, metrics.drain_ms
    )?;
    write_network(output, metrics)?;
    write_store(output, metrics)?;
    write_process(output, metrics)
}

fn write_network(output: &mut impl Write, metrics: &SweepMetrics) -> Result<()> {
    write!(
        output,
        " api_attempts={} api_retries={} api_throttles={}",
        metrics.api_attempts, metrics.api_retries, metrics.api_throttles
    )?;
    write_transport_metric(output, "requests_sent", metrics.requests_sent)?;
    write_transport_metric(output, "bytes_read", metrics.bytes_read)?;
    write_transport_metric(output, "request_errors", metrics.request_errors)
}

fn write_transport_metric(output: &mut impl Write, name: &str, value: Option<u64>) -> Result<()> {
    match value {
        Some(value) => write!(output, " {name}={value}")?,
        None => write!(output, " {name}=unavailable")?,
    }
    Ok(())
}

fn write_store(output: &mut impl Write, metrics: &SweepMetrics) -> Result<()> {
    write!(
        output,
        " pages={} store_commit_ns={} store_commits={} claims={} progress_dropped={} child_requests_skipped={}",
        metrics.pages,
        metrics.store_commit_ns,
        metrics.store_commits,
        metrics.claims,
        metrics.progress_dropped,
        metrics.child_requests_skipped
    )?;
    Ok(())
}

fn write_process(output: &mut impl Write, metrics: &SweepMetrics) -> Result<()> {
    let available = if metrics.process_metrics_available {
        "available"
    } else {
        "unavailable"
    };
    writeln!(
        output,
        " cpu_user_ms={} cpu_system_ms={} peak_rss_kb={} process_metrics={available}",
        metrics.cpu_user_ms, metrics.cpu_system_ms, metrics.peak_rss_kb
    )?;
    Ok(())
}

#[cfg(test)]
mod tests;
