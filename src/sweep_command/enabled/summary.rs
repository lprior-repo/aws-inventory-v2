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
    write_timing_diagnostics(output, &summary.metrics)?;
    write_aws_throttling(output, &summary.aws_limits)
}

fn write_timing_diagnostics(output: &mut impl Write, metrics: &SweepMetrics) -> Result<()> {
    if metrics.phase_timing.is_none()
        && metrics.slowest_scopes.is_empty()
        && metrics.bootstrap_ms == 0
        && metrics.seed_ms == 0
        && metrics.drain_ms == 0
        && metrics.api_attempts == 0
        && metrics.pages == 0
        && metrics.store_commits == 0
    {
        return Ok(());
    }
    writeln!(
        output,
        "timing_known bootstrap_ms={} seed_ms={} drain_ms={} pages={} api_attempts={} api_retries={} store_commit_ns={} store_commits={}",
        metrics.bootstrap_ms,
        metrics.seed_ms,
        metrics.drain_ms,
        metrics.pages,
        metrics.api_attempts,
        metrics.api_retries,
        metrics.store_commit_ns,
        metrics.store_commits
    )?;
    match metrics.phase_timing {
        Some(timing) => write_phase_walls(output, timing)?,
        None => writeln!(output, "phase_wall_ms=unavailable")?,
    }
    write_slowest_scopes(output, &metrics.slowest_scopes)?;
    writeln!(
        output,
        "longest_lease_chain=deferred (page hooks are Pipeline-owned)"
    )?;
    Ok(())
}

fn write_phase_walls(
    output: &mut impl Write,
    timing: inventory_sweep::SweepPhaseTiming,
) -> Result<()> {
    write!(output, "phase_wall_ms")?;
    write_phase_delta(
        output,
        "collection_start_to_catalog_loaded",
        Some(0),
        Some(timing.catalog_loaded_ms),
    )?;
    write_phase_delta(
        output,
        "catalog_loaded_to_first_aws_request",
        Some(timing.catalog_loaded_ms),
        timing.first_aws_request_ms,
    )?;
    write_phase_delta(
        output,
        "first_aws_request_to_last_aws_response",
        timing.first_aws_request_ms,
        timing.last_aws_response_ms,
    )?;
    write_phase_delta(
        output,
        "last_aws_response_to_final_commit",
        timing.last_aws_response_ms,
        timing.final_commit_ms,
    )?;
    write_phase_delta(
        output,
        "final_commit_to_collection_exit",
        timing.final_commit_ms,
        Some(timing.exit_ms),
    )?;
    Ok(writeln!(output)?)
}

fn write_phase_delta(
    output: &mut impl Write,
    name: &str,
    start_ms: Option<u64>,
    end_ms: Option<u64>,
) -> Result<()> {
    write!(output, " {name}=")?;
    match (start_ms, end_ms) {
        (Some(start), Some(end)) => write!(output, "{}", end.saturating_sub(start))?,
        _ => write!(output, "unavailable")?,
    }
    Ok(())
}

fn write_slowest_scopes(
    output: &mut impl Write,
    scopes: &[inventory_sweep::SlowScopeMetric],
) -> Result<()> {
    writeln!(
        output,
        "slowest_scopes service operation region pages wall_ns retries"
    )?;
    if scopes.is_empty() {
        writeln!(output, "  none")?;
    }
    Ok(scopes.iter().try_for_each(|scope| {
        writeln!(
            output,
            "  {} {} {} {} {} {}",
            scope.service, scope.operation, scope.region, scope.pages, scope.wall_ns, scope.retries
        )
    })?)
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
    write_transport_metric(output, "connections_opened", metrics.connections_opened)?;
    write_transport_metric(output, "requests_sent", metrics.requests_sent)?;
    write_transport_metric(output, "requests_reused", metrics.requests_reused)?;
    write_transport_metric(output, "http2_requests", metrics.http2_requests)?;
    write_transport_metric(output, "bytes_read", metrics.bytes_read)?;
    write_transport_metric(output, "handshake_ns", metrics.handshake_ns)?;
    write_transport_metric(output, "hosts", metrics.hosts)?;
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
        " pages={} decode_ns={} store_commit_ns={} store_commits={} claims={} progress_dropped={} child_requests_skipped={}",
        metrics.pages,
        metrics.decode_ns,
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
