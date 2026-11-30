use inventory_fleet_core::{AccountReport, Budget, BudgetSpec, FleetPlan, FleetTotals, Shard};
use serde::Serialize;

#[derive(Debug, Serialize)]
pub struct FleetReport {
    pub version: u32,
    pub plan_fingerprint: String,
    pub shard: Shard,
    pub selected_accounts: usize,
    pub admission: AdmissionReport,
    pub elapsed_ms: u64,
    pub complete: bool,
    pub totals: FleetTotals,
    pub accounts: Vec<AccountReport>,
    pub transport: Option<TransportReport>,
    pub global_projection: Option<ProjectionReport>,
    pub writer: Option<inventory_writer::WriterStats>,
    pub quota: Option<QuotaReport>,
}

impl FleetReport {
    pub(crate) fn from_settled_accounts(
        plan: &FleetPlan,
        shard: Shard,
        selected: usize,
        started: std::time::Instant,
        totals: FleetTotals,
        mut accounts: Vec<AccountReport>,
    ) -> Self {
        accounts.sort_unstable_by(|left, right| left.account.cmp(&right.account));
        Self {
            version: 1,
            plan_fingerprint: plan.fingerprint_hex(),
            shard,
            selected_accounts: selected,
            admission: AdmissionReport::new(plan.budget(), selected),
            elapsed_ms: elapsed(started),
            complete: totals.is_complete(selected),
            totals,
            accounts,
            transport: None,
            global_projection: None,
            writer: None,
            quota: None,
        }
    }
}

/// Validated configuration and derived limits, not sampled rate or CPU telemetry.
#[derive(Clone, Debug, Serialize)]
pub struct AdmissionReport {
    pub configured: BudgetSpec,
    pub effective_global_calls: u16,
    pub effective_per_bucket_concurrency: u16,
    pub effective_account_execution_workers: usize,
    /// None selects the separate below-one-RPS period policy.
    pub initial_adaptive_rps: Option<u32>,
}

impl AdmissionReport {
    pub(crate) fn new(budget: &Budget, selected_accounts: usize) -> Self {
        let spec = budget.spec();
        let initial_adaptive_rps = match spec.max_rps_milli {
            Some(rate) if rate < 1_000 => None,
            ceiling => Some(
                spec.initial_rps
                    .unwrap_or(10)
                    .min(ceiling.unwrap_or(100_000_000).saturating_div(1_000)),
            ),
        };
        Self {
            configured: spec.clone(),
            effective_global_calls: budget.effective_global_calls(),
            effective_per_bucket_concurrency: spec
                .per_bucket_concurrency
                .unwrap_or_else(|| spec.calls_per_account.min(8)),
            effective_account_execution_workers: budget
                .effective_account_execution_workers(selected_accounts),
            initial_adaptive_rps,
        }
    }
}

#[derive(Clone, Copy, Debug, Serialize)]
pub struct QuotaReport {
    pub capacity: usize,
    pub retained_entries: usize,
}

/// One database-wide snapshot, which may include other shards' pending work.
/// Collection does not perform graph delivery; None means no snapshot obtained.
#[derive(Clone, Copy, Debug, Serialize)]
pub struct ProjectionReport {
    pub pending: u64,
    pub rebuild_required: bool,
}

/// These counters belong to the shared pool, so they are reported once for the
/// fleet. Subtracting overlapping account snapshots would double-count them.
#[derive(Clone, Copy, Debug, Default, Serialize)]
pub struct TransportReport {
    pub connections_opened: usize,
    pub connections_open: usize,
    pub requests_sent: usize,
    pub requests_reused: usize,
    pub timeouts: usize,
    pub http2_requests: usize,
    pub bytes_read: usize,
    pub handshake_ns: u64,
    pub hosts: usize,
    pub idle_pool_evictions: usize,
    pub connection_admission_wait_ns: u64,
}

impl From<aws_wire::transport::Statistics> for TransportReport {
    fn from(value: aws_wire::transport::Statistics) -> Self {
        Self {
            connections_opened: value.connections_opened,
            connections_open: value.connections_open,
            requests_sent: value.requests_sent,
            requests_reused: value.requests_reused,
            timeouts: value.timeouts,
            http2_requests: value.http2_requests,
            bytes_read: value.bytes_read,
            handshake_ns: value.handshake_ns,
            hosts: value.hosts,
            idle_pool_evictions: value.idle_pool_evictions,
            connection_admission_wait_ns: value.connection_admission_wait_ns,
        }
    }
}

pub(crate) fn elapsed(started: std::time::Instant) -> u64 {
    u64::try_from(started.elapsed().as_millis()).unwrap_or(u64::MAX)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reported_default_start_respects_lower_whole_rate_ceilings()
    -> Result<(), Box<dyn std::error::Error>> {
        for (ceiling, expected) in [(None, 10), (Some(3_000), 3), (Some(50_000), 10)] {
            let budget = Budget::new(BudgetSpec {
                max_rps_milli: ceiling,
                ..BudgetSpec::default()
            })?;
            let report = AdmissionReport::new(&budget, 1);
            assert_eq!(report.initial_adaptive_rps, Some(expected));
            assert_eq!(report.effective_per_bucket_concurrency, 8);
            assert_eq!(report.effective_account_execution_workers, 1);
        }
        Ok(())
    }

    #[test]
    fn fractional_period_policies_do_not_report_an_adaptive_start()
    -> Result<(), Box<dyn std::error::Error>> {
        for rate in [4, 500, 999] {
            let budget = Budget::new(BudgetSpec {
                max_rps_milli: Some(rate),
                calls_per_account: 2,
                ..BudgetSpec::default()
            })?;
            let report = AdmissionReport::new(&budget, 1);
            assert_eq!(report.initial_adaptive_rps, None);
            assert_eq!(report.configured.max_rps_milli, Some(rate));
            assert_eq!(report.effective_per_bucket_concurrency, 2);
        }
        Ok(())
    }

    #[test]
    fn reports_independent_global_bucket_and_worker_limits()
    -> Result<(), Box<dyn std::error::Error>> {
        let budget = Budget::new(BudgetSpec {
            execution_workers: 8,
            account_execution_workers: Some(8),
            active_accounts: 4,
            calls_per_account: 128,
            per_bucket_concurrency: Some(64),
            global_calls: 4,
            initial_rps: Some(50),
            max_rps_milli: Some(100_000),
            ..BudgetSpec::default()
        })?;
        let report = AdmissionReport::new(&budget, 4);
        assert_eq!(report.configured, *budget.spec());
        assert_eq!(report.effective_global_calls, 4);
        assert_eq!(report.effective_per_bucket_concurrency, 64);
        assert_eq!(report.effective_account_execution_workers, 2);
        assert_eq!(report.initial_adaptive_rps, Some(50));
        Ok(())
    }
}
