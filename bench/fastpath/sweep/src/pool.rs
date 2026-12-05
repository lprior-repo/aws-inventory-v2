//! Idle keep-alive connections, kept per host. A chain that finishes cleanly hands its
//! connection here, and the next chain to the same host takes it instead of paying for a TCP
//! and TLS handshake.

use fastpath::http::Conn;
use std::collections::HashMap;
use std::net::SocketAddr;
use std::sync::{Mutex, MutexGuard};
use std::time::{Duration, Instant};
use tokio::sync::{OwnedSemaphorePermit, Semaphore, TryAcquireError};

/// Idle connections kept for one host. The sweep has no per-host concurrency limit (only the
/// global `--max-connections`), so this is a fixed cap; the oldest idle connection goes first.
pub const MAX_IDLE_PER_HOST: usize = 32;

/// Longest a connection may sit idle before it is dropped. AWS closes idle keep-alive
/// connections after roughly 20 to 60 seconds, so this stays well inside that.
pub const MAX_IDLE: Duration = Duration::from_secs(15);
const DEFAULT_SOCKET_CAPACITY: usize = 1024;

/// The peer a connection is to. A TLS connection is validated against one server name, so
/// two chains share a connection only when both the address and the name match.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct HostKey {
    pub addr: SocketAddr,
    /// The TLS server name; `None` for plain HTTP.
    pub tls_name: Option<String>,
}

struct Idle {
    credited: CreditedConn,
    since: Instant,
}

/// A live socket and its global credit are inseparable.
pub struct CreditedConn {
    pub conn: Conn,
    pub(crate) permit: OwnedSemaphorePermit,
}

impl Drop for CreditedConn {
    fn drop(&mut self) {
        let _ = &self.permit;
    }
}

pub enum Checkout {
    Reuse(CreditedConn),
    Open(OwnedSemaphorePermit),
}

pub struct ConnPool {
    idle: Mutex<HashMap<HostKey, Vec<Idle>>>,
    per_host: usize,
    max_idle: Duration,
    slots: std::sync::Arc<Semaphore>,
}

impl Default for ConnPool {
    fn default() -> Self {
        Self::new(MAX_IDLE_PER_HOST, MAX_IDLE)
    }
}

impl ConnPool {
    pub fn new(per_host: usize, max_idle: Duration) -> Self {
        Self::with_capacity(per_host, max_idle, DEFAULT_SOCKET_CAPACITY)
    }

    pub fn with_capacity(per_host: usize, max_idle: Duration, capacity: usize) -> Self {
        Self {
            idle: Mutex::new(HashMap::new()),
            per_host,
            max_idle,
            slots: std::sync::Arc::new(Semaphore::new(capacity)),
        }
    }

    /// Takes the most recently returned idle connection to `key`.
    #[cfg(test)]
    fn take(&self, key: &HostKey, now: Instant) -> Option<CreditedConn> {
        let mut map = self.lock();
        self.purge(&mut map, now);
        Self::take_locked(&mut map, key)
    }

    /// Keeps a connection for the next chain to `key`. A connection that is not reusable is
    /// dropped, and so is the oldest idle one when the host is full.
    #[cfg(test)]
    fn put(&self, key: HostKey, conn: Conn, now: Instant) {
        let Ok(permit) = self.slots.clone().try_acquire_owned() else {
            return;
        };
        self.put_credited(key, CreditedConn { conn, permit }, now);
    }

    pub fn put_credited(&self, key: HostKey, mut credited: CreditedConn, now: Instant) {
        if self.per_host == 0 || !credited.conn.is_reusable() {
            return;
        }
        credited.conn.trim();
        let mut map = self.lock();
        self.purge(&mut map, now);
        let list = map.entry(key).or_default();
        if list.len() >= self.per_host {
            drop(list.remove(0));
        }
        list.push(Idle {
            credited,
            since: now,
        });
    }

    /// Checks out a matching idle socket first. Otherwise reserves one global socket slot;
    /// when only nonmatching idle sockets occupy the cap, evicts one to free a credit.
    pub fn checkout(
        &self,
        key: &HostKey,
        now: Instant,
        skip_idle: bool,
    ) -> Result<Checkout, &'static str> {
        if self.per_host == 0 {
            return self
                .slots
                .clone()
                .try_acquire_owned()
                .map(Checkout::Open)
                .map_err(|_| "ConnectionPoolExhausted");
        }
        let mut map = self.lock();
        self.purge(&mut map, now);
        loop {
            if !skip_idle {
                if let Some(pooled) = Self::take_locked(&mut map, key) {
                    return Ok(Checkout::Reuse(pooled));
                }
            }
            match self.slots.clone().try_acquire_owned() {
                Ok(permit) => return Ok(Checkout::Open(permit)),
                Err(TryAcquireError::Closed) => return Err("ConnectionPoolClosed"),
                Err(TryAcquireError::NoPermits) if Self::evict_one_locked(&mut map) => continue,
                Err(TryAcquireError::NoPermits) => return Err("ConnectionPoolExhausted"),
            }
        }
    }

    /// Idle connections held for `key`.
    pub fn idle(&self, key: &HostKey) -> usize {
        self.lock().get(key).map_or(0, Vec::len)
    }

    /// Drops every idle connection past the limit, whichever host it is for. Without this a
    /// host the sweep never uses again would keep its sockets open until the sweep ends.
    fn purge(&self, map: &mut HashMap<HostKey, Vec<Idle>>, now: Instant) {
        let max_idle = self.max_idle;
        map.retain(|_, list| {
            list.retain(|idle| now.saturating_duration_since(idle.since) <= max_idle);
            !list.is_empty()
        });
    }

    fn take_locked(map: &mut HashMap<HostKey, Vec<Idle>>, key: &HostKey) -> Option<CreditedConn> {
        let list = map.get_mut(key)?;
        let conn = list.pop().map(|idle| idle.credited);
        if list.is_empty() {
            map.remove(key);
        }
        conn
    }

    /// Evict one idle socket so a new chain can acquire its global socket credit. This is
    /// needed when every credit is currently held by idle connections.
    #[cfg(test)]
    fn evict_one(&self) -> bool {
        let mut map = self.lock();
        Self::evict_one_locked(&mut map)
    }

    fn evict_one_locked(map: &mut HashMap<HostKey, Vec<Idle>>) -> bool {
        let Some(key) = map.keys().next().cloned() else {
            return false;
        };
        let list = map.get_mut(&key).expect("key from map");
        let removed = list.pop().is_some();
        if list.is_empty() {
            map.remove(&key);
        }
        removed
    }

    /// The map holds no state a panic could leave half-written, so a poisoned lock is used as is.
    fn lock(&self) -> MutexGuard<'_, HashMap<HostKey, Vec<Idle>>> {
        self.idle
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use tokio::io::{AsyncReadExt, AsyncWriteExt};
    use tokio::net::TcpListener;

    /// A listener that accepts forever and keeps every accepted socket open. Requests are
    /// answered with `response` when one is given, else not at all.
    async fn listener(response: Option<&'static str>) -> (SocketAddr, tokio::task::JoinHandle<()>) {
        let listener = TcpListener::bind("127.0.0.1:0").await.expect("bind");
        let addr = listener.local_addr().expect("addr");
        let task = tokio::spawn(async move {
            let mut held = Vec::new();
            while let Ok((mut sock, _)) = listener.accept().await {
                if let Some(response) = response {
                    let mut buf = [0_u8; 1024];
                    if sock.read(&mut buf).await.unwrap_or(0) > 0 {
                        let _ = sock.write_all(response.as_bytes()).await;
                    }
                }
                held.push(sock);
            }
        });
        (addr, task)
    }

    fn key(addr: SocketAddr) -> HostKey {
        HostKey {
            addr,
            tls_name: None,
        }
    }

    async fn conn(addr: SocketAddr) -> Conn {
        Conn::connect(addr, Duration::from_secs(5))
            .await
            .expect("connect")
    }

    #[tokio::test]
    async fn a_returned_connection_is_taken_back_and_then_gone() {
        let (addr, server) = listener(None).await;
        let pool = ConnPool::default();
        let now = Instant::now();
        pool.put(key(addr), conn(addr).await, now);
        assert_eq!(pool.idle(&key(addr)), 1);
        assert!(pool.take(&key(addr), now).is_some());
        assert!(pool.take(&key(addr), now).is_none());
        assert_eq!(pool.idle(&key(addr)), 0);
        server.abort();
    }

    #[tokio::test]
    async fn a_connection_is_kept_only_for_its_own_host_and_tls_name() {
        let (addr, server) = listener(None).await;
        let pool = ConnPool::default();
        let now = Instant::now();
        pool.put(key(addr), conn(addr).await, now);
        let other_name = HostKey {
            addr,
            tls_name: Some("ec2.us-east-1.amazonaws.com".into()),
        };
        assert!(pool.take(&other_name, now).is_none());
        assert!(pool.take(&key(addr), now).is_some());
        server.abort();
    }

    #[tokio::test]
    async fn a_host_keeps_at_most_its_cap() {
        let (addr, server) = listener(None).await;
        let pool = ConnPool::new(2, MAX_IDLE);
        let now = Instant::now();
        for _ in 0..3 {
            pool.put(key(addr), conn(addr).await, now);
        }
        assert_eq!(pool.idle(&key(addr)), 2);
        assert!(pool.take(&key(addr), now).is_some());
        assert!(pool.take(&key(addr), now).is_some());
        assert!(pool.take(&key(addr), now).is_none());
        server.abort();
    }

    #[tokio::test]
    async fn a_connection_idle_too_long_is_dropped_and_never_handed_out() {
        let (addr, server) = listener(None).await;
        let pool = ConnPool::new(MAX_IDLE_PER_HOST, Duration::from_secs(15));
        let start = Instant::now();
        pool.put(key(addr), conn(addr).await, start);
        let past = start + Duration::from_secs(16);
        assert!(pool.take(&key(addr), past).is_none());
        assert_eq!(pool.idle(&key(addr)), 0);
        pool.put(key(addr), conn(addr).await, start);
        let within = start + Duration::from_secs(14);
        assert!(pool.take(&key(addr), within).is_some());
        server.abort();
    }

    #[tokio::test]
    async fn a_connection_idle_too_long_is_dropped_even_for_a_host_nobody_takes_from_again() {
        let (addr, server) = listener(None).await;
        let pool = ConnPool::new(MAX_IDLE_PER_HOST, Duration::from_secs(15));
        let start = Instant::now();
        pool.put(key(addr), conn(addr).await, start);
        let other = HostKey {
            addr,
            tls_name: Some("other.example".into()),
        };
        // A later return to a different host drops the first host's stale connection.
        pool.put(
            other.clone(),
            conn(addr).await,
            start + Duration::from_secs(20),
        );
        assert_eq!(pool.idle(&key(addr)), 0);
        assert_eq!(pool.idle(&other), 1);
        server.abort();
    }

    #[tokio::test]
    async fn a_response_that_says_connection_close_is_not_kept() {
        let (addr, server) = listener(Some(
            "HTTP/1.1 200 OK\r\nConnection: close\r\nContent-Length: 0\r\n\r\n",
        ))
        .await;
        let pool = ConnPool::default();
        let now = Instant::now();
        let mut closing = conn(addr).await;
        closing
            .wbuf
            .extend_from_slice(b"GET / HTTP/1.1\r\nHost: x\r\n\r\n");
        let (status, _) = closing.roundtrip().await.expect("exchange");
        assert_eq!(status, 200);
        assert!(!closing.is_reusable());
        pool.put(key(addr), closing, now);
        assert_eq!(pool.idle(&key(addr)), 0);
        server.abort();
    }

    #[tokio::test]
    async fn global_socket_credits_cover_idle_connections_and_evict_for_liveness() {
        let pool = ConnPool::new(32, MAX_IDLE);
        let credits = std::sync::Arc::new(tokio::sync::Semaphore::new(2));
        let (first, first_server) = listener(None).await;
        let (second, second_server) = listener(None).await;
        let now = Instant::now();
        pool.put_credited(
            key(first),
            CreditedConn {
                conn: conn(first).await,
                permit: credits.clone().acquire_owned().await.expect("credit"),
            },
            now,
        );
        pool.put_credited(
            key(second),
            CreditedConn {
                conn: conn(second).await,
                permit: credits.clone().acquire_owned().await.expect("credit"),
            },
            now,
        );
        assert_eq!(credits.available_permits(), 0);
        assert!(pool.evict_one());
        assert_eq!(credits.available_permits(), 1);
        assert_eq!(pool.idle(&key(first)) + pool.idle(&key(second)), 1);
        first_server.abort();
        second_server.abort();
    }

    #[tokio::test]
    async fn a_cap_one_pool_reuses_matching_idle_before_reserving() {
        let pool = ConnPool::with_capacity(32, MAX_IDLE, 1);
        let (addr, server) = listener(None).await;
        let now = Instant::now();
        let permit = match pool.checkout(&key(addr), now, false).expect("slot") {
            Checkout::Open(permit) => permit,
            Checkout::Reuse(_) => panic!("unexpected idle connection"),
        };
        pool.put_credited(
            key(addr),
            CreditedConn {
                conn: conn(addr).await,
                permit,
            },
            now,
        );
        assert!(matches!(
            pool.checkout(&key(addr), now, false),
            Ok(Checkout::Reuse(_))
        ));
        server.abort();
    }

    #[tokio::test]
    async fn a_zero_cap_keeps_nothing() {
        let (addr, server) = listener(None).await;
        let pool = ConnPool::new(0, MAX_IDLE);
        pool.put(key(addr), conn(addr).await, Instant::now());
        assert_eq!(pool.idle(&key(addr)), 0);
        server.abort();
    }
}
