use inventory_core::inventory::AccountId;
use inventory_engine::limiter::QuotaBudget;
use inventory_fleet_core::Target;
use inventory_sweep::{AccountQuotaState, SweepConfig};
use tokio::sync::OnceCell;

use crate::{QuotaReport, RunFailure};

/// Dense target slots are cheap and bounded by the validated fleet plan. The
/// shared key budget bounds populated limiter state across all of those slots.
pub(super) struct States {
    entries: Vec<OnceCell<AccountQuotaState>>,
    budget: QuotaBudget,
}

impl States {
    pub(super) fn new(targets: usize, maximum_keys: usize) -> Result<Self, RunFailure> {
        if targets > inventory_fleet_core::MAX_ACCOUNTS {
            return Err(RunFailure::failed("quota_target_bound"));
        }
        let budget =
            QuotaBudget::new(maximum_keys).map_err(|_| RunFailure::failed("quota_entry_bound"))?;
        let mut entries = Vec::new();
        entries
            .try_reserve_exact(targets)
            .map_err(|_| RunFailure::failed("quota_target_capacity"))?;
        entries.resize_with(targets, OnceCell::new);
        Ok(Self { entries, budget })
    }

    pub(super) async fn target(
        &self,
        target: &Target,
        account: &AccountId,
        config: &SweepConfig,
    ) -> Result<&AccountQuotaState, RunFailure> {
        let ordinal = usize::try_from(target.id().ordinal())
            .map_err(|_| RunFailure::failed("quota_target_ordinal"))?;
        let cell = self
            .entries
            .get(ordinal)
            .ok_or(RunFailure::failed("quota_target_identity"))?;
        cell.get_or_try_init(|| {
            std::future::ready(AccountQuotaState::new(account, config, self.budget.clone()))
        })
        .await
        .map_err(|error| {
            tracing::warn!(%error, "retained account quota initialization failed");
            RunFailure::failed("quota_initialization")
        })
    }

    pub(super) fn statistics(&self) -> QuotaReport {
        QuotaReport {
            capacity: self.budget.capacity(),
            retained_entries: self.budget.retained_entries(),
        }
    }
}
