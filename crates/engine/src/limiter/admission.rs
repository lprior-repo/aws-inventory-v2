use super::*;

impl ApiExecutor {
    pub(super) fn ensure_running(&self) -> Result<(), ApiError> {
        if self.cancellation.is_cancelled() {
            Err(ApiError::Cancelled)
        } else {
            Ok(())
        }
    }

    pub(super) async fn acquire_local<'a>(
        &self,
        bucket: &'a Bucket,
    ) -> Result<ConcurrencyPermit<'a>, ApiError> {
        self.acquire_window(&bucket.concurrency, bucket).await
    }

    pub(super) async fn acquire_service<'a>(
        &self,
        bucket: &'a Bucket,
    ) -> Result<Option<ConcurrencyPermit<'a>>, ApiError> {
        match bucket.service_concurrency.as_deref() {
            Some(window) => self.acquire_window(window, bucket).await.map(Some),
            None => Ok(None),
        }
    }

    async fn acquire_window<'a>(
        &self,
        window: &'a AdaptiveConcurrency,
        bucket: &Bucket,
    ) -> Result<ConcurrencyPermit<'a>, ApiError> {
        loop {
            if let Some(permit) = window.try_acquire() {
                return Ok(permit);
            }
            let notified = window.changed.notified();
            tokio::pin!(notified);
            notified.as_mut().enable();
            if let Some(permit) = window.try_acquire() {
                return Ok(permit);
            }
            tokio::select! {
                biased;
                () = self.cancellation.cancelled() => return Err(ApiError::Cancelled),
                () = bucket.rejected.cancelled() => return Err(bucket.rejection_error()),
                () = &mut notified => {}
            }
        }
    }

    pub(super) async fn wait_until(
        &self,
        deadline: Option<Instant>,
        bucket: &Bucket,
    ) -> Result<(), ApiError> {
        let Some(deadline) = deadline else {
            return self.ensure_running();
        };
        tokio::select! {
            biased;
            () = self.cancellation.cancelled() => Err(ApiError::Cancelled),
            () = bucket.rejected.cancelled() => Err(bucket.rejection_error()),
            () = sleep_until(deadline) => Ok(()),
        }
    }

    pub(super) async fn admit<'a>(
        &'a self,
        bucket: &'a Bucket,
    ) -> Result<AttemptPermit<'a>, ApiError> {
        loop {
            self.wait_until(bucket.due_at()?, bucket).await?;
            let service = self.acquire_service(bucket).await?;
            let local = self.acquire_local(bucket).await?;
            self.ensure_running()?;
            match bucket.start(Instant::now()) {
                Ok(()) => return Ok(AttemptPermit::new(local, service, &self.counters)),
                Err(ApiError::Exhausted(_)) => {
                    drop(local);
                    drop(service);
                }
                Err(error) => return Err(error),
            }
        }
    }
}

pub(super) struct AttemptPermit<'a> {
    pub(super) _local: ConcurrencyPermit<'a>,
    pub(super) _service: Option<ConcurrencyPermit<'a>>,
    counters: &'a Counters,
}

impl<'a> AttemptPermit<'a> {
    pub(super) fn new(
        local: ConcurrencyPermit<'a>,
        service: Option<ConcurrencyPermit<'a>>,
        counters: &'a Counters,
    ) -> Self {
        let current = increment(&counters.in_flight);
        counters
            .peak_in_flight
            .fetch_max(current, Ordering::Relaxed);
        Self {
            _local: local,
            _service: service,
            counters,
        }
    }

    pub(super) fn epoch(&self) -> u64 {
        self._local.epoch
    }
    pub(super) fn service_epoch(&self) -> Option<u64> {
        self._service.as_ref().map(|permit| permit.epoch)
    }
}

impl Drop for AttemptPermit<'_> {
    fn drop(&mut self) {
        self.counters
            .in_flight
            .update(Ordering::Relaxed, Ordering::Relaxed, |value| {
                value.saturating_sub(1)
            });
    }
}
