use super::*;

impl ApiExecutor {
    pub fn new(config: ExecutorConfig) -> Result<Self, ApiError> {
        Self::with_seed(config, RandomState::new().hash_one("inventory-api-jitter"))
    }

    pub fn with_seed(config: ExecutorConfig, jitter_seed: u64) -> Result<Self, ApiError> {
        Self::build(
            config,
            BucketPolicy::from(BucketLimits::defaults(config)),
            BTreeMap::new(),
            jitter_seed,
        )
    }

    pub fn with_bucket_policies(
        config: ExecutorConfig,
        policies: BTreeMap<String, BucketLimits>,
    ) -> Result<Self, ApiError> {
        if policies.len() > MAX_BUCKETS {
            return Err(ApiError::InvalidConfig(
                "at most 65536 bucket policies are permitted".into(),
            ));
        }
        Self::with_rate_policies(
            config,
            policies
                .into_iter()
                .take(MAX_BUCKETS)
                .map(|(key, limits)| (key, BucketPolicy::from(limits)))
                .collect(),
        )
    }

    pub fn with_rate_policies(
        config: ExecutorConfig,
        policies: BTreeMap<String, BucketPolicy>,
    ) -> Result<Self, ApiError> {
        Self::build(
            config,
            BucketPolicy::from(BucketLimits::defaults(config)),
            policies,
            RandomState::new().hash_one("inventory-api-jitter"),
        )
    }

    pub fn with_default_policy(
        config: ExecutorConfig,
        default_policy: BucketPolicy,
        policies: BTreeMap<String, BucketPolicy>,
    ) -> Result<Self, ApiError> {
        Self::build(
            config,
            default_policy,
            policies,
            RandomState::new().hash_one("inventory-api-jitter"),
        )
    }

    pub(super) fn build(
        config: ExecutorConfig,
        default_policy: BucketPolicy,
        policies: BTreeMap<String, BucketPolicy>,
        jitter_seed: u64,
    ) -> Result<Self, ApiError> {
        let config = config.validate()?;
        let default_limits = default_policy.validate(config.global_concurrency)?;
        let policies = validate_policies(config, policies)?;
        Ok(Self::from_validated(
            config,
            default_limits,
            Arc::new(policies),
            Registry::default(),
            jitter_seed,
            None,
        ))
    }

    pub(super) fn from_validated(
        config: ExecutorConfig,
        default_limits: ValidatedLimits,
        policies: Arc<BTreeMap<String, ValidatedLimits>>,
        registry: Registry,
        jitter_seed: u64,
        retained: Option<Arc<retained::State>>,
    ) -> Self {
        let counters = Counters::default();
        counters.record_registry(&registry);
        Self {
            config,
            global: Semaphore::new(config.global_concurrency),
            pending: Semaphore::new(MAX_PENDING_OPERATIONS),
            registry: Mutex::new(registry),
            default_limits,
            policies,
            cancellation: CancellationToken::new(),
            counters,
            jitter_seed,
            nonce: AtomicU64::new(0),
            retained,
        }
    }
}
