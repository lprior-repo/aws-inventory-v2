use crate::SweepError;
use inventory_core::{catalog::CatalogError, inventory::InventoryError, record::BuildError};
use inventory_engine::limiter::ApiError;
use std::{
    sync::{Arc, Mutex},
    time::Duration,
};
use tokio::{sync::watch, time::Instant};
use tokio_util::sync::CancellationToken;

const MAX_LEASES: usize = 256;
const FAILURE_RETRY_DELAY: Duration = Duration::from_millis(50);
use crate::lookup::{Key, Map, Owned as EndpointKey};
type FlightSignal = watch::Sender<Option<DiscoveryOutcome>>;

#[derive(Default)]
pub(crate) struct EndpointCache {
    entries: Mutex<Map<CacheEntry>>,
    capacity: watch::Sender<()>,
}

#[derive(Clone)]
struct Lease {
    endpoint: Arc<str>,
    expires: Instant,
}
enum CacheEntry {
    Ready(Lease),
    Discovering(FlightSignal),
    CoolingDown { retry_at: Instant },
}
#[derive(Clone)]
enum DiscoveryOutcome {
    Ready(Lease),
    Failed(DiscoveryFailure),
    Cancelled,
}
#[derive(Clone)]
enum DiscoveryFailure {
    Api(ApiError),
    Absent(String),
    Operation(&'static str),
    Record(inventory_core::record::RecordError),
    Inventory(InventoryError),
    Build(BuildError),
    Allocation(std::collections::TryReserveError),
    Catalog(inventory_core::catalog::runtime::RuntimeCatalogError),
    Model(CatalogError),
    Unknown,
}

impl DiscoveryFailure {
    fn capture(error: &SweepError) -> Self {
        match error {
            SweepError::Api(api_error) => Self::Api(api_error.clone()),
            SweepError::Absent(reason) => Self::Absent(reason.clone()),
            SweepError::Operation(message) => Self::Operation(message),
            SweepError::Record(record_error) => Self::Record(*record_error),
            SweepError::Inventory(inventory_error) => Self::Inventory(inventory_error.clone()),
            SweepError::Build(build_error) => Self::Build(build_error.clone()),
            SweepError::Allocation(allocation_error) => Self::Allocation(allocation_error.clone()),
            SweepError::Catalog(catalog_error) => Self::Catalog(catalog_error.clone()),
            SweepError::Model(model_error) => Self::Model(model_error.clone()),
            SweepError::InvalidConfig(_)
            | SweepError::InvalidIdleTimeout { .. }
            | SweepError::InvalidPoolIdlePerHost { .. }
            | SweepError::Store(_)
            | SweepError::SweepPlan(_)
            | SweepError::WorkerStart(_)
            | SweepError::WorkerPanicked
            | SweepError::ShutdownIncomplete { .. } => Self::Unknown,
        }
    }

    fn into_sweep_error(self) -> SweepError {
        match self {
            Self::Api(error) => error.into(),
            Self::Absent(reason) => SweepError::Absent(reason),
            Self::Operation(message) => SweepError::Operation(message),
            Self::Record(error) => SweepError::Record(error),
            Self::Inventory(error) => SweepError::Inventory(error),
            Self::Build(error) => SweepError::Build(error),
            Self::Allocation(error) => SweepError::Allocation(error),
            Self::Catalog(error) => SweepError::Catalog(error),
            Self::Model(error) => SweepError::Model(error),
            Self::Unknown => SweepError::Operation("endpoint discovery failed"),
        }
    }
}

enum CacheClaim<'a> {
    Ready(Arc<str>),
    Leader(DiscoveryGuard<'a>),
    Waiter(watch::Receiver<Option<DiscoveryOutcome>>),
    Busy {
        changed: watch::Receiver<()>,
        retry_at: Option<Instant>,
    },
    RetryAfter(Instant),
}

struct DiscoveryGuard<'a> {
    cache: &'a EndpointCache,
    key: EndpointKey,
    signal: FlightSignal,
    finished: bool,
}

impl Drop for DiscoveryGuard<'_> {
    fn drop(&mut self) {
        if !self.finished {
            self.finish(DiscoveryOutcome::Cancelled);
        }
    }
}

impl DiscoveryGuard<'_> {
    fn finish(&mut self, outcome: DiscoveryOutcome) {
        let mut entries = self
            .cache
            .entries
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        if let Some(entry) = entries.get_mut(&self.key)
            && matches!(&*entry, CacheEntry::Discovering(signal) if signal.same_channel(&self.signal))
        {
            match &outcome {
                DiscoveryOutcome::Ready(lease) => *entry = CacheEntry::Ready(lease.clone()),
                DiscoveryOutcome::Failed(_) => {
                    let retry_at = Instant::now()
                        .checked_add(FAILURE_RETRY_DELAY)
                        .unwrap_or_else(Instant::now);
                    *entry = CacheEntry::CoolingDown { retry_at };
                }
                DiscoveryOutcome::Cancelled => {
                    entries.remove(&self.key);
                }
            }
        }
        drop(entries);
        self.finished = true;
        self.signal.send_replace(Some(outcome));
        self.cache.capacity.send_replace(());
    }
}

impl EndpointCache {
    #[cfg(test)]
    fn claim(&self, key: &EndpointKey, now: Instant) -> CacheClaim<'_> {
        self.claim_borrowed(&Key::from(key), now)
    }

    fn claim_borrowed(&self, key: &Key<'_>, now: Instant) -> CacheClaim<'_> {
        let mut entries = self
            .entries
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        match entries.get(key) {
            Some(CacheEntry::Ready(lease)) if lease.expires > now => {
                return CacheClaim::Ready(Arc::clone(&lease.endpoint));
            }
            Some(CacheEntry::Discovering(signal)) => return CacheClaim::Waiter(signal.subscribe()),
            Some(CacheEntry::CoolingDown { retry_at }) if *retry_at > now => {
                return CacheClaim::RetryAfter(*retry_at);
            }
            _ => {}
        }
        if entries.len() >= MAX_LEASES && !entries.contains_key(key) {
            let oldest = entries
                .iter()
                .filter_map(|(candidate, entry)| match entry {
                    CacheEntry::Ready(lease) => Some((candidate, lease.expires)),
                    CacheEntry::CoolingDown { retry_at } if *retry_at <= now => {
                        Some((candidate, *retry_at))
                    }
                    CacheEntry::Discovering(_) => None,
                    CacheEntry::CoolingDown { .. } => None,
                })
                .min_by_key(|(_, expires)| *expires)
                .map(|(candidate, _)| candidate.clone());
            let Some(present_oldest) = oldest else {
                let retry_at = entries
                    .values()
                    .filter_map(|entry| match entry {
                        CacheEntry::CoolingDown { retry_at } if *retry_at > now => Some(*retry_at),
                        CacheEntry::Ready(_)
                        | CacheEntry::Discovering(_)
                        | CacheEntry::CoolingDown { .. } => None,
                    })
                    .min();
                return CacheClaim::Busy {
                    changed: self.capacity.subscribe(),
                    retry_at,
                };
            };
            entries.remove(&present_oldest);
        }
        let signal = watch::Sender::new(None);
        let converted_key = EndpointKey::from(key);
        entries.insert(
            converted_key.clone(),
            CacheEntry::Discovering(signal.clone()),
        );
        CacheClaim::Leader(DiscoveryGuard {
            cache: self,
            key: converted_key,
            signal,
            finished: false,
        })
    }

    #[cfg(test)]
    pub(super) async fn resolve_with<F, Fut>(
        &self,
        key: &EndpointKey,
        cancel: &CancellationToken,
        discover: F,
    ) -> Result<Arc<str>, SweepError>
    where
        F: FnOnce() -> Fut,
        Fut: std::future::Future<Output = Result<(String, Duration), SweepError>>,
    {
        self.resolve_borrowed(&Key::from(key), cancel, discover)
            .await
    }

    pub(super) async fn resolve_borrowed<F, Fut>(
        &self,
        key: &Key<'_>,
        cancel: &CancellationToken,
        discover: F,
    ) -> Result<Arc<str>, SweepError>
    where
        F: FnOnce() -> Fut,
        Fut: std::future::Future<Output = Result<(String, Duration), SweepError>>,
    {
        loop {
            if cancel.is_cancelled() {
                return Err(ApiError::Cancelled.into());
            }
            let now = Instant::now();
            let mut completed = None;
            match self.claim_borrowed(key, now) {
                CacheClaim::Ready(url) => return Ok(url),
                CacheClaim::Busy {
                    mut changed,
                    retry_at,
                } => {
                    Self::wait_for_change(&mut changed, retry_at, cancel).await?;
                }
                CacheClaim::RetryAfter(retry_at) => {
                    Self::wait_until(retry_at, cancel).await?;
                }
                CacheClaim::Waiter(mut ready) => {
                    let outcome = Self::await_flight(&mut ready, cancel).await?;
                    completed = Self::completed_flight(outcome);
                }
                CacheClaim::Leader(guard) => {
                    return Self::resolve_leader(guard, now, cancel, discover).await;
                }
            }
            if let Some(result) = completed {
                return result;
            }
        }
    }

    async fn wait_for_change(
        changed: &mut watch::Receiver<()>,
        retry_at: Option<Instant>,
        cancel: &CancellationToken,
    ) -> Result<(), SweepError> {
        match retry_at {
            Some(retry_at) => {
                tokio::select! {
                    result = changed.changed() => result.map_err(|_| SweepError::Operation("endpoint cache closed"))?,
                    () = cancel.cancelled() => return Err(ApiError::Cancelled.into()),
                    () = tokio::time::sleep_until(retry_at) => {}
                }
            }
            None => {
                tokio::select! {
                    result = changed.changed() => result.map_err(|_| SweepError::Operation("endpoint cache closed"))?,
                    () = cancel.cancelled() => return Err(ApiError::Cancelled.into()),
                }
            }
        }
        Ok(())
    }

    async fn wait_until(retry_at: Instant, cancel: &CancellationToken) -> Result<(), SweepError> {
        tokio::select! {
            biased;
            () = cancel.cancelled() => Err(ApiError::Cancelled.into()),
            () = tokio::time::sleep_until(retry_at) => Ok(()),
        }
    }

    async fn await_flight(
        ready: &mut watch::Receiver<Option<DiscoveryOutcome>>,
        cancel: &CancellationToken,
    ) -> Result<Option<DiscoveryOutcome>, SweepError> {
        tokio::select! {
            result = ready.changed() => result.map_err(|_| SweepError::Operation("endpoint discovery flight closed"))?,
            () = cancel.cancelled() => return Err(ApiError::Cancelled.into()),
        }
        Ok(ready.borrow().clone())
    }

    fn completed_flight(outcome: Option<DiscoveryOutcome>) -> Option<Result<Arc<str>, SweepError>> {
        match outcome {
            Some(DiscoveryOutcome::Ready(lease)) if lease.expires > Instant::now() => {
                Some(Ok(lease.endpoint))
            }
            Some(DiscoveryOutcome::Failed(error)) => Some(Err(error.into_sweep_error())),
            _ => None,
        }
    }

    async fn resolve_leader<F, Fut>(
        mut guard: DiscoveryGuard<'_>,
        now: Instant,
        cancel: &CancellationToken,
        discover: F,
    ) -> Result<Arc<str>, SweepError>
    where
        F: FnOnce() -> Fut,
        Fut: Future<Output = Result<(String, Duration), SweepError>>,
    {
        let result = tokio::select! {
            biased;
            () = cancel.cancelled() => return Err(ApiError::Cancelled.into()),
            result = discover() => result,
        };
        let inner_result = result.and_then(|(url, ttl)| {
            let expires = now
                .checked_add(ttl)
                .ok_or(SweepError::Operation("endpoint lease expiry overflow"))?;
            if expires <= Instant::now() {
                return Err(SweepError::Operation("endpoint expired during discovery"));
            }
            Ok(Lease {
                endpoint: Arc::from(url),
                expires,
            })
        });
        guard.finish(match &inner_result {
            Ok(lease) => DiscoveryOutcome::Ready(lease.clone()),
            Err(error) => DiscoveryOutcome::Failed(DiscoveryFailure::capture(error)),
        });
        inner_result.map(|lease| lease.endpoint)
    }
}

#[cfg(test)]
mod tests;
