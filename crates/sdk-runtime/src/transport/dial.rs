//! Decide when the uncapped transport may open another connection.
//!
//! Hyper starts one dial for every request that finds no idle connection. It
//! learns only after the TLS handshake that an origin speaks HTTP/2 and that
//! all but one of those sockets are redundant. A cold sweep reaches thousands
//! of origins at once, so the surplus is large: a traced sweep opened 14,377
//! connections for 4,353 hosts, sent 9,180 SYNs in one second and then spent
//! sixteen seconds retransmitting.
//!
//! Two controls bound that work. Each origin admits a single probing dial
//! until its protocol is known. An HTTP/2 origin then keeps one dial at a
//! time, and every other origin may run a small number in parallel. Dials that
//! pass an origin gate then leave at a paced rate that falls when connection
//! setup slows down and climbs again while it stays clean.
//!
//! Nothing here delays a request that can use a pooled connection. Hyper
//! polls the pool before it polls the connector.
use std::cmp::Reverse;
use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::sync::atomic::{AtomicU32, AtomicU64, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use crate::dispatch::Pressure;

use tokio::sync::Notify;
use tokio::time::Instant;

use super::lock;

/// Parallel dials for an origin that does not multiplex.
const PARALLEL_DIALS: usize = 8;
/// Hyper publishes a new HTTP/2 connection to waiting requests just after the
/// connector returns. A queued dial waits this long for that hand-off. It is
/// dropped if the pool serves its request first.
const HTTP2_HANDOFF: Duration = Duration::from_millis(100);
const MAX_HTTP1_HANDOFF: Duration = Duration::from_millis(400);
/// The kernel retransmits an unanswered SYN after one second. A TCP connect
/// that takes this long lost at least one.
pub(super) const SLOW_CONNECT: Duration = Duration::from_millis(900);
const TLS_STALL: Duration = Duration::from_millis(150);
const QUEUE_HIGH: Duration = Duration::from_millis(100);
const QUEUE_LOW: Duration = Duration::from_millis(40);
const MIN_WINDOW_SAMPLES: u32 = 4;
const CONGESTION_HOLD: Duration = Duration::from_millis(500);
const INITIAL_RATE: u32 = 500;
const MIN_RATE: u32 = 250;
const MAX_RATE: u32 = 32_000;
const BURST: u32 = 0;
const EPOCH: Duration = Duration::from_millis(250);
/// A slow connect reports congestion a second late. Hold a reduced rate long
/// enough for dials sent at that rate to report back.
const HOLD: Duration = Duration::from_secs(2);
const MAX_ORIGINS: usize = 65_536;
const MAX_TURN_QUEUE: usize = 65_536;

pub(super) const RATE_VARIABLE: &str = "INVENTORY_DIAL_RATE";

/// The rate pinned by the environment, when one is configured and parses.
/// Read once at the transport setup boundary; the policy decision is pure.
pub(super) fn pinned_rate() -> Option<u32> {
    std::env::var(RATE_VARIABLE)
        .ok()
        .and_then(|value| value.trim().parse::<u32>().ok())
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
enum Protocol {
    Unknown,
    Http1 { reuse_until: Instant },
    Http2,
}

struct OriginState {
    dialing: usize,
    recent: usize,
    protocol: Protocol,
    /// A dial has finished or failed, so the single probe is no longer needed.
    probed: bool,
    /// This origin's first negotiated protocol is in the gate's totals.
    counted: bool,
}

impl OriginState {
    fn limit(&self) -> usize {
        match self.protocol {
            Protocol::Http2 => 1,
            Protocol::Http1 { .. } => PARALLEL_DIALS,
            Protocol::Unknown if self.probed => PARALLEL_DIALS,
            Protocol::Unknown => 1,
        }
    }
}

struct Origin {
    name: Arc<str>,
    state: Mutex<OriginState>,
    changed: Notify,
    mix: Arc<Mix>,
}

struct OriginQueue {
    name: Arc<str>,
    head: Option<(u64, Arc<Notify>)>,
    tail: BTreeMap<u64, Arc<Notify>>,
    demand: usize,
}

impl OriginQueue {
    fn priority(&self, id: usize) -> Option<(Reverse<usize>, u64, usize)> {
        self.head
            .as_ref()
            .map(|(sequence, _)| (Reverse(self.demand), *sequence, id))
    }

    fn pop(&mut self) -> Option<Arc<Notify>> {
        let (_, token) = self.head.take()?;
        self.head = self.tail.pop_first();
        Some(token)
    }
}

#[derive(Default)]
struct TurnState {
    origins: Vec<Option<OriginQueue>>,
    interned: HashMap<Arc<str>, usize>,
    vacant: Vec<usize>,
    order: BTreeSet<(Reverse<usize>, u64, usize)>,
    queued: usize,
    next_sequence: u64,
    demand_total: usize,
    owner: Option<Arc<Notify>>,
}

#[derive(Default)]
pub(super) struct Turnstile {
    state: Mutex<TurnState>,
    space: Notify,
}

struct TurnWaiter {
    turn: Arc<Turnstile>,
    notify: Arc<Notify>,
    origin_id: usize,
    sequence: u64,
    active: bool,
}

struct DemandWaiter {
    turn: Arc<Turnstile>,
    origin_id: usize,
    active: bool,
}

impl Turnstile {
    async fn register(self: &Arc<Self>, origin: Arc<str>) -> DemandWaiter {
        loop {
            let space = self.space.notified();
            let registered = {
                let mut state = lock(&self.state);
                if state.demand_total < MAX_TURN_QUEUE {
                    let id = Self::origin_id(&mut state, &origin);
                    if Self::adjust_demand(&mut state, id, true) {
                        state.demand_total = state.demand_total.saturating_add(1);
                        Some(id)
                    } else {
                        None
                    }
                } else {
                    None
                }
            };
            if let Some(origin_id) = registered {
                return DemandWaiter {
                    turn: Arc::clone(self),
                    origin_id,
                    active: true,
                };
            }
            space.await;
        }
    }

    fn origin_id(state: &mut TurnState, name: &Arc<str>) -> usize {
        if let Some(id) = state.interned.get(name) {
            return *id;
        }
        let id = match state.vacant.pop() {
            Some(id) => id,
            None => {
                state.origins.push(None);
                state.origins.len().saturating_sub(1)
            }
        };
        state.interned.insert(Arc::clone(name), id);
        if let Some(origin) = state.origins.get_mut(id) {
            *origin = Some(OriginQueue {
                name: Arc::clone(name),
                head: None,
                tail: BTreeMap::new(),
                demand: 0,
            });
        }
        id
    }

    fn adjust_demand(state: &mut TurnState, id: usize, add: bool) -> bool {
        let Some(Some(queue)) = state.origins.get_mut(id) else {
            return false;
        };
        if let Some(key) = queue.priority(id) {
            state.order.remove(&key);
        }
        queue.demand = if add {
            queue.demand.saturating_add(1)
        } else {
            queue.demand.saturating_sub(1)
        };
        if let Some(key) = queue.priority(id) {
            state.order.insert(key);
        }
        true
    }

    fn remove_demand(&self, id: usize) {
        let mut state = lock(&self.state);
        if !Self::adjust_demand(&mut state, id, false) {
            return;
        }
        let full = state.demand_total == MAX_TURN_QUEUE;
        state.demand_total = state.demand_total.saturating_sub(1);
        Self::release_origin(&mut state, id);
        drop(state);
        if full {
            self.space.notify_waiters();
        }
    }

    fn release_origin(state: &mut TurnState, id: usize) {
        let Some(slot @ Some(_)) = state.origins.get_mut(id) else {
            return;
        };
        if slot
            .as_ref()
            .is_some_and(|queue| queue.demand == 0 && queue.head.is_none())
            && let Some(queue) = slot.take()
        {
            state.interned.remove(&queue.name);
            state.vacant.push(id);
        }
    }

    #[cfg(feature = "turnstile-bench")]
    pub(super) async fn benchmark_8000_tickets() -> u64 {
        let turn = Arc::new(Self::default());
        let mut tickets = Vec::with_capacity(8_000);
        for sequence in 0..8_000_u64 {
            let origin = Arc::<str>::from(format!("bench-origin-{}", sequence % 4_000));
            let demand = turn.register(origin).await;
            tickets.push(demand.enqueue().await);
            demand.finish();
        }
        let mut checksum = 0_u64;
        for ticket in tickets {
            ticket.wait().await;
            checksum = checksum.wrapping_add(ticket.sequence);
            ticket.finish();
        }
        checksum
    }
}

impl DemandWaiter {
    async fn enqueue(&self) -> TurnWaiter {
        let notify = Arc::new(Notify::new());
        let id = self.origin_id;
        loop {
            let space = self.turn.space.notified();
            let enqueued = {
                let mut state = lock(&self.turn.state);
                if state.queued < MAX_TURN_QUEUE {
                    let sequence = state.next_sequence;
                    state.next_sequence = state.next_sequence.saturating_add(1);
                    if let Some(Some(queue)) = state.origins.get_mut(id) {
                        if queue.head.is_none() {
                            queue.head = Some((sequence, Arc::clone(&notify)));
                            let key = (Reverse(queue.demand), sequence, id);
                            state.order.insert(key);
                        } else {
                            queue.tail.insert(sequence, Arc::clone(&notify));
                        }
                        state.queued = state.queued.saturating_add(1);
                        Turnstile::dispatch(&mut state);
                        Some(sequence)
                    } else {
                        None
                    }
                } else {
                    None
                }
            };
            if let Some(sequence) = enqueued {
                return TurnWaiter {
                    turn: Arc::clone(&self.turn),
                    notify,
                    origin_id: id,
                    sequence,
                    active: true,
                };
            }
            space.await;
        }
    }
}

impl Turnstile {
    fn dispatch(state: &mut TurnState) {
        if state.owner.is_some() {
            return;
        }
        let Some((_, _, id)) = state.order.pop_first() else {
            return;
        };
        let Some(Some(queue)) = state.origins.get_mut(id) else {
            return;
        };
        let Some(ticket) = queue.pop() else {
            return;
        };
        state.queued = state.queued.saturating_sub(1);
        if let Some(next) = queue.priority(id) {
            state.order.insert(next);
        }
        Self::release_origin(state, id);
        ticket.notify_one();
        state.owner = Some(ticket);
    }

    fn waiting(&self) -> usize {
        lock(&self.state).queued
    }

    fn release(&self, token: &Arc<Notify>, id: usize, sequence: u64) {
        let mut state = lock(&self.state);
        let full = state.queued == MAX_TURN_QUEUE;
        if state
            .owner
            .as_ref()
            .is_some_and(|owner| Arc::ptr_eq(owner, token))
        {
            state.owner = None;
            Self::dispatch(&mut state);
        } else {
            let state = &mut *state;
            let Some(Some(queue)) = state.origins.get_mut(id) else {
                return;
            };
            if queue
                .head
                .as_ref()
                .is_some_and(|(first, _)| *first == sequence)
            {
                state.order.remove(&(Reverse(queue.demand), sequence, id));
                drop(queue.pop());
                if let Some(next) = queue.priority(id) {
                    state.order.insert(next);
                }
            } else if queue.tail.remove(&sequence).is_none() {
                return;
            }
            state.queued = state.queued.saturating_sub(1);
            Self::release_origin(state, id);
        }
        drop(state);
        if full {
            self.space.notify_waiters();
        }
    }
}

impl TurnWaiter {
    async fn wait(&self) {
        self.notify.notified().await;
    }

    fn finish(mut self) {
        self.turn
            .release(&self.notify, self.origin_id, self.sequence);
        self.active = false;
    }
}

impl DemandWaiter {
    fn can_reuse(&self, capacity: usize) -> bool {
        lock(&self.turn.state)
            .origins
            .get(self.origin_id)
            .and_then(Option::as_ref)
            .is_some_and(|queue| queue.demand < PARALLEL_DIALS && queue.demand <= capacity)
    }

    fn finish(mut self) {
        self.turn.remove_demand(self.origin_id);
        self.active = false;
    }
}

impl Drop for DemandWaiter {
    fn drop(&mut self) {
        if self.active {
            self.turn.remove_demand(self.origin_id);
        }
    }
}

impl Drop for TurnWaiter {
    fn drop(&mut self) {
        if self.active {
            self.turn
                .release(&self.notify, self.origin_id, self.sequence);
        }
    }
}

/// Origins by the protocol their first connection negotiated.
#[derive(Default)]
struct Mix {
    http1: AtomicU32,
    http2: AtomicU32,
}

/// The rate a gate departs at and whether demand may adjust it.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(super) struct RatePolicy {
    rate: u32,
    pinned: bool,
}

/// Decide the dial-rate policy from inputs alone: an explicitly configured
/// pin wins; otherwise an upstream pressure source pins the ceiling; else the
/// default initial rate adapts to demand.
pub(super) fn rate_policy(pinned: Option<u32>, upstream: bool) -> RatePolicy {
    match pinned {
        Some(rate) => RatePolicy { rate, pinned: true },
        None if upstream => RatePolicy { rate: MAX_RATE, pinned: true },
        None => RatePolicy { rate: INITIAL_RATE, pinned: false },
    }
}

const MAX_REGIONS: usize = 256;

struct RegionPace {
    base: Duration,
    current: Option<Duration>,
    samples: u32,
}

fn region_label(host: &str) -> Option<&str> {
    host.split('.').find(|label| {
        let mut parts = label.split('-');
        let (Some(first), Some(last)) = (parts.next(), parts.next_back()) else {
            return false;
        };
        (2..=3).contains(&first.len())
            && first.bytes().all(|b| b.is_ascii_lowercase())
            && !last.is_empty()
            && last.bytes().all(|b| b.is_ascii_digit())
            && parts.clone().next().is_some()
            && parts.all(|part| !part.is_empty() && part.bytes().all(|b| b.is_ascii_lowercase()))
    })
}

struct Pace {
    rate: u32,
    pinned: bool,
    next: Instant,
    epoch: Instant,
    connected: u32,
    slow: u32,
    base: Option<Duration>,
    current: Option<Duration>,
    regions: HashMap<Box<str>, RegionPace>,
    limited: bool,
    hold_until: Instant,
    left: u32,
    abandoned: u32,
    waiting: usize,
    bytes_written: u64,
    over_one_second: u32,
}

impl Pace {
    fn add_bytes(&mut self, bytes: u64) {
        self.bytes_written = self.bytes_written.saturating_add(bytes);
    }
    fn new(rate: u32, pinned: bool, now: Instant) -> Self {
        let mut pace = Self {
            rate: rate.clamp(MIN_RATE, MAX_RATE),
            pinned,
            next: now,
            epoch: now,
            connected: 0,
            slow: 0,
            base: None,
            current: None,
            regions: HashMap::new(),
            limited: false,
            hold_until: now,
            left: 0,
            abandoned: 0,
            waiting: 0,
            bytes_written: 0,
            over_one_second: 0,
        };
        // Start with the whole burst available.
        pace.next = pace.earliest(now);
        pace
    }

    /// The oldest departure time that unused capacity may still claim.
    fn earliest(&self, now: Instant) -> Instant {
        now.checked_sub(self.interval().saturating_mul(BURST))
            .unwrap_or(now)
    }

    fn interval(&self) -> Duration {
        Duration::from_nanos(
            1_000_000_000_u64
                .checked_div(u64::from(self.rate))
                .unwrap_or(1),
        )
    }

    /// Close a finished measurement window and adjust the rate.
    fn roll(&mut self, now: Instant, mix: &Mix) {
        if now.saturating_duration_since(self.epoch) < EPOCH {
            return;
        }
        let before = self.rate;
        self.adjust(now);
        if self.rate != before {
            tracing::trace!(target: "inventory_sched", kind = "dial_rate", rate = self.rate,
                previous = before, connected = self.connected, slow = self.slow,
                base_us = duration_us(self.base), current_us = duration_us(self.current),
                waiting = self.waiting, bytes_written = self.bytes_written,
                over_one_second = self.over_one_second, budget = self.rate);
        }
        if self.left > 0 || self.connected > 0 || self.abandoned > 0 || self.bytes_written > 0 {
            tracing::trace!(target: "inventory_sched", kind = "dial", rate = before,
                left = self.left, connected = self.connected, slow = self.slow,
                abandoned = self.abandoned, limited = self.limited,
                base_us = duration_us(self.base), current_us = duration_us(self.current),
                waiting = self.waiting, bytes_written = self.bytes_written,
                over_one_second = self.over_one_second, budget = self.rate,
                http1 = mix.http1.load(Ordering::Relaxed),
                http2 = mix.http2.load(Ordering::Relaxed));
        }
        self.epoch = now;
        self.connected = 0;
        self.slow = 0;
        self.current = None;
        self.regions.values_mut().for_each(|region| {
            region.current = None;
            region.samples = 0;
        });
        self.limited = false;
        self.left = 0;
        self.abandoned = 0;
        self.bytes_written = 0;
        self.over_one_second = 0;
    }

    fn region_sample(&mut self, host: &str, tcp: Duration) {
        let Some(label) = region_label(host) else {
            return;
        };
        if let Some(region) = self.regions.get_mut(label) {
            region.base = region.base.min(tcp);
            region.current = Some(region.current.map_or(tcp, |current| current.min(tcp)));
            region.samples = region.samples.saturating_add(1);
            return;
        }
        if self.regions.len() >= MAX_REGIONS {
            return;
        }
        self.regions.insert(
            Box::<str>::from(label),
            RegionPace {
                base: tcp,
                current: Some(tcp),
                samples: 1,
            },
        );
    }

    fn regional_pressure(&self) -> std::cmp::Ordering {
        let mut sampled = 0_u32;
        let mut clear = 0_u32;
        let mut congested = 0_u32;
        for region in self.regions.values() {
            if region.samples < MIN_WINDOW_SAMPLES {
                continue;
            }
            if let Some(current) = region.current {
                let delay = current.saturating_sub(region.base);
                sampled = sampled.saturating_add(1);
                clear = clear.saturating_add(u32::from(delay < QUEUE_LOW));
                congested = congested.saturating_add(u32::from(delay > QUEUE_HIGH));
            }
        }
        if congested > sampled / 2 {
            std::cmp::Ordering::Greater
        } else if clear > sampled / 2 {
            std::cmp::Ordering::Less
        } else {
            std::cmp::Ordering::Equal
        }
    }

    fn reduce_for_stall(&mut self, now: Instant) {
        if self.pinned || now < self.hold_until {
            return;
        }
        self.rate = self.rate.checked_div(2).unwrap_or(MIN_RATE).max(MIN_RATE);
        self.hold_until = now.checked_add(HOLD).unwrap_or(now);
    }

    fn adjust(&mut self, now: Instant) {
        if self.pinned || now < self.hold_until {
            return;
        }
        let tolerated = self.connected.checked_div(32).unwrap_or(0).max(2);
        if self.slow >= tolerated {
            self.reduce_for_stall(now);
        } else if self.limited {
            let pressure = self.regional_pressure();
            if pressure.is_gt() {
                self.rate = self
                    .rate
                    .checked_mul(4)
                    .and_then(|rate| rate.checked_div(5))
                    .unwrap_or(MIN_RATE)
                    .max(MIN_RATE);
                self.hold_until = now.checked_add(CONGESTION_HOLD).unwrap_or(now);
            } else if pressure.is_lt() && self.slow == 0 {
                let step = (self.rate / 32).min(self.connected);
                self.rate = self.rate.saturating_add(step).min(MAX_RATE);
            }
        }
    }

    fn departure(&mut self, now: Instant, mix: &Mix, waiting: usize, bytes: u64) -> Instant {
        self.waiting = waiting;
        self.add_bytes(bytes);
        self.roll(now, mix);
        let at = self.next.max(self.earliest(now));
        if at > now || waiting > 0 {
            self.limited = true;
        }
        at
    }

    fn depart(&mut self, at: Instant) {
        self.left = self.left.saturating_add(1);
        self.next = at.checked_add(self.interval()).unwrap_or(at);
    }

    fn sample(
        &mut self,
        now: Instant,
        host: &str,
        tcp: Duration,
        tls: Duration,
        slow: bool,
        mix: &Mix,
    ) {
        self.roll(now, mix);
        self.connected = self.connected.saturating_add(1);
        self.region_sample(host, tcp);
        if tcp >= Duration::from_secs(1) || tls >= Duration::from_secs(1) {
            self.over_one_second = self.over_one_second.saturating_add(1);
            self.reduce_for_stall(now);
        }
        self.base = Some(self.base.map_or(tcp, |base| base.min(tcp)));
        self.current = Some(self.current.map_or(tcp, |current| current.min(tcp)));
        if slow {
            self.slow = self.slow.saturating_add(1);
        }
    }

    fn stalled(
        &mut self,
        now: Instant,
        host: &str,
        mix: &Mix,
        waiting: usize,
        failure: super::deadline::SetupFailure,
        bytes: u64,
    ) {
        let super::deadline::Timing { tcp, tls, .. } = failure.timing;
        self.waiting = waiting;
        self.add_bytes(bytes);
        self.roll(now, mix);
        self.connected = self.connected.saturating_add(1);
        if failure.phase == super::deadline::Phase::Tls && !tcp.is_zero() {
            self.region_sample(host, tcp);
        }
        if tcp >= Duration::from_secs(1) || tls >= Duration::from_secs(1) {
            self.over_one_second = self.over_one_second.saturating_add(1);
            self.reduce_for_stall(now);
        }
        self.slow = self.slow.saturating_add(1);
    }
}

fn duration_us(duration: Option<Duration>) -> u64 {
    duration
        .map(|duration| duration.as_micros())
        .and_then(|micros| u64::try_from(micros).ok())
        .unwrap_or(u64::MAX)
}

pub(super) struct DialGate {
    origins: Mutex<HashMap<Arc<str>, Arc<Origin>>>,
    pace: Mutex<Pace>,
    bytes_written: AtomicU64,
    turn: Arc<Turnstile>,
    mix: Arc<Mix>,
    upstream: Option<Arc<Pressure>>,
}

impl DialGate {
    /// Build a gate whose rate policy [`rate_policy`] decided from explicit
    /// inputs at the transport setup boundary.
    pub(super) fn new(policy: RatePolicy, upstream: Option<Arc<Pressure>>) -> Self {
        Self::with_pace(policy.rate, policy.pinned, upstream)
    }

    #[cfg(test)]
    pub(super) fn with_rate(rate: u32) -> Self {
        Self::with_pace(rate, false, None)
    }

    fn with_pace(rate: u32, pinned: bool, upstream: Option<Arc<Pressure>>) -> Self {
        Self {
            origins: Mutex::default(),
            pace: Mutex::new(Pace::new(rate, pinned, Instant::now())),
            bytes_written: AtomicU64::new(0),
            turn: Arc::default(),
            mix: Arc::default(),
            upstream,
        }
    }

    fn origin(&self, name: &str) -> Arc<Origin> {
        let mut origins = lock(&self.origins);
        if let Some(origin) = origins.get(name) {
            return Arc::clone(origin);
        }
        let name = Arc::<str>::from(name);
        let origin = Arc::new(Origin {
            name: Arc::clone(&name),
            state: Mutex::new(OriginState {
                dialing: 0,
                recent: 0,
                protocol: Protocol::Unknown,
                probed: false,
                counted: false,
            }),
            changed: Notify::new(),
            mix: Arc::clone(&self.mix),
        });
        if origins.len() >= MAX_ORIGINS {
            origins.retain(|_, origin| Arc::strong_count(origin) > 1);
            if origins.len() >= MAX_ORIGINS {
                // Every entry is held by a live dial. Admit this origin
                // detached so the map never exceeds its bound.
                return origin;
            }
        }
        origins.insert(name, Arc::clone(&origin));
        origin
    }

    /// Wait for this origin's turn and for the next paced departure.
    ///
    /// The wait is not part of the connect budget. Dropping the returned slot
    /// before `connected` records a failed or abandoned dial.
    pub(super) async fn enter(&self, name: &str) -> DialSlot {
        let queued = Instant::now();
        let origin = self.origin(name);
        let demand = self.turn.register(Arc::clone(&origin.name)).await;
        let (protocol, capacity) = loop {
            let changed = origin.changed.notified();
            tokio::pin!(changed);
            // Register before checking so a release between the check and
            // the wait cannot be missed.
            changed.as_mut().enable();
            let admitted = {
                let mut state = lock(&origin.state);
                if state.dialing < state.limit() {
                    state.dialing = state.dialing.saturating_add(1);
                    let capacity = state.recent.saturating_add(state.dialing);
                    Some((state.protocol, capacity))
                } else {
                    None
                }
            };
            if let Some(admitted) = admitted {
                break admitted;
            }
            changed.await;
        };
        // From here the slot releases its place if this future is dropped.
        let mut slot = DialSlot {
            origin,
            settled: false,
            wait: Duration::ZERO,
        };
        match protocol {
            Protocol::Http2 => tokio::time::sleep(HTTP2_HANDOFF).await,
            Protocol::Http1 { reuse_until }
                if reuse_until > Instant::now() && demand.can_reuse(capacity) =>
            {
                tokio::time::sleep_until(reuse_until).await;
            }
            Protocol::Unknown | Protocol::Http1 { .. } => {}
        }
        let turn = demand.enqueue().await;
        turn.wait().await;
        let now = Instant::now();
        let waiting = self.turn.waiting();
        let bytes = self.bytes_written.swap(0, Ordering::Relaxed);
        let at = lock(&self.pace).departure(now, &self.mix, waiting, bytes);
        if at > now {
            tokio::time::sleep_until(at).await;
        }
        lock(&self.pace).depart(at);
        demand.finish();
        turn.finish();
        slot.wait = queued.elapsed();
        slot
    }

    /// Record one finished TCP connect, or one dial that outlived its budget.
    #[cfg(test)]
    pub(super) fn sample(&self, slow: bool) {
        self.sample_tcp("", Duration::ZERO, Duration::ZERO, slow);
    }

    pub(super) fn failed(&self, host: &str, failure: super::deadline::SetupFailure) {
        let waiting = self.turn.waiting();
        let bytes = self.bytes_written.swap(0, Ordering::Relaxed);
        lock(&self.pace).stalled(Instant::now(), host, &self.mix, waiting, failure, bytes);
        if let Some(upstream) = &self.upstream {
            upstream.stalled();
        }
    }

    pub(super) fn sample_tcp(&self, host: &str, tcp: Duration, tls: Duration, slow: bool) {
        let waiting = self.turn.waiting();
        let bytes = self.bytes_written.swap(0, Ordering::Relaxed);
        let stalled = slow
            || tls >= Duration::from_secs(1)
            || tls >= tcp.saturating_mul(2).saturating_add(TLS_STALL);
        {
            let mut pace = lock(&self.pace);
            pace.waiting = waiting;
            pace.add_bytes(bytes);
            pace.sample(Instant::now(), host, tcp, tls, stalled, &self.mix);
        }
        if (stalled || tcp >= Duration::from_secs(1))
            && let Some(upstream) = &self.upstream
        {
            upstream.stalled();
        }
    }

    pub(super) fn record_bytes(&self, bytes: usize) {
        let bytes = u64::try_from(bytes).unwrap_or(u64::MAX);
        if let Some(upstream) = &self.upstream {
            upstream.wrote(bytes);
        }
        self.bytes_written.fetch_add(bytes, Ordering::Relaxed);
    }

    #[cfg(test)]
    pub(super) fn pinned(rate: u32) -> Self {
        Self::with_pace(rate, true, None)
    }

    #[cfg(test)]
    pub(super) fn rate(&self) -> u32 {
        lock(&self.pace).rate
    }
}

pub(super) struct DialSlot {
    origin: Arc<Origin>,
    settled: bool,
    wait: Duration,
}

impl DialSlot {
    pub(super) fn wait_duration(&self) -> Duration {
        self.wait
    }

    /// The dial produced a usable connection.
    pub(super) fn connected(mut self, http2: bool, tcp: Duration) {
        self.settle(Some(if http2 {
            Protocol::Http2
        } else {
            let now = Instant::now();
            let grace = tcp.saturating_mul(2).min(MAX_HTTP1_HANDOFF);
            Protocol::Http1 {
                reuse_until: now.checked_add(grace).unwrap_or(now),
            }
        }));
    }

    pub(super) fn failed(mut self) {
        self.settle(Some(Protocol::Unknown));
    }

    fn settle(&mut self, outcome: Option<Protocol>) {
        if self.settled {
            return;
        }
        self.settled = true;
        {
            let mut state = lock(&self.origin.state);
            state.dialing = state.dialing.saturating_sub(1);
            if let Some(protocol) = outcome {
                state.probed = true;
                if matches!(protocol, Protocol::Http1 { .. }) {
                    let now = Instant::now();
                    let joining = matches!(
                        state.protocol,
                        Protocol::Http1 { reuse_until } if reuse_until > now
                    );
                    state.recent = if joining {
                        state.recent.saturating_add(1).min(PARALLEL_DIALS)
                    } else {
                        1
                    };
                }
                state.protocol = protocol;
                if !state.counted {
                    let total = match protocol {
                        Protocol::Http2 => Some(&self.origin.mix.http2),
                        Protocol::Http1 { .. } => Some(&self.origin.mix.http1),
                        Protocol::Unknown => None,
                    };
                    if let Some(total) = total {
                        state.counted = true;
                        total.fetch_add(1, Ordering::Relaxed);
                    }
                }
            }
        }
        self.origin.changed.notify_waiters();
    }
}

impl Drop for DialSlot {
    fn drop(&mut self) {
        self.settle(None);
    }
}

#[cfg(test)]
mod tests;
