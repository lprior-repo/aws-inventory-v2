//! Quota admission survives a job, but cancellation and result counters do not.
//! An executor exclusively borrows its account registry and returns it on drop.
use super::*;
use std::sync::Weak;
use tokio::sync::OwnedSemaphorePermit;

pub const MAX_RETAINED_QUOTA_ENTRIES: usize = 16_777_216;
const MAX_RETAINED_ACCOUNTS: usize = 100_000;
const LEARNED_IDLE: Duration = Duration::from_secs(300);

mod pressure;

/// Aggregate bound on retained bucket/learned-rate keys across all accounts.
/// Exhaustion refuses a new key; it never discards an outstanding cooldown.
#[derive(Clone, Debug)]
pub struct QuotaBudget {
    inner: Arc<Budget>,
}

#[derive(Debug)]
struct Budget {
    slots: Arc<Semaphore>,
    capacity: usize,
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
                "retained quota entries must be 1..=16777216".into(),
            ));
        }
        Ok(Self {
            inner: Arc::new(Budget {
                slots: Arc::new(Semaphore::new(capacity)),
                capacity,
                accounts: Mutex::new(Accounts::default()),
            }),
        })
    }

    pub fn capacity(&self) -> usize {
        self.inner.capacity
    }

    pub fn retained_entries(&self) -> usize {
        self.inner
            .capacity
            .saturating_sub(self.inner.slots.available_permits())
    }

    pub(super) fn reserve(&self) -> Result<OwnedSemaphorePermit, ApiError> {
        Arc::clone(&self.inner.slots)
            .try_acquire_owned()
            .or_else(|_| self.inner.reserve_after_expiry())
            .map_err(|_| ApiError::Exhausted("aggregate retained quota capacity reached".into()))
    }
}

/// Immutable policies and reusable pacing for one independently scheduled
/// account. Only one executor may borrow this state at a time. Drop the job's
/// executor after draining its borrowed operations, including cancelled ones.
#[derive(Clone, Debug)]
pub struct ExecutorQuotaState {
    state: Arc<State>,
}

#[derive(Debug)]
pub(super) struct State {
    config: ExecutorConfig,
    default_limits: ValidatedLimits,
    policies: Arc<BTreeMap<String, ValidatedLimits>>,
    slot: Mutex<Slot>,
}

#[derive(Debug)]
struct Slot {
    registry: Option<Registry>,
    failed: bool,
    idle_since: Option<Instant>,
}

impl ExecutorQuotaState {
    pub fn new(
        config: ExecutorConfig,
        default_policy: BucketPolicy,
        policies: BTreeMap<String, BucketPolicy>,
        budget: QuotaBudget,
    ) -> Result<Self, ApiError> {
        let config = config.validate()?;
        let default_limits = default_policy.validate(config.global_concurrency)?;
        let policies = Arc::new(validate_policies(config, policies)?);
        let state = Arc::new(State {
            config,
            default_limits,
            policies,
            slot: Mutex::new(Slot {
                registry: Some(Registry::with_budget(budget.clone())),
                failed: false,
                idle_since: None,
            }),
        });
        budget.inner.register(&state)?;
        Ok(Self { state })
    }

    /// Fresh counters, cancellation and retry rejection; retained admission
    /// deadlines and learned rates. Concurrent borrowing fails explicitly.
    pub fn begin_job(&self) -> Result<ApiExecutor, ApiError> {
        let registry = self.state.take()?;
        Ok(ApiExecutor::from_validated(
            self.state.config,
            self.state.default_limits,
            Arc::clone(&self.state.policies),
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
