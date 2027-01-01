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
const REGIONS: usize = 64;
const SHARED_REGION: u8 = 63;
const BURST: Duration = Duration::from_millis(5);

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Lane {
    Continuation,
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
    Continuation,
    Lead,
    Home,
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

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
enum RegionalProbe {
    Open,
    Queued(u64),
    Released,
}

struct Family {
    standing: Standing,
    probes: u8,
    regional_probe: RegionalProbe,
    empties: u8,
    yielded: u64,
    waiting: BTreeMap<u64, (Class, Lane, u8)>,
}

type Slot = (Class, u8, u64);

struct Entry {
    family: Option<u32>,
    release: oneshot::Sender<bool>,
}

#[derive(Default)]
struct Queue {
    lanes: BTreeMap<u8, BTreeMap<(Class, u64), Entry>>,
    len: usize,
}

impl Queue {
    fn insert(&mut self, (class, lane, sequence): Slot, entry: Entry) {
        let old = self
            .lanes
            .entry(lane)
            .or_default()
            .insert((class, sequence), entry);
        self.len = self.len.saturating_add(usize::from(old.is_none()));
    }

    fn remove(&mut self, &(class, lane, sequence): &Slot) -> Option<Entry> {
        let entries = self.lanes.get_mut(&lane)?;
        let entry = entries.remove(&(class, sequence))?;
        self.len = self.len.saturating_sub(1);
        if entries.is_empty() {
            self.lanes.remove(&lane);
        }
        Some(entry)
    }

    fn is_empty(&self) -> bool {
        self.lanes.is_empty()
    }

    fn len(&self) -> usize {
        self.len
    }
}

struct State {
    families: Vec<Family>,
    interned: HashMap<u64, u32>,
    located: HashMap<u64, u8>,
    next_region: u8,
    activity: [u32; REGIONS],
    queue: Queue,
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
    region: u8,
    lane: Lane,
    probe: bool,
}

#[must_use]
pub fn family(service: &str, operation: &str) -> u64 {
    let mut hasher = std::collections::hash_map::DefaultHasher::new();
    service.hash(&mut hasher);
    operation.hash(&mut hasher);
    hasher.finish()
}

#[must_use]
pub fn region(name: &str) -> u64 {
    let mut hasher = std::collections::hash_map::DefaultHasher::new();
    name.hash(&mut hasher);
    hasher.finish()
}

fn slot(class: Class, region: u8, sequence: u64) -> Slot {
    let lane = if class == Class::Empty { region } else { 0 };
    (class, lane, sequence)
}

fn pinned_rate() -> Option<u32> {
    std::env::var(RATE_VARIABLE)
        .ok()
        .and_then(|value| value.trim().parse::<u32>().ok())
}

fn lock(state: &Mutex<State>) -> MutexGuard<'_, State> {
    state.lock().unwrap_or_else(PoisonError::into_inner)
}

fn immediate_admission(state: &State, now: Instant) -> bool {
    state.queue.is_empty() && !state.driving && state.next_departure <= now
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
                    located: HashMap::new(),
                    next_region: 0,
                    activity: [0; REGIONS],
                    queue: Queue::default(),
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

    pub async fn admit(&self, family: u64, region: u64, lane: Lane) -> Ticket<'_> {
        let Some(inner) = self.inner.as_ref() else {
            return Ticket::inert();
        };
        let Ok(runtime) = tokio::runtime::Handle::try_current() else {
            return Ticket::inert();
        };
        let now = Instant::now();
        let waiting = {
            let mut state = lock(&inner.state);
            let inner_family = state.family_id(family);
            let inner_region = state.region_id(region);
            if immediate_admission(&state, now) {
                state.depart(now);
                state.control.released();
                state.note_direct_regional_probe(inner_family, inner_region, lane);
                let probe = state.released(inner_family, None);
                return Ticket {
                    inner: Some(inner),
                    family: inner_family,
                    region: inner_region,
                    lane,
                    probe,
                };
            }
            if state.queue.len() >= MAX_WAITING {
                return Ticket::inert();
            }
            state.control.limited();
            let (sender, receiver) = oneshot::channel();
            state.enqueue(inner_family, inner_region, lane, sender);
            if !state.driving {
                state.driving = true;
                state.control.resume(now);
                drop(runtime.spawn(drive(Arc::clone(inner))));
            }
            (inner_family, inner_region, receiver)
        };
        let (next_family, next_region_2, receiver) = waiting;
        match receiver.await {
            Ok(probe) => Ticket {
                inner: Some(inner),
                family: next_family,
                region: next_region_2,
                lane,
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
            region: SHARED_REGION,
            lane: Lane::Normal,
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
        lock(&inner.state).settle(self.family, self.region, self.lane, self.probe, outcome);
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
            regional_probe: RegionalProbe::Open,
            empties: 0,
            yielded: 0,
            waiting: BTreeMap::new(),
        });
        self.interned.insert(key, id);
        Some(id)
    }

    fn region_id(&mut self, key: u64) -> u8 {
        if let Some(id) = self.located.get(&key) {
            return *id;
        }
        if self.next_region >= SHARED_REGION {
            return SHARED_REGION;
        }
        let id = self.next_region;
        self.next_region = id.saturating_add(1);
        self.located.insert(key, id);
        id
    }

    fn credit(&mut self, regions: u64) {
        let mut pending = regions;
        while pending != 0 {
            let region = pending.trailing_zeros();
            pending &= pending.wrapping_sub(1);
            if let Some(score) = usize::try_from(region)
                .ok()
                .and_then(|index| self.activity.get_mut(index))
            {
                *score = score.saturating_add(1);
            }
        }
    }

    fn next_slot(&self) -> Option<Slot> {
        let mut best: Option<(u32, Slot)> = None;
        for (&region, entries) in &self.queue.lanes {
            let (&(class, sequence), _) = entries.first_key_value()?;
            let held = (class, region, sequence);
            if class != Class::Empty {
                return Some(held);
            }
            let score = self.activity.get(usize::from(region)).copied().unwrap_or(0);
            if best.is_none_or(|(top, slot)| score > top || (score == top && sequence < slot.2)) {
                best = Some((score, held));
            }
        }
        best.map(|(_, slot)| slot)
    }

    fn family_mut(&mut self, id: Option<u32>) -> Option<&mut Family> {
        self.family_queue(id).map(|(family, _)| family)
    }

    fn depart(&mut self, now: Instant) {
        let earliest = now.checked_sub(BURST).unwrap_or(now);
        let from = self.next_departure.max(earliest);
        self.next_departure = from.checked_add(self.control.interval()).unwrap_or(from);
    }

    fn enqueue(&mut self, id: Option<u32>, region: u8, lane: Lane, release: oneshot::Sender<bool>) {
        let sequence = self.next_sequence;
        self.next_sequence = self.next_sequence.saturating_add(1);
        let productive = self.productive_region(region);
        let class = match self.family_mut(id) {
            Some(family) => {
                let class = if family.can_open_regional_probe(lane, productive) {
                    family.regional_probe = RegionalProbe::Queued(sequence);
                    Class::Probe
                } else {
                    family.entry_class(lane)
                };
                family.waiting.insert(sequence, (class, lane, region));
                class
            }
            None if lane == Lane::Continuation => Class::Continuation,
            None if lane == Lane::Lead => Class::Lead,
            None if lane == Lane::Home => Class::Home,
            None => Class::Unknown,
        };
        self.queue.insert(
            slot(class, region, sequence),
            Entry {
                family: id,
                release,
            },
        );
    }

    fn productive_region(&self, region: u8) -> bool {
        self.activity
            .get(usize::from(region))
            .is_some_and(|score| *score > 0)
    }

    fn note_direct_regional_probe(&mut self, id: Option<u32>, region: u8, lane: Lane) {
        let productive = self.productive_region(region);
        if let Some(family) = self.family_mut(id)
            && family.can_open_regional_probe(lane, productive)
        {
            family.regional_probe = RegionalProbe::Released;
        }
    }

    fn released(&mut self, id: Option<u32>, queued: Option<(Class, u64)>) -> bool {
        let Some(family) = self.family_mut(id) else {
            return false;
        };
        if let Some((class, sequence)) = queued {
            family.waiting.remove(&sequence);
            if class == Class::Probe && family.regional_probe == RegionalProbe::Queued(sequence) {
                family.regional_probe = RegionalProbe::Released;
            }
        }
        if family.standing != Standing::Unknown {
            return false;
        }
        if queued.is_none_or(|(class, _)| !class.probing()) {
            family.probes = family.probes.saturating_add(1);
        }
        true
    }

    fn abandoned(&mut self, id: Option<u32>, class: Class, sequence: u64) {
        let Some(family) = self.family_mut(id) else {
            return;
        };
        family.waiting.remove(&sequence);
        if class.probing() && family.standing == Standing::Unknown {
            family.probes = family.probes.saturating_sub(1);
            self.promote(id);
        } else if family.regional_probe == RegionalProbe::Queued(sequence) {
            self.refresh_probe(id, sequence);
        }
    }

    fn refresh_probe(&mut self, id: Option<u32>, sequence: u64) -> bool {
        let Some(family) =
            id.and_then(|converted_id| self.families.get_mut(usize::try_from(converted_id).ok()?))
        else {
            return false;
        };
        if family.standing != Standing::Empty || family.regional_probe == RegionalProbe::Released {
            return false;
        }
        let target = family.regional_probe(&self.activity, &self.queue);
        if target == Some(sequence) {
            return false;
        }
        family.regional_probe = target.map_or(RegionalProbe::Open, RegionalProbe::Queued);
        if let Some((class, _, region)) = family.waiting.get_mut(&sequence) {
            Self::requeue(&mut self.queue, *class, Class::Empty, *region, sequence);
            *class = Class::Empty;
        }
        if let Some(next) = target
            && let Some((class, _, region)) = family.waiting.get_mut(&next)
        {
            Self::requeue(&mut self.queue, *class, Class::Probe, *region, next);
            *class = Class::Probe;
        }
        true
    }

    fn release_due(&mut self, now: Instant) {
        while self.next_departure <= now {
            let Some(held) = self.next_slot() else {
                return;
            };
            let (class, lane, sequence) = held;
            if class == Class::Probe
                && let Some(entry) = self
                    .queue
                    .lanes
                    .get(&lane)
                    .and_then(|entries| entries.get(&(class, sequence)))
                && self.refresh_probe(entry.family, sequence)
            {
                continue;
            }
            let Some(entry) = self.queue.remove(&held) else {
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
        if let Some((family, queue)) = self.family_queue(id) {
            if family.standing != Standing::Unknown {
                return;
            }
            for (sequence, (class, _, region)) in &mut family.waiting {
                if family.probes >= PROBE_WIDTH {
                    break;
                }
                if *class == Class::Unknown {
                    *class = Class::Probe;
                    family.probes = family.probes.saturating_add(1);
                    Self::requeue(queue, Class::Unknown, Class::Probe, *region, *sequence);
                }
            }
        }
    }

    fn family_queue(&mut self, id: Option<u32>) -> Option<(&mut Family, &mut Queue)> {
        let index = usize::try_from(id?).ok()?;
        Some((self.families.get_mut(index)?, &mut self.queue))
    }

    fn requeue(queue: &mut Queue, from: Class, to: Class, region: u8, sequence: u64) {
        if let Some(entry) = queue.remove(&slot(from, region, sequence)) {
            queue.insert(slot(to, region, sequence), entry);
        }
    }

    fn reclass(&mut self, id: Option<u32>, standing: Standing) {
        let Some(index) = id.and_then(|value| usize::try_from(value).ok()) else {
            return;
        };
        if let Some(family) = self.families.get_mut(index) {
            family.standing = standing;
            let regional_probe = family.regional_probe(&self.activity, &self.queue);
            if family.regional_probe != RegionalProbe::Released {
                family.regional_probe =
                    regional_probe.map_or(RegionalProbe::Open, RegionalProbe::Queued);
            }
            family.probes = 0;
            let queue = &mut self.queue;
            for (sequence, (class, lane, region)) in &mut family.waiting {
                let target = match (standing, *lane) {
                    (_, Lane::Continuation) => Class::Continuation,
                    (_, Lane::Lead) => Class::Lead,
                    (_, Lane::Home) => Class::Home,
                    (Standing::Yielding, Lane::Normal) => Class::Yielding,
                    (Standing::Empty, Lane::Normal) if regional_probe == Some(*sequence) => {
                        Class::Probe
                    }
                    (Standing::Empty, Lane::Normal) => Class::Empty,
                    (Standing::Unknown, Lane::Normal) => *class,
                };
                if target != *class {
                    Self::requeue(queue, *class, target, *region, *sequence);
                    *class = target;
                }
            }
        }
    }

    fn settle(&mut self, id: Option<u32>, region: u8, lane: Lane, probe: bool, outcome: Outcome) {
        self.control.settled();
        let Some(family) = self.family_mut(id) else {
            return;
        };
        if probe && family.standing == Standing::Unknown {
            family.probes = family.probes.saturating_sub(1);
        }
        let place = 1_u64.checked_shl(u32::from(region)).unwrap_or(0);
        let earned = match outcome {
            Outcome::Yielded => {
                let fresh = family.yielded & place == 0 && family.empties > 0;
                family.yielded |= place;
                if fresh { place } else { 0 }
            }
            Outcome::Empty => {
                let first = family.empties == 0;
                family.empties = family.empties.saturating_add(1);
                if first { family.yielded } else { 0 }
            }
            Outcome::Unknown => 0,
        };
        let standing = family.standing;
        let confirmed = lane == Lane::Home || family.empties >= EMPTY_CONFIRM;
        self.credit(earned);
        match (outcome, standing) {
            (Outcome::Yielded, Standing::Unknown | Standing::Empty) => {
                self.reclass(id, Standing::Yielding);
            }
            (Outcome::Empty, Standing::Unknown) if confirmed => {
                self.reclass(id, Standing::Empty);
            }
            (Outcome::Empty | Outcome::Unknown, Standing::Unknown) => self.promote(id),
            _ => {}
        }
    }
}

impl Class {
    fn probing(self) -> bool {
        matches!(self, Self::Home | Self::Probe)
    }
}

impl Family {
    fn can_open_regional_probe(&self, lane: Lane, productive: bool) -> bool {
        self.standing == Standing::Empty
            && self.empties == 1
            && self.regional_probe == RegionalProbe::Open
            && lane == Lane::Normal
            && productive
    }

    fn regional_probe(&self, activity: &[u32; REGIONS], queue: &Queue) -> Option<u64> {
        if self.standing != Standing::Empty
            || self.empties != 1
            || self.regional_probe == RegionalProbe::Released
        {
            return None;
        }
        let mut best: Option<(u32, u64)> = None;
        for (&seq, &(class, lane, region)) in &self.waiting {
            if lane != Lane::Normal {
                continue;
            }
            let Some(&score) = activity.get(usize::from(region)) else {
                continue;
            };
            if score == 0 {
                continue;
            }
            if let Some((top, _)) = best
                && score <= top
            {
                continue;
            }
            let held = slot(class, region, seq);
            let live = queue
                .lanes
                .get(&held.1)
                .and_then(|entries| entries.get(&(held.0, held.2)))
                .is_some_and(|entry| !entry.release.is_closed());
            if live {
                best = Some((score, seq));
            }
        }
        best.map(|(_, seq)| seq)
    }

    fn entry_class(&mut self, lane: Lane) -> Class {
        match (lane, self.standing) {
            (Lane::Continuation, _) => Class::Continuation,
            (Lane::Lead, _) => Class::Lead,
            (Lane::Home, Standing::Unknown) => {
                self.probes = self.probes.saturating_add(1);
                Class::Home
            }
            (Lane::Home, _) => Class::Home,
            (Lane::Normal, Standing::Yielding) => Class::Yielding,
            (Lane::Normal, Standing::Empty) => Class::Empty,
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
            written: inner.pressure.take_written(),
        });
        let wake = {
            let mut state = lock(&inner.state);
            let now = Instant::now();
            if let Some(present_sample) = sample {
                let waiting = state.queue.len();
                state.control.adjust(now, present_sample, waiting);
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
