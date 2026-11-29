use super::*;
use inventory_engine::limiter::{BucketPolicy, ExecutorQuotaState, QuotaBudget};
use std::collections::BTreeMap;

/// Account admission state shared by successive warm jobs. Exact pacing and
/// valid server cooldowns survive cancellation. Reuse requires the same account
/// and executor/rate configuration; changing either is an explicit error.
#[derive(Clone, Debug)]
pub struct AccountQuotaState {
    account: AccountId,
    settings: ExecutorConfig,
    policy: BucketPolicy,
    state: ExecutorQuotaState,
}

impl AccountQuotaState {
    pub fn new(
        account: &AccountId,
        config: &SweepConfig,
        budget: QuotaBudget,
    ) -> Result<Self, SweepError> {
        config.validate()?;
        let settings = executor_config(config.concurrency, config.per_bucket_concurrency)?;
        let policy = rate::policy(
            config.max_rps,
            config.max_rps_milli,
            config.initial_rps,
            settings.per_bucket_concurrency,
        );
        Ok(Self {
            account: account.clone(),
            settings,
            policy,
            state: ExecutorQuotaState::new(settings, policy, BTreeMap::new(), budget)?,
        })
    }

    pub(super) fn begin(
        &self,
        account: &AccountId,
        config: &SweepConfig,
    ) -> Result<ApiExecutor, SweepError> {
        config.validate()?;
        let settings = executor_config(config.concurrency, config.per_bucket_concurrency)?;
        let policy = rate::policy(
            config.max_rps,
            config.max_rps_milli,
            config.initial_rps,
            settings.per_bucket_concurrency,
        );
        if account != &self.account || settings != self.settings || policy != self.policy {
            return Err(SweepError::InvalidConfig(
                "retained account quota identity or rate configuration changed",
            ));
        }
        Ok(self.state.begin_job()?)
    }
}

#[cfg(test)]
mod tests;
