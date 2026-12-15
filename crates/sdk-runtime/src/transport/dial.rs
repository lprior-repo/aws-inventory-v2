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
use std::collections::{HashMap, VecDeque};
use std::sync::atomic::{AtomicU32, AtomicU64, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use tokio::sync::Notify;
use tokio::time::Instant;

use super::lock;

/// Parallel dials for an origin that does not multiplex.
const PARALLEL_DIALS: usize = 8;
/// Hyper publishes a new HTTP/2 connection to waiting requests just after the
/// connector returns. A queued dial waits this long for that hand-off. It is
/// dropped if the pool serves its request first.
const HTTP2_HANDOFF: Duration = Duration::from_millis(100);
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

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
enum Protocol {
    Unknown,
    Http1,
    Http2,
}

struct OriginState {
    dialing: usize,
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
            Protocol::Http1 => PARALLEL_DIALS,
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

struct Ticket {
    token: Arc<()>,
    origin: Arc<str>,
    notify: Arc<Notify>,
}

#[derive(Default)]
struct TurnState {
    queue: VecDeque<Ticket>,
    waiting: HashMap<Arc<str>, usize>,
    demand_total: usize,
    owner: Option<Arc<()>>,
}

#[derive(Default)]
struct Turnstile {
    state: Mutex<TurnState>,
    space: Notify,
}

struct TurnWaiter {
    turn: Arc<Turnstile>,
    token: Arc<()>,
    notify: Arc<Notify>,
    active: bool,
}

struct DemandWaiter {
    turn: Arc<Turnstile>,
    origin: Arc<str>,
    active: bool,
}

impl Turnstile {
    async fn register(self: &Arc<Self>, origin: Arc<str>) -> DemandWaiter {
        loop {
            let space = self.space.notified();
            tokio::pin!(space);
            space.as_mut().enable();
            let mut state = lock(&self.state);
            if state.demand_total < MAX_TURN_QUEUE {
                let count = state.waiting.entry(Arc::clone(&origin)).or_default();
                *count = count.saturating_add(1);
                state.demand_total = state.demand_total.saturating_add(1);
                return DemandWaiter {
                    turn: Arc::clone(self),
                    origin,
                    active: true,
                };
            }
            drop(state);
            space.await;
        }
    }

    fn remove_demand(&self, origin: &Arc<str>) {
        let mut state = lock(&self.state);
        Self::decrement(&mut state, origin);
        state.demand_total = state.demand_total.saturating_sub(1);
        Self::dispatch(&mut state);
        self.space.notify_waiters();
    }

    async fn enqueue(self: &Arc<Self>, origin: Arc<str>) -> TurnWaiter {
        let token = Arc::new(());
        let notify = Arc::new(Notify::new());
        loop {
            let space = self.space.notified();
            tokio::pin!(space);
            space.as_mut().enable();
            let mut state = lock(&self.state);
            if state.queue.len() < MAX_TURN_QUEUE {
                state.queue.push_back(Ticket {
                    token: Arc::clone(&token),
                    origin: Arc::clone(&origin),
                    notify: Arc::clone(&notify),
                });
                Self::dispatch(&mut state);
                return TurnWaiter {
                    turn: Arc::clone(self),
                    token,
                    notify,
                    active: true,
                };
            }
            drop(state);
            space.await;
        }
    }

    fn dispatch(state: &mut TurnState) {
        if state.owner.is_some() {
            return;
        }
        let largest = state
            .queue
            .iter()
            .filter_map(|ticket| state.waiting.get(&ticket.origin).copied())
            .max();
        let Some(largest) = largest else {
            return;
        };
        let position = state.queue.iter().position(|ticket| {
            state.waiting.get(&ticket.origin).copied() == Some(largest)
        });
        let Some(position) = position else {
            return;
        };
        let Some(ticket) = state.queue.remove(position) else {
            return;
        };
        Self::decrement(state, &ticket.origin);
        state.owner = Some(Arc::clone(&ticket.token));
        ticket.notify.notify_one();
    }

    fn decrement(state: &mut TurnState, origin: &Arc<str>) {
        let remove = if let Some(count) = state.waiting.get_mut(origin) {
            *count = count.saturating_sub(1);
            *count == 0
        } else {
            false
        };
        if remove {
            state.waiting.remove(origin);
        }
    }

    fn waiting(&self) -> usize {
        lock(&self.state).queue.len()
    }

    fn finish(&self, token: &Arc<()>) {
        let mut state = lock(&self.state);
        if state.owner.as_ref().is_some_and(|owner| Arc::ptr_eq(owner, token)) {
            state.owner = None;
            Self::dispatch(&mut state);
            self.space.notify_waiters();
        }
    }

    fn cancel(&self, token: &Arc<()>) {
        let mut state = lock(&self.state);
        if state.owner.as_ref().is_some_and(|owner| Arc::ptr_eq(owner, token)) {
            state.owner = None;
        } else if let Some(position) = state
            .queue
            .iter()
            .position(|ticket| Arc::ptr_eq(&ticket.token, token))
        {
            state.queue.remove(position);
        }
        Self::dispatch(&mut state);
        self.space.notify_waiters();
    }
}

impl TurnWaiter {
    async fn wait(&self) {
        loop {
            let notified = self.notify.notified();
            tokio::pin!(notified);
            notified.as_mut().enable();
            let owns_turn = lock(&self.turn.state)
                .owner
                .as_ref()
                .is_some_and(|owner| Arc::ptr_eq(owner, &self.token));
            if owns_turn {
                return;
            }
            notified.await;
        }
    }

    fn finish(mut self) {
        self.turn.finish(&self.token);
        self.active = false;
    }
}

impl DemandWaiter {
    fn finish(mut self) {
        self.turn.remove_demand(&self.origin);
        self.active = false;
    }
}

impl Drop for DemandWaiter {
    fn drop(&mut self) {
        if self.active {
            self.turn.remove_demand(&self.origin);
        }
    }
}

impl Drop for TurnWaiter {
    fn drop(&mut self) {
        if self.active {
            self.turn.cancel(&self.token);
        }
    }
}

/// Origins by the protocol their first connection negotiated.
#[derive(Default)]
struct Mix {
    http1: AtomicU32,
    http2: AtomicU32,
}

struct Pace {
    rate: u32,
    pinned: bool,
    probing: bool,
    next: Instant,
    epoch: Instant,
    connected: u32,
    slow: u32,
    base: Option<Duration>,
    current: Option<Duration>,
    samples: u32,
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
            probing: true,
            next: now,
            epoch: now,
            connected: 0,
            slow: 0,
            base: None,
            current: None,
            samples: 0,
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
        self.samples = 0;
        self.limited = false;
        self.left = 0;
        self.abandoned = 0;
        self.bytes_written = 0;
        self.over_one_second = 0;
    }

    fn adjust(&mut self, now: Instant) {
        if self.pinned || now < self.hold_until {
            return;
        }
        let tolerated = self.connected.checked_div(32).map_or(0, |count| count).max(2);
        if self.slow >= tolerated {
            self.rate = self.rate.checked_div(2).map_or(MIN_RATE, |rate| rate).max(MIN_RATE);
            self.hold_until = now.checked_add(HOLD).map_or(now, |until| until);
            self.probing = false;
        } else if self.limited && self.samples >= MIN_WINDOW_SAMPLES {
            let delay = self
                .base
                .zip(self.current)
                .map(|(base, current)| current.saturating_sub(base));
            match delay {
                Some(delay) if delay > QUEUE_HIGH => {
                    self.rate = self
                        .rate
                        .checked_mul(4)
                        .and_then(|rate| rate.checked_div(5))
                        .map_or(MIN_RATE, |rate| rate)
                        .max(MIN_RATE);
                    self.hold_until = now
                        .checked_add(CONGESTION_HOLD)
                        .map_or(now, |until| until);
                    self.probing = false;
                }
                Some(delay) if delay < QUEUE_LOW => {
                    let divisor = if self.probing { 4 } else { 16 };
                    let step = self.rate.checked_div(divisor).map_or(0, |step| step);
                    self.rate = self
                        .rate
                        .checked_add(step)
                        .map_or(MAX_RATE, |rate| rate)
                        .min(MAX_RATE);
                }
                _ => {}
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

    fn sample(&mut self, now: Instant, tcp: Duration, tls: Duration, slow: bool, mix: &Mix, bytes: u64) {
        self.add_bytes(bytes);
        self.roll(now, mix);
        self.connected = self.connected.saturating_add(1);
        self.samples = self.samples.saturating_add(1);
        if tcp >= Duration::from_secs(1) || tls >= Duration::from_secs(1) {
            self.over_one_second = self.over_one_second.saturating_add(1);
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
        mix: &Mix,
        waiting: usize,
        tcp: Duration,
        tls: Duration,
        bytes: u64,
    ) {
        self.waiting = waiting;
        self.add_bytes(bytes);
        self.roll(now, mix);
        if tcp >= Duration::from_secs(1) || tls >= Duration::from_secs(1) {
            self.over_one_second = self.over_one_second.saturating_add(1);
        }
        self.slow = self.slow.saturating_add(1);
    }
}

fn duration_us(duration: Option<Duration>) -> u64 {
    duration
        .map(|duration| duration.as_micros())
        .and_then(|micros| u64::try_from(micros).ok())
        .map_or(u64::MAX, |micros| micros)
}

pub(super) struct DialGate {
    origins: Mutex<HashMap<Arc<str>, Arc<Origin>>>,
    pace: Mutex<Pace>,
    bytes_written: AtomicU64,
    turn: Arc<Turnstile>,
    mix: Arc<Mix>,
}

impl DialGate {
    pub(super) fn new() -> Self {
        let pinned = std::env::var(RATE_VARIABLE)
            .ok()
            .and_then(|value| value.trim().parse::<u32>().ok());
        Self::with_pace(pinned.unwrap_or(INITIAL_RATE), pinned.is_some())
    }

    #[cfg(test)]
    pub(super) fn with_rate(rate: u32) -> Self {
        Self::with_pace(rate, false)
    }

    fn with_pace(rate: u32, pinned: bool) -> Self {
        Self {
            origins: Mutex::default(),
            pace: Mutex::new(Pace::new(rate, pinned, Instant::now())),
            bytes_written: AtomicU64::new(0),
            turn: Arc::default(),
            mix: Arc::default(),
        }
    }

    fn origin(&self, name: &str) -> Arc<Origin> {
        let mut origins = lock(&self.origins);
        if let Some(origin) = origins.get(name) {
            return Arc::clone(origin);
        }
        if origins.len() >= MAX_ORIGINS {
            origins.retain(|_, origin| Arc::strong_count(origin) > 1);
        }
        let name = Arc::<str>::from(name);
        let origin = Arc::new(Origin {
            name: Arc::clone(&name),
            state: Mutex::new(OriginState {
                dialing: 0,
                protocol: Protocol::Unknown,
                probed: false,
                counted: false,
            }),
            changed: Notify::new(),
            mix: Arc::clone(&self.mix),
        });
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
        let mut demand = self.turn.register(Arc::clone(&origin.name)).await;
        let multiplexed = loop {
            let changed = origin.changed.notified();
            tokio::pin!(changed);
            // Register before checking so a release between the check and
            // the wait cannot be missed.
            changed.as_mut().enable();
            let admitted = {
                let mut state = lock(&origin.state);
                if state.dialing < state.limit() {
                    state.dialing = state.dialing.saturating_add(1);
                    Some(state.protocol == Protocol::Http2)
                } else {
                    None
                }
            };
            if let Some(multiplexed) = admitted {
                break multiplexed;
            }
            changed.await;
        };
        // From here the slot releases its place if this future is dropped.
        let mut slot = DialSlot {
            origin: Arc::clone(&origin),
            started: false,
            settled: false,
            wait: Duration::ZERO,
        };
        if multiplexed {
            tokio::time::sleep(HTTP2_HANDOFF).await;
        }
        let mut turn = self.turn.enqueue(Arc::clone(&origin.name)).await;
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
        slot.started = true;
        slot
    }

    /// Record one finished TCP connect, or one dial that outlived its budget.
    pub(super) fn sample(&self, slow: bool) {
        self.sample_tcp(Duration::ZERO, Duration::ZERO, slow);
    }

    pub(super) fn failed(&self, tcp: Duration, tls: Duration) {
        let waiting = self.turn.waiting();
        let bytes = self.bytes_written.swap(0, Ordering::Relaxed);
        lock(&self.pace).stalled(Instant::now(), &self.mix, waiting, tcp, tls, bytes);
    }

    pub(super) fn sample_tcp(&self, tcp: Duration, tls: Duration, slow: bool) {
        let waiting = self.turn.waiting();
        let bytes = self.bytes_written.swap(0, Ordering::Relaxed);
        let mut pace = lock(&self.pace);
        pace.waiting = waiting;
        pace.sample(Instant::now(), tcp, tls, slow, &self.mix, bytes);
    }

    pub(super) fn record_bytes(&self, bytes: usize) {
        let bytes = u64::try_from(bytes).map_or(u64::MAX, |bytes| bytes);
        match self.bytes_written.fetch_update(
            Ordering::Relaxed,
            Ordering::Relaxed,
            |current| Some(current.saturating_add(bytes)),
        ) {
            Ok(_) => {}
            Err(current) => self.bytes_written.store(
                current.saturating_add(bytes),
                Ordering::Relaxed,
            ),
        }
    }

    pub(super) fn handshake(&self, tcp: Duration, tls: Duration) {
        if tls >= Duration::from_secs(1)
            || tls >= tcp.saturating_mul(2).saturating_add(TLS_STALL)
        {
            let waiting = self.turn.waiting();
            let bytes = self.bytes_written.swap(0, Ordering::Relaxed);
            lock(&self.pace).stalled(Instant::now(), &self.mix, waiting, tcp, tls, bytes);
        }
    }

    #[cfg(test)]
    pub(super) fn pinned(rate: u32) -> Self {
        Self::with_pace(rate, true)
    }

    #[cfg(test)]
    pub(super) fn rate(&self) -> u32 {
        lock(&self.pace).rate
    }
}

pub(super) struct DialSlot {
    origin: Arc<Origin>,
    started: bool,
    settled: bool,
    wait: Duration,
}

impl DialSlot {
    pub(super) fn wait_duration(&self) -> Duration {
        self.wait
    }

    /// The dial produced a usable connection.
    pub(super) fn connected(mut self, http2: bool) {
        self.settle(Some(if http2 {
            Protocol::Http2
        } else {
            Protocol::Http1
        }));
    }

    fn settle(&mut self, outcome: Option<Protocol>) {
        if self.settled {
            return;
        }
        self.settled = true;
        {
            let mut state = lock(&self.origin.state);
            state.dialing = state.dialing.saturating_sub(1);
            match outcome {
                Some(protocol) => {
                    state.probed = true;
                    state.protocol = protocol;
                    if !state.counted {
                        state.counted = true;
                        let total = match protocol {
                            Protocol::Http2 => &self.origin.mix.http2,
                            Protocol::Http1 | Protocol::Unknown => &self.origin.mix.http1,
                        };
                        total.fetch_add(1, Ordering::Relaxed);
                    }
                }
                // A dial that left and did not connect ends the probe. Later
                // requests then fail or succeed in parallel, not one by one.
                None if self.started => {
                    state.probed = true;
                    state.protocol = Protocol::Unknown;
                }
                // Dropped while queued. The origin's knowledge is unchanged.
                None => {}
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
