#![forbid(unsafe_code)]
mod orchestration;
mod parallel;
pub use orchestration::{AccountRunner, RunFailure};
pub use parallel::{ParallelError, run_parallel};
pub struct TransportReport;

pub struct FleetReport {
    transport: Option<TransportReport>,
    aws_limits: Vec<inventory_sweep::BucketLimit>,
}
use inventory_fleet_core::{AccountReport, FleetPlan, FleetTotals, Shard};
impl FleetReport {
    fn from_settled_accounts(
        _: &FleetPlan,
        _: Shard,
        _: usize,
        _: std::time::Instant,
        _: FleetTotals,
        _: Vec<AccountReport>,
    ) -> Self {
        Self {
            transport: None,
            aws_limits: Vec::new(),
        }
    }
}
mod report {
    pub(crate) fn elapsed(start: std::time::Instant) -> u64 {
        u64::try_from(start.elapsed().as_millis()).unwrap_or(u64::MAX)
    }
}

#[cfg(test)]
mod unwind;
