use std::cmp::Reverse;
use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::sync::atomic::{AtomicU32, AtomicU64, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use crate::dispatch::Pressure;

use tokio::sync::Notify;
use tokio::time::Instant;

use super::lock;

const PARALLEL_DIALS: usize = 8;

const HTTP2_HANDOFF: Duration = Duration::from_millis(100);
const MAX_HTTP1_HANDOFF: Duration = Duration::from_millis(400);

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

const HOLD: Duration = Duration::from_secs(2);
const MAX_ORIGINS: usize = 65_536;
const MAX_TURN_QUEUE: usize = 65_536;

pub(super) const RATE_VARIABLE: &str = "INVENTORY_DIAL_RATE";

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

    probed: bool,

    counted: bool,
}

impl OriginState {
    fn record_protocol(&mut self, protocol: Protocol, mix: &Mix) {
        self.probed = true;
        if matches!(protocol, Protocol::Http1 { .. }) {
            let now = Instant::now();
            let joining = matches!(
                self.protocol,
                Protocol::Http1 { reuse_until } if reuse_until > now
            );
            self.recent = if joining {
                self.recent.saturating_add(1).min(PARALLEL_DIALS)
            } else {
                1
            };
        }
        self.protocol = protocol;
        if !self.counted {
            let total = match protocol {
                Protocol::Http2 => Some(&mix.http2),
                Protocol::Http1 { .. } => Some(&mix.http1),
                Protocol::Unknown => None,
            };
            if let Some(present_total) = total {
                self.counted = true;
                present_total.fetch_add(1, Ordering::Relaxed);
            }
        }
    }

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
            if let Some(origin_id) = self.try_register(&origin) {
                return DemandWaiter {
                    turn: Arc::clone(self),
                    origin_id,
                    active: true,
                };
            }
            space.await;
        }
    }

    fn try_register(&self, origin: &Arc<str>) -> Option<usize> {
        let mut state = lock(&self.state);
        if state.demand_total >= MAX_TURN_QUEUE {
            return None;
        }
        let id = Self::origin_id(&mut state, origin);
        if !Self::adjust_demand(&mut state, id, true) {
            return None;
        }
        state.demand_total = state.demand_total.saturating_add(1);
        Some(id)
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
        loop {
            let space = self.turn.space.notified();
            if let Some(sequence) = self.try_enqueue(&notify) {
                return TurnWaiter {
                    turn: Arc::clone(&self.turn),
                    notify,
                    origin_id: self.origin_id,
                    sequence,
                    active: true,
                };
            }
            space.await;
        }
    }

    fn try_enqueue(&self, notify: &Arc<Notify>) -> Option<u64> {
        let id = self.origin_id;
        let mut state = lock(&self.turn.state);
        if state.queued >= MAX_TURN_QUEUE {
            return None;
        }
        let sequence = state.next_sequence;
        state.next_sequence = state.next_sequence.saturating_add(1);
        let Some(Some(queue)) = state.origins.get_mut(id) else {
            return None;
        };
        if queue.head.is_none() {
            queue.head = Some((sequence, Arc::clone(notify)));
            let key = (Reverse(queue.demand), sequence, id);
            state.order.insert(key);
        } else {
            queue.tail.insert(sequence, Arc::clone(notify));
        }
        state.queued = state.queued.saturating_add(1);
        Turnstile::dispatch(&mut state);
        Some(sequence)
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

    fn remove_waiter(state_ref: &mut TurnState, id: usize, sequence: u64) -> bool {
        let Some(Some(queue)) = state_ref.origins.get_mut(id) else {
            return false;
        };
        if queue
            .head
            .as_ref()
            .is_some_and(|(first, _)| *first == sequence)
        {
            state_ref
                .order
                .remove(&(Reverse(queue.demand), sequence, id));
            drop(queue.pop());
            if let Some(next) = queue.priority(id) {
                state_ref.order.insert(next);
            }
        } else if queue.tail.remove(&sequence).is_none() {
            return false;
        }
        state_ref.queued = state_ref.queued.saturating_sub(1);
        Self::release_origin(state_ref, id);
        true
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
        } else if !Self::remove_waiter(&mut state, id, sequence) {
            return;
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

#[derive(Default)]
struct Mix {
    http1: AtomicU32,
    http2: AtomicU32,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(super) struct RatePolicy {
    rate: u32,
    pinned: bool,
}

pub(super) fn rate_policy(pinned: Option<u32>, upstream: bool) -> RatePolicy {
    match pinned {
        Some(rate) => RatePolicy { rate, pinned: true },
        None if upstream => RatePolicy {
            rate: MAX_RATE,
            pinned: true,
        },
        None => RatePolicy {
            rate: INITIAL_RATE,
            pinned: false,
        },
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

        pace.next = pace.earliest(now);
        pace
    }

    fn earliest(&self, now: Instant) -> Instant {
        match now.checked_sub(self.interval().saturating_mul(BURST)) {
            Some(earliest) => earliest,
            None => now,
        }
    }

    fn interval(&self) -> Duration {
        let nanos = 1_000_000_000_u64
            .checked_div(u64::from(self.rate))
            .unwrap_or(1);
        Duration::from_nanos(nanos)
    }

    fn roll(&mut self, now: Instant, mix: &Mix) {
        if now.saturating_duration_since(self.epoch) < EPOCH {
            return;
        }
        let before = self.rate;
        self.adjust(now);
        self.trace_rate_change(before);
        self.trace_epoch(before, mix);
        self.reset_epoch(now);
    }

    fn trace_rate_change(&self, before: u32) {
        if self.rate != before {
            tracing::trace!(target: "inventory_sched", kind = "dial_rate", rate = self.rate,
                previous = before, connected = self.connected, slow = self.slow,
                base_us = duration_us(self.base), current_us = duration_us(self.current),
                waiting = self.waiting, bytes_written = self.bytes_written,
                over_one_second = self.over_one_second, budget = self.rate);
        }
    }

    fn trace_epoch(&self, before: u32, mix: &Mix) {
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
    }

    fn reset_epoch(&mut self, now: Instant) {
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
        self.rate = match self.rate.checked_div(2) {
            Some(rate) => rate.max(MIN_RATE),
            None => MIN_RATE,
        };
        self.hold_until = match now.checked_add(HOLD) {
            Some(hold_until) => hold_until,
            None => now,
        };
    }

    fn adjust(&mut self, now: Instant) {
        if self.pinned || now < self.hold_until {
            return;
        }
        let tolerated = match self.connected.checked_div(32) {
            Some(tolerated) => tolerated.max(2),
            None => 2,
        };
        if self.slow >= tolerated {
            self.reduce_for_stall(now);
            return;
        }
        if !self.limited {
            return;
        }
        self.adjust_limited(now);
    }

    fn adjust_limited(&mut self, now: Instant) {
        let pressure = self.regional_pressure();
        if pressure.is_gt() {
            self.rate = match self
                .rate
                .checked_mul(4)
                .and_then(|rate| rate.checked_div(5))
            {
                Some(rate) => rate.max(MIN_RATE),
                None => MIN_RATE,
            };
            self.hold_until = match now.checked_add(CONGESTION_HOLD) {
                Some(hold_until) => hold_until,
                None => now,
            };
            return;
        }
        if pressure.is_lt() && self.slow == 0 {
            let step = (self.rate / 32).min(self.connected);
            self.rate = self.rate.saturating_add(step).min(MAX_RATE);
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
        self.next = match at.checked_add(self.interval()) {
            Some(next) => next,
            None => at,
        };
    }

    fn begin_sample(&mut self, now: Instant, mix: &Mix) {
        self.roll(now, mix);
        self.connected = self.connected.saturating_add(1);
    }

    fn sample(&mut self, now: Instant, host: &str, tcp: Duration, tls: Duration, slow: bool) {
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

    fn stalled(&mut self, now: Instant, host: &str, failure: &super::deadline::SetupFailure) {
        let super::deadline::Timing { tcp, tls, .. } = failure.timing;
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
    let micros = match duration {
        Some(duration) => duration.as_micros(),
        None => return u64::MAX,
    };
    u64::try_from(micros).unwrap_or(u64::MAX)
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
        let converted_name = Arc::<str>::from(name);
        let origin = Arc::new(Origin {
            name: Arc::clone(&converted_name),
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
            origins.retain(|_, item_origin| Arc::strong_count(item_origin) > 1);
        }
        if origins.len() >= MAX_ORIGINS {
            return origin;
        }
        origins.insert(converted_name, Arc::clone(&origin));
        origin
    }

    pub(super) async fn enter(&self, name: &str) -> DialSlot {
        let queued = Instant::now();
        let origin = self.origin(name);
        let demand = self.turn.register(Arc::clone(&origin.name)).await;
        let (protocol, capacity) = loop {
            let changed = origin.changed.notified();
            tokio::pin!(changed);
            changed.as_mut().enable();
            if let Some(admitted) = self.try_admit(&origin) {
                break admitted;
            }
            changed.await;
        };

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

    #[cfg(test)]
    pub(super) fn sample(&self, slow: bool) {
        self.sample_tcp("", Duration::ZERO, Duration::ZERO, slow);
    }

    pub(super) fn failed(&self, host: &str, failure: &super::deadline::SetupFailure) {
        let waiting = self.turn.waiting();
        let bytes = self.bytes_written.swap(0, Ordering::Relaxed);
        {
            let mut pace = lock(&self.pace);
            let now = Instant::now();
            pace.waiting = waiting;
            pace.add_bytes(bytes);
            pace.begin_sample(now, &self.mix);
            pace.stalled(now, host, failure);
        }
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
            let now = Instant::now();
            pace.begin_sample(now, &self.mix);
            pace.sample(now, host, tcp, tls, stalled);
        }
        if (stalled || tcp >= Duration::from_secs(1))
            && let Some(upstream) = &self.upstream
        {
            upstream.stalled();
        }
    }

    fn try_admit(&self, origin: &Origin) -> Option<(Protocol, usize)> {
        let mut state = lock(&origin.state);
        if state.dialing >= state.limit() {
            return None;
        }
        state.dialing = state.dialing.saturating_add(1);
        let capacity = state.recent.saturating_add(state.dialing);
        Some((state.protocol, capacity))
    }

    pub(super) fn record_bytes(&self, bytes: usize) {
        let converted_bytes = u64::try_from(bytes).unwrap_or(u64::MAX);
        if let Some(upstream) = &self.upstream {
            upstream.wrote(converted_bytes);
        }
        self.bytes_written
            .fetch_add(converted_bytes, Ordering::Relaxed);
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

    pub(super) fn connected(mut self, http2: bool, tcp: Duration) {
        self.settle(Some(if http2 {
            Protocol::Http2
        } else {
            let now = Instant::now();
            let grace = tcp.saturating_mul(2).min(MAX_HTTP1_HANDOFF);
            Protocol::Http1 {
                reuse_until: match now.checked_add(grace) {
                    Some(reuse_until) => reuse_until,
                    None => now,
                },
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
                state.record_protocol(protocol, &self.origin.mix);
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
