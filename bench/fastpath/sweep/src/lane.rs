//! Throttle-aware lanes. A lane is the set of requests that share one AWS rate limit: one
//! (service, region, bucket) with the bucket of an operation, or the group of operations that
//! AWS meters together (every Lambda control-plane call but GetFunction).
//!
//! A lane starts unlimited, so an unthrottled sweep never waits. The first throttle of a
//! congestion event sets the rate to what AWS let through in the last second. Later throttles of
//! the same event only extend the pause. Waiting requests poll the lane in short slices, and no
//! request holds a reserved future slot, so a rate change takes effect within one slice. The
//! state is arithmetic over an explicit `now`, so the tests run it with a fake clock.

use std::collections::BTreeMap;
use std::sync::{Arc, Mutex, MutexGuard};
use std::time::{Duration, Instant};

/// Bucket that every Lambda operation except GetFunction shares, per region.
pub const CONTROL_PLANE: &str = "control-plane";
/// Multiplicative decrease of the rate at a congestion event that follows a limited rate.
const DECREASE: f64 = 0.7;
/// Slowest rate a throttle leaves behind, in requests per second.
const MIN_RATE: f64 = 1.0;
/// Additive increase, once per second without a throttle: `max(INCREASE_FLOOR, INCREASE * rate)`.
const INCREASE: f64 = 0.05;
const INCREASE_FLOOR: f64 = 0.5;
/// Throttles within this window of a cut belong to the same congestion event.
const CONGESTION_WINDOW: Duration = Duration::from_secs(1);
/// Every throttle pauses the lane for at least this long, or for Retry-After if longer.
const MIN_PAUSE: Duration = Duration::from_millis(500);
/// Longest Retry-After honored, so a hostile header cannot park a lane.
const MAX_PAUSE: Duration = Duration::from_secs(60);
/// A lane clean for this long, running above `RESET_FACTOR` times its last throttle rate,
/// goes back to unlimited.
const RESET_QUIET: Duration = Duration::from_secs(60);
const RESET_FACTOR: f64 = 4.0;
/// A waiting request re-checks its lane at most this often.
const POLL_SLICE: Duration = Duration::from_millis(100);

/// The bucket an operation is metered in.
pub fn bucket_of<'a>(signing_name: &str, operation: &'a str) -> &'a str {
    if signing_name == "lambda" && operation != "GetFunction" {
        CONTROL_PLANE
    } else {
        operation
    }
}

/// How long a waiting request sleeps before it checks the lane again.
fn slice(wait: Duration) -> Duration {
    wait.min(POLL_SLICE)
}

/// Counters of one lane, for the report.
#[derive(Clone, Debug, PartialEq)]
pub struct LaneLine {
    pub service: String,
    pub region: String,
    pub bucket: String,
    /// Requests admitted in this lane, retries included.
    pub requests: u64,
    pub throttles: u64,
    /// Time requests spent waiting for the lane, in milliseconds.
    pub waited_ms: u64,
    /// The rate at the end of the sweep; `None` when unlimited.
    pub rate: Option<f64>,
}

/// One lane: its rate state and counters, shared by the chains of the lane.
pub struct Lane {
    state: Mutex<State>,
}

#[derive(Debug)]
struct State {
    rate: Option<f64>,
    tokens: f64,
    refilled: Instant,
    pause_until: Instant,
    last_cut: Option<Instant>,
    last_throttle_rate: Option<f64>,
    last_increase: Instant,
    created: Instant,
    successes: Window,
    requests: u64,
    throttles: u64,
    waited: Duration,
}

/// Successes counted over fixed one-second windows.
#[derive(Debug)]
struct Window {
    start: Instant,
    count: u64,
    previous: u64,
}

impl Window {
    fn roll(&mut self, now: Instant) {
        let elapsed = now.saturating_duration_since(self.start);
        if elapsed >= Duration::from_secs(1) {
            self.previous = if elapsed >= Duration::from_secs(2) {
                0
            } else {
                self.count
            };
            self.count = 0;
            self.start = now;
        }
    }

    /// Successes in the last second before `now`, estimated from the open and the last window.
    fn last_second(&self, now: Instant) -> f64 {
        let open = now
            .saturating_duration_since(self.start)
            .as_secs_f64()
            .min(1.0);
        self.count as f64 + self.previous as f64 * (1.0 - open)
    }
}

impl Lane {
    pub fn new(now: Instant) -> Self {
        Self {
            state: Mutex::new(State {
                rate: None,
                tokens: 0.0,
                refilled: now,
                pause_until: now,
                last_cut: None,
                last_throttle_rate: None,
                last_increase: now,
                created: now,
                successes: Window {
                    start: now,
                    count: 0,
                    previous: 0,
                },
                requests: 0,
                throttles: 0,
                waited: Duration::ZERO,
            }),
        }
    }

    /// Waits until the lane admits one request. Returns at once when the lane is unlimited and
    /// not paused.
    pub async fn acquire(&self) {
        let started = Instant::now();
        while let Some(wait) = self.try_take(Instant::now()) {
            tokio::time::sleep(slice(wait)).await;
        }
        lock(&self.state).waited += started.elapsed();
    }

    /// Admits one request at `now` (`None`), or says how long to wait before asking again.
    fn try_take(&self, now: Instant) -> Option<Duration> {
        let mut s = lock(&self.state);
        refill(&mut s, now);
        if now < s.pause_until {
            return Some(s.pause_until - now);
        }
        if let Some(rate) = s.rate {
            if s.tokens < 1.0 {
                return Some(secs((1.0 - s.tokens) / rate));
            }
            s.tokens -= 1.0;
        }
        s.requests += 1;
        None
    }

    /// A throttled response at `now`. The first throttle of a congestion event cuts the rate;
    /// later ones within [`CONGESTION_WINDOW`] only extend the pause. Returns the pause.
    pub fn on_throttle(&self, now: Instant, retry_after: Option<Duration>) -> Duration {
        let mut s = lock(&self.state);
        s.successes.roll(now);
        refill(&mut s, now);
        s.throttles += 1;
        let pause = retry_after
            .unwrap_or(Duration::ZERO)
            .min(MAX_PAUSE)
            .max(MIN_PAUSE);
        s.pause_until = s.pause_until.max(now.checked_add(pause).unwrap_or(now));
        let congested = s
            .last_cut
            .is_some_and(|cut| now.saturating_duration_since(cut) < CONGESTION_WINDOW);
        if !congested {
            let next = match s.rate {
                Some(rate) => (rate * DECREASE).max(MIN_RATE),
                None => s.successes.last_second(now).max(MIN_RATE),
            };
            set_rate(&mut s, Some(next), now);
            s.last_cut = Some(now);
            s.last_increase = now;
            s.last_throttle_rate = Some(next);
        }
        pause
    }

    /// A successful response at `now`: counts it, grows a limited rate once per second without a
    /// throttle, and returns an overgrown rate to unlimited after a clean minute.
    pub fn on_success(&self, now: Instant) {
        let mut s = lock(&self.state);
        s.successes.roll(now);
        s.successes.count += 1;
        let Some(rate) = s.rate else {
            return;
        };
        refill(&mut s, now);
        if now.saturating_duration_since(s.last_increase) >= Duration::from_secs(1) {
            let next = rate + (INCREASE * rate).max(INCREASE_FLOOR);
            set_rate(&mut s, Some(next), now);
            s.last_increase = now;
        }
        let quiet_from = s.last_cut.unwrap_or(s.created);
        let quiet = now.saturating_duration_since(quiet_from);
        if let (Some(rate), Some(last)) = (s.rate, s.last_throttle_rate)
            && quiet >= RESET_QUIET
            && rate > RESET_FACTOR * last
        {
            set_rate(&mut s, None, now);
        }
    }

    pub fn line(&self, service: &str, region: &str, bucket: &str) -> LaneLine {
        let s = lock(&self.state);
        LaneLine {
            service: service.to_owned(),
            region: region.to_owned(),
            bucket: bucket.to_owned(),
            requests: s.requests,
            throttles: s.throttles,
            waited_ms: u64::try_from(s.waited.as_millis()).unwrap_or(u64::MAX),
            rate: s.rate,
        }
    }

    #[cfg(test)]
    fn rate(&self) -> Option<f64> {
        lock(&self.state).rate
    }
}

/// Adds the tokens earned since the last refill, up to one second of rate (at least one).
fn refill(s: &mut State, now: Instant) {
    if let Some(rate) = s.rate {
        let elapsed = now.saturating_duration_since(s.refilled).as_secs_f64();
        s.tokens = (s.tokens + elapsed * rate).min(rate.max(1.0));
    }
    s.refilled = now;
}

/// Sets the rate. A lane that becomes limited starts with one token; one that stays limited keeps
/// its tokens, capped at the new burst.
fn set_rate(s: &mut State, rate: Option<f64>, now: Instant) {
    s.tokens = match (s.rate, rate) {
        (_, None) => 0.0,
        (None, Some(_)) => 1.0,
        (Some(_), Some(new)) => s.tokens.min(new.max(1.0)),
    };
    s.rate = rate;
    s.refilled = now;
}

/// A duration from seconds, clamped to [0, MAX_PAUSE]. Never panics.
fn secs(value: f64) -> Duration {
    let clamped = if value.is_finite() {
        value.clamp(0.0, MAX_PAUSE.as_secs_f64())
    } else {
        0.0
    };
    Duration::try_from_secs_f64(clamped).unwrap_or(Duration::ZERO)
}

/// Every lane of one sweep, created by the first chain that needs it.
#[derive(Default)]
pub struct Lanes {
    lanes: Mutex<BTreeMap<(String, String, String), Arc<Lane>>>,
}

impl Lanes {
    /// The lane an operation in a region is metered in.
    pub fn lane(&self, signing_name: &str, operation: &str, region: &str) -> Arc<Lane> {
        let bucket = bucket_of(signing_name, operation);
        let key = (
            signing_name.to_owned(),
            region.to_owned(),
            bucket.to_owned(),
        );
        lock(&self.lanes)
            .entry(key)
            .or_insert_with(|| Arc::new(Lane::new(Instant::now())))
            .clone()
    }

    /// Counters of every lane, in key order.
    pub fn snapshot(&self) -> Vec<LaneLine> {
        lock(&self.lanes)
            .iter()
            .map(|((service, region, bucket), lane)| lane.line(service, region, bucket))
            .collect()
    }
}

fn lock<T>(m: &Mutex<T>) -> MutexGuard<'_, T> {
    m.lock().unwrap_or_else(|poisoned| poisoned.into_inner())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn t0() -> Instant {
        Instant::now()
    }

    /// A lane whose first throttle sets its rate to `successes` (the last second's successes).
    fn limited(successes: u64, now: Instant) -> Lane {
        let lane = Lane::new(now);
        for _ in 0..successes {
            lane.on_success(now);
        }
        lane.on_throttle(now, None);
        lane
    }

    #[test]
    fn an_unlimited_lane_never_waits() {
        let now = t0();
        let lane = Lane::new(now);
        for _ in 0..1000 {
            assert_eq!(lane.try_take(now), None);
        }
        assert_eq!(lane.rate(), None);
    }

    #[test]
    fn the_first_throttle_adopts_what_aws_let_through_in_the_last_second() {
        let now = t0();
        let lane = limited(20, now);
        assert!((lane.rate().unwrap_or(0.0) - 20.0).abs() < 1e-9);
    }

    #[test]
    fn throttles_of_one_congestion_event_cut_the_rate_once() {
        let now = t0();
        let lane = limited(20, now);
        let pause = lane.on_throttle(now + Duration::from_millis(100), None);
        assert_eq!(pause, MIN_PAUSE);
        assert!(
            (lane.rate().unwrap_or(0.0) - 20.0).abs() < 1e-9,
            "no second cut"
        );
        lane.on_throttle(now + Duration::from_millis(1500), None);
        assert!(
            (lane.rate().unwrap_or(0.0) - 14.0).abs() < 1e-9,
            "0.7x in a new event"
        );
    }

    #[test]
    fn a_throttle_pauses_the_lane_for_at_least_half_a_second() {
        let now = t0();
        let lane = limited(10, now);
        assert!(lane.try_take(now).is_some());
        assert!(lane.try_take(now + Duration::from_millis(499)).is_some());
        assert_eq!(lane.try_take(now + Duration::from_millis(501)), None);
    }

    #[test]
    fn retry_after_is_respected_and_capped() {
        let now = t0();
        let lane = Lane::new(now);
        assert_eq!(
            lane.on_throttle(now, Some(Duration::from_secs(2))),
            Duration::from_secs(2)
        );
        assert!(lane.try_take(now + Duration::from_secs(1)).is_some());
        assert_eq!(lane.try_take(now + Duration::from_secs(2)), None);
        let capped = Lane::new(now);
        assert_eq!(
            capped.on_throttle(now, Some(Duration::from_secs(3600))),
            MAX_PAUSE
        );
    }

    #[test]
    fn the_rate_never_falls_below_one_per_second() {
        let now = t0();
        let lane = limited(2, now);
        for event in 1..=10 {
            lane.on_throttle(now + Duration::from_secs(event * 2), None);
        }
        assert_eq!(lane.rate(), Some(MIN_RATE));
    }

    #[test]
    fn waiters_poll_in_slices_of_at_most_a_tenth_of_a_second() {
        assert_eq!(slice(Duration::from_secs(2)), POLL_SLICE);
        assert_eq!(slice(Duration::from_millis(3)), Duration::from_millis(3));
    }

    #[test]
    fn a_limited_lane_admits_at_its_rate_without_reserving_slots() {
        let now = t0();
        let lane = limited(10, now);
        let later = now + Duration::from_secs(1);
        // The pause is over. The bucket holds one second of rate (10 tokens) and refills at 10/s,
        // so over 300 ms at most 10 + 3 requests are admitted. Nothing is reserved beyond that.
        let mut admitted = 0;
        for k in 0..30 {
            let at = later + Duration::from_millis(10 * k);
            if lane.try_take(at).is_none() {
                admitted += 1;
            }
        }
        assert!(admitted <= 13, "{admitted}");
    }

    #[test]
    fn the_rate_grows_by_five_percent_once_per_second_without_a_throttle() {
        let now = t0();
        let lane = limited(10, now);
        lane.on_success(now + Duration::from_secs(1));
        assert!((lane.rate().unwrap_or(0.0) - 10.5).abs() < 1e-9);
        lane.on_success(now + Duration::from_millis(1500));
        assert!(
            (lane.rate().unwrap_or(0.0) - 10.5).abs() < 1e-9,
            "not twice in a second"
        );
        lane.on_success(now + Duration::from_millis(2500));
        assert!((lane.rate().unwrap_or(0.0) - 11.025).abs() < 1e-9);
    }

    #[test]
    fn an_overgrown_rate_resets_to_unlimited_after_a_clean_minute() {
        let now = t0();
        let lane = limited(10, now);
        let mut first_unlimited = None;
        for k in 1..=200 {
            let at = now + Duration::from_secs(k);
            lane.on_success(at);
            if lane.rate().is_none() && first_unlimited.is_none() {
                first_unlimited = Some(k);
            }
            if k < 60 {
                assert!(lane.rate().is_some(), "still limited at {k} s");
            }
        }
        assert_eq!(first_unlimited, Some(60), "reset at the first clean minute");
    }

    #[test]
    fn lanes_are_keyed_by_bucket_and_region() {
        let lanes = Lanes::default();
        let a = lanes.lane("lambda", "ListFunctions", "us-east-1");
        let b = lanes.lane("lambda", "ListLayers", "us-east-1");
        let c = lanes.lane("lambda", "GetFunction", "us-east-1");
        let d = lanes.lane("lambda", "ListFunctions", "us-west-2");
        assert!(Arc::ptr_eq(&a, &b), "control plane is one lane");
        assert!(!Arc::ptr_eq(&a, &c), "GetFunction has its own lane");
        assert!(!Arc::ptr_eq(&a, &d), "lanes are per region");
        assert_eq!(lanes.snapshot().len(), 3);
        assert_eq!(bucket_of("logs", "DescribeLogGroups"), "DescribeLogGroups");
    }

    #[test]
    fn the_window_counts_successes_and_estimates_the_last_second() {
        let now = t0();
        let mut w = Window {
            start: now,
            count: 0,
            previous: 0,
        };
        w.count = 5;
        assert!((w.last_second(now) - 5.0).abs() < 1e-9);
        w.roll(now + Duration::from_secs(1));
        assert_eq!((w.count, w.previous), (0, 5));
        assert!((w.last_second(now + Duration::from_millis(1500)) - 2.5).abs() < 1e-9);
    }

    #[test]
    fn secs_clamps_bad_values() {
        assert_eq!(secs(f64::NAN), Duration::ZERO);
        assert_eq!(secs(1e300), MAX_PAUSE);
    }
}
