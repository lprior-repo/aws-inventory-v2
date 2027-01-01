use crate::command_output::write_aws_throttling;
use anyhow::Result;
use inventory_sweep::{SweepMetrics, SweepSummary};
use std::io::Write;

pub(super) fn print_summary(
    summary: SweepSummary,
    writer_synchronous_commit: Option<&str>,
) -> Result<()> {
    write_summary(
        &mut std::io::stdout().lock(),
        summary,
        writer_synchronous_commit,
    )
}

fn write_summary(
    output: &mut impl Write,
    summary: SweepSummary,
    writer_synchronous_commit: Option<&str>,
) -> Result<()> {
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
    writeln!(
        output,
        "enabled_regions={}",
        summary
            .enabled_regions
            .iter()
            .cloned()
            .collect::<Vec<_>>()
            .join(",")
    )?;
    writeln!(
        output,
        "child_scope_census={} xor={} sum={}",
        summary.child_scope_census.count,
        summary
            .child_scope_census
            .xor
            .iter()
            .map(|byte| format!("{byte:02x}"))
            .collect::<String>(),
        summary
            .child_scope_census
            .sum
            .iter()
            .map(|byte| format!("{byte:02x}"))
            .collect::<String>(),
    )?;
    if summary.metrics.unavailable_root_scopes != 0 {
        writeln!(
            output,
            "unavailable_root_scopes={} reason=reviewed_endpoint_availability",
            summary.metrics.unavailable_root_scopes
        )?;
    }
    for (service, roots) in &summary.metrics.retired_service_roots {
        writeln!(
            output,
            "service_status=retired service={service} excluded_root_scopes={roots}"
        )?;
    }
    write_timing_diagnostics(output, &summary.metrics)?;
    write_aws_throttling(output, &summary.aws_limits)?;
    if let Some(value) = writer_synchronous_commit {
        writeln!(output, "collector_writer_synchronous_commit={value}")?;
    }
    Ok(())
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
        Some(timing) => write_phase_walls(output, &timing)?,
        None => writeln!(output, "phase_wall_ms=unavailable")?,
    }
    write_slowest_scopes(output, &metrics.slowest_scopes)?;
    write_phase_histograms(output, &metrics.phase_histograms)?;
    write_endpoint_phase_histograms(output, &metrics.endpoint_phase_histograms)?;
    writeln!(
        output,
        "longest_lease_chain=deferred (page hooks are Pipeline-owned)"
    )?;
    Ok(())
}

fn write_phase_walls(
    output: &mut impl Write,
    timing: &inventory_sweep::SweepPhaseTiming,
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

fn write_phase_histograms(
    output: &mut impl Write,
    phases: &[inventory_sweep::PhaseHistogramMetric],
) -> Result<()> {
    if phases.is_empty() {
        return Ok(());
    }
    writeln!(
        output,
        "phase_histograms service operation region phase samples p50_ns p99_ns max_ns"
    )?;
    for phase in phases {
        writeln!(
            output,
            "  {} {} {} {} {} {} {} {}",
            phase.service,
            phase.operation,
            phase.region,
            phase.phase,
            phase.samples,
            phase.p50_ns,
            phase.p99_ns,
            phase.max_ns
        )?;
    }
    Ok(())
}

fn write_endpoint_phase_histograms(
    output: &mut impl Write,
    phases: &[inventory_sdk_runtime::EndpointPhaseHistogram],
) -> Result<()> {
    if phases.is_empty() {
        return Ok(());
    }
    writeln!(
        output,
        "endpoint_phase_histograms service region phase samples p50_ns p99_ns max_ns"
    )?;
    for phase in phases {
        writeln!(
            output,
            "  {} {} {} {} {} {} {}",
            phase.service,
            phase.region,
            phase.phase,
            phase.samples,
            phase.p50_ns,
            phase.p99_ns,
            phase.max_ns
        )?;
    }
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
    write_transport_metric(output, "connections_closed", metrics.connections_closed)?;
    write_transport_metric(output, "capacity_evictions", metrics.capacity_evictions)?;
    write_transport_metric(output, "idle_gaps", metrics.idle_gaps)?;
    write_transport_metric(
        output,
        "idle_gaps_over_timeout",
        metrics.idle_gaps_over_timeout,
    )?;
    write_transport_metric(output, "idle_gap_reconnects", metrics.idle_gap_reconnects)?;
    write_transport_metric(
        output,
        "idle_gap_reconnect_rate_ppm",
        metrics.idle_gap_reconnect_rate_ppm,
    )?;
    write_transport_metric(output, "requests_sent", metrics.requests_sent)?;
    write_transport_metric(output, "requests_reused", metrics.requests_reused)?;
    write_transport_metric(output, "http2_requests", metrics.http2_requests)?;
    write_transport_metric(output, "bytes_read", metrics.bytes_read)?;
    write_transport_metric(output, "handshake_ns", metrics.handshake_ns)?;
    write_transport_metric(output, "dns_ns", metrics.dns_ns)?;
    write_transport_metric(output, "tcp_ns", metrics.tcp_ns)?;
    write_transport_metric(output, "tls_ns", metrics.tls_ns)?;
    write_transport_metric(output, "hosts", metrics.hosts)?;
    write_transport_metric(output, "network_timeouts", metrics.network_timeouts)?;
    write_transport_metric(output, "dns_deadlines", metrics.dns_deadlines)?;
    write_transport_metric(output, "tcp_deadlines", metrics.tcp_deadlines)?;
    write_transport_metric(output, "tls_deadlines", metrics.tls_deadlines)?;
    write_transport_metric(
        output,
        "connection_admission_wait_ns",
        metrics.connection_admission_wait_ns,
    )?;
    write_transport_metric(output, "handshake_p99_ns", metrics.handshake_p99_ns)?;
    write_transport_metric(output, "dns_p99_ns", metrics.dns_p99_ns)?;
    write_transport_metric(output, "dns_max_ns", metrics.dns_max_ns)?;
    write_transport_metric(output, "tcp_p99_ns", metrics.tcp_p99_ns)?;
    write_transport_metric(output, "tcp_max_ns", metrics.tcp_max_ns)?;
    write_transport_metric(output, "tls_p99_ns", metrics.tls_p99_ns)?;
    write_transport_metric(output, "tls_max_ns", metrics.tls_max_ns)?;
    write_transport_metric(output, "request_errors", metrics.request_errors)
}

fn write_transport_metric(output: &mut impl Write, name: &str, value: Option<u64>) -> Result<()> {
    match value {
        Some(present_value) => write!(output, " {name}={present_value}")?,
        None => write!(output, " {name}=unavailable")?,
    }
    Ok(())
}

fn write_store(output: &mut impl Write, metrics: &SweepMetrics) -> Result<()> {
    write!(
        output,
        " pages={} decode_ns={} store_commit_ns={} store_commits={} claims={} claim_calls={} progress_dropped={} child_requests_skipped={}",
        metrics.pages,
        metrics.decode_ns,
        metrics.store_commit_ns,
        metrics.store_commits,
        metrics.claims,
        metrics.claim_calls,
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
