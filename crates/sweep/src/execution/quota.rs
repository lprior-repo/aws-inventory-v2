use super::*;
use inventory_engine::limiter::{ExecutorQuotaState, QuotaBudget};

/// Account admission state shared by successive warm jobs.
/// Reuse requires the same account and executor configuration.
#[derive(Clone, Debug)]
pub struct AccountQuotaState {
    account: AccountId,
    settings: ExecutorConfig,

    state: ExecutorQuotaState,
}

impl AccountQuotaState {
    pub fn new(
        account: &AccountId,
        config: &SweepConfig,
        budget: QuotaBudget,
    ) -> Result<Self, SweepError> {
        config.validate()?;
        let settings = executor_config();
        Ok(Self {
            account: account.clone(),
            settings,
            state: ExecutorQuotaState::new(settings, budget)?,
        })
    }

    pub(super) fn begin(
        &self,
        account: &AccountId,
        config: &SweepConfig,
    ) -> Result<ApiExecutor, SweepError> {
        config.validate()?;
        let settings = executor_config();
        if account != &self.account || settings != self.settings {
            return Err(SweepError::InvalidConfig(
                "retained account quota identity or executor configuration changed",
            ));
        }
        Ok(self.state.begin_job()?.with_hedging())
    }
}
