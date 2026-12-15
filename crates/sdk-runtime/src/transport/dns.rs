use std::collections::HashMap;
use std::future::{Future, poll_fn};
use std::io;
use std::net::SocketAddr;
use std::pin::Pin;
use std::sync::{Arc, Mutex, Weak};
use std::task::Poll;
use std::time::Duration;

use futures_util::StreamExt;
use hyper_util::client::legacy::connect::dns::Name;
use tokio::sync::{OnceCell, Semaphore};
use tokio::time::Instant;
use tower_service::Service;

const CACHE_TTL: Duration = Duration::from_secs(60);
const MAX_NAMES: usize = 65_536;
const LOOKUPS_IN_FLIGHT: usize = 64;

#[derive(Debug)]
struct SharedError {
    kind: io::ErrorKind,
    message: String,
    raw_os_error: Option<i32>,
}

type SharedResult = Result<Arc<[SocketAddr]>, SharedError>;

struct Flight {
    result: OnceCell<SharedResult>,
    recovery_at: std::sync::OnceLock<tokio::time::Instant>,
    elapsed: std::sync::OnceLock<Duration>,
    flights: Weak<Mutex<HashMap<Name, Weak<Flight>>>>,
    name: Name,
}

impl Drop for Flight {
    fn drop(&mut self) {
        if self.result.initialized() {
            return;
        }
        let Some(flights) = self.flights.upgrade() else {
            return;
        };
        let mut flights = flights
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        if flights
            .get(&self.name)
            .is_some_and(|current| std::ptr::eq(current.as_ptr(), self))
        {
            flights.remove(&self.name);
        }
    }
}

#[derive(Debug)]
pub(super) struct SharedAddrs {
    addrs: Arc<[SocketAddr]>,
    index: usize,
}

impl Iterator for SharedAddrs {
    type Item = SocketAddr;

    fn next(&mut self) -> Option<Self::Item> {
        let address = self.addrs.get(self.index).copied()?;
        self.index = self.index.checked_add(1)?;
        Some(address)
    }
}

struct Cached {
    addrs: Arc<[SocketAddr]>,
    expires: Instant,
}

pub(super) struct SharedResolver<R> {
    inner: R,
    flights: Arc<Mutex<HashMap<Name, Weak<Flight>>>>,
    cache: Arc<Mutex<HashMap<Name, Cached>>>,
    lookups: Arc<Semaphore>,
}

impl<R: Clone> Clone for SharedResolver<R> {
    fn clone(&self) -> Self {
        Self {
            inner: self.inner.clone(),
            flights: Arc::clone(&self.flights),
            cache: Arc::clone(&self.cache),
            lookups: Arc::clone(&self.lookups),
        }
    }
}

impl<R> SharedResolver<R> {
    pub(super) fn new(inner: R) -> Self {
        Self {
            inner,
            flights: Arc::new(Mutex::new(HashMap::new())),
            cache: Arc::new(Mutex::new(HashMap::new())),
            lookups: Arc::new(Semaphore::new(LOOKUPS_IN_FLIGHT)),
        }
    }

    pub(super) fn prefetch<I>(&self, names: I) -> tokio::task::JoinHandle<()>
    where
        I: IntoIterator<Item = Name> + Send + 'static,
        I::IntoIter: Send,
        R: Service<Name, Error = io::Error> + Clone + Send + 'static,
        R::Future: Send + 'static,
        R::Response: IntoIterator<Item = SocketAddr> + Send + 'static,
    {
        let resolver = self.clone();
        tokio::spawn(async move {
            futures_util::stream::iter(names)
                .for_each_concurrent(LOOKUPS_IN_FLIGHT, move |name| {
                    let mut resolver = resolver.clone();
                    async move {
                        if let Err(error) = resolver.call(name).await {
                            tracing::debug!(target: "inventory_sched", kind = "dns_prefetch_failed",
                                error_kind = ?error.kind());
                        }
                    }
                })
                .await;
        })
    }
}

fn cache_success(
    cache: &Mutex<HashMap<Name, Cached>>,
    name: Name,
    addrs: Arc<[SocketAddr]>,
) {
    let now = Instant::now();
    let Some(expires) = now.checked_add(CACHE_TTL) else {
        return;
    };
    let mut cache = cache
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner());
    cache.retain(|_, entry| entry.expires > now);
    if cache.len() >= MAX_NAMES
        && !cache.contains_key(&name)
        && let Some(oldest) = cache
            .iter()
            .min_by_key(|(_, entry)| entry.expires)
            .map(|(name, _)| name.clone())
    {
        cache.remove(&oldest);
    }
    cache.insert(name, Cached { addrs, expires });
}

async fn lookup<R>(resolver: &mut R, name: &Name) -> io::Result<Arc<[SocketAddr]>>
where
    R: Service<Name, Error = io::Error>,
    R::Response: IntoIterator<Item = SocketAddr>,
{
    poll_fn(|cx| resolver.poll_ready(cx)).await?;
    let addrs = resolver.call(name.clone()).await?;
    Ok(addrs.into_iter().collect::<Vec<_>>().into())
}

impl<R> Service<Name> for SharedResolver<R>
where
    R: Service<Name, Error = io::Error> + Clone + Send + 'static,
    R::Future: Send + 'static,
    R::Response: IntoIterator<Item = SocketAddr> + Send + 'static,
{
    type Response = SharedAddrs;
    type Error = io::Error;
    type Future = Pin<Box<dyn Future<Output = io::Result<Self::Response>> + Send>>;

    fn poll_ready(
        &mut self,
        _context: &mut std::task::Context<'_>,
    ) -> Poll<Result<(), Self::Error>> {
        Poll::Ready(Ok(()))
    }

    fn call(&mut self, name: Name) -> Self::Future {
        let cached = {
            let mut cache = self
                .cache
                .lock()
                .unwrap_or_else(|poisoned| poisoned.into_inner());
            match cache.get(&name) {
                Some(entry) if entry.expires > Instant::now() => Some(Arc::clone(&entry.addrs)),
                Some(_) => {
                    cache.remove(&name);
                    None
                }
                None => None,
            }
        };
        if let Some(addrs) = cached {
            return Box::pin(async move {
                super::deadline::dns_result(Duration::ZERO, true);
                super::deadline::enter(super::deadline::Phase::Tcp);
                Ok(SharedAddrs { addrs, index: 0 })
            });
        }
        let inner = self.inner.clone();
        let flights = Arc::clone(&self.flights);
        let cache = Arc::clone(&self.cache);
        let lookups = Arc::clone(&self.lookups);
        let flight = {
            let mut flights = flights
                .lock()
                .unwrap_or_else(|poisoned| poisoned.into_inner());
            if let Some(flight) = flights.get(&name).and_then(Weak::upgrade) {
                flight
            } else {
                let flight = Arc::new(Flight {
                    result: OnceCell::new(),
                    recovery_at: std::sync::OnceLock::new(),
                    elapsed: std::sync::OnceLock::new(),
                    flights: Arc::downgrade(&self.flights),
                    name: name.clone(),
                });
                flights.insert(name.clone(), Arc::downgrade(&flight));
                flight
            }
        };
        let flight_weak = Arc::downgrade(&flight);
        let timed_flight = Arc::clone(&flight);

        Box::pin(async move {
            let recovery_at = &flight.recovery_at;
            let result = flight
                .result
                .get_or_init(|| async move {
                    let _permit = lookups.acquire().await.map_err(|error| SharedError {
                        kind: io::ErrorKind::Other,
                        message: error.to_string(),
                        raw_os_error: None,
                    })?;
                    super::deadline::enter(super::deadline::Phase::Dns);
                    let started = Instant::now();
                    let mut resolver = inner;
                    let resolved = lookup(&mut resolver, &name).await;
                    // A single negative OS lookup can suppress every remaining
                    // scope for this endpoint. Confirm it within the original
                    // shared flight and setup deadline. A transient second
                    // failure must not be reported as an absent endpoint.
                    let resolved = match resolved {
                        Err(error) if crate::error::is_name_resolution_error(&error) => {
                            super::deadline::before_confirmation(name.as_str(), recovery_at).await;
                            lookup(&mut resolver, &name).await
                        }
                        result => result,
                    };
                    let result = resolved.map_err(|error| SharedError {
                        kind: error.kind(),
                        message: error.to_string(),
                        raw_os_error: error.raw_os_error(),
                    });
                    let elapsed = Instant::now().saturating_duration_since(started);
                    timed_flight.elapsed.get_or_init(|| elapsed);

                    if let Ok(addrs) = &result {
                        cache_success(&cache, name.clone(), Arc::clone(addrs));
                    }
                    let mut flights = flights
                        .lock()
                        .unwrap_or_else(|poisoned| poisoned.into_inner());
                    if flights
                        .get(&name)
                        .is_some_and(|current| current.ptr_eq(&flight_weak))
                    {
                        flights.remove(&name);
                    }
                    result
                })
                .await;

            let elapsed = flight
                .elapsed
                .get()
                .copied()
                .unwrap_or(Duration::ZERO);
            super::deadline::dns_result(elapsed, false);
            super::deadline::enter(super::deadline::Phase::Tcp);
            match result {
                Ok(addrs) => Ok(SharedAddrs {
                    addrs: Arc::clone(addrs),
                    index: 0,
                }),
                Err(error) => Err(match error.raw_os_error {
                    Some(code) => io::Error::from_raw_os_error(code),
                    None => io::Error::new(error.kind, error.message.clone()),
                }),
            }
        })
    }
}

#[cfg(test)]
mod tests;
