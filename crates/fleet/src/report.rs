use inventory_fleet_core::{
    AccountReport, Budget, BudgetSpec, FleetPlan, FleetTotals, PageMemory, Shard,
};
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
    #[serde(skip)]
    pub aws_limits: Vec<inventory_sweep::BucketLimit>,
}

impl FleetReport {
    pub(crate) fn from_ordered_accounts(
        plan: &FleetPlan,
        shard: Shard,
        selected: usize,
        started: std::time::Instant,
        totals: FleetTotals,
        accounts: Vec<AccountReport>,
    ) -> Self {
        Self {
            version: 1,
            plan_fingerprint: plan.fingerprint_hex(),
            shard,
            selected_accounts: selected,
            admission: AdmissionReport::new(plan.budget()),
            elapsed_ms: elapsed(started),
            complete: totals.is_complete(selected),
            totals,
            accounts,
            transport: None,
            global_projection: None,
            writer: None,
            quota: None,
            aws_limits: Vec::new(),
        }
    }
}

/// Validated configuration and derived limits, not sampled rate or CPU telemetry.
#[derive(Clone, Debug, Serialize)]
pub struct AdmissionReport {
    pub configured: BudgetSpec,
    /// Resolved page memory and whether it was configured or probed (and how).
    pub page_memory: PageMemory,
    pub effective_page_slots: u64,
    pub effective_account_execution_workers: usize,
}

impl AdmissionReport {
    pub(crate) fn new(budget: &Budget) -> Self {
        Self {
            configured: budget.spec().clone(),
            page_memory: budget.page_memory(),
            effective_page_slots: budget.effective_page_slots(),
            effective_account_execution_workers: budget.effective_account_execution_workers(),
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

#[derive(Clone, Debug, Default, Serialize)]
pub struct EndpointPhaseReport {
    pub service: Box<str>,
    pub region: Box<str>,
    pub phase: String,
    pub samples: u64,
    pub p50_ns: u64,
    pub p99_ns: u64,
    pub max_ns: u64,
}

/// Fleet-wide SDK transport observations, shared by CLI and warm-job reports.
#[derive(Clone, Debug, Default, Serialize)]
pub struct TransportReport {
    pub requests_sent: u64,
    pub bytes_read: u64,
    pub bytes_written: u64,
    pub request_errors: u64,
    pub connections_opened: u64,
    pub connections_closed: u64,
    pub connections_open: u64,
    pub requests_reused: u64,
    pub http2_requests: u64,
    pub handshake_ns: u64,
    pub handshake_p99_ns: u64,
    pub handshake_max_ns: u64,
    pub dns_ns: u64,
    pub dns_p99_ns: u64,
    pub dns_max_ns: u64,
    pub tcp_ns: u64,
    pub tcp_p99_ns: u64,
    pub tcp_max_ns: u64,
    pub tls_ns: u64,
    pub tls_p99_ns: u64,
    pub tls_max_ns: u64,
    pub endpoint_phase_histograms: Vec<EndpointPhaseReport>,
    pub capacity_evictions: u64,
    pub idle_gaps: u64,
    pub idle_gap_p99_ns: u64,
    pub idle_gap_max_ns: u64,
    pub idle_gaps_over_timeout: u64,
    pub idle_gap_reconnects: u64,
    pub idle_gap_reconnect_rate_ppm: u64,
    pub timeouts: u64,
    pub idle_pool_evictions: u64,
    pub connection_admission_wait_ns: u64,
    pub hosts: u64,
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

impl From<inventory_sdk_runtime::Statistics> for TransportReport {
    fn from(value: inventory_sdk_runtime::Statistics) -> Self {
        Self {
            requests_sent: value.requests_sent,
            bytes_read: value.bytes_read,
            bytes_written: value.bytes_written,
            request_errors: value.request_errors,
            connections_opened: value.connections_opened,
            connections_closed: value.connections_closed,
            connections_open: value
                .connections_opened
                .saturating_sub(value.connections_closed),
            requests_reused: value.requests_reused,
            http2_requests: value.http2_requests,
            handshake_ns: value.handshake_ns,
            handshake_p99_ns: value.handshake_p99_ns,
            handshake_max_ns: value.handshake_max_ns,
            dns_ns: value.dns_ns,
            dns_p99_ns: value.dns_p99_ns,
            dns_max_ns: value.dns_max_ns,
            tcp_ns: value.tcp_ns,
            tcp_p99_ns: value.tcp_p99_ns,
            tcp_max_ns: value.tcp_max_ns,
            tls_ns: value.tls_ns,
            tls_p99_ns: value.tls_p99_ns,
            tls_max_ns: value.tls_max_ns,
            endpoint_phase_histograms: value
                .endpoint_phase_histograms
                .into_iter()
                .map(|phase| EndpointPhaseReport {
                    service: phase.service,
                    region: phase.region,
                    phase: phase.phase,
                    samples: phase.samples,
                    p50_ns: phase.p50_ns,
                    p99_ns: phase.p99_ns,
                    max_ns: phase.max_ns,
                })
                .collect(),
            capacity_evictions: value.capacity_evictions,
            idle_gaps: value.idle_gaps,
            idle_gap_p99_ns: value.idle_gap_p99_ns,
            idle_gap_max_ns: value.idle_gap_max_ns,
            idle_gaps_over_timeout: value.idle_gaps_over_timeout,
            idle_gap_reconnects: value.idle_gap_reconnects,
            idle_gap_reconnect_rate_ppm: value.idle_gap_reconnect_rate_ppm,
            timeouts: value.timeouts,
            idle_pool_evictions: value.idle_pool_evictions,
            connection_admission_wait_ns: value.connection_admission_wait_ns,
            hosts: value.hosts,
            successful_api_latency: SuccessfulApiLatencyReport::default(),
        }
    }
}

impl
    From<(
        inventory_sdk_runtime::Statistics,
        inventory_sdk_runtime::ApiLatencySummary,
    )> for TransportReport
{
    fn from(
        (statistics, latency): (
            inventory_sdk_runtime::Statistics,
            inventory_sdk_runtime::ApiLatencySummary,
        ),
    ) -> Self {
        let mut report = Self::from(statistics);
        report.successful_api_latency = latency.into();
        report
    }
}

impl From<inventory_sdk_runtime::ApiLatencySummary> for SuccessfulApiLatencyReport {
    fn from(value: inventory_sdk_runtime::ApiLatencySummary) -> Self {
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

impl From<inventory_sdk_runtime::LatencySummary> for ApiLatencyPercentiles {
    fn from(value: inventory_sdk_runtime::LatencySummary) -> Self {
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
    use inventory_fleet_core::{
        FALLBACK_PAGE_MEMORY, Host, HostMemory, MemoryReadings, MemorySource, Parallelism,
    };

    fn unprobed_host() -> Host {
        Host {
            memory: HostMemory::from_readings(MemoryReadings::default()),
            parallelism: Parallelism::Unavailable,
        }
    }

    #[test]
    fn admission_report_resolves_unconfigured_memory_and_workers_from_the_host()
    -> Result<(), Box<dyn std::error::Error>> {
        let budget = Budget::new(BudgetSpec::default(), &unprobed_host())?;
        let report = AdmissionReport::new(&budget);
        assert_eq!(report.configured, BudgetSpec::default());
        assert_eq!(
            report.page_memory,
            PageMemory::Host(HostMemory {
                bytes: FALLBACK_PAGE_MEMORY,
                source: MemorySource::Fallback,
            })
        );
        assert_eq!(report.effective_page_slots, 511);
        assert_eq!(report.effective_account_execution_workers, 1);
        Ok(())
    }

    #[test]
    fn configured_budget_overrides_the_host() -> Result<(), Box<dyn std::error::Error>> {
        let budget = Budget::new(
            BudgetSpec {
                account_execution_workers: Some(8),
                page_memory_bytes: Some(67_239_936),
                ..BudgetSpec::default()
            },
            &unprobed_host(),
        )?;
        let report = AdmissionReport::new(&budget);
        assert_eq!(report.page_memory, PageMemory::Configured(67_239_936));
        assert_eq!(report.effective_page_slots, 2);
        assert_eq!(report.effective_account_execution_workers, 8);
        Ok(())
    }

    #[test]
    fn fleet_summary_serializes_latency_percentiles_and_top_services()
    -> Result<(), Box<dyn std::error::Error>> {
        let value = serde_json::to_value(report_with_telemetry()?)?;
        for (path, expected) in [
            ("/transport/requests_sent", 100),
            ("/transport/request_errors", 3),
            ("/transport/bytes_written", 8_192),
            ("/transport/connections_opened", 20),
            ("/transport/connections_closed", 7),
            ("/transport/connections_open", 13),
            ("/transport/requests_reused", 80),
            ("/transport/http2_requests", 90),
            ("/transport/handshake_ns", 1_234),
            ("/transport/handshake_p99_ns", 333),
            ("/transport/handshake_max_ns", 444),
            ("/transport/timeouts", 2),
            ("/transport/idle_pool_evictions", 3),
            ("/transport/connection_admission_wait_ns", 555),
            ("/transport/hosts", 2),
        ] {
            assert_eq!(report_number(&value, path)?, expected);
        }
        assert_eq!(
            report_number(&value, "/transport/successful_api_latency/overall/p999_ns")?,
            38
        );
        let phases = value
            .pointer("/transport/endpoint_phase_histograms")
            .and_then(serde_json::Value::as_array)
            .ok_or_else(|| std::io::Error::other("endpoint phases are missing"))?;
        assert_eq!(phases.len(), 3);
        for phase in phases {
            let service = phase
                .get("service")
                .and_then(serde_json::Value::as_str)
                .ok_or_else(|| std::io::Error::other("endpoint service is missing"))?;
            let region = phase
                .get("region")
                .and_then(serde_json::Value::as_str)
                .ok_or_else(|| std::io::Error::other("endpoint region is missing"))?;
            let name = phase
                .get("phase")
                .and_then(serde_json::Value::as_str)
                .ok_or_else(|| std::io::Error::other("endpoint phase name is missing"))?;
            assert_eq!((service, region), ("s3", "us-east-1"));
            assert!(matches!(name, "dns" | "tcp" | "tls"));
            let expected = match name {
                "dns" => 2,
                "tcp" => 3,
                "tls" => 4,
                _ => 0,
            };
            assert_eq!(
                phase.get("samples").and_then(serde_json::Value::as_u64),
                Some(expected)
            );
        }
        for (path, expected) in [
            ("/transport/dns_ns", 101),
            ("/transport/dns_p99_ns", 111),
            ("/transport/dns_max_ns", 121),
            ("/transport/tcp_ns", 202),
            ("/transport/tls_ns", 303),
            ("/transport/idle_gap_p99_ns", 222),
            ("/transport/idle_gap_max_ns", 444),
        ] {
            assert_eq!(report_number(&value, path)?, expected);
        }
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
        let budget = Budget::new(BudgetSpec::default(), &unprobed_host())?;
        let transport = TransportReport::from((
            inventory_sdk_runtime::Statistics {
                requests_sent: 100,
                bytes_read: 4_096,
                bytes_written: 8_192,
                request_errors: 3,
                connections_opened: 20,
                connections_closed: 7,
                requests_reused: 80,
                http2_requests: 90,
                handshake_ns: 1_234,
                handshake_p99_ns: 333,
                dns_ns: 101,
                dns_p99_ns: 111,
                dns_max_ns: 121,
                tcp_ns: 202,
                tcp_p99_ns: 212,
                tcp_max_ns: 222,
                tls_ns: 303,
                tls_p99_ns: 313,
                tls_max_ns: 323,
                endpoint_phase_histograms: vec![
                    inventory_sdk_runtime::EndpointPhaseHistogram {
                        service: "s3".into(),
                        region: "us-east-1".into(),
                        phase: "dns".into(),
                        samples: 2,
                        p50_ns: 5,
                        p99_ns: 7,
                        max_ns: 8,
                        buckets: {
                            let mut buckets = [0; 64];
                            buckets[2] = 2;
                            buckets
                        },
                    },
                    inventory_sdk_runtime::EndpointPhaseHistogram {
                        service: "s3".into(),
                        region: "us-east-1".into(),
                        phase: "tcp".into(),
                        samples: 3,
                        p50_ns: 11,
                        p99_ns: 15,
                        max_ns: 16,
                        buckets: {
                            let mut buckets = [0; 64];
                            buckets[3] = 3;
                            buckets
                        },
                    },
                    inventory_sdk_runtime::EndpointPhaseHistogram {
                        service: "s3".into(),
                        region: "us-east-1".into(),
                        phase: "tls".into(),
                        samples: 4,
                        p50_ns: 21,
                        p99_ns: 31,
                        max_ns: 32,
                        buckets: {
                            let mut buckets = [0; 64];
                            buckets[4] = 4;
                            buckets
                        },
                    },
                ],
                handshake_max_ns: 444,
                timeouts: 2,
                dns_deadlines: 0,
                tcp_deadlines: 0,
                tls_deadlines: 0,
                idle_gap_p99_ns: 222,
                idle_gap_max_ns: 444,
                idle_pool_evictions: 3,
                capacity_evictions: 3,
                idle_gaps: 4,
                idle_gaps_over_timeout: 2,
                idle_gap_reconnects: 1,
                idle_gap_reconnect_rate_ppm: 500_000,
                connection_admission_wait_ns: 555,
                hosts: 2,
            },
            inventory_sdk_runtime::ApiLatencySummary {
                overall: inventory_sdk_runtime::LatencySummary {
                    samples: 100,
                    p50_ns: 11,
                    p99_ns: 32,
                    p999_ns: 38,
                    max_ns: 44,
                },
                top_services_by_max: vec![inventory_sdk_runtime::ServiceLatencySummary {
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
            admission: AdmissionReport::new(&budget),
            elapsed_ms: 0,
            complete: true,
            totals: FleetTotals::default(),
            accounts: Vec::new(),
            transport: Some(transport),
            global_projection: None,
            writer: None,
            quota: None,
            aws_limits: Vec::new(),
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
