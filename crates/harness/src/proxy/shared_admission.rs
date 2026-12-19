use super::{ProxyError, state::SharedBucket};
use std::sync::Arc;
use tokio::time::Instant;

#[derive(Clone, Default)]
pub struct SharedAdmission {
    state: Arc<SharedBucket>,
}

impl std::fmt::Debug for SharedAdmission {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter
            .debug_struct("SharedAdmission")
            .finish_non_exhaustive()
    }
}

impl SharedAdmission {
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    pub(super) fn configure(
        &self,
        rate: std::num::NonZeroU32,
        now: Instant,
    ) -> Result<(), ProxyError> {
        self.state.configure(rate, now)
    }

    pub(super) fn admit(
        &self,
        rate: std::num::NonZeroU32,
        now: Instant,
    ) -> Result<bool, ProxyError> {
        self.state.admit(rate, now)
    }
}
