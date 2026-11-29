#![forbid(unsafe_code)]
#![deny(unused_must_use)]

mod bounds;
mod budget;
mod credential;
mod error;
mod outcome;
mod plan;
mod shard;

pub use bounds::{MAX_ACCOUNTS, MAX_PLAN_BYTES, MAX_REGIONS, PLAN_VERSION};
pub use budget::{Budget, BudgetSpec};
pub use credential::{CredentialSpec, Partition};
pub use error::{Error, Result};
pub use outcome::{AccountOutcome, AccountReport, FleetTotals, Outcome};
pub use plan::{FleetPlan, PlanSpec, Target, TargetId, TargetSpec};
pub use shard::Shard;
