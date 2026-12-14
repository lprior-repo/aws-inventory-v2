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
use std::collections::{BinaryHeap, HashMap};
use std::sync::atomic::{AtomicU32, Ordering};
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
/// Two traced sweeps sustained about 2,600 new connections per second before
/// any SYN was retransmitted.
const INITIAL_RATE: u32 = 2_000;
const MIN_RATE: u32 = 250;
const MAX_RATE: u32 = 32_000;
/// Dials that may leave together after an idle spell.
const BURST: u32 = 64;
const EPOCH: Duration = Duration::from_millis(250);
/// A slow connect reports congestion a second late. Hold a reduced rate long
/// enough for dials sent at that rate to report back.
const HOLD: Duration = Duration::from_secs(2);
const MAX_ORIGINS: usize = 65_536;
/// Departures handed back by abandoned dials that the pace still remembers.
const MAX_RETURNED: usize = 4_096;
/// Optional starting rate in dials per second, for a measured network.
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
    state: Mutex<OriginState>,
    changed: Notify,
    mix: Arc<Mix>,
}

/// Origins by the protocol their first connection negotiated.
#[derive(Default)]
struct Mix {
    http1: AtomicU32,
    http2: AtomicU32,
}

struct Pace {
    rate: u32,
    next: Instant,
    epoch: Instant,
    connected: u32,
    slow: u32,
    limited: bool,
    hold_until: Instant,
    /// Reserved departures whose dials were dropped while they waited. The
    /// path tolerates a fixed number of new connections per second, so an
    /// unused departure goes to the next dial instead of being lost.
    returned: BinaryHeap<Reverse<Instant>>,
    left: u32,
    abandoned: u32,
}

impl Pace {
    fn new(rate: u32, now: Instant) -> Self {
        let mut pace = Self {
            rate: rate.clamp(MIN_RATE, MAX_RATE),
            next: now,
            epoch: now,
            connected: 0,
            slow: 0,
            limited: false,
            hold_until: now,
            returned: BinaryHeap::new(),
            left: 0,
            abandoned: 0,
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
        let tolerated = self.connected.checked_div(32).unwrap_or(0).max(2);
        let before = self.rate;
        if self.slow >= tolerated {
            self.rate = self.rate.checked_div(2).unwrap_or(MIN_RATE).max(MIN_RATE);
            self.hold_until = now.checked_add(HOLD).unwrap_or(now);
        } else if self.limited && now >= self.hold_until {
            let step = self.rate.checked_div(8).unwrap_or(0);
            self.rate = self.rate.saturating_add(step).min(MAX_RATE);
        }
        if self.rate != before {
            tracing::trace!(target: "inventory_sched", kind = "dial_rate", rate = self.rate,
                previous = before, connected = self.connected, slow = self.slow);
        }
        if self.left > 0 || self.connected > 0 || self.abandoned > 0 {
            tracing::trace!(target: "inventory_sched", kind = "dial", rate = before,
                left = self.left, connected = self.connected, slow = self.slow,
                abandoned = self.abandoned, limited = self.limited,
                http1 = mix.http1.load(Ordering::Relaxed),
                http2 = mix.http2.load(Ordering::Relaxed));
        }
        self.epoch = now;
        self.connected = 0;
        self.slow = 0;
        self.limited = false;
        self.left = 0;
        self.abandoned = 0;
    }

    fn reserve(&mut self, now: Instant, mix: &Mix) -> Instant {
        self.roll(now, mix);
        self.left = self.left.saturating_add(1);
        // A returned departure that has already passed is spent capacity.
        while let Some(Reverse(slot)) = self.returned.pop() {
            if slot >= now {
                self.limited = true;
                return slot;
            }
        }
        let slot = self.next.max(self.earliest(now));
        self.next = slot.checked_add(self.interval()).unwrap_or(slot);
        if slot > now {
            self.limited = true;
        }
        slot
    }

    /// Take back the departure of a dial that was dropped before it left.
    fn give_back(&mut self, slot: Instant) {
        self.left = self.left.saturating_sub(1);
        self.abandoned = self.abandoned.saturating_add(1);
        if self.returned.len() < MAX_RETURNED {
            self.returned.push(Reverse(slot));
        }
    }

    fn sample(&mut self, now: Instant, slow: bool, mix: &Mix) {
        self.roll(now, mix);
        self.connected = self.connected.saturating_add(1);
        if slow {
            self.slow = self.slow.saturating_add(1);
        }
    }
}

pub(super) struct DialGate {
    origins: Mutex<HashMap<Box<str>, Arc<Origin>>>,
    pace: Mutex<Pace>,
    mix: Arc<Mix>,
}

/// Returns a reserved departure to the pace unless the dial leaves on it.
struct Departure<'a> {
    pace: &'a Mutex<Pace>,
    slot: Option<Instant>,
}

impl Drop for Departure<'_> {
    fn drop(&mut self) {
        if let Some(slot) = self.slot.take() {
            lock(self.pace).give_back(slot);
        }
    }
}

impl DialGate {
    pub(super) fn new() -> Self {
        let rate = std::env::var(RATE_VARIABLE)
            .ok()
            .and_then(|value| value.trim().parse::<u32>().ok())
            .unwrap_or(INITIAL_RATE);
        Self::with_rate(rate)
    }

    pub(super) fn with_rate(rate: u32) -> Self {
        Self {
            origins: Mutex::default(),
            pace: Mutex::new(Pace::new(rate, Instant::now())),
            mix: Arc::default(),
        }
    }

    fn origin(&self, name: &str) -> Arc<Origin> {
        let mut origins = lock(&self.origins);
        if let Some(origin) = origins.get(name) {
            return Arc::clone(origin);
        }
        if origins.len() >= MAX_ORIGINS {
            // Forgetting an idle origin costs one probing dial later. Keep
            // every origin that a queued or running dial still refers to.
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

    /// Wait for this origin's turn and for the next paced departure.
    ///
    /// The wait is not part of the connect budget. Dropping the returned slot
    /// before `connected` records a failed or abandoned dial.
    pub(super) async fn enter(&self, name: &str) -> DialSlot {
        let origin = self.origin(name);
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
            origin,
            started: false,
            settled: false,
        };
        if multiplexed {
            tokio::time::sleep(HTTP2_HANDOFF).await;
        }
        let now = Instant::now();
        let departure = lock(&self.pace).reserve(now, &self.mix);
        if departure > now {
            let mut reserved = Departure {
                pace: &self.pace,
                slot: Some(departure),
            };
            tokio::time::sleep_until(departure).await;
            reserved.slot = None;
        }
        slot.started = true;
        slot
    }

    /// Record one finished TCP connect, or one dial that outlived its budget.
    pub(super) fn sample(&self, slow: bool) {
        lock(&self.pace).sample(Instant::now(), slow, &self.mix);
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
}

impl DialSlot {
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
