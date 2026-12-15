use std::collections::{BTreeMap, HashMap};
use std::hash::{Hash, Hasher};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::time::Duration;

use tokio::sync::oneshot;
use tokio::time::Instant;

mod control;
use control::{Control, Sample};
pub use control::{Pressure, TcpCounters};

pub const RATE_VARIABLE: &str = "INVENTORY_SEND_RATE";
const PROBE_WIDTH: u8 = 2;
const EMPTY_CONFIRM: u8 = 2;
const MAX_FAMILIES: usize = 65_536;
const MAX_WAITING: usize = 1 << 20;
const BURST: Duration = Duration::from_millis(5);

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Lane {
    Lead,
    Home,
    Normal,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Outcome {
    Yielded,
    Empty,
    Unknown,
}

#[derive(Clone, Copy, Debug, Eq, Ord, PartialEq, PartialOrd)]
enum Class {
    Lead,
    Yielding,
    Probe,
    Unknown,
    Empty,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
enum Standing {
    Unknown,
    Yielding,
    Empty,
}

struct Family {
    standing: Standing,
    probes: u8,
    empties: u8,
    waiting: BTreeMap<u64, (Class, Lane)>,
}

struct Entry {
    family: Option<u32>,
    release: oneshot::Sender<bool>,
}

struct State {
    families: Vec<Family>,
    interned: HashMap<u64, u32>,
    queue: BTreeMap<(Class, u64), Entry>,
    next_sequence: u64,
    next_departure: Instant,
    driving: bool,
    control: Control,
}

type Feedback = Box<dyn Fn() -> Option<TcpCounters> + Send + Sync>;

struct Inner {
    state: Mutex<State>,
    feedback: Feedback,
    pressure: Arc<Pressure>,
}

#[derive(Clone)]
pub struct Gate {
    inner: Option<Arc<Inner>>,
}

pub struct Ticket<'a> {
    inner: Option<&'a Inner>,
    family: Option<u32>,
    probe: bool,
}

#[must_use]
pub fn family(service: &str, operation: &str) -> u64 {
    let mut hasher = std::collections::hash_map::DefaultHasher::new();
    service.hash(&mut hasher);
    operation.hash(&mut hasher);
    hasher.finish()
}

fn pinned_rate() -> Option<u32> {
    std::env::var(RATE_VARIABLE)
        .ok()
        .and_then(|value| value.trim().parse::<u32>().ok())
}

fn lock(state: &Mutex<State>) -> MutexGuard<'_, State> {
    state.lock().unwrap_or_else(PoisonError::into_inner)
}

impl Default for Gate {
    fn default() -> Self {
        Self::new()
    }
}

impl Gate {
    #[must_use]
    pub fn new() -> Self {
        match pinned_rate() {
            Some(0) => Self::unpaced(),
            Some(rate) => Self::with_signals(
                rate,
                true,
                Arc::default(),
                Box::new(control::kernel_counters),
            ),
            None => Self::with_signals(
                control::INITIAL_RATE,
                false,
                Arc::default(),
                Box::new(control::kernel_counters),
            ),
        }
    }

    #[must_use]
    pub fn unpaced() -> Self {
        Self { inner: None }
    }

    #[must_use]
    pub fn with_signals(
        rate: u32,
        pinned: bool,
        pressure: Arc<Pressure>,
        feedback: Feedback,
    ) -> Self {
        let now = Instant::now();
        Self {
            inner: Some(Arc::new(Inner {
                state: Mutex::new(State {
                    families: Vec::new(),
                    interned: HashMap::new(),
                    queue: BTreeMap::new(),
                    next_sequence: 0,
                    next_departure: now,
                    driving: false,
                    control: Control::new(rate, pinned, now),
                }),
                feedback,
                pressure,
            })),
        }
    }

    #[must_use]
    pub fn pressure(&self) -> Option<Arc<Pressure>> {
        self.inner.as_ref().map(|inner| Arc::clone(&inner.pressure))
    }

    #[must_use]
    pub fn paces(&self) -> bool {
        self.inner.is_some()
    }

    #[must_use]
    pub fn rate(&self) -> Option<u32> {
        self.inner
            .as_ref()
            .map(|inner| lock(&inner.state).control.rate())
    }

    pub async fn admit(&self, family: u64, lane: Lane) -> Ticket<'_> {
        let Some(inner) = self.inner.as_ref() else {
            return Ticket::inert();
        };
        let Ok(runtime) = tokio::runtime::Handle::try_current() else {
            return Ticket::inert();
        };
        let waiting = {
            let mut state = lock(&inner.state);
            let now = Instant::now();
            let family = state.family_id(family);
            if state.queue.is_empty() && !state.driving && state.next_departure <= now {
                state.depart(now);
                state.control.released();
                let probe = state.released(family, None);
                return Ticket {
                    inner: Some(inner),
                    family,
                    probe,
                };
            }
            if state.queue.len() >= MAX_WAITING {
                return Ticket::inert();
            }
            state.control.limited();
            let (sender, receiver) = oneshot::channel();
            state.enqueue(family, lane, sender);
            if !state.driving {
                state.driving = true;
                state.control.resume(now);
                drop(runtime.spawn(drive(Arc::clone(inner))));
            }
            (family, receiver)
        };
        let (family, receiver) = waiting;
        match receiver.await {
            Ok(probe) => Ticket {
                inner: Some(inner),
                family,
                probe,
            },
            Err(_) => Ticket::inert(),
        }
    }
}

impl Ticket<'_> {
    fn inert() -> Self {
        Self {
            inner: None,
            family: None,
            probe: false,
        }
    }

    pub fn settle(mut self, outcome: Outcome) {
        self.finish(outcome);
    }

    fn finish(&mut self, outcome: Outcome) {
        let Some(inner) = self.inner.take() else {
            return;
        };
        lock(&inner.state).settle(self.family, self.probe, outcome);
    }
}

impl Drop for Ticket<'_> {
    fn drop(&mut self) {
        self.finish(Outcome::Unknown);
    }
}

impl State {
    fn family_id(&mut self, key: u64) -> Option<u32> {
        if let Some(id) = self.interned.get(&key) {
            return Some(*id);
        }
        if self.families.len() >= MAX_FAMILIES {
            return None;
        }
        let id = u32::try_from(self.families.len()).ok()?;
        self.families.push(Family {
            standing: Standing::Unknown,
            probes: 0,
            empties: 0,
            waiting: BTreeMap::new(),
        });
        self.interned.insert(key, id);
        Some(id)
    }

    fn family_mut(&mut self, id: Option<u32>) -> Option<&mut Family> {
        let index = usize::try_from(id?).ok()?;
        self.families.get_mut(index)
    }

    fn depart(&mut self, now: Instant) {
        let earliest = now.checked_sub(BURST).unwrap_or(now);
        let from = self.next_departure.max(earliest);
        self.next_departure = from.checked_add(self.control.interval()).unwrap_or(from);
    }

    fn enqueue(&mut self, id: Option<u32>, lane: Lane, release: oneshot::Sender<bool>) {
        let sequence = self.next_sequence;
        self.next_sequence = self.next_sequence.saturating_add(1);
        let class = match self.family_mut(id) {
            Some(family) => {
                let class = family.entry_class(lane);
                family.waiting.insert(sequence, (class, lane));
                class
            }
            None if lane == Lane::Lead => Class::Lead,
            None => Class::Unknown,
        };
        self.queue.insert(
            (class, sequence),
            Entry {
                family: id,
                release,
            },
        );
    }

    fn released(&mut self, id: Option<u32>, queued: Option<(Class, u64)>) -> bool {
        let Some(family) = self.family_mut(id) else {
            return false;
        };
        if let Some((_, sequence)) = queued {
            family.waiting.remove(&sequence);
        }
        if family.standing != Standing::Unknown {
            return false;
        }
        if queued.is_none_or(|(class, _)| class != Class::Probe) {
            family.probes = family.probes.saturating_add(1);
        }
        true
    }

    fn abandoned(&mut self, id: Option<u32>, class: Class, sequence: u64) {
        let Some(family) = self.family_mut(id) else {
            return;
        };
        family.waiting.remove(&sequence);
        if class == Class::Probe && family.standing == Standing::Unknown {
            family.probes = family.probes.saturating_sub(1);
            self.promote(id);
        }
    }

    fn release_due(&mut self, now: Instant) {
        while self.next_departure <= now {
            let Some(((class, sequence), entry)) = self.queue.pop_first() else {
                return;
            };
            let standing_unknown = self
                .family_mut(entry.family)
                .is_some_and(|family| family.standing == Standing::Unknown);
            if entry.release.send(standing_unknown).is_ok() {
                self.released(entry.family, Some((class, sequence)));
                self.depart(now);
                self.control.released();
            } else {
                self.abandoned(entry.family, class, sequence);
            }
        }
        if !self.queue.is_empty() {
            self.control.limited();
        }
    }

    fn promote(&mut self, id: Option<u32>) {
        let mut moved = Vec::new();
        if let Some(family) = self.family_mut(id) {
            if family.standing != Standing::Unknown {
                return;
            }
            for (sequence, (class, _)) in &mut family.waiting {
                if family.probes >= PROBE_WIDTH {
                    break;
                }
                if *class == Class::Unknown {
                    *class = Class::Probe;
                    family.probes = family.probes.saturating_add(1);
                    moved.push(*sequence);
                }
            }
        }
        for sequence in moved {
            self.requeue(Class::Unknown, Class::Probe, sequence);
        }
    }

    fn requeue(&mut self, from: Class, to: Class, sequence: u64) {
        if from != to
            && let Some(entry) = self.queue.remove(&(from, sequence))
        {
            self.queue.insert((to, sequence), entry);
        }
    }

    fn reclass(&mut self, id: Option<u32>, standing: Standing) {
        let mut moves = Vec::new();
        if let Some(family) = self.family_mut(id) {
            family.standing = standing;
            family.probes = 0;
            for (sequence, (class, lane)) in &mut family.waiting {
                let target = match (standing, *lane) {
                    (_, Lane::Lead) => Class::Lead,
                    (Standing::Yielding, _) => Class::Yielding,
                    (Standing::Empty, Lane::Home) => Class::Probe,
                    (Standing::Empty, Lane::Normal) => Class::Empty,
                    (Standing::Unknown, _) => *class,
                };
                if target != *class {
                    moves.push((*class, target, *sequence));
                    *class = target;
                }
            }
        }
        for (from, to, sequence) in moves {
            self.requeue(from, to, sequence);
        }
    }

    fn settle(&mut self, id: Option<u32>, probe: bool, outcome: Outcome) {
        self.control.settled();
        let Some(family) = self.family_mut(id) else {
            return;
        };
        if probe && family.standing == Standing::Unknown {
            family.probes = family.probes.saturating_sub(1);
        }
        match (outcome, family.standing) {
            (Outcome::Yielded, Standing::Unknown | Standing::Empty) => {
                self.reclass(id, Standing::Yielding);
            }
            (Outcome::Empty, Standing::Unknown) => {
                family.empties = family.empties.saturating_add(1);
                if family.empties >= EMPTY_CONFIRM {
                    self.reclass(id, Standing::Empty);
                } else {
                    self.promote(id);
                }
            }
            (Outcome::Unknown, Standing::Unknown) => self.promote(id),
            _ => {}
        }
    }
}

impl Family {
    fn entry_class(&mut self, lane: Lane) -> Class {
        match (lane, self.standing) {
            (Lane::Lead, _) => Class::Lead,
            (_, Standing::Yielding) => Class::Yielding,
            (Lane::Home, Standing::Empty) => Class::Probe,
            (Lane::Normal, Standing::Empty) => Class::Empty,
            (Lane::Home, Standing::Unknown) => {
                self.probes = self.probes.saturating_add(1);
                Class::Probe
            }
            (Lane::Normal, Standing::Unknown) if self.probes < PROBE_WIDTH => {
                self.probes = self.probes.saturating_add(1);
                Class::Probe
            }
            (Lane::Normal, Standing::Unknown) => Class::Unknown,
        }
    }
}

async fn drive(inner: Arc<Inner>) {
    loop {
        let due = lock(&inner.state).control.due(Instant::now());
        let sample = due.then(|| Sample {
            tcp: (inner.feedback)(),
            stalled: inner.pressure.take(),
        });
        let wake = {
            let mut state = lock(&inner.state);
            let now = Instant::now();
            if let Some(sample) = sample {
                let waiting = state.queue.len();
                state.control.adjust(now, sample, waiting);
            }
            state.release_due(now);
            if state.queue.is_empty() {
                state.driving = false;
                return;
            }
            state.next_departure
        };
        tokio::time::sleep_until(wake).await;
    }
}

#[cfg(test)]
mod tests;
