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

    #[tracing::instrument(skip(self, operation), fields(quota_bucket = bucket))]
    pub async fn execute<T, F, Fut>(&self, bucket: &str, operation: F) -> Result<T, ApiError>
    where
        F: FnMut() -> Fut,
        Fut: Future<Output = Result<T, ApiError>>,
    {
        let mut record = RequestRecord::new(&self.counters);
        let result = self.execute_inner(bucket, operation).await;
        record.complete(&result);
        result
    }

    #[tracing::instrument(skip_all)]
    pub(super) async fn execute_inner<T, F, Fut>(
        &self,
        key: &str,
        mut operation: F,
    ) -> Result<T, ApiError>
    where
        F: FnMut() -> Fut,
        Fut: Future<Output = Result<T, ApiError>>,
    {
        self.ensure_running()?;
        let _pending = self.pending.try_acquire().map_err(|_| {
            ApiError::Exhausted("executor pending-operation capacity reached".into())
        })?;
        let bucket = self.bucket(key)?;

        let nonce = self.nonce.fetch_add(1, Ordering::Relaxed);
        let mut timeout_attempts = 0_u32;
        for attempt in 0..MAX_ATTEMPTS {
            if attempt >= self.config.max_attempts {
                break;
            }
            let result = self.attempt(&bucket, attempt, &mut operation).await;
            match result {
                Ok(value) => return Ok(value),
                Err(error) if retryable(&error) => {
                    if retry_kind(&error) == Some(RetryKind::Timeout) {
                        timeout_attempts = timeout_attempts.saturating_add(1);
                    }
                    if attempt.saturating_add(1) >= self.config.max_attempts
                        || timeout_attempts >= 2
                    {
                        return Err(exhausted(error));
                    }
                    self.backoff(&bucket, nonce, attempt).await?;
                }
                Err(error) => return Err(error),
            }
        }
        Err(ApiError::Exhausted("static attempt ceiling reached".into()))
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
