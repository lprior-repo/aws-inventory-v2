use super::{
    ApiError, ApiExecutor, Arc, BuildHasher, Duration, ExecutorConfig, Instant, Mutex, RandomState,
    Registry, Semaphore,
};
use std::sync::Weak;
use tokio::sync::OwnedSemaphorePermit;

pub const MAX_RETAINED_QUOTA_ENTRIES: usize = 16_777_216;
const MAX_RETAINED_ACCOUNTS: usize = 100_000;
const LEARNED_IDLE: Duration = Duration::from_secs(300);

mod pressure;

#[derive(Clone, Debug)]
pub struct QuotaBudget {
    inner: Arc<Budget>,
}

#[derive(Debug)]
struct Budget {
    capacity: usize,
    slots: Arc<Semaphore>,
    accounts: Mutex<Accounts>,
}

#[derive(Debug, Default)]
struct Accounts {
    states: Vec<Weak<State>>,
    next: usize,
}

impl QuotaBudget {
    pub fn new(capacity: usize) -> Result<Self, ApiError> {
        if !(1..=MAX_RETAINED_QUOTA_ENTRIES).contains(&capacity) {
            return Err(ApiError::InvalidConfig(
                "retained quota capacity must be in 1..=16777216".into(),
            ));
        }
        Ok(Self {
            inner: Arc::new(Budget {
                capacity,
                slots: Arc::new(Semaphore::new(capacity)),
                accounts: Mutex::new(Accounts::default()),
            }),
        })
    }

    #[must_use]
    pub fn capacity(&self) -> usize {
        self.inner.capacity
    }

    #[must_use]
    pub fn retained_entries(&self) -> usize {
        self.inner
            .capacity
            .saturating_sub(self.inner.slots.available_permits())
    }

    pub(super) fn reserve(&self) -> Result<OwnedSemaphorePermit, ApiError> {
        self.inner
            .reserve_after_expiry()
            .map_err(|_| ApiError::Exhausted("retained quota capacity reached".into()))
    }
}

#[derive(Clone, Debug)]
pub struct ExecutorQuotaState {
    state: Arc<State>,
}

#[derive(Debug)]
pub(super) struct State {
    config: ExecutorConfig,
    slot: Mutex<Slot>,
}

#[derive(Debug)]
struct Slot {
    registry: Option<Registry>,
    failed: bool,
    idle_since: Option<Instant>,
}

impl ExecutorQuotaState {
    pub fn new(config: ExecutorConfig, budget: QuotaBudget) -> Result<Self, ApiError> {
        let resolved_config = config.validate()?;
        let state = Arc::new(State {
            config: resolved_config,
            slot: Mutex::new(Slot {
                registry: Some(Registry::with_budget(budget.clone())),
                failed: false,
                idle_since: None,
            }),
        });
        budget.inner.register(&state)?;
        Ok(Self { state })
    }

    pub fn begin_job(&self) -> Result<ApiExecutor, ApiError> {
        let registry = self.state.take()?;
        Ok(ApiExecutor::from_validated(
            self.state.config,
            registry,
            RandomState::new().hash_one("inventory-api-jitter"),
            Some(Arc::clone(&self.state)),
        ))
    }
}

impl State {
    fn take(&self) -> Result<Registry, ApiError> {
        let mut slot = self
            .slot
            .lock()
            .map_err(|_| ApiError::Permanent("retained quota registry poisoned".into()))?;
        if slot.failed {
            return Err(ApiError::Permanent("retained quota registry failed".into()));
        }
        let registry = slot.registry.as_mut().ok_or_else(|| {
            ApiError::Exhausted("retained quota registry is in use by another job".into())
        })?;
        registry.restart_job()?;
        slot.registry
            .take()
            .ok_or_else(|| ApiError::Permanent("retained quota loan disappeared".into()))
    }

    fn restore(&self, registry: Registry, failed: bool) {
        let mut slot = match self.slot.lock() {
            Ok(slot) => slot,
            Err(poisoned) => {
                let mut slot = poisoned.into_inner();
                slot.failed = true;
                slot
            }
        };
        if slot.registry.is_some() {
            slot.failed = true;
            tracing::error!("retained quota registry returned to an occupied slot");
            return;
        }
        slot.failed |= failed;
        slot.idle_since = Some(Instant::now());
        slot.registry = Some(registry);
    }
}

impl Drop for ApiExecutor {
    fn drop(&mut self) {
        let Some(owner) = self.retained.take() else {
            return;
        };
        let (registry, failed) = match self.registry.get_mut() {
            Ok(registry) => (std::mem::take(registry), false),
            Err(poisoned) => (std::mem::take(poisoned.into_inner()), true),
        };
        owner.restore(registry, failed);
    }
}
