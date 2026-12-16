use std::collections::{HashMap, VecDeque};
use std::sync::atomic::{AtomicBool, AtomicU32, Ordering};
use std::sync::{Arc, Mutex, MutexGuard, OnceLock, PoisonError};
use std::time::Duration;

use tokio::sync::Notify;
use tokio::time::Instant;

pub const PARALLEL_DIALS: usize = 4;
pub const HTTP2_HANDOFF: Duration = Duration::from_millis(100);
pub const SLOW_CONNECT: Duration = Duration::from_millis(900);
pub const INITIAL_RATE: u32 = 500;
pub const MIN_RATE: u32 = 125;
pub const MAX_RATE: u32 = 32_000;
pub const BURST: u32 = 64;
pub const EPOCH: Duration = Duration::from_millis(250);
pub const HOLD: Duration = Duration::from_secs(2);
pub const RATE_VARIABLE: &str = "INVENTORY_DIAL_RATE";

pub const MAX_SHARDS: usize = 64;

const MAX_ORIGINS: usize = 65_536;
const FNV_OFFSET_BASIS: u64 = 0xcbf2_9ce4_8422_2325;
const FNV_PRIME: u64 = 0x0000_0100_0000_01b3;

fn lock<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(PoisonError::into_inner)
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
enum Protocol {
    Unknown,
    Http1,
    Http2,
}

struct OriginState {
    dialing: usize,
    protocol: Protocol,
    probed: bool,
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
    state: Mutex<OriginState>,
    changed: Notify,
    mix: Arc<Mix>,
}

#[derive(Default)]
struct Mix {
    http1: AtomicU32,
    http2: AtomicU32,
}

struct PacerWaiter {
    notify: Notify,
    cancelled: AtomicBool,
}

impl PacerWaiter {
    fn new() -> Self {
        Self {
            notify: Notify::new(),
            cancelled: AtomicBool::new(false),
        }
    }
}

struct Pace {
    rate: u32,
    pinned: bool,
    next_departure: Instant,
    last_departure_slot: Option<Instant>,
    epoch: Instant,
    connected: u32,
    slow: u32,
    limited: bool,
    hold_until: Instant,
    left: u32,
    abandoned: u32,
    waiters: VecDeque<Arc<PacerWaiter>>,
}

impl Pace {
    fn new(rate: u32, pinned: bool, now: Instant) -> Self {
        let clamped = rate.clamp(MIN_RATE, MAX_RATE);
        let mut pace = Self {
            rate: clamped,
            pinned,
            next_departure: now,
            last_departure_slot: None,
            epoch: now,
            connected: 0,
            slow: 0,
            limited: false,
            hold_until: now,
            left: 0,
            abandoned: 0,
            waiters: VecDeque::new(),
        };
        pace.next_departure = pace.earliest(now);
        pace
    }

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

    fn prune_cancelled_front(&mut self) {
        while let Some(front) = self.waiters.front() {
            if front.cancelled.load(Ordering::Acquire) {
                let _ = self.waiters.pop_front();
            } else {
                break;
            }
        }
    }

    fn notify_head(&mut self) {
        self.prune_cancelled_front();
        if let Some(head) = self.waiters.front() {
            head.notify.notify_one();
        }
    }

    fn roll(&mut self, now: Instant) {
        if now.saturating_duration_since(self.epoch) < EPOCH {
            return;
        }
        let before = self.rate;
        if !self.pinned {
            let tolerated = self.connected.checked_div(32).unwrap_or(0).max(2);
            let demand_limited = self.limited || !self.waiters.is_empty();
            if self.slow >= tolerated {
                if now >= self.hold_until {
                    self.rate = self.rate.checked_div(2).unwrap_or(MIN_RATE).max(MIN_RATE);
                    self.hold_until = now.checked_add(HOLD).unwrap_or(now);
                }
            } else if demand_limited && now >= self.hold_until {
                let step = self.rate.checked_div(8).unwrap_or(0).max(1);
                self.rate = self.rate.saturating_add(step).min(MAX_RATE);
            }
        }
        if self.rate != before {
            if let Some(last) = self.last_departure_slot {
                let updated = last
                    .checked_add(self.interval())
                    .unwrap_or(self.next_departure);
                if updated > now || self.next_departure > now {
                    self.next_departure = updated;
                }
            }
            self.notify_head();
        }
        self.epoch = now;
        self.connected = 0;
        self.slow = 0;
        self.limited = false;
        self.left = 0;
        self.abandoned = 0;
    }

    fn try_depart_or_enqueue(&mut self, now: Instant) -> Option<Arc<PacerWaiter>> {
        self.roll(now);
        self.prune_cancelled_front();
        if self.waiters.is_empty() {
            let slot = self.next_departure.max(self.earliest(now));
            if slot <= now {
                self.last_departure_slot = Some(slot);
                self.next_departure = slot.checked_add(self.interval()).unwrap_or(slot);
                self.left = self.left.saturating_add(1);
                return None;
            }
        }
        self.limited = true;
        let waiter = Arc::new(PacerWaiter::new());
        self.waiters.push_back(Arc::clone(&waiter));
        Some(waiter)
    }

    fn poll_waiter(&mut self, waiter: &Arc<PacerWaiter>, now: Instant) -> WaiterPoll {
        self.roll(now);
        self.prune_cancelled_front();
        let is_head = self
            .waiters
            .front()
            .is_some_and(|front| Arc::ptr_eq(front, waiter));
        if !is_head {
            return WaiterPoll::Queued;
        }
        let slot = self.next_departure.max(self.earliest(now));
        if slot <= now {
            let _ = self.waiters.pop_front();
            self.last_departure_slot = Some(slot);
            self.next_departure = slot.checked_add(self.interval()).unwrap_or(slot);
            self.left = self.left.saturating_add(1);
            self.limited = true;
            self.notify_head();
            WaiterPoll::Departed
        } else {
            self.limited = true;
            WaiterPoll::SleepUntil(slot)
        }
    }

    fn cancel_waiter(&mut self, waiter: &Arc<PacerWaiter>) {
        waiter.cancelled.store(true, Ordering::Release);
        self.abandoned = self.abandoned.saturating_add(1);
        let was_head = self
            .waiters
            .front()
            .is_some_and(|front| Arc::ptr_eq(front, waiter));
        if was_head {
            self.notify_head();
        }
    }

    fn sample_tcp(&mut self, now: Instant, slow_tcp: bool) {
        self.roll(now);
        self.connected = self.connected.saturating_add(1);
        if slow_tcp {
            self.slow = self.slow.saturating_add(1);
        }
    }

    fn sample_slow_tls(&mut self, now: Instant) {
        self.roll(now);
        self.slow = self.slow.saturating_add(1);
    }
}

enum WaiterPoll {
    Departed,
    SleepUntil(Instant),
    Queued,
}

struct WaiterGuard<'a> {
    pace: &'a Mutex<Pace>,
    waiter: Option<Arc<PacerWaiter>>,
}

impl Drop for WaiterGuard<'_> {
    fn drop(&mut self) {
        if let Some(waiter) = self.waiter.take() {
            lock(self.pace).cancel_waiter(&waiter);
        }
    }
}

pub struct DialGate {
    origins: Mutex<HashMap<Box<str>, Arc<Origin>>>,
    pace: Mutex<Pace>,
    mix: Arc<Mix>,
}

impl Default for DialGate {
    fn default() -> Self {
        Self::new()
    }
}

impl DialGate {
    pub fn new() -> Self {
        match std::env::var(RATE_VARIABLE)
            .ok()
            .and_then(|value| value.trim().parse::<u32>().ok())
        {
            Some(rate) => Self::with_pinned_rate(rate),
            None => Self::with_rate(INITIAL_RATE),
        }
    }

    pub fn with_rate(rate: u32) -> Self {
        Self {
            origins: Mutex::default(),
            pace: Mutex::new(Pace::new(rate, false, Instant::now())),
            mix: Arc::default(),
        }
    }

    pub fn with_pinned_rate(rate: u32) -> Self {
        Self {
            origins: Mutex::default(),
            pace: Mutex::new(Pace::new(rate, true, Instant::now())),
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
        let origin = Arc::new(Origin {
            state: Mutex::new(OriginState {
                dialing: 0,
                protocol: Protocol::Unknown,
                probed: false,
                counted: false,
            }),
            changed: Notify::new(),
            mix: Arc::clone(&self.mix),
        });
        origins.insert(name.into(), Arc::clone(&origin));
        origin
    }

    pub async fn enter(&self, name: &str) -> DialSlot {
        let origin = self.origin(name);
        let multiplexed = loop {
            let changed = origin.changed.notified();
            tokio::pin!(changed);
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

        let mut slot = DialSlot {
            origin,
            started: false,
            settled: false,
        };
        if multiplexed {
            tokio::time::sleep(HTTP2_HANDOFF).await;
        }

        let waiter = {
            let now = Instant::now();
            lock(&self.pace).try_depart_or_enqueue(now)
        };
        if let Some(waiter) = waiter {
            let mut guard = WaiterGuard {
                pace: &self.pace,
                waiter: Some(Arc::clone(&waiter)),
            };
            loop {
                let poll = {
                    let now = Instant::now();
                    lock(&self.pace).poll_waiter(&waiter, now)
                };
                match poll {
                    WaiterPoll::Departed => {
                        guard.waiter = None;
                        break;
                    }
                    WaiterPoll::Queued => {
                        waiter.notify.notified().await;
                    }
                    WaiterPoll::SleepUntil(deadline) => {
                        tokio::select! {
                            biased;
                            () = waiter.notify.notified() => {}
                            () = tokio::time::sleep_until(deadline) => {}
                        }
                    }
                }
            }
        }

        slot.started = true;
        slot
    }

    pub fn sample(&self, slow_tcp: bool) {
        lock(&self.pace).sample_tcp(Instant::now(), slow_tcp);
    }

    pub fn sample_slow_tls(&self) {
        lock(&self.pace).sample_slow_tls(Instant::now());
    }

    pub fn rate(&self) -> u32 {
        lock(&self.pace).rate
    }

    pub fn is_pinned(&self) -> bool {
        lock(&self.pace).pinned
    }

    pub fn protocol_mix(&self) -> (u32, u32) {
        (
            self.mix.http1.load(Ordering::Relaxed),
            self.mix.http2.load(Ordering::Relaxed),
        )
    }
}

pub struct DialSlot {
    origin: Arc<Origin>,
    started: bool,
    settled: bool,
}

impl DialSlot {
    pub fn connected(mut self, http2: bool) {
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
                None if self.started => {
                    state.probed = true;
                    state.protocol = Protocol::Unknown;
                }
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

#[cold]
fn fallback_gate() -> &'static DialGate {
    static FALLBACK: OnceLock<DialGate> = OnceLock::new();
    FALLBACK.get_or_init(|| DialGate::with_rate(MIN_RATE))
}

pub struct ShardedDialGate {
    shards: Box<[DialGate]>,
}

impl ShardedDialGate {
    #[must_use]
    pub fn new(num_shards: usize, total_rate: u32, pinned: bool) -> Self {
        let count = num_shards.clamp(1, MAX_SHARDS);
        let count_u32 = u32::try_from(count).unwrap_or(1);
        let per_shard_rate = total_rate
            .checked_div(count_u32)
            .unwrap_or(MIN_RATE)
            .max(MIN_RATE);
        let mut shards = Vec::with_capacity(count);
        for _ in 0..count {
            let gate = if pinned {
                DialGate::with_pinned_rate(per_shard_rate)
            } else {
                DialGate::with_rate(per_shard_rate)
            };
            shards.push(gate);
        }
        Self {
            shards: shards.into_boxed_slice(),
        }
    }

    #[must_use]
    pub fn shard_count(&self) -> usize {
        self.shards.len()
    }

    #[must_use]
    pub fn shard_index(&self, origin: &str) -> usize {
        let mut hash = FNV_OFFSET_BASIS;
        for &byte in origin.as_bytes() {
            hash ^= u64::from(byte);
            hash = hash.wrapping_mul(FNV_PRIME);
        }
        let len = u64::try_from(self.shards.len()).unwrap_or(1);
        let rem = hash.checked_rem(len).unwrap_or(0);
        usize::try_from(rem).unwrap_or(0)
    }

    #[must_use]
    pub fn shard_for(&self, origin: &str) -> &DialGate {
        if let Some(gate) = self.shards.get(self.shard_index(origin)) {
            gate
        } else {
            fallback_gate()
        }
    }

    pub async fn enter(&self, origin: &str) -> DialSlot {
        self.shard_for(origin).enter(origin).await
    }

    pub fn sample(&self, origin: &str, slow: bool) {
        self.shard_for(origin).sample(slow);
    }

    pub fn sample_slow_tls(&self, origin: &str) {
        self.shard_for(origin).sample_slow_tls();
    }

    #[must_use]
    pub fn total_rate(&self) -> u32 {
        self.shards
            .iter()
            .fold(0_u32, |acc, shard| acc.saturating_add(shard.rate()))
    }

    #[must_use]
    pub fn protocol_mix(&self) -> (u32, u32) {
        self.shards.iter().fold((0_u32, 0_u32), |(h1, h2), shard| {
            let (s1, s2) = shard.protocol_mix();
            (h1.saturating_add(s1), h2.saturating_add(s2))
        })
    }
}

#[cfg(test)]
mod tests {
    use std::sync::Arc;
    use std::time::Duration;

    use tokio::time::Instant;

    use super::{
        BURST, DialGate, EPOCH, HOLD, HTTP2_HANDOFF, INITIAL_RATE, MAX_RATE, MAX_SHARDS, MIN_RATE,
        PARALLEL_DIALS, ShardedDialGate,
    };

    type TestResult<T = ()> = Result<T, Box<dyn std::error::Error>>;

    fn ensure(condition: bool, message: &str) -> TestResult {
        if condition {
            Ok(())
        } else {
            Err(message.into())
        }
    }

    async fn settled() {
        for _ in 0..8 {
            tokio::task::yield_now().await;
        }
    }

    #[tokio::test(start_paused = true)]
    async fn unknown_origin_admits_one_probe_then_http1_dials_in_parallel() -> TestResult {
        let gate = Arc::new(DialGate::with_rate(MAX_RATE));
        let probe = gate.enter("https://one.test").await;
        let queued: Vec<_> = (0..PARALLEL_DIALS.saturating_add(1))
            .map(|_| {
                let gate = Arc::clone(&gate);
                tokio::spawn(async move { gate.enter("https://one.test").await })
            })
            .collect();
        settled().await;
        ensure(
            queued.iter().all(|dial| !dial.is_finished()),
            "a second dial left before the probe finished",
        )?;
        probe.connected(false);
        settled().await;
        let admitted = queued.iter().filter(|dial| dial.is_finished()).count();
        ensure(
            admitted == PARALLEL_DIALS,
            "HTTP/1 origin did not admit PARALLEL_DIALS (= 4) concurrent dials",
        )?;
        ensure(
            gate.protocol_mix() == (1, 0),
            "protocol mix did not record HTTP/1 origin",
        )?;
        for dial in queued {
            dial.abort();
        }
        Ok(())
    }

    #[tokio::test(start_paused = true)]
    async fn other_origins_are_not_held_by_a_pending_probe() -> TestResult {
        let gate = DialGate::with_rate(MAX_RATE);
        let _first = gate.enter("https://one.test").await;
        let started = Instant::now();
        let _second = gate.enter("https://two.test").await;
        ensure(
            started.elapsed() < Duration::from_millis(5),
            "an unrelated origin waited for another origin's probe",
        )
    }

    #[tokio::test(start_paused = true)]
    async fn http2_origin_holds_queued_dials_for_the_pool_handoff() -> TestResult {
        let gate = Arc::new(DialGate::with_rate(MAX_RATE));
        gate.enter("https://two.test").await.connected(true);
        let started = Instant::now();
        let waiter = {
            let gate = Arc::clone(&gate);
            tokio::spawn(async move { gate.enter("https://two.test").await })
        };
        let behind = {
            let gate = Arc::clone(&gate);
            tokio::spawn(async move { gate.enter("https://two.test").await })
        };
        settled().await;
        ensure(
            !waiter.is_finished() && !behind.is_finished(),
            "a dial to a live HTTP/2 origin left without waiting for the pool",
        )?;
        waiter.abort();
        settled().await;
        ensure(
            !behind.is_finished(),
            "the next queued dial skipped its own hand-off wait",
        )?;
        let slot = behind.await?;
        ensure(
            started.elapsed() >= HTTP2_HANDOFF,
            "a replacement dial left before the hand-off wait ended",
        )?;
        drop(slot);
        let first = gate.enter("https://two.test").await;
        let second = gate.enter("https://two.test").await;
        drop((first, second));
        Ok(())
    }

    #[tokio::test(start_paused = true)]
    async fn failed_probe_lets_the_remaining_requests_dial_together() -> TestResult {
        let gate = Arc::new(DialGate::with_rate(MAX_RATE));
        let probe = gate.enter("https://dead.test").await;
        let queued: Vec<_> = (0..3)
            .map(|_| {
                let gate = Arc::clone(&gate);
                tokio::spawn(async move { gate.enter("https://dead.test").await })
            })
            .collect();
        settled().await;
        drop(probe);
        settled().await;
        ensure(
            queued.iter().all(tokio::task::JoinHandle::is_finished),
            "requests behind a failed probe still dialed one at a time",
        )
    }

    #[tokio::test(start_paused = true)]
    async fn abandoning_a_queued_dial_keeps_the_probe_exclusive() -> TestResult {
        let gate = Arc::new(DialGate::with_rate(MAX_RATE));
        let probe = gate.enter("https://one.test").await;
        let abandoned = {
            let gate = Arc::clone(&gate);
            tokio::spawn(async move { gate.enter("https://one.test").await })
        };
        let waiting = {
            let gate = Arc::clone(&gate);
            tokio::spawn(async move { gate.enter("https://one.test").await })
        };
        settled().await;
        abandoned.abort();
        settled().await;
        ensure(
            !waiting.is_finished(),
            "dropping a queued dial released the probe's place",
        )?;
        probe.connected(true);
        waiting.abort();
        Ok(())
    }

    #[tokio::test(start_paused = true)]
    async fn departures_are_spaced_after_the_burst() -> TestResult {
        let gate = DialGate::with_pinned_rate(MIN_RATE);
        let dials = BURST.saturating_add(50);
        let started = Instant::now();
        for index in 0..dials {
            let _slot = gate.enter(&format!("https://host-{index}.test")).await;
        }
        let interval = Duration::from_secs(1)
            .checked_div(MIN_RATE)
            .ok_or("zero rate")?;
        let floor = interval.saturating_mul(49);
        ensure(
            started.elapsed() >= floor,
            "dials beyond the burst left faster than the pace",
        )?;
        ensure(
            started.elapsed() <= interval.saturating_mul(60),
            "pacing delayed dials far beyond the configured rate",
        )
    }

    #[tokio::test(start_paused = true)]
    async fn halving_occurs_at_most_once_per_hold_period() -> TestResult {
        let gate = DialGate::with_rate(2_000);
        gate.sample(true);
        gate.sample(true);
        tokio::time::advance(EPOCH).await;
        gate.sample(false);
        ensure(gate.rate() == 1_000, "first slow epoch did not halve rate")?;

        for _ in 0..4 {
            gate.sample(true);
            gate.sample(true);
            tokio::time::advance(EPOCH).await;
            gate.sample(false);
            ensure(
                gate.rate() == 1_000,
                "rate halved a second time during the HOLD period",
            )?;
        }

        tokio::time::advance(HOLD).await;
        gate.sample(true);
        gate.sample(true);
        tokio::time::advance(EPOCH).await;
        gate.sample(false);
        ensure(
            gate.rate() == 500,
            "rate did not halve again after HOLD elapsed",
        )
    }

    #[tokio::test(start_paused = true)]
    async fn slow_tls_does_not_double_count_connected() -> TestResult {
        let gate = DialGate::with_rate(INITIAL_RATE);
        for _ in 0..95 {
            gate.sample(false);
        }
        gate.sample_slow_tls();
        gate.sample_slow_tls();
        tokio::time::advance(EPOCH).await;
        gate.sample(false);
        ensure(
            gate.rate() == INITIAL_RATE.checked_div(2).unwrap_or(MIN_RATE),
            "sample_slow_tls double-counted connected and prevented expected halving",
        )
    }

    #[tokio::test(start_paused = true)]
    async fn pinned_rate_never_adapts() -> TestResult {
        let gate = DialGate::with_pinned_rate(1_000);
        ensure(gate.is_pinned(), "gate should report pinned")?;
        for _ in 0..10 {
            gate.sample(true);
        }
        tokio::time::advance(EPOCH).await;
        gate.sample(false);
        ensure(gate.rate() == 1_000, "pinned rate halved on slow connects")?;

        tokio::time::advance(HOLD).await;
        for index in 0..500_u32 {
            let _slot = gate.enter(&format!("https://pin-{index}.test")).await;
        }
        ensure(gate.rate() == 1_000, "pinned rate climbed under demand")
    }

    #[tokio::test(start_paused = true)]
    async fn rate_reduction_applies_immediately_to_already_queued_dials() -> TestResult {
        let gate = Arc::new(DialGate::with_rate(500));
        gate.sample(true);
        gate.sample(true);
        tokio::time::advance(EPOCH.saturating_sub(Duration::from_millis(1))).await;

        for index in 0..=BURST {
            let _slot = gate.enter(&format!("https://burst-{index}.test")).await;
        }
        let queued: Vec<_> = (0..10_u32)
            .map(|index| {
                let gate = Arc::clone(&gate);
                tokio::spawn(async move {
                    let _slot = gate.enter(&format!("https://q-{index}.test")).await;
                    Instant::now()
                })
            })
            .collect();
        settled().await;
        ensure(
            gate.rate() == 500,
            "rate should still be 500 before epoch rolls",
        )?;

        tokio::time::advance(Duration::from_millis(1)).await;
        gate.sample(false);
        ensure(gate.rate() == 250, "rate did not halve to 250")?;

        let mut departures = Vec::new();
        for handle in queued {
            departures.push(handle.await?);
        }
        let first = departures
            .first()
            .copied()
            .ok_or("missing first departure")?;
        let last = departures.last().copied().ok_or("missing last departure")?;
        let span = last.saturating_duration_since(first);
        ensure(
            span >= Duration::from_millis(32),
            "rate reduction did not immediately slow down already-queued dials",
        )
    }

    #[tokio::test(start_paused = true)]
    async fn fifo_order_and_abandoned_waiter_handoff() -> TestResult {
        let gate = Arc::new(DialGate::with_rate(MIN_RATE));
        for index in 0..=BURST {
            let _slot = gate.enter(&format!("https://burst-{index}.test")).await;
        }
        let interval = Duration::from_secs(1)
            .checked_div(MIN_RATE)
            .ok_or("zero rate")?;
        let started = Instant::now();

        let abandoned = {
            let gate = Arc::clone(&gate);
            tokio::spawn(async move { gate.enter("https://abandoned.test").await })
        };
        settled().await;
        let second = {
            let gate = Arc::clone(&gate);
            tokio::spawn(async move {
                let _slot = gate.enter("https://second.test").await;
                Instant::now()
            })
        };
        settled().await;
        let third = {
            let gate = Arc::clone(&gate);
            tokio::spawn(async move {
                let _slot = gate.enter("https://third.test").await;
                Instant::now()
            })
        };
        settled().await;

        abandoned.abort();
        settled().await;

        let t2 = second.await?;
        let t3 = third.await?;
        ensure(t2 <= t3, "FIFO ordering violated")?;
        ensure(
            t2.saturating_duration_since(started) <= interval.saturating_mul(2),
            "second waiter did not inherit abandoned head slot promptly",
        )?;
        ensure(
            t3.saturating_duration_since(started) <= interval.saturating_mul(3),
            "third waiter was delayed beyond expected interval",
        )
    }

    #[tokio::test(start_paused = true)]
    async fn clean_demand_restores_rate_after_hold() -> TestResult {
        let gate = DialGate::with_rate(2_000);
        gate.sample(true);
        gate.sample(true);
        tokio::time::advance(EPOCH).await;
        gate.sample(false);
        ensure(gate.rate() == 1_000, "rate did not halve")?;

        for index in 0..200_u32 {
            let _slot = gate.enter(&format!("https://hold-{index}.test")).await;
        }
        ensure(gate.rate() == 1_000, "rate climbed during HOLD")?;

        tokio::time::advance(HOLD).await;
        for index in 0..600_u32 {
            let _slot = gate.enter(&format!("https://climb-{index}.test")).await;
        }
        ensure(
            gate.rate() > 1_000,
            "sustained clean demand did not raise rate after HOLD",
        )
    }

    #[test]
    fn sharded_gate_clamps_shard_count_and_splits_rate() -> TestResult {
        let zero = ShardedDialGate::new(0, 1_000, false);
        ensure(zero.shard_count() == 1, "zero shards did not clamp to 1")?;
        ensure(zero.total_rate() == 1_000, "single shard rate mismatch")?;

        let huge = ShardedDialGate::new(256, 1_000, false);
        ensure(
            huge.shard_count() == MAX_SHARDS,
            "excessive shard count did not clamp to MAX_SHARDS",
        )?;
        ensure(
            huge.shard_for("https://a.test").rate() == MIN_RATE,
            "per-shard rate did not floor at MIN_RATE",
        )?;

        let pinned = ShardedDialGate::new(4, 2_000, true);
        ensure(pinned.shard_count() == 4, "expected 4 shards")?;
        ensure(
            pinned.shard_for("https://pin.test").rate() == 500,
            "expected 2000 / 4 = 500 per shard",
        )?;
        ensure(
            pinned.shard_for("https://pin.test").is_pinned(),
            "pinned flag was not propagated to shards",
        )?;

        let floored = ShardedDialGate::new(4, 200, false);
        ensure(
            floored.shard_for("https://low.test").rate() == MIN_RATE,
            "low total_rate did not floor per-shard rate at MIN_RATE",
        )
    }

    #[test]
    fn sharded_gate_hashes_origins_deterministically() -> TestResult {
        let gate_a = ShardedDialGate::new(4, 2_000, false);
        let gate_b = ShardedDialGate::new(4, 2_000, false);
        let origins = [
            "https://s3.us-east-1.amazonaws.com",
            "https://ec2.eu-west-1.amazonaws.com",
            "https://iam.amazonaws.com",
            "https://dynamodb.ap-northeast-1.amazonaws.com",
            "https://sts.us-west-2.amazonaws.com",
            "",
        ];
        for origin in origins {
            let idx_a = gate_a.shard_index(origin);
            let idx_a_repeat = gate_a.shard_index(origin);
            let idx_b = gate_b.shard_index(origin);
            ensure(idx_a < 4, "shard index out of bounds")?;
            ensure(
                idx_a == idx_a_repeat,
                "shard_index was not deterministic across repeated calls",
            )?;
            ensure(
                idx_a == idx_b,
                "shard_index differed across independent ShardedDialGate instances",
            )?;
            ensure(
                std::ptr::eq(gate_a.shard_for(origin), gate_a.shard_for(origin)),
                "shard_for did not return the same DialGate reference",
            )?;
        }
        Ok(())
    }

    #[test]
    fn sharded_gate_distributes_origins_balanced_across_four_shards() -> TestResult {
        let gate = ShardedDialGate::new(4, 2_000, false);
        let mut counts = [0_usize; 4];
        for i in 0..400_u32 {
            let origin = format!("https://svc-{i}.us-east-1.amazonaws.com");
            let idx = gate.shard_index(&origin);
            let slot = counts.get_mut(idx).ok_or("shard index out of range")?;
            *slot = slot.saturating_add(1);
        }
        for count in counts {
            ensure(
                (70..=130).contains(&count),
                "origin distribution across 4 shards was unbalanced",
            )?;
        }
        Ok(())
    }

    #[tokio::test(start_paused = true)]
    async fn sharded_gate_halves_rates_independently_per_shard() -> TestResult {
        let gate = ShardedDialGate::new(4, 4_000, false);
        let mut shard_origins: [Option<String>; 4] = [None, None, None, None];
        for i in 0..1_000_u32 {
            let candidate = format!("https://origin-{i}.aws.test");
            let idx = gate.shard_index(&candidate);
            if let Some(slot) = shard_origins.get_mut(idx)
                && slot.is_none()
            {
                *slot = Some(candidate);
            }
            if shard_origins.iter().all(Option::is_some) {
                break;
            }
        }
        let origin_0 = shard_origins[0]
            .as_deref()
            .ok_or("failed to find origin for shard 0")?;
        let origin_1 = shard_origins[1]
            .as_deref()
            .ok_or("failed to find origin for shard 1")?;
        let origin_2 = shard_origins[2]
            .as_deref()
            .ok_or("failed to find origin for shard 2")?;
        let origin_3 = shard_origins[3]
            .as_deref()
            .ok_or("failed to find origin for shard 3")?;

        gate.enter(origin_0).await.connected(true);
        ensure(
            gate.protocol_mix() == (0, 1),
            "sharded protocol_mix did not reflect HTTP/2 connection",
        )?;

        gate.sample(origin_0, true);
        gate.sample_slow_tls(origin_0);

        tokio::time::advance(EPOCH).await;

        for origin in [origin_0, origin_1, origin_2, origin_3] {
            gate.sample(origin, false);
        }

        ensure(
            gate.shard_for(origin_0).rate() == 500,
            "congested shard 0 did not halve from 1000 to 500",
        )?;
        for origin in [origin_1, origin_2, origin_3] {
            ensure(
                gate.shard_for(origin).rate() == 1_000,
                "uncongested peer shard rate changed when only shard 0 was slow",
            )?;
        }
        ensure(
            gate.total_rate() == 3_500,
            "aggregate total_rate did not reflect independent shard halving",
        )
    }
}
