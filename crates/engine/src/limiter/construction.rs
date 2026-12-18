use super::*;

impl ApiExecutor {
    pub fn new(config: ExecutorConfig) -> Result<Self, ApiError> {
        Self::with_seed(config, RandomState::new().hash_one("inventory-api-jitter"))
    }

    pub fn with_seed(config: ExecutorConfig, jitter_seed: u64) -> Result<Self, ApiError> {
        let config = config.validate()?;
        Ok(Self::from_validated(
            config,
            Registry::default(),
            jitter_seed,
            None,
        ))
    }

    /// Lets a slow attempt race one duplicate request through the same send
    /// gate. Only for idempotent reads.
    #[must_use]
    pub fn with_hedging(mut self) -> Self {
        self.hedging = true;
        self
    }

    pub(super) fn from_validated(
        config: ExecutorConfig,
        registry: Registry,
        jitter_seed: u64,
        retained: Option<Arc<retained::State>>,
    ) -> Self {
        let counters = Counters::default();
        counters.record_registry(&registry);
        Self {
            config,
            registry: Mutex::new(registry),
            cancellation: CancellationToken::new(),
            counters,
            jitter_seed,
            nonce: AtomicU64::new(0),
            retained,
            hedging: false,
            p99_ms: AtomicU64::new(HEDGE_P99_START_MS),
        }
    }
}
