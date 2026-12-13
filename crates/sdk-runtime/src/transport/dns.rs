use std::collections::HashMap;
use std::future::{Future, poll_fn};
use std::io;
use std::net::SocketAddr;
use std::pin::Pin;
use std::sync::{Arc, Mutex, Weak};
use std::task::Poll;

use hyper_util::client::legacy::connect::dns::Name;
use tokio::sync::OnceCell;
use tower_service::Service;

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

/// Shares only lookups that are currently in flight. The weak entries mean a
/// canceled set of waiters cannot leave cached addresses or errors behind.
pub(super) struct SharedResolver<R> {
    inner: R,
    flights: Arc<Mutex<HashMap<Name, Weak<Flight>>>>,
}

impl<R: Clone> Clone for SharedResolver<R> {
    fn clone(&self) -> Self {
        Self {
            inner: self.inner.clone(),
            flights: Arc::clone(&self.flights),
        }
    }
}

impl<R> SharedResolver<R> {
    pub(super) fn new(inner: R) -> Self {
        Self {
            inner,
            flights: Arc::new(Mutex::new(HashMap::new())),
        }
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
        let inner = self.inner.clone();
        let flights = Arc::clone(&self.flights);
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
                    flights: Arc::downgrade(&self.flights),
                    name: name.clone(),
                });
                flights.insert(name.clone(), Arc::downgrade(&flight));
                flight
            }
        };
        let flight_weak = Arc::downgrade(&flight);

        Box::pin(async move {
            super::deadline::enter(super::deadline::Phase::Dns);
            let recovery_at = &flight.recovery_at;
            let result = flight
                .result
                .get_or_init(|| async move {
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

                    // Remove the weak map entry before publishing completion.
                    // This keeps successes and failures from becoming a cache,
                    // even if the caller is canceled immediately afterward.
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
