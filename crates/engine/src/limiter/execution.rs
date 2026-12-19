use super::*;

impl ApiExecutor {
    /// Link an executor to its owner's cancellation before admitting work.
    /// Cancelling this executor never cancels its owner or sibling executors.
    #[must_use]
    pub fn with_cancellation_parent(mut self, parent: &CancellationToken) -> Self {
        let cancellation = parent.child_token();
        if self.cancellation.is_cancelled() {
            cancellation.cancel();
        }
        self.cancellation = cancellation;
        self
    }

    pub fn cancel(&self) {
        self.cancellation.cancel();
    }

    #[must_use]
    pub fn is_cancelled(&self) -> bool {
        self.cancellation.is_cancelled()
    }

    #[tracing::instrument(skip_all)]
    pub async fn cancelled(&self) {
        self.cancellation.cancelled().await;
    }

    #[must_use]
    pub fn stats(&self) -> ExecutorStats {
        self.counters.snapshot()
    }

    /// Returns observations for every bucket used by this executor, including
    /// buckets that were evicted from the live registry.
    #[must_use]
    pub fn bucket_limits(&self) -> Vec<BucketLimit> {
        self.registry
            .lock()
            .map_or_else(|_| Vec::new(), |registry| registry.observations())
    }

    pub async fn execute<T, F, Fut>(&self, bucket: &str, operation: F) -> Result<T, ApiError>
    where
        F: FnMut() -> Fut,
        Fut: Future<Output = Result<T, ApiError>>,
    {
        self.execute_scheduled(bucket, AdmissionPolicy::default(), operation)
            .await
    }

    pub async fn execute_scheduled<T, F, Fut>(
        &self,
        bucket: &str,
        policy: AdmissionPolicy,
        operation: F,
    ) -> Result<T, ApiError>
    where
        F: FnMut() -> Fut,
        Fut: Future<Output = Result<T, ApiError>>,
    {
        self.execute_scheduled_timed(bucket, policy, operation, None)
            .await
    }

    pub async fn execute_scheduled_timed<T, F, Fut>(
        &self,
        bucket: &str,
        policy: AdmissionPolicy,
        operation: F,
        observer: Option<&dyn ExecutionTimingObserver>,
    ) -> Result<T, ApiError>
    where
        F: FnMut() -> Fut,
        Fut: Future<Output = Result<T, ApiError>>,
    {
        let mut record = RequestRecord::new(&self.counters);
        let result = self
            .execute_inner(bucket, policy, operation, observer)
            .await;
        record.complete(&result);
        result
    }

    async fn execute_inner<T, F, Fut>(
        &self,
        key: &str,
        policy: AdmissionPolicy,
        mut operation: F,
        observer: Option<&dyn ExecutionTimingObserver>,
    ) -> Result<T, ApiError>
    where
        F: FnMut() -> Fut,
        Fut: Future<Output = Result<T, ApiError>>,
    {
        self.ensure_running()?;
        let bucket = self.bucket(key)?;
        let nonce = self.nonce.fetch_add(1, Ordering::Relaxed);
        let mut chain = RetryChain {
            bucket: &bucket,
            started: None,
        };
        let mut attempts = 0_u32;
        let mut throttles = 0_u32;
        let mut timeouts = 0_u32;
        loop {
            let result = self
                .attempt(
                    &bucket,
                    policy,
                    attempts.saturating_add(throttles),
                    &mut operation,
                    observer,
                )
                .await;
            match result {
                Ok(value) => return Ok(value),
                Err(error) if retry_kind(&error) == Some(RetryKind::Throttled) => {
                    if throttles >= MAX_THROTTLE_RETRIES {
                        return Err(exhausted(error));
                    }
                    throttles = throttles.saturating_add(1);
                    chain.started.get_or_insert_with(Instant::now);
                    self.backoff(
                        key,
                        &bucket,
                        nonce,
                        throttles.saturating_sub(1),
                        self.config.max_backoff_ms.min(MAX_THROTTLE_BACKOFF_MS),
                        observer,
                    )
                    .await?;
                }
                Err(error) if retryable(&error) => {
                    attempts = attempts.saturating_add(1);
                    if retry_kind(&error) == Some(RetryKind::Timeout) {
                        timeouts = timeouts.saturating_add(1);
                    }
                    if attempts >= self.config.max_attempts || timeouts >= 2 {
                        return Err(exhausted(error));
                    }
                    chain.started.get_or_insert_with(Instant::now);
                    self.backoff(
                        key,
                        &bucket,
                        nonce,
                        attempts.saturating_sub(1),
                        self.config.max_backoff_ms,
                        observer,
                    )
                    .await?;
                }
                Err(error) => return Err(error),
            }
        }
    }
}
// Record even if cancellation drops a future while it is sleeping. A successful
// first attempt needs no extra clock read or atomic update.
struct RetryChain<'a> {
    bucket: &'a Bucket,
    started: Option<Instant>,
}

impl Drop for RetryChain<'_> {
    fn drop(&mut self) {
        if let Some(started) = self.started {
            self.bucket.record_retry_chain(started.elapsed());
        }
    }
}

pub(super) struct RequestRecord<'a> {
    pub(super) counters: &'a Counters,
    pub(super) complete: bool,
}

impl<'a> RequestRecord<'a> {
    pub(super) fn new(counters: &'a Counters) -> Self {
        Self {
            counters,
            complete: false,
        }
    }

    pub(super) fn complete<T>(&mut self, result: &Result<T, ApiError>) {
        match result {
            Ok(_) => increment(&self.counters.successes),
            Err(ApiError::Cancelled) => increment(&self.counters.cancelled),
            Err(_) => increment(&self.counters.failures),
        };
        self.complete = true;
    }
}

impl Drop for RequestRecord<'_> {
    fn drop(&mut self) {
        if !self.complete {
            increment(&self.counters.cancelled);
        }
    }
}

#[cfg(test)]
mod parent_cancellation_tests {
    use super::*;

    #[tokio::test]
    async fn parent_cancellation_reaches_a_pending_executor_without_a_supervisor_poll()
    -> Result<(), ApiError> {
        let parent = CancellationToken::new();
        let executor =
            ApiExecutor::new(ExecutorConfig::default())?.with_cancellation_parent(&parent);
        parent.cancel();
        let result = executor
            .execute("account/service", || async { Ok(42) })
            .await;
        assert_eq!(result, Err(ApiError::Cancelled));
        assert_eq!(executor.stats().attempts, 0);
        Ok(())
    }

    #[test]
    fn executor_cancellation_does_not_reach_parent_or_siblings() -> Result<(), ApiError> {
        let parent = CancellationToken::new();
        let first = ApiExecutor::new(ExecutorConfig::default())?.with_cancellation_parent(&parent);
        let sibling =
            ApiExecutor::new(ExecutorConfig::default())?.with_cancellation_parent(&parent);
        first.cancel();
        assert!(first.is_cancelled());
        assert!(!parent.is_cancelled());
        assert!(!sibling.is_cancelled());
        Ok(())
    }

    #[test]
    fn linking_does_not_reset_prior_cancellation() -> Result<(), ApiError> {
        let executor = ApiExecutor::new(ExecutorConfig::default())?;
        executor.cancel();
        let parent = CancellationToken::new();
        let linked = executor.with_cancellation_parent(&parent);
        assert!(linked.is_cancelled());
        assert!(!parent.is_cancelled());
        Ok(())
    }
}

#[cfg(test)]
mod throttle_retry_tests {
    use super::*;
    use std::sync::atomic::{AtomicUsize, Ordering};

    #[tokio::test]
    async fn throttles_retry_past_attempt_limit_until_success() -> Result<(), ApiError> {
        let executor = ApiExecutor::new(ExecutorConfig {
            max_attempts: 3,
            attempt_timeout_ms: 1_000,
            max_backoff_ms: 1,
        })?;
        let calls = AtomicUsize::new(0);
        let result = executor
            .execute("account/service", || {
                let call = calls.fetch_add(1, Ordering::Relaxed);
                async move {
                    if call < 5 {
                        Err(ApiError::Throttled("rate exceeded".into()))
                    } else {
                        Ok(call)
                    }
                }
            })
            .await;

        assert_eq!(result, Ok(5));
        assert_eq!(calls.load(Ordering::Relaxed), 6);
        assert_eq!(executor.stats().throttles, 5);
        Ok(())
    }
}
