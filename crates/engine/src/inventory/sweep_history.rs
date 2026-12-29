mod db;
#[cfg(test)]
mod tests;

use super::work::SweepId;
pub use db::{last_completed_sweep, plan_run};
use inventory_core::inventory::AccountId;

/// How a scheduled collection for one account must begin, given persisted state.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum RunStart {
    /// Unfinished work already belongs to this account: continue it.
    Resume(SweepId),
    /// No unfinished work exists (fresh or fully completed database): start a new sweep.
    Fresh,
    /// Unfinished work belongs to another (or unidentified) account; starting would be unsafe.
    Blocked(SweepId),
}

/// Pure decision over the persisted active sweep and its manifest owner.
pub fn decide_start(active: Option<(SweepId, Option<&str>)>, account: &AccountId) -> RunStart {
    match active {
        None => RunStart::Fresh,
        Some((sweep, Some(owner))) if owner == account.as_str() => RunStart::Resume(sweep),
        Some((sweep, _)) => RunStart::Blocked(sweep),
    }
}

pub struct LastSweep {
    pub sweep_id: String,
    pub ended_at_ms: i64,
}

fn last_completed(row: Option<(String, i64)>) -> Option<LastSweep> {
    row.map(|(sweep_id, ended_at_ms)| LastSweep {
        sweep_id,
        ended_at_ms,
    })
}
