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
use inventory_fleet_core::FleetPlan;
impl FleetReport {
    fn from_ordered_accounts(_: &FleetPlan, _: report::OrderedAccounts) -> Self {
        Self {
            transport: None,
            aws_limits: Vec::new(),
        }
    }
}
mod report {
    use inventory_fleet_core::{AccountReport, FleetTotals, Shard};

    pub(crate) struct OrderedAccounts {
        pub shard: Shard,
        pub selected: usize,
        pub started: std::time::Instant,
        pub totals: FleetTotals,
        pub accounts: Vec<AccountReport>,
    }

    pub(crate) fn elapsed(start: std::time::Instant) -> u64 {
        match u64::try_from(start.elapsed().as_millis()) {
            Ok(millis) => millis,
            Err(_) => u64::MAX,
        }
    }
}

#[cfg(test)]
mod unwind;
