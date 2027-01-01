use std::collections::HashMap;
use std::future::{Future, poll_fn};
use std::io;
use std::net::SocketAddr;
use std::pin::Pin;
use std::sync::{Arc, Mutex, Weak};
use std::task::Poll;
use std::time::Duration;

use futures_util::StreamExt;
use hashlink::LinkedHashMap;
use hyper_util::client::legacy::connect::dns::Name;
use tokio::sync::{OnceCell, Semaphore};
use tokio::time::Instant;
use tower_service::Service;

const CACHE_TTL: Duration = Duration::from_secs(60);
const MAX_NAMES: usize = 65_536;
const LOOKUPS_IN_FLIGHT: usize = 64;
const PREFETCH_IN_FLIGHT: usize = LOOKUPS_IN_FLIGHT / 4;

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
        let mut inner_flights = flights
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        if inner_flights
            .get(&self.name)
            .is_some_and(|current| std::ptr::eq(current.as_ptr(), self))
        {
            inner_flights.remove(&self.name);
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
    cache: Arc<Mutex<LinkedHashMap<Name, Cached>>>,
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
            cache: Arc::default(),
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
                .for_each_concurrent(PREFETCH_IN_FLIGHT, move |name| {
                    let mut resolver_copy = resolver.clone();
                    async move {
                        report_prefetch(resolver_copy.call(name).await);
                    }
                })
                .await;
        })
    }
}

fn report_prefetch(result: io::Result<SharedAddrs>) {
    if let Err(error) = result {
        tracing::debug!(target: "inventory_sched", kind = "dns_prefetch_failed", error_kind = ?error.kind());
    }
}

fn cache_success(cache: &Mutex<LinkedHashMap<Name, Cached>>, name: Name, addrs: Arc<[SocketAddr]>) {
    let mut inner_cache = cache
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner());
    let now = Instant::now();
    let Some(expires) = now.checked_add(CACHE_TTL) else {
        return;
    };
    inner_cache.insert(name, Cached { addrs, expires });
    if inner_cache.len() > MAX_NAMES
        || inner_cache
            .front()
            .is_some_and(|(_, entry)| entry.expires <= now)
    {
        inner_cache.pop_front();
    }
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
        if name.as_str().ends_with(".localhost") {
            let addrs: Arc<[SocketAddr]> = Arc::new([
                SocketAddr::from((std::net::Ipv6Addr::LOCALHOST, 0)),
                SocketAddr::from((std::net::Ipv4Addr::LOCALHOST, 0)),
            ]);
            return Box::pin(async move {
                super::deadline::dns_result(Duration::ZERO, true);
                super::deadline::enter(super::deadline::Phase::Tcp);
                Ok(SharedAddrs { addrs, index: 0 })
            });
        }
        let flight = {
            let cache = self
                .cache
                .lock()
                .unwrap_or_else(|poisoned| poisoned.into_inner());
            if let Some(entry) = cache.get(&name)
                && entry.expires > Instant::now()
            {
                let addrs = Arc::clone(&entry.addrs);
                drop(cache);
                return Box::pin(async move {
                    super::deadline::dns_result(Duration::ZERO, true);
                    super::deadline::enter(super::deadline::Phase::Tcp);
                    Ok(SharedAddrs { addrs, index: 0 })
                });
            }
            let mut flights = self
                .flights
                .lock()
                .unwrap_or_else(|poisoned| poisoned.into_inner());
            drop(cache);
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
        let inner = self.inner.clone();
        let flights = Arc::clone(&self.flights);
        let cache = Arc::clone(&self.cache);
        let lookups = Arc::clone(&self.lookups);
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
                    let inner_resolved = match resolved {
                        Err(error) if crate::error::is_name_resolution_error(&error) => {
                            super::deadline::before_confirmation(name.as_str(), recovery_at).await;
                            lookup(&mut resolver, &name).await
                        }
                        result => result,
                    };
                    let result = inner_resolved.map_err(|error| SharedError {
                        kind: error.kind(),
                        message: error.to_string(),
                        raw_os_error: error.raw_os_error(),
                    });
                    let elapsed = Instant::now().saturating_duration_since(started);
                    timed_flight.elapsed.get_or_init(|| elapsed);

                    if let Ok(addrs) = &result {
                        cache_success(&cache, name, Arc::clone(addrs));
                    }
                    let mut inner_flights = flights
                        .lock()
                        .unwrap_or_else(|poisoned| poisoned.into_inner());
                    if inner_flights
                        .get(&timed_flight.name)
                        .is_some_and(|current| {
                            std::ptr::eq(current.as_ptr(), Arc::as_ptr(&timed_flight))
                        })
                    {
                        inner_flights.remove(&timed_flight.name);
                    }
                    result
                })
                .await;

            let elapsed = flight.elapsed.get().copied().unwrap_or(Duration::ZERO);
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

#[cfg(feature = "test-dns-confirmation")]
mod confirmation_fixture;
#[cfg(test)]
mod tests;
#[cfg(feature = "test-dns-confirmation")]
pub(crate) use confirmation_fixture::confirmed_absent_api_error;

#[cfg(test)]
mod invariant_tests;
