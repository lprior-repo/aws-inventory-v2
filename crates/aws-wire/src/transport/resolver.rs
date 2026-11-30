use super::error::TransportError;
use hickory_resolver::{Hosts, TokioResolver, lookup_ip::LookupIpIntoIter};

use hyper_util::client::legacy::connect::dns::Name;
use std::{
    collections::{HashSet, VecDeque},
    io,
    net::{IpAddr, SocketAddr},
    pin::Pin,
    sync::{Arc, Mutex},
    task::{Context, Poll},
};
use tokio::sync::Semaphore;
use tower_service::Service;

type Addresses = std::iter::Map<LookupIpIntoIter, fn(IpAddr) -> SocketAddr>;
type Resolving = Pin<Box<dyn Future<Output = io::Result<Addresses>> + Send>>;
const MAX_CONCURRENT_LOOKUPS: usize = 32;
const MAX_CACHED_NEGATIVE_HOSTS: usize = 4096;

#[derive(Default)]
struct NegativeCache {
    hosts: HashSet<String>,
    insertion_order: VecDeque<String>,
}

impl NegativeCache {
    fn contains(&self, hostname: &str) -> bool {
        self.hosts.contains(hostname)
    }

    fn insert(&mut self, hostname: &str) {
        if self.hosts.contains(hostname) {
            return;
        }
        if self.hosts.len() == MAX_CACHED_NEGATIVE_HOSTS {
            if let Some(oldest) = self.insertion_order.pop_front() {
                self.hosts.remove(&oldest);
            }
        }
        let owned = hostname.to_owned();
        self.hosts.insert(owned.clone());
        self.insertion_order.push_back(owned);
    }
}

#[derive(Clone)]
pub(super) struct Resolver {
    inner: TokioResolver,
    slots: Arc<Semaphore>,
    negative_cache: Arc<Mutex<NegativeCache>>,
}

impl Resolver {
    pub(super) fn new() -> io::Result<Self> {
        let hosts = Hosts::from_system()?;
        let mut inner = TokioResolver::builder_tokio()
            .map_err(io::Error::other)?
            .build()
            .map_err(io::Error::other)?;
        inner.set_hosts(Arc::new(hosts));
        Ok(Self {
            inner,
            slots: Arc::new(Semaphore::new(MAX_CONCURRENT_LOOKUPS)),
            negative_cache: Arc::new(Mutex::new(NegativeCache::default())),
        })
    }
}

impl Service<Name> for Resolver {
    type Response = Addresses;
    type Error = io::Error;
    type Future = Resolving;

    fn poll_ready(&mut self, _: &mut Context<'_>) -> Poll<io::Result<()>> {
        Poll::Ready(Ok(()))
    }

    fn call(&mut self, name: Name) -> Self::Future {
        Box::pin(resolve(
            name,
            self.inner.clone(),
            Arc::clone(&self.slots),
            Arc::clone(&self.negative_cache),
        ))
    }
}

async fn resolve(
    name: Name,
    resolver: TokioResolver,
    slots: Arc<Semaphore>,
    negative_cache: Arc<Mutex<NegativeCache>>,
) -> io::Result<Addresses> {
    if is_cached(&negative_cache, name.as_str())? {
        return Err(name_resolution_error());
    }
    let _permit = slots.acquire().await.map_err(io::Error::other)?;
    let addresses = match resolver.lookup_ip(name.as_str()).await {
        Ok(addresses) => addresses,
        Err(error) if error.is_nx_domain() => {
            cache_negative(&negative_cache, name.as_str())?;
            return Err(name_resolution_error());
        }
        Err(error) => {
            return Err(io::Error::other(TransportError::Resolver(Box::new(error))));
        }
    };
    if addresses.iter().next().is_none() {
        cache_negative(&negative_cache, name.as_str())?;
        return Err(name_resolution_error());
    }
    let address: fn(IpAddr) -> SocketAddr = socket_address;
    Ok(addresses.into_iter().map(address))
}

fn is_cached(cache: &Mutex<NegativeCache>, hostname: &str) -> io::Result<bool> {
    cache
        .lock()
        .map(|cache| cache.contains(hostname))
        .map_err(|_| cache_lock_error())
}

fn cache_negative(cache: &Mutex<NegativeCache>, hostname: &str) -> io::Result<()> {
    cache
        .lock()
        .map(|mut cache| {
            cache.insert(hostname);
        })
        .map_err(|_| cache_lock_error())
}

fn name_resolution_error() -> io::Error {
    io::Error::new(io::ErrorKind::NotFound, TransportError::NameResolution)
}

fn cache_lock_error() -> io::Error {
    io::Error::other(TransportError::Resolver(Box::new(io::Error::other(
        "negative DNS cache lock poisoned",
    ))))
}

fn socket_address(address: IpAddr) -> SocketAddr {
    SocketAddr::new(address, 0)
}

#[cfg(test)]
#[path = "resolver_tests.rs"]
mod tests;
