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
    /// None indicates feedback-only or fractional-period rate admission.
    pub initial_adaptive_rps: Option<u32>,
}

impl AdmissionReport {
    pub(crate) fn new(budget: &Budget, selected_accounts: usize) -> Self {
        let spec = budget.spec();
        let initial_adaptive_rps = match (spec.max_rps_milli, spec.initial_rps) {
            (None, None) => None,
            (Some(rate), None) if rate < 1_000 => None,
            (ceiling, initial) => {
                let initial = match initial {
                    Some(value) => value,
                    None => 10,
                };
                let ceiling = match ceiling {
                    Some(value) => value,
                    None => 100_000_000,
                };
                Some(initial.min(ceiling.saturating_div(1_000)))
            }
        };
        Self {
            configured: spec.clone(),
            effective_global_calls: budget.effective_global_calls(),
            effective_per_bucket_concurrency: spec
                .per_bucket_concurrency
                .unwrap_or(spec.calls_per_account)
                .min(budget.effective_global_calls()),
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
#[derive(Clone, Debug, Default, Serialize)]
pub struct TransportReport {
    pub connections_opened: usize,
    pub connections_open: usize,
    pub requests_sent: usize,
    pub requests_reused: usize,
    pub timeouts: usize,
    pub http2_requests: usize,
    pub bytes_read: usize,
    pub handshake_ns: u64,
    pub handshake_p99_ns: u64,
    pub handshake_max_ns: u64,
    pub hosts: usize,
    pub idle_pool_evictions: usize,
    pub connection_admission_wait_ns: u64,
    pub successful_api_latency: SuccessfulApiLatencyReport,
}

#[derive(Clone, Debug, Default, Serialize)]
pub struct SuccessfulApiLatencyReport {
    pub overall: ApiLatencyPercentiles,
    pub top_services_by_max: Vec<ServiceLatencyReport>,
}

#[derive(Clone, Copy, Debug, Default, Serialize)]
pub struct ApiLatencyPercentiles {
    pub samples: u64,
    pub p50_ns: u64,
    pub p99_ns: u64,
    pub p999_ns: u64,
    pub max_ns: u64,
}

#[derive(Clone, Debug, Default, Serialize)]
pub struct ServiceLatencyReport {
    pub service: Box<str>,
    pub samples: u64,
    pub max_ns: u64,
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
            handshake_p99_ns: value.handshake_p99_ns,
            handshake_max_ns: value.handshake_max_ns,
            hosts: value.hosts,
            idle_pool_evictions: value.idle_pool_evictions,
            connection_admission_wait_ns: value.connection_admission_wait_ns,
            successful_api_latency: SuccessfulApiLatencyReport::default(),
        }
    }
}

impl
    From<(
        aws_wire::transport::Statistics,
        aws_wire::transport::ApiLatencySummary,
    )> for TransportReport
{
    fn from(
        (statistics, latency): (
            aws_wire::transport::Statistics,
            aws_wire::transport::ApiLatencySummary,
        ),
    ) -> Self {
        let mut report = Self::from(statistics);
        report.successful_api_latency = latency.into();
        report
    }
}

impl From<aws_wire::transport::ApiLatencySummary> for SuccessfulApiLatencyReport {
    fn from(value: aws_wire::transport::ApiLatencySummary) -> Self {
        Self {
            overall: value.overall.into(),
            top_services_by_max: value
                .top_services_by_max
                .into_iter()
                .map(|service| ServiceLatencyReport {
                    service: service.service,
                    samples: service.samples,
                    max_ns: service.max_ns,
                })
                .collect(),
        }
    }
}

impl From<aws_wire::transport::LatencySummary> for ApiLatencyPercentiles {
    fn from(value: aws_wire::transport::LatencySummary) -> Self {
        Self {
            samples: value.samples,
            p50_ns: value.p50_ns,
            p99_ns: value.p99_ns,
            p999_ns: value.p999_ns,
            max_ns: value.max_ns,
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
    fn feedback_only_defaults_report_no_rate_or_bucket_cap()
    -> Result<(), Box<dyn std::error::Error>> {
        // Given: a default budget with no rate or bucket override.
        // When: admission settings are reported for one selected account.
        // Then: reporting shows no adaptive start and the complete account window.
        let budget = Budget::new(BudgetSpec::default())?;
        let report = AdmissionReport::new(&budget, 1);
        assert_eq!(report.initial_adaptive_rps, None);
        assert_eq!(
            report.effective_per_bucket_concurrency,
            budget.effective_global_calls()
        );
        assert_eq!(report.effective_account_execution_workers, 8);
        Ok(())
    }

    #[test]
    fn explicit_bucket_and_rate_limits_remain_reported() -> Result<(), Box<dyn std::error::Error>> {
        // Given: explicit bucket concurrency and whole-number rate ceilings.
        // When: those settings are reported.
        // Then: the configured bucket cap and adaptive start are visible.
        for (ceiling, expected) in [(Some(3_000), 3), (Some(50_000), 10)] {
            let budget = Budget::new(BudgetSpec {
                max_rps_milli: ceiling,
                per_bucket_concurrency: Some(8),
                ..BudgetSpec::default()
            })?;
            let report = AdmissionReport::new(&budget, 1);
            assert_eq!(report.initial_adaptive_rps, Some(expected));
            assert_eq!(report.effective_per_bucket_concurrency, 8);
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
        assert_eq!(report.effective_per_bucket_concurrency, 4);
        assert_eq!(report.effective_account_execution_workers, 2);
        assert_eq!(report.initial_adaptive_rps, Some(50));
        Ok(())
    }

    #[test]
    fn fleet_summary_serializes_latency_percentiles_and_top_services()
    -> Result<(), Box<dyn std::error::Error>> {
        let value = serde_json::to_value(report_with_telemetry()?)?;
        assert_eq!(report_number(&value, "/transport/handshake_p99_ns")?, 41);
        assert_eq!(report_number(&value, "/transport/handshake_max_ns")?, 52);
        assert_eq!(
            report_number(&value, "/transport/successful_api_latency/overall/p999_ns")?,
            38
        );
        for (path, expected) in [
            ("/transport/successful_api_latency/overall/p50_ns", 11),
            ("/transport/successful_api_latency/overall/p99_ns", 32),
            ("/transport/successful_api_latency/overall/max_ns", 44),
        ] {
            assert_eq!(report_number(&value, path)?, expected);
        }
        let service = value
            .pointer("/transport/successful_api_latency/top_services_by_max/0/service")
            .and_then(serde_json::Value::as_str)
            .ok_or_else(|| std::io::Error::other("top service name is missing"))?;
        assert_eq!(service, "s3");
        assert_eq!(
            report_number(
                &value,
                "/transport/successful_api_latency/top_services_by_max/0/max_ns"
            )?,
            44
        );
        Ok(())
    }

    fn report_with_telemetry() -> Result<FleetReport, Box<dyn std::error::Error>> {
        let budget = Budget::new(BudgetSpec::default())?;
        let transport = TransportReport::from((
            aws_wire::transport::Statistics {
                handshake_p99_ns: 41,
                handshake_max_ns: 52,
                ..Default::default()
            },
            aws_wire::transport::ApiLatencySummary {
                overall: aws_wire::transport::LatencySummary {
                    samples: 100,
                    p50_ns: 11,
                    p99_ns: 32,
                    p999_ns: 38,
                    max_ns: 44,
                },
                top_services_by_max: vec![aws_wire::transport::ServiceLatencySummary {
                    service: "s3".into(),
                    samples: 10,
                    max_ns: 44,
                }],
            },
        ));
        Ok(FleetReport {
            version: 1,
            plan_fingerprint: String::new(),
            shard: Shard::default(),
            selected_accounts: 1,
            admission: AdmissionReport::new(&budget, 1),
            elapsed_ms: 0,
            complete: true,
            totals: FleetTotals::default(),
            accounts: Vec::new(),
            transport: Some(transport),
            global_projection: None,
            writer: None,
            quota: None,
        })
    }

    fn report_number(
        value: &serde_json::Value,
        path: &str,
    ) -> Result<u64, Box<dyn std::error::Error>> {
        value
            .pointer(path)
            .and_then(serde_json::Value::as_u64)
            .ok_or_else(|| std::io::Error::other("numeric report value is missing").into())
    }
}
