//! Bounded host pools sharing one socket budget. A full socket budget retires
//! only pools without any live request lease. This releases idle connections
//! without waiting for their normal reuse timeout or interrupting HTTP/2 work.

use super::{Config, Counters, HttpPool, TransportError, bounded::Bounded, connector::Connector};
use bytes::Bytes;
use http::{
    Request, Uri,
    uri::{Authority, Scheme},
};
use http_body_util::Full;
use hyper::body::Incoming;
use hyper_util::{
    client::legacy::Client as Pool,
    rt::{TokioExecutor, TokioTimer},
};
use std::{
    collections::HashMap,
    sync::{Arc, Mutex, MutexGuard, PoisonError},
    time::Duration,
};
use tokio::sync::Notify;

/// Independent of sockets: requests waiting for the socket budget also own a
/// pool lease. Bound metadata even for arbitrary caller-supplied authorities.
const MAX_POOL_HOSTS: usize = 16_384;

#[derive(Clone, PartialEq, Eq, Hash)]
struct Key {
    scheme: Scheme,
    authority: Authority,
}

struct Entry {
    pool: Arc<HttpPool>,
    touched: u64,
}

#[derive(Default)]
struct State {
    entries: HashMap<Key, Entry>,
    clock: u64,
}

type Https = Bounded<hyper_rustls::HttpsConnector<Connector>>;

pub(super) struct Pools {
    state: Mutex<State>,
    connector: Https,
    idle_timeout: Duration,
    idle_per_host: usize,
    counters: Arc<Counters>,
    pub(super) changed: Notify,
}

impl Pools {
    pub(super) fn new(
        config: &Config,
        counters: Arc<Counters>,
    ) -> Result<Arc<Self>, TransportError> {
        let connector = Connector::new(config.max_connections, Arc::clone(&counters))
            .map_err(|error| TransportError::Io(Box::new(error)))?;
        let tls = super::trust::load(config)?;
        Ok(Arc::new_cyclic(|weak| {
            let connector = connector.with_pools(weak.clone());
            let https = hyper_rustls::HttpsConnectorBuilder::new()
                .with_tls_config(tls)
                .https_or_http()
                .enable_http1()
                .enable_http2()
                .wrap_connector(connector);
            Self {
                state: Mutex::new(State::default()),
                connector: Bounded::new(https, config.connect_timeout, Arc::clone(&counters)),
                idle_timeout: config.idle_timeout,
                idle_per_host: config.pool_idle_per_host,
                counters,
                changed: Notify::new(),
            }
        }))
    }

    pub(super) fn checkout(self: &Arc<Self>, uri: &Uri) -> Result<Lease, TransportError> {
        let key = Key {
            scheme: uri
                .scheme()
                .cloned()
                .ok_or(TransportError::InvalidRequest("URI scheme"))?,
            authority: uri
                .authority()
                .cloned()
                .ok_or(TransportError::InvalidRequest("URI authority"))?,
        };
        let mut state = self.state();
        state.clock = state.clock.saturating_add(1);
        let touched = state.clock;
        if let Some(entry) = state.entries.get_mut(&key) {
            entry.touched = touched;
            return Ok(Lease {
                pool: Some(Arc::clone(&entry.pool)),
                pools: Arc::clone(self),
            });
        }
        // Metadata eviction and pressure eviction use the same no-live-request
        // proof. Never discard a pool that is connecting, reading or streaming.
        let retired = if state.entries.len() >= MAX_POOL_HOSTS {
            Some(
                retire(&mut state)
                    .ok_or(TransportError::InvalidRequest("host pool metadata limit"))?,
            )
        } else {
            None
        };
        let pool = Arc::new(
            Pool::builder(TokioExecutor::new())
                .pool_timer(TokioTimer::new())
                .pool_idle_timeout(self.idle_timeout)
                .pool_max_idle_per_host(self.idle_per_host)
                .http1_max_buf_size(64 * 1024)
                // Inventory requests are idempotent reads; retry once when a
                // reused socket is discovered stale during request dispatch.
                .retry_canceled_requests(true)
                .build(self.connector.clone()),
        );
        state.entries.insert(
            key,
            Entry {
                pool: Arc::clone(&pool),
                touched,
            },
        );
        drop(state);
        if retired.is_some() {
            self.counters.idle_pool_evicted();
        }
        drop(retired);
        Ok(Lease {
            pool: Some(pool),
            pools: Arc::clone(self),
        })
    }

    /// A checked-out pool has at least two strong references: its table entry
    /// and request lease. This test is made under the checkout mutex, so no new
    /// lease can race between the idle check and removal. Drop outside the lock.
    pub(super) fn retire_idle(&self) -> bool {
        let retired = retire(&mut self.state());
        let removed = retired.is_some();
        if removed {
            self.counters.idle_pool_evicted();
        }
        drop(retired);
        removed
    }

    fn state(&self) -> MutexGuard<'_, State> {
        self.state.lock().unwrap_or_else(PoisonError::into_inner)
    }
}

fn retire(state: &mut State) -> Option<Arc<HttpPool>> {
    let key = state
        .entries
        .iter()
        .filter(|(_, entry)| Arc::strong_count(&entry.pool) == 1)
        .min_by_key(|(_, entry)| entry.touched)
        .map(|(key, _)| key.clone())?;
    state.entries.remove(&key).map(|entry| entry.pool)
}

pub(super) struct Lease {
    pool: Option<Arc<HttpPool>>,
    pools: Arc<Pools>,
}

impl Lease {
    pub(super) async fn request(
        &self,
        request: Request<Full<Bytes>>,
    ) -> Result<http::Response<Incoming>, TransportError> {
        let pool = self
            .pool
            .as_ref()
            .ok_or(TransportError::InvalidRequest("released host pool"))?;
        pool.request(request)
            .await
            .map_err(|error| super::error::classify(Box::new(error)))
    }
}

impl Drop for Lease {
    fn drop(&mut self) {
        // Release the request reference before waking competing connectors.
        // This also runs on timeout, cancellation, decode error and unwind.
        drop(self.pool.take());
        self.pools.changed.notify_waiters();
    }
}
