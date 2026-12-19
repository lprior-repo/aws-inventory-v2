use super::*;
use std::hash::{BuildHasher, RandomState};
use std::sync::atomic::AtomicUsize;

pub(super) struct ConnectionState {
    pub(super) closing: AtomicBool,
    pub(super) protocol: AtomicU64,
    pub(super) read_waker: Mutex<Option<Waker>>,
    pub(super) pool: Option<Arc<PoolGeneration>>,
}

impl ConnectionState {
    #[cfg(test)]
    pub(super) fn new() -> Self {
        Self::in_pool(None)
    }

    pub(super) fn in_pool(pool: Option<Arc<PoolGeneration>>) -> Self {
        Self {
            closing: AtomicBool::new(false),
            protocol: AtomicU64::new(0),
            read_waker: Mutex::new(None),
            pool,
        }
    }

    pub(super) fn request_close(&self) {
        self.closing.store(true, Ordering::Release);
        let waker = match self.read_waker.lock() {
            Ok(mut waker) => waker.take(),
            Err(poisoned) => poisoned.into_inner().take(),
        };
        if let Some(waker) = waker {
            waker.wake();
        }
    }

    pub(super) fn is_http1(&self) -> bool {
        self.protocol.load(Ordering::Acquire) == 1
    }
}

#[derive(Clone)]
pub(super) struct ConnectionMarker {
    shard: usize,
    pub(super) lifecycle: Weak<ConnectionState>,
    pub(super) idle: Weak<IdleRegistry>,
}

impl ConnectionMarker {
    pub(super) fn report(&self, h2: bool) {
        let Some(idle) = self.idle.upgrade() else {
            return;
        };
        let Some(connection) = self.lifecycle.upgrade() else {
            return;
        };
        let registry = lock(idle.shard(self.shard));
        if !connection.closing.load(Ordering::Acquire)
            && !connection.pool.as_ref().is_some_and(|pool| pool.retired())
        {
            connection
                .protocol
                .store(if h2 { 2 } else { 1 }, Ordering::Release);
        }
        drop(registry);
    }
}

pub(super) struct PoolGeneration {
    pub(super) origin: Arc<str>,
    pub(super) retired: AtomicBool,
}

impl PoolGeneration {
    pub(super) fn new(origin: Box<str>) -> Self {
        Self {
            origin: origin.into(),
            retired: AtomicBool::new(false),
        }
    }

    pub(super) fn retired(&self) -> bool {
        self.retired.load(Ordering::Acquire)
    }

    pub(super) fn retire(&self) {
        self.retired.store(true, Ordering::Release);
    }
}

pub(super) struct OriginClient {
    pub(super) client: HyperClient,
    pub(super) pool: Arc<PoolGeneration>,
}

type Eviction = (Arc<ConnectionState>, Option<OriginClient>);

#[derive(Default)]
pub(super) struct IdleRegistryState {
    pub(super) origins: HashMap<Box<str>, usize>,
    pub(super) origin_states: Vec<OriginRegistryState>,
    pub(super) free_origin_states: Vec<usize>,
    pub(super) idle_head: Option<usize>,
    pub(super) idle_tail: Option<usize>,
    pub(super) prune_candidates: VecDeque<usize>,
    pub(super) retired_batches: VecDeque<VecDeque<Weak<ConnectionState>>>,
    pub(super) retired_candidate_count: usize,
    pub(super) retired_prune_at: usize,
    pub(super) clients: HashMap<Arc<str>, OriginClient>,
    #[cfg(test)]
    pub(super) entries_inspected: usize,
    #[cfg(test)]
    pub(super) socket_entries_inspected: usize,
}

#[derive(Default)]
pub(super) struct OriginRegistryState {
    pub(super) host: Option<Box<str>>,
    pub(super) connections: VecDeque<Weak<ConnectionState>>,
    pub(super) active_requests: usize,
    pub(super) last_request_finished: Option<Instant>,
    pub(super) idle_gap_reconnect_pending: bool,
    pub(super) previous: Option<usize>,
    pub(super) next: Option<usize>,
    pub(super) linked: bool,
    pub(super) prune_queued: bool,
    pub(super) prune_at: usize,
    #[cfg(test)]
    pub(super) queue_inspected: usize,
}

const SHARDS: usize = 8;

#[derive(Default)]
pub(super) struct IdleRegistry {
    pub(super) state: Mutex<IdleRegistryState>,
    telemetry: Option<Weak<SocketTelemetry>>,
    shards: Option<Box<[Mutex<IdleRegistryState>; SHARDS]>>,
    hasher: RandomState,
    next_shard: AtomicUsize,
    pub(super) idle_notify: tokio::sync::Notify,
}

impl IdleRegistry {
    pub(super) fn new(cap: Option<usize>, telemetry: Weak<SocketTelemetry>) -> Self {
        Self {
            shards: cap.filter(|&n| n >= SHARDS).map(|_| Box::default()),
            telemetry: Some(telemetry),
            ..Self::default()
        }
    }

    fn shard_index(&self, host: &str) -> usize {
        if self.shards.is_none() {
            return 0;
        }
        let [first, ..] = self.hasher.hash_one(host).to_le_bytes();
        usize::from(first) % SHARDS
    }

    pub(super) fn state_for(&self, host: &str) -> &Mutex<IdleRegistryState> {
        self.shard(self.shard_index(host))
    }

    fn shard(&self, index: usize) -> &Mutex<IdleRegistryState> {
        self.shards
            .as_ref()
            .and_then(|shards| shards.get(index))
            .unwrap_or(&self.state)
    }

    #[cfg(test)]
    pub(super) fn all_shards_available(&self) -> bool {
        self.state.try_lock().is_ok()
            && self
                .shards
                .as_ref()
                .is_none_or(|shards| shards.iter().all(|shard| shard.try_lock().is_ok()))
    }

    pub(super) fn uncapped_activity(
        self: &Arc<Self>,
        host: &str,
        timeout: Option<Duration>,
        telemetry: &SocketTelemetry,
    ) -> Arc<RequestActivity> {
        let mut state = lock(self.state_for(host));
        if let Some(timeout) = timeout
            && let Some(origin) = state.origins.get(host).copied()
            && let Some(origin_state) = state.origin_states.get_mut(origin)
            && origin_state.active_requests == 0
            && let Some(last_request) = origin_state.last_request_finished.take()
        {
            let gap = last_request.elapsed();
            telemetry.record_origin_idle_gap(gap);
            if gap >= timeout {
                telemetry.record_idle_timeout_gap();
                origin_state.idle_gap_reconnect_pending = true;
            }
        }
        protect_origin(&mut state, host);
        drop(state);
        self.activity(host.into())
    }
    pub(super) fn client_for_request(
        self: &Arc<Self>,
        host: &str,
        factory: &ClientFactory,
    ) -> (HyperClient, Arc<RequestActivity>) {
        let mut state = lock(self.state_for(host));
        if let Some(timeout) = factory.pool_idle_timeout
            && let Some(origin) = state.origins.get(host).copied()
            && let Some(origin_state) = state.origin_states.get_mut(origin)
            && origin_state.active_requests == 0
            && let Some(last_request) = origin_state.last_request_finished.take()
        {
            let gap = last_request.elapsed();
            factory.telemetry.record_origin_idle_gap(gap);
            if gap >= timeout {
                factory.telemetry.record_idle_timeout_gap();
                origin_state.idle_gap_reconnect_pending = true;
            }
        }
        let (client, key, removed) = if let Some(existing) = state.clients.get(host) {
            (
                existing.client.clone(),
                Arc::clone(&existing.pool.origin),
                None,
            )
        } else {
            let removed = prune_one_client(&mut state);
            let pool = Arc::new(PoolGeneration::new(host.into()));
            let client = factory.build(Some((Arc::downgrade(self), Arc::clone(&pool))));
            let key = Arc::clone(&pool.origin);
            state.clients.insert(
                Arc::clone(&key),
                OriginClient {
                    client: client.clone(),
                    pool,
                },
            );
            (client, key, removed)
        };
        protect_origin(&mut state, host);
        drop(state);
        drop(removed);
        (client, self.activity(key))
    }

    #[cfg(test)]
    pub(super) fn begin_request(self: &Arc<Self>, host: Box<str>) -> Arc<RequestActivity> {
        let mut state = lock(self.state_for(&host));
        protect_origin(&mut state, &host);
        drop(state);
        self.activity(host.into())
    }

    pub(super) fn activity(self: &Arc<Self>, host: Arc<str>) -> Arc<RequestActivity> {
        Arc::new(RequestActivity {
            registry: Arc::clone(self),
            host,
            finished: AtomicBool::new(false),
        })
    }

    pub(super) fn register_connection(
        self: &Arc<Self>,
        transport_host: Box<str>,
        connection: &Arc<ConnectionState>,
    ) -> ConnectionMarker {
        // A transport URI can identify a proxy. Protect the pool's logical
        // origin, and keep the exact registration shard for protocol reports.
        let host = connection
            .pool
            .as_ref()
            .map_or(transport_host.as_ref(), |pool| pool.origin.as_ref());
        let shard = self.shard_index(host);
        let marker = ConnectionMarker {
            shard,
            lifecycle: Arc::downgrade(connection),
            idle: Arc::downgrade(self),
        };
        let mut guard = lock(self.shard(shard));
        let state = &mut *guard;
        if connection.pool.as_ref().is_some_and(|pool| pool.retired()) {
            drop(guard);
            connection.request_close();
            return marker;
        }
        let origin = ensure_origin(state, host);
        let idle = state
            .origin_states
            .get(origin)
            .is_some_and(|entry| entry.active_requests == 0);
        #[cfg(test)]
        let mut inspected = 0_usize;
        {
            let Some(origin_state) = state.origin_states.get_mut(origin) else {
                return marker;
            };
            if origin_state.connections.len() >= origin_state.prune_at {
                #[cfg(test)]
                {
                    inspected = origin_state.connections.len();
                }
                origin_state
                    .connections
                    .retain(|entry| entry.strong_count() > 0);
                origin_state.prune_at = origin_state.connections.len().saturating_mul(2).max(1024);
                #[cfg(test)]
                {
                    origin_state.queue_inspected =
                        origin_state.queue_inspected.saturating_add(inspected);
                }
            }
            origin_state
                .connections
                .push_back(Arc::downgrade(connection));
            if std::mem::take(&mut origin_state.idle_gap_reconnect_pending)
                && let Some(telemetry) = self.telemetry.as_ref().and_then(Weak::upgrade)
            {
                telemetry.record_idle_gap_reconnect();
            }
        }
        #[cfg(test)]
        {
            state.socket_entries_inspected =
                state.socket_entries_inspected.saturating_add(inspected);
        }
        if idle {
            link_idle_origin(state, origin);
        }
        drop(guard);
        if idle {
            self.idle_notify.notify_one();
        }
        marker
    }

    pub(super) fn finish_request(&self, host: &str) {
        let mut state = lock(self.state_for(host));
        let origin = state.origins.get(host).copied();
        let last_request = origin.is_some_and(|index| {
            let Some(entry) = state.origin_states.get_mut(index) else {
                return false;
            };
            entry.active_requests = entry.active_requests.saturating_sub(1);
            if entry.active_requests == 0 {
                entry.last_request_finished = Some(Instant::now());
                true
            } else {
                false
            }
        });
        if last_request && let Some(origin) = origin {
            link_idle_origin(&mut state, origin);
        }
        let no_connections = origin.is_none_or(|index| {
            state
                .origin_states
                .get(index)
                .is_none_or(|entry| entry.connections.is_empty())
        });
        if last_request
            && !no_connections
            && let Some(origin) = origin
        {
            enqueue_prune_candidate(&mut state, origin);
        }
        let removed = if last_request && no_connections {
            let removed = state.clients.remove(host);
            if let Some(client) = &removed {
                client.pool.retire();
            }
            if let Some(origin) = origin {
                unlink_idle_origin(&mut state, origin);
                remove_origin(&mut state, origin);
            }
            removed
        } else {
            None
        };
        drop(state);
        drop(removed);
        if last_request {
            self.idle_notify.notify_one();
        }
    }

    pub(super) fn evict_one(
        &self,
        requested_origin: Option<&str>,
        requested_pool: Option<&PoolGeneration>,
    ) -> io::Result<bool> {
        // Notify and Waker callbacks can synchronously cancel requests. Even
        // dropping a connection's last strong reference may drop a Waker.
        let mut stale = Vec::new();
        let chosen = self
            .select_eviction(requested_origin, requested_pool, &mut stale)
            .inspect_err(|_| self.idle_notify.notify_one())?;
        if let Some((connection, removed)) = chosen {
            connection.request_close();
            drop(removed);
            return Ok(true);
        }
        Ok(false)
    }

    fn select_eviction(
        &self,
        requested_origin: Option<&str>,
        requested_pool: Option<&PoolGeneration>,
        stale: &mut Vec<Arc<ConnectionState>>,
    ) -> io::Result<Option<Eviction>> {
        // Admission, registration and completion lock only the origin's shard.
        // At saturation take the fixed set in index order so request validation
        // and retirement remain atomic even when the victim is on another shard.
        let chosen = if let Some(shards) = &self.shards {
            let mut guards = shards.each_ref().map(lock);
            let requested = requested_origin.map_or(0, |host| self.shard_index(host));
            if let Some(registry) = guards.get(requested) {
                Self::check_request(registry, requested_origin, requested_pool)?;
            }
            let start = self.next_shard.fetch_add(1, Ordering::Relaxed) % SHARDS;
            guards.rotate_left(start);
            guards
                .iter_mut()
                .find_map(|registry| Self::evict_locked(registry, stale))
        } else {
            let mut registry = lock(&self.state);
            Self::check_request(&registry, requested_origin, requested_pool)?;
            Self::evict_locked(&mut registry, stale)
        };
        Ok(chosen)
    }

    fn check_request(
        registry: &IdleRegistryState,
        requested_origin: Option<&str>,
        requested_pool: Option<&PoolGeneration>,
    ) -> io::Result<()> {
        if requested_origin.is_some_and(|host| {
            registry
                .origins
                .get(host)
                .and_then(|origin| registry.origin_states.get(*origin))
                .is_none_or(|origin| origin.active_requests == 0)
        }) || requested_pool.is_some_and(PoolGeneration::retired)
        {
            return Err(io::Error::new(
                io::ErrorKind::Interrupted,
                "speculative connection no longer has an active request",
            ));
        }
        Ok(())
    }

    fn evict_locked(
        registry: &mut IdleRegistryState,
        stale: &mut Vec<Arc<ConnectionState>>,
    ) -> Option<Eviction> {
        let mut evicted = None;
        while let Some(mut batch) = registry.retired_batches.pop_front() {
            let Some(entry) = batch.pop_front() else {
                continue;
            };
            registry.retired_candidate_count = registry.retired_candidate_count.saturating_sub(1);
            if !batch.is_empty() {
                registry.retired_batches.push_front(batch);
            }
            #[cfg(test)]
            {
                registry.entries_inspected = registry.entries_inspected.saturating_add(1);
                registry.socket_entries_inspected =
                    registry.socket_entries_inspected.saturating_add(1);
            }
            if let Some(connection) = entry.upgrade() {
                if connection.closing.load(Ordering::Acquire) {
                    stale.push(connection);
                    continue;
                }
                evicted = Some(connection);
                break;
            }
        }
        while evicted.is_none()
            && let Some(origin) = registry.idle_head
        {
            #[cfg(test)]
            {
                registry.entries_inspected = registry.entries_inspected.saturating_add(1);
            }
            unlink_idle_origin(registry, origin);
            let Some(origin_state) = registry.origin_states.get_mut(origin) else {
                continue;
            };
            #[cfg(test)]
            let mut socket_inspected = 0_usize;
            while let Some(entry) = origin_state.connections.pop_front() {
                #[cfg(test)]
                {
                    origin_state.queue_inspected = origin_state.queue_inspected.saturating_add(1);
                    socket_inspected = socket_inspected.saturating_add(1);
                }
                let Some(connection) = entry.upgrade() else {
                    continue;
                };
                if !connection.closing.load(Ordering::Acquire) {
                    evicted = Some(connection);
                    break;
                }
                stale.push(connection);
            }
            let has_candidates = !origin_state.connections.is_empty();
            #[cfg(test)]
            {
                registry.socket_entries_inspected = registry
                    .socket_entries_inspected
                    .saturating_add(socket_inspected);
            }
            if has_candidates {
                link_idle_origin(registry, origin);
            }
            if evicted.is_some() {
                break;
            }
        }
        let removed = if let Some(pool) = evicted.as_ref().and_then(|socket| socket.pool.as_ref()) {
            if evicted.as_ref().is_some_and(|socket| !socket.is_http1()) {
                if !pool.retired() {
                    pool.retire();
                    retire_pool_connections(registry, pool);
                }
                if registry
                    .clients
                    .get(&pool.origin)
                    .is_some_and(|client| Arc::ptr_eq(&client.pool, pool))
                {
                    registry.clients.remove(&pool.origin)
                } else {
                    None
                }
            } else {
                None
            }
        } else {
            None
        };
        let connection = evicted?;
        // Publish under the lock. Wake the reader only after all locks drop.
        connection.closing.store(true, Ordering::Release);
        Some((connection, removed))
    }

    pub(super) async fn wait_for_idle(&self) {
        self.idle_notify.notified().await;
    }
}

pub(super) fn retire_pool_connections(state: &mut IdleRegistryState, pool: &Arc<PoolGeneration>) {
    let Some(origin) = state.origins.get(pool.origin.as_ref()).copied() else {
        return;
    };
    let retired = {
        let Some(origin_state) = state.origin_states.get_mut(origin) else {
            return;
        };
        std::mem::take(&mut origin_state.connections)
    };
    let incoming = retired.len();
    if incoming == 0 {
        unlink_idle_origin(state, origin);
        return;
    }
    if state.retired_candidate_count.saturating_add(incoming) >= state.retired_prune_at {
        compact_retired_batches(state);
    }
    state.retired_candidate_count = state.retired_candidate_count.saturating_add(incoming);
    state.retired_batches.push_back(retired);
    unlink_idle_origin(state, origin);
}

pub(super) fn compact_retired_batches(state: &mut IdleRegistryState) {
    #[cfg(test)]
    let inspected = state.retired_candidate_count;
    let mut live_count = 0_usize;
    for batch in &mut state.retired_batches {
        batch.retain(|entry| entry.strong_count() > 0);
        live_count = live_count.saturating_add(batch.len());
    }
    state.retired_batches.retain(|batch| !batch.is_empty());
    state.retired_candidate_count = live_count;
    state.retired_prune_at = live_count.saturating_mul(2).max(1024);
    #[cfg(test)]
    {
        state.socket_entries_inspected = state.socket_entries_inspected.saturating_add(inspected);
    }
}

pub(super) fn ensure_origin(state: &mut IdleRegistryState, host: &str) -> usize {
    if let Some(origin) = state.origins.get(host) {
        return *origin;
    }
    let key: Box<str> = host.into();
    let origin = match state.free_origin_states.pop() {
        Some(origin) => origin,
        None => {
            state.origin_states.push(OriginRegistryState::default());
            state.origin_states.len().saturating_sub(1)
        }
    };
    if let Some(entry) = state.origin_states.get_mut(origin) {
        *entry = OriginRegistryState {
            host: Some(key.clone()),
            ..OriginRegistryState::default()
        };
    }
    state.origins.insert(key, origin);
    origin
}

pub(super) fn protect_origin(state: &mut IdleRegistryState, host: &str) {
    let origin = ensure_origin(state, host);
    let Some(entry) = state.origin_states.get_mut(origin) else {
        return;
    };
    let was_idle = entry.active_requests == 0;
    entry.active_requests = entry.active_requests.saturating_add(1);
    if was_idle {
        unlink_idle_origin(state, origin);
    }
}

pub(super) fn link_idle_origin(state: &mut IdleRegistryState, origin: usize) {
    let Some(entry) = state.origin_states.get(origin) else {
        return;
    };
    if entry.active_requests != 0 || entry.connections.is_empty() || entry.linked {
        return;
    }
    let tail = state.idle_tail;
    {
        let Some(entry) = state.origin_states.get_mut(origin) else {
            return;
        };
        entry.previous = tail;
        entry.next = None;
        entry.linked = true;
    }
    if let Some(tail) = tail {
        if let Some(entry) = state.origin_states.get_mut(tail) {
            entry.next = Some(origin);
        }
    } else {
        state.idle_head = Some(origin);
    }
    state.idle_tail = Some(origin);
}

pub(super) fn unlink_idle_origin(state: &mut IdleRegistryState, origin: usize) {
    if !state
        .origin_states
        .get(origin)
        .is_some_and(|entry| entry.linked)
    {
        return;
    }
    let Some(entry) = state.origin_states.get(origin) else {
        return;
    };
    let previous = entry.previous;
    let next = entry.next;
    if let Some(previous) = previous {
        if let Some(entry) = state.origin_states.get_mut(previous) {
            entry.next = next;
        }
    } else {
        state.idle_head = next;
    }
    if let Some(next) = next {
        if let Some(entry) = state.origin_states.get_mut(next) {
            entry.previous = previous;
        }
    } else {
        state.idle_tail = previous;
    }
    let Some(entry) = state.origin_states.get_mut(origin) else {
        return;
    };
    entry.previous = None;
    entry.next = None;
    entry.linked = false;
}

pub(super) fn enqueue_prune_candidate(state: &mut IdleRegistryState, origin: usize) {
    let Some(entry) = state.origin_states.get_mut(origin) else {
        return;
    };
    if !entry.prune_queued {
        entry.prune_queued = true;
        state.prune_candidates.push_back(origin);
    }
}

pub(super) fn prune_one_client(state: &mut IdleRegistryState) -> Option<OriginClient> {
    let origin = state.prune_candidates.pop_front()?;
    let entry = state.origin_states.get_mut(origin)?;
    entry.prune_queued = false;
    if entry.host.is_none() {
        state.free_origin_states.push(origin);
        return None;
    }
    if entry.active_requests != 0 {
        return None;
    }
    #[cfg(test)]
    let mut inspected = 0_usize;
    while entry
        .connections
        .front()
        .is_some_and(|connection| connection.strong_count() == 0)
    {
        entry.connections.pop_front();
        #[cfg(test)]
        {
            inspected = inspected.saturating_add(1);
        }
    }
    let has_connections = !entry.connections.is_empty();
    #[cfg(test)]
    {
        entry.queue_inspected = entry.queue_inspected.saturating_add(inspected);
    }
    #[cfg(test)]
    {
        state.socket_entries_inspected = state.socket_entries_inspected.saturating_add(inspected);
    }
    if has_connections {
        enqueue_prune_candidate(state, origin);
        return None;
    }
    let host = state.origin_states.get_mut(origin)?.host.take()?;
    state.origins.remove(host.as_ref());
    unlink_idle_origin(state, origin);
    let removed = state.clients.remove(host.as_ref());
    if let Some(client) = &removed {
        client.pool.retire();
    }
    if let Some(entry) = state.origin_states.get_mut(origin) {
        *entry = OriginRegistryState::default();
    }
    state.free_origin_states.push(origin);
    removed
}

pub(super) fn remove_origin(state: &mut IdleRegistryState, origin: usize) {
    let Some(entry) = state.origin_states.get(origin) else {
        return;
    };
    if entry.active_requests != 0 || !entry.connections.is_empty() {
        return;
    }
    if let Some(host) = state
        .origin_states
        .get_mut(origin)
        .and_then(|entry| entry.host.take())
    {
        state.origins.remove(host.as_ref());
    }
    unlink_idle_origin(state, origin);
    let prune_queued = state
        .origin_states
        .get(origin)
        .is_some_and(|entry| entry.prune_queued);
    if let Some(entry) = state.origin_states.get_mut(origin) {
        *entry = OriginRegistryState {
            prune_queued,
            ..OriginRegistryState::default()
        };
    }
    if !prune_queued {
        state.free_origin_states.push(origin);
    }
}

pub(crate) struct RequestActivity {
    pub(super) registry: Arc<IdleRegistry>,
    pub(super) host: Arc<str>,
    pub(super) finished: AtomicBool,
}

impl RequestActivity {
    pub(crate) fn finish(&self) {
        if !self.finished.swap(true, Ordering::AcqRel) {
            self.registry.finish_request(&self.host);
        }
    }
}

impl Drop for RequestActivity {
    fn drop(&mut self) {
        self.finish();
    }
}
pub(super) struct AdmissionWaitGuard {
    pub(super) telemetry: Arc<SocketTelemetry>,
    pub(super) started: Instant,
}

impl AdmissionWaitGuard {
    fn new(telemetry: Arc<SocketTelemetry>) -> Self {
        Self {
            telemetry,
            started: Instant::now(),
        }
    }
}

impl Drop for AdmissionWaitGuard {
    fn drop(&mut self) {
        let wait_ns = crate::latency::duration_ns(self.started.elapsed());
        self.telemetry.record_admission_wait(wait_ns);
    }
}

#[cfg(test)]
pub(super) async fn acquire_permit(
    permits: Arc<Semaphore>,
    idle: Arc<IdleRegistry>,
    telemetry: Arc<SocketTelemetry>,
    host: &str,
    pool: Option<&PoolGeneration>,
) -> io::Result<tokio::sync::OwnedSemaphorePermit> {
    acquire_permit_with_timeout(
        permits,
        idle,
        telemetry,
        host,
        pool,
        DEFAULT_ADMISSION_TIMEOUT,
    )
    .await
}

pub(super) async fn acquire_permit_with_timeout(
    permits: Arc<Semaphore>,
    idle: Arc<IdleRegistry>,
    telemetry: Arc<SocketTelemetry>,
    host: &str,
    pool: Option<&PoolGeneration>,
    admission_timeout: Duration,
) -> io::Result<tokio::sync::OwnedSemaphorePermit> {
    match timeout(
        admission_timeout,
        acquire_permit_until_available(permits, idle, telemetry, host, pool),
    )
    .await
    {
        Ok(result) => result,
        Err(_) => Err(io::Error::new(io::ErrorKind::TimedOut, AdmissionTimeout)),
    }
}

async fn acquire_permit_until_available(
    permits: Arc<Semaphore>,
    idle: Arc<IdleRegistry>,
    telemetry: Arc<SocketTelemetry>,
    host: &str,
    pool: Option<&PoolGeneration>,
) -> io::Result<tokio::sync::OwnedSemaphorePermit> {
    ensure_pool_current(pool)?;
    if let Ok(permit) = Arc::clone(&permits).try_acquire_owned() {
        return Ok(permit);
    }
    let _wait = AdmissionWaitGuard::new(Arc::clone(&telemetry));
    loop {
        if idle.evict_one(Some(host), pool)? {
            idle.idle_notify.notify_one();
        }
        tokio::select! {
            permit = Arc::clone(&permits).acquire_owned() => {
                ensure_pool_current(pool)?;
                return permit.map_err(io::Error::other);
            }
            _ = idle.wait_for_idle() => {}
        }
    }
}

#[derive(Debug)]
pub(super) struct AdmissionTimeout;

impl fmt::Display for AdmissionTimeout {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str("connection admission deadline elapsed")
    }
}

impl std::error::Error for AdmissionTimeout {}

pub(super) fn ensure_pool_current(pool: Option<&PoolGeneration>) -> io::Result<()> {
    if pool.is_some_and(PoolGeneration::retired) {
        Err(io::Error::new(
            io::ErrorKind::Interrupted,
            "connection belongs to a retired origin pool",
        ))
    } else {
        Ok(())
    }
}
