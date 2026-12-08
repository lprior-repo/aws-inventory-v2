//! Throttle-aware lanes. A lane is the set of requests that share one AWS rate limit: one
//! (service, region, bucket) with the bucket of an operation, or the group of operations that
//! AWS meters together (every Lambda control-plane call but GetFunction).
//!
//! A lane is a client-side token bucket with no rate until AWS throttles it, so an unthrottled
//! sweep waits for nothing. Seeds are recovery hints only; they do not pace the first request. A
//! throttle cuts the rate and pauses the lane, and successes grow the rate back again. The
//! state is pure arithmetic over an explicit `now`, so the tests run it with a fake clock.

use std::collections::BTreeMap;
use std::sync::{Arc, Mutex, MutexGuard};
use std::time::{Duration, Instant};

/// Bucket that every Lambda operation except GetFunction shares, per region.
pub const CONTROL_PLANE: &str = "control-plane";
/// Documented limits applied from the first request: (signing name, bucket, requests per second).
/// SSM uses the default quota for `DescribeParameters`, not the optional higher-throughput quota.
const SEEDS: &[(&str, &str, f64)] = &[
    ("logs", "DescribeLogGroups", 10.0),
    ("ssm", "DescribeParameters", 10.0),
    ("lambda", CONTROL_PLANE, 15.0),
];
/// Multiplicative decrease of the first throttle of an unlimited lane.
const DECREASE: f64 = 0.7;
/// Multiplicative decrease of a throttle that finds the lane already limited.
const CUT_LIMITED: f64 = 0.85;
/// Slowest rate a throttle leaves behind, in requests per second.
const MIN_RATE: f64 = 1.0;
/// Recovery after a cut: after every `rate` successes the rate multiplies by `RECOVER_FACTOR`
/// until it reaches `RECOVER_FRACTION` of the ceiling (the rate before the cut); then it grows by
/// `max(MIN_RATE, INCREASE_FRACTION * rate)` per `rate` successes.
const RECOVER_FACTOR: f64 = 1.25;
const RECOVER_FRACTION: f64 = 0.9;
const INCREASE_FRACTION: f64 = 0.05;
/// Pause after a throttle is `PAUSE_UNIT` times a jitter in `[0.5, 1.0]`, or Retry-After if longer.
const PAUSE_UNIT: Duration = Duration::from_secs(1);
/// Longest Retry-After honored, so a hostile header cannot park a lane.
const MAX_PAUSE: Duration = Duration::from_secs(60);
/// A lane with no throttle for this long, running above `RESET_FACTOR` times its last throttle
/// rate, goes back to unlimited.
const RESET_QUIET: Duration = Duration::from_secs(30);
const RESET_FACTOR: f64 = 4.0;

/// The bucket an operation is metered in.
pub fn bucket_of<'a>(signing_name: &str, operation: &'a str) -> &'a str {
    if signing_name == "lambda" && operation != "GetFunction" {
        CONTROL_PLANE
    } else {
        operation
    }
}

/// The documented limit of an operation's bucket, if one is seeded.
pub fn seed_rate(signing_name: &str, operation: &str) -> Option<f64> {
    let bucket = bucket_of(signing_name, operation);
    SEEDS
        .iter()
        .find(|(s, b, _)| *s == signing_name && *b == bucket)
        .map(|(_, _, rate)| *rate)
}

/// Counters of one lane, for the report.
#[derive(Clone, Debug, PartialEq)]
pub struct LaneLine {
    pub service: String,
    pub region: String,
    pub bucket: String,
    /// Attempts admitted to transport, including retries.
    pub requests: u64,
    pub throttles: u64,
    /// Total time spent waiting by attempts admitted to transport, in milliseconds.
    pub waited_ms: u64,
    /// The rate at the end of the sweep; `None` when unlimited.
    pub rate: Option<f64>,
}

/// One lane: its rate state and counters, shared by the chains of the lane.
pub struct Lane {
    seed: Option<f64>,
    state: Mutex<State>,
    paced: tokio::sync::Mutex<()>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Admission {
    generation: u64,
}

#[derive(Debug)]
struct State {
    rate: Option<f64>,
    /// The rate before the last cut. Recovery climbs back toward most of it.
    ceiling: Option<f64>,
    next_at: Instant,
    pause_until: Instant,
    generation: u64,
    successes: u64,
    last_throttle_rate: Option<f64>,
    quiet_since: Instant,
    window: Window,
    requests: u64,
    throttles: u64,
    waited: Duration,
}

/// Sends counted over the last whole second, for a lane that has no rate yet.
#[derive(Debug)]
struct Window {
    start: Instant,
    count: u64,
    last_rate: f64,
}

impl Lane {
    pub fn new(seed: Option<f64>, now: Instant) -> Self {
        Self {
            seed,
            paced: tokio::sync::Mutex::new(()),
            state: Mutex::new(State {
                rate: None,
                ceiling: None,
                next_at: now,
                pause_until: now,
                generation: 0,
                successes: 0,
                last_throttle_rate: None,
                quiet_since: now,
                window: Window {
                    start: now,
                    count: 0,
                    last_rate: 0.0,
                },
                requests: 0,
                throttles: 0,
                waited: Duration::ZERO,
            }),
        }
    }

    /// Unthrottled requests pass immediately. Paced requests yield scarce transport
    /// resources and take a FIFO turn, then confirm admission after reacquiring capacity.
    pub(crate) async fn acquire<T, E>(
        &self,
        resources: &mut T,
        mut park: impl FnMut(&mut T),
        mut resume: impl AsyncFnMut(&mut T) -> Result<(), E>,
    ) -> Result<Admission, E> {
        {
            let mut state = lock(&self.state);
            let now = Instant::now();
            if state.rate.is_none() && state.wait_time(now).is_zero() {
                return Ok(state.admit(now));
            }
        }

        let started = Instant::now();
        park(resources);
        let _turn = self.paced.lock().await;
        loop {
            let wait = self.wait_time();
            if !wait.is_zero() {
                tokio::time::sleep(wait).await;
                continue;
            }
            resume(resources).await?;
            let admitted = {
                let mut state = lock(&self.state);
                let now = Instant::now();
                state
                    .try_admit(now)
                    .inspect(|_| state.waited += now - started)
            };
            match admitted {
                Ok(admission) => return Ok(admission),
                Err(_) => park(resources),
            }
        }
    }

    fn wait_time(&self) -> Duration {
        let state = lock(&self.state);
        state.wait_time(Instant::now())
    }

    /// A throttled response at `now`: cuts the rate, pauses the lane and returns the pause.
    /// `roll` is a random value that jitters the pause.
    pub fn on_throttle(
        &self,
        admission: Admission,
        now: Instant,
        retry_after: Option<Duration>,
        roll: u64,
    ) -> Duration {
        let mut s = lock(&self.state);
        s.throttles += 1;
        if admission.generation != s.generation {
            if let Some(retry_after) = retry_after {
                s.pause_until = s
                    .pause_until
                    .max(now.checked_add(retry_after.min(MAX_PAUSE)).unwrap_or(now));
            }
            return s.pause_until.saturating_duration_since(now);
        }
        let limited = s.rate.is_some();
        let base = s
            .rate
            .or(self.seed)
            .unwrap_or_else(|| s.window.measured(now));
        let cut = (base * if limited { CUT_LIMITED } else { DECREASE }).max(MIN_RATE);
        // An unlimited lane keeps the jittered floor. A limited one waits for Retry-After when the
        // server sent it, else for one token interval at the rate it now admits, jittered over
        // [1, 2) intervals so limited chains do not wake in lockstep.
        let pause = match (limited, retry_after) {
            (true, Some(hint)) => hint.min(MAX_PAUSE),
            (true, None) => {
                let fraction = 1.0 + roll as f64 / u64::MAX as f64;
                secs(fraction / cut)
            }
            (false, hint) => {
                let fraction = 0.5 + 0.5 * (roll as f64 / u64::MAX as f64);
                let jittered = secs(PAUSE_UNIT.as_secs_f64() * fraction);
                hint.unwrap_or(Duration::ZERO).min(MAX_PAUSE).max(jittered)
            }
        };
        s.pause_until = s.pause_until.max(now.checked_add(pause).unwrap_or(now));
        s.last_throttle_rate = Some(base);
        // The ceiling is the rate before the first cut of this episode. Additive growth can carry
        // a limited lane past it, so a throttle above it raises it; a throttle below it never
        // lowers it, so recovery keeps aiming at the level it reached.
        s.ceiling = Some(match (limited, s.ceiling) {
            (true, Some(ceiling)) => ceiling.max(base),
            _ => base,
        });
        s.quiet_since = now;
        s.successes = 0;
        s.rate = Some(cut);
        s.next_at = s.next_at.max(now + secs(1.0 / cut));
        s.generation = s.generation.wrapping_add(1);
        pause
    }

    /// A successful response at `now`: grows the rate, and resets an overgrown rate after a
    /// quiet spell.
    pub fn on_success(&self, admission: Admission, now: Instant) {
        let mut s = lock(&self.state);
        if admission.generation != s.generation {
            return;
        }
        let Some(mut rate) = s.rate else {
            return;
        };
        s.successes += 1;
        if (s.successes as f64) >= rate.ceil() {
            s.successes = 0;
            rate = grow(rate, s.ceiling);
            s.rate = Some(rate);
        }
        let quiet = now.saturating_duration_since(s.quiet_since);
        let baseline = s.last_throttle_rate.or(self.seed);
        if let Some(baseline) = baseline
            && quiet >= RESET_QUIET
            && rate > RESET_FACTOR * baseline
        {
            s.rate = None;
            s.ceiling = None;
            s.next_at = now;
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

    /// The current rate, for tests and the report.
    #[cfg(test)]
    fn rate(&self) -> Option<f64> {
        lock(&self.state).rate
    }

    #[cfg(test)]
    fn ceiling(&self) -> Option<f64> {
        lock(&self.state).ceiling
    }
}

impl Window {
    /// Counts one send at `now`, closing the window once a second has passed.
    fn tick(&mut self, now: Instant) {
        let elapsed = now.saturating_duration_since(self.start);
        if elapsed >= Duration::from_secs(1) {
            self.last_rate = self.count as f64 / elapsed.as_secs_f64();
            self.start = now;
            self.count = 0;
        }
        self.count += 1;
    }

    /// Sends per second over the last whole window, or over the open one so far.
    fn measured(&self, now: Instant) -> f64 {
        if self.last_rate > 0.0 {
            return self.last_rate;
        }
        let elapsed = now.saturating_duration_since(self.start).as_secs_f64();
        self.count as f64 / elapsed.max(1.0)
    }
}

impl State {
    fn wait_time(&self, now: Instant) -> Duration {
        self.next_at
            .max(self.pause_until)
            .saturating_duration_since(now)
    }

    fn try_admit(&mut self, now: Instant) -> Result<Admission, Duration> {
        let wait = self.wait_time(now);
        if wait.is_zero() {
            Ok(self.admit(now))
        } else {
            Err(wait)
        }
    }

    fn admit(&mut self, now: Instant) -> Admission {
        self.requests += 1;
        self.window.tick(now);
        if let Some(rate) = self.rate {
            self.next_at = now + secs(1.0 / rate);
        }
        Admission {
            generation: self.generation,
        }
    }
}

/// The rate after `rate` successes: multiplicative up to the recovery fraction of the ceiling,
/// then additive. Never panics.
fn grow(rate: f64, ceiling: Option<f64>) -> f64 {
    match ceiling {
        Some(ceiling) if rate < RECOVER_FRACTION * ceiling => {
            (rate * RECOVER_FACTOR).min(RECOVER_FRACTION * ceiling)
        }
        _ => rate + (INCREASE_FRACTION * rate).max(MIN_RATE),
    }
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
        let mut lanes = lock(&self.lanes);
        lanes
            .entry(key)
            .or_insert_with(|| {
                Arc::new(Lane::new(
                    seed_rate(signing_name, operation),
                    Instant::now(),
                ))
            })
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

    fn admit(lane: &Lane, now: Instant) -> Duration {
        lock(&lane.state).try_admit(now).err().unwrap_or_default()
    }

    #[test]
    fn an_unlimited_lane_never_waits() {
        let now = t0();
        let lane = Lane::new(None, now);
        for _ in 0..1000 {
            assert_eq!(admit(&lane, now), Duration::ZERO);
        }
        assert_eq!(lane.rate(), None);
    }

    #[test]
    fn a_seeded_lane_does_not_wait_before_a_throttle() {
        let now = t0();
        let lane = Lane::new(Some(10.0), now);
        for _ in 0..10 {
            assert_eq!(admit(&lane, now), Duration::ZERO);
        }
        assert_eq!(lane.rate(), None, "seeds do not pace before a throttle");
    }

    #[test]
    fn a_throttle_cuts_the_rate_and_pauses_the_lane() {
        let now = t0();
        let lane = Lane::new(Some(10.0), now);
        let pause = lane.on_throttle(Admission { generation: 0 }, now, None, 0);
        assert_eq!(
            pause,
            Duration::from_millis(500),
            "jitter floor is half a second"
        );
        assert!((lane.rate().unwrap_or(0.0) - 7.0).abs() < 1e-9);
        assert!(admit(&lane, now) >= Duration::from_millis(500));
    }

    #[test]
    fn the_pause_jitter_reaches_a_full_second() {
        let now = t0();
        let lane = Lane::new(Some(10.0), now);
        assert_eq!(
            lane.on_throttle(Admission { generation: 0 }, now, None, u64::MAX),
            Duration::from_secs(1)
        );
    }

    #[test]
    fn retry_after_is_respected_and_capped() {
        let now = t0();
        let lane = Lane::new(Some(10.0), now);
        assert_eq!(
            lane.on_throttle(
                Admission { generation: 0 },
                now,
                Some(Duration::from_secs(2)),
                0
            ),
            Duration::from_secs(2)
        );
        assert!(admit(&lane, now) >= Duration::from_secs(2));
        let lane = Lane::new(Some(10.0), now);
        assert_eq!(
            lane.on_throttle(
                Admission { generation: 0 },
                now,
                Some(Duration::from_secs(3600)),
                0
            ),
            MAX_PAUSE
        );
    }

    #[test]
    fn an_unlimited_lane_adopts_its_measured_send_rate_when_throttled() {
        let now = t0();
        let lane = Lane::new(None, now);
        for _ in 0..20 {
            admit(&lane, now);
        }
        lane.on_throttle(Admission { generation: 0 }, now, None, 0);
        assert!((lane.rate().unwrap_or(0.0) - 14.0).abs() < 1e-9);
    }

    #[test]
    fn the_rate_never_falls_below_one_per_second() {
        let now = t0();
        let lane = Lane::new(Some(10.0), now);
        for generation in 0..50 {
            lane.on_throttle(Admission { generation }, now, None, 0);
        }
        assert_eq!(lane.rate(), Some(MIN_RATE));
    }

    #[test]
    fn stale_throttles_count_but_do_not_recut_or_extend_jitter() {
        let now = t0();
        let lane = Lane::new(Some(10.0), now);
        lane.on_throttle(Admission { generation: 0 }, now, None, 0);
        let pause = lane.on_throttle(
            Admission { generation: 0 },
            now,
            Some(Duration::from_secs(3)),
            u64::MAX,
        );
        assert_eq!(lane.rate(), Some(7.0));
        assert_eq!(pause, Duration::from_secs(3));
        assert_eq!(lane.line("x", "y", "z").throttles, 2);
    }

    #[test]
    fn successes_recover_toward_the_ceiling_once_per_rate_of_them() {
        let now = t0();
        let lane = Lane::new(Some(10.0), now);
        lane.on_throttle(Admission { generation: 0 }, now, None, 0);
        for _ in 0..6 {
            lane.on_success(Admission { generation: 1 }, now);
        }
        assert!((lane.rate().unwrap_or(0.0) - 7.0).abs() < 1e-9);
        lane.on_success(Admission { generation: 1 }, now);
        assert!(
            (lane.rate().unwrap_or(0.0) - 8.75).abs() < 1e-9,
            "7 successes below 0.9 x ceiling (10) multiply by 1.25, capped at 9"
        );
    }

    #[test]
    fn a_throttle_on_a_limited_lane_cuts_gently_and_pauses_one_token_interval() {
        let now = t0();
        let lane = Lane::new(Some(10.0), now);
        lane.on_throttle(Admission { generation: 0 }, now, None, 0);
        assert!((lane.rate().unwrap_or(0.0) - 7.0).abs() < 1e-9);
        let pause = lane.on_throttle(
            Admission { generation: 1 },
            now + Duration::from_secs(2),
            None,
            0,
        );
        assert!((lane.rate().unwrap_or(0.0) - 5.95).abs() < 1e-9, "0.85 x 7");
        assert!((pause.as_secs_f64() - 1.0 / 5.95).abs() < 1e-6, "{pause:?}");
        let hinted = lane.on_throttle(
            Admission { generation: 2 },
            now + Duration::from_secs(4),
            Some(Duration::from_secs(2)),
            0,
        );
        assert_eq!(hinted, Duration::from_secs(2), "Retry-After is not padded");
    }

    #[test]
    fn repeated_throttles_keep_the_ceiling_at_the_rate_before_the_first_cut() {
        let now = t0();
        let lane = Lane::new(Some(10.0), now);
        lane.on_throttle(Admission { generation: 0 }, now, None, 0);
        lane.on_throttle(Admission { generation: 1 }, now, None, 0);
        assert!((lane.rate().unwrap_or(0.0) - 5.95).abs() < 1e-9, "0.85 x 7");
        assert_eq!(lock(&lane.state).ceiling, Some(10.0));
        // Recovery aims at 0.9 x the first ceiling (9), not 0.9 x the second cut (5.355).
        let mut successes = 0;
        while lane.rate().unwrap_or(0.0) < 9.0 - 1e-9 && successes < 1_000 {
            lane.on_success(Admission { generation: 2 }, now);
            successes += 1;
        }
        assert!((lane.rate().unwrap_or(0.0) - 9.0).abs() < 1e-9);
    }

    #[test]
    fn recovery_stops_at_the_ceiling_and_then_grows_additively() {
        let now = t0();
        let lane = Lane::new(Some(10.0), now);
        lane.on_throttle(Admission { generation: 0 }, now, None, 0);
        // 0.9 x ceiling (10) is 9. From 7, one step of 1.25 reaches the cap.
        for _ in 0..7 {
            lane.on_success(Admission { generation: 1 }, now);
        }
        assert!((lane.rate().unwrap_or(0.0) - 8.75).abs() < 1e-9);
        for _ in 0..9 {
            lane.on_success(Admission { generation: 1 }, now);
        }
        assert!(
            (lane.rate().unwrap_or(0.0) - 9.0).abs() < 1e-9,
            "capped at 0.9 x ceiling"
        );
        for _ in 0..9 {
            lane.on_success(Admission { generation: 1 }, now);
        }
        assert!(
            (lane.rate().unwrap_or(0.0) - 10.0).abs() < 1e-9,
            "then additive by max(1, 5%)"
        );
    }

    #[test]
    fn an_overgrown_rate_resets_to_unlimited_after_a_quiet_spell() {
        let now = t0();
        let lane = Lane::new(Some(10.0), now);
        lane.on_throttle(Admission { generation: 0 }, now, None, 0);
        while lane.rate().unwrap_or(0.0) <= 40.0 {
            lane.on_success(Admission { generation: 1 }, now);
        }
        lane.on_success(Admission { generation: 1 }, now + Duration::from_secs(29));
        assert!(lane.rate().is_some(), "not quiet long enough");
        lane.on_success(Admission { generation: 1 }, now + Duration::from_secs(31));
        assert_eq!(lane.rate(), None);
        assert_eq!(admit(&lane, now + Duration::from_secs(31)), Duration::ZERO);
    }

    #[tokio::test]
    async fn parked_admissions_recheck_a_new_cooldown_and_preserve_fifo_spacing() {
        let lane = Arc::new(Lane::new(Some(10.0), Instant::now()));
        let initial = lane
            .acquire(&mut (), |_| {}, async |_| Ok::<(), ()>(()))
            .await
            .unwrap();
        lane.on_throttle(initial, Instant::now(), None, 0);
        let (parked_tx, mut parked_rx) = tokio::sync::mpsc::unbounded_channel();
        let (resumed_tx, mut resumed_rx) = tokio::sync::mpsc::unbounded_channel();
        let (hold_tx, hold_rx) = tokio::sync::oneshot::channel();
        let first = tokio::spawn({
            let lane = lane.clone();
            let parked_tx = parked_tx.clone();
            let resumed_tx = resumed_tx.clone();
            async move {
                let mut held = (Some(hold_rx), resumed_tx);
                lane.acquire(
                    &mut held,
                    |_| parked_tx.send(1).unwrap(),
                    async |held| {
                        if let Some(release) = held.0.take() {
                            held.1.send(()).unwrap();
                            release.await.unwrap();
                        }
                        Ok::<(), ()>(())
                    },
                )
                .await
                .unwrap();
                (1, Instant::now())
            }
        });
        assert_eq!(
            tokio::time::timeout(Duration::from_secs(5), parked_rx.recv())
                .await
                .unwrap(),
            Some(1)
        );
        let cancelled = tokio::spawn({
            let lane = lane.clone();
            let parked_tx = parked_tx.clone();
            async move {
                lane.acquire(
                    &mut (),
                    |_| parked_tx.send(2).unwrap(),
                    async |_| Ok::<(), ()>(()),
                )
                .await
                .unwrap();
            }
        });
        assert_eq!(
            tokio::time::timeout(Duration::from_secs(5), parked_rx.recv())
                .await
                .unwrap(),
            Some(2)
        );
        cancelled.abort();
        assert!(cancelled.await.unwrap_err().is_cancelled());
        let third = tokio::spawn({
            let lane = lane.clone();
            async move {
                lane.acquire(
                    &mut (),
                    |_| parked_tx.send(3).unwrap(),
                    async |_| Ok::<(), ()>(()),
                )
                .await
                .unwrap();
                (3, Instant::now())
            }
        });
        assert_eq!(
            tokio::time::timeout(Duration::from_secs(5), parked_rx.recv())
                .await
                .unwrap(),
            Some(3)
        );
        tokio::time::timeout(Duration::from_secs(5), resumed_rx.recv())
            .await
            .unwrap()
            .unwrap();
        let later = Instant::now();
        lane.on_throttle(initial, later, Some(Duration::from_millis(250)), 0);
        hold_tx.send(()).unwrap();
        let (one, three) =
            tokio::time::timeout(Duration::from_secs(5), async { tokio::join!(first, third) })
                .await
                .unwrap();
        let (_, first_at) = one.unwrap();
        let (_, third_at) = three.unwrap();
        assert!(first_at - later >= Duration::from_millis(250));
        assert!(
            third_at.saturating_duration_since(first_at)
                >= secs(1.0 / 7.0) - Duration::from_millis(20)
        );
        assert_eq!(
            lane.line("logs", "us-east-1", "DescribeLogGroups").requests,
            3
        );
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
        assert_eq!(a.rate(), None);
        assert_eq!(c.rate(), None);
        let logs = lanes.lane("logs", "DescribeLogGroups", "us-east-1");
        assert_eq!(logs.rate(), None);
        assert_eq!(lanes.snapshot().len(), 4);
    }

    #[test]
    fn seeds_cover_only_the_documented_limits() {
        assert_eq!(seed_rate("logs", "DescribeLogGroups"), Some(10.0));
        assert_eq!(seed_rate("ssm", "DescribeParameters"), Some(10.0));
        assert_eq!(seed_rate("lambda", "ListFunctions"), Some(15.0));
        assert_eq!(seed_rate("ec2", "DescribeInstances"), None);
        assert_eq!(secs(f64::NAN), Duration::ZERO);
        assert_eq!(secs(1e300), MAX_PAUSE);
    }

    #[test]
    fn the_window_counts_sends_and_closes_each_second() {
        let now = t0();
        let mut w = Window {
            start: now,
            count: 0,
            last_rate: 0.0,
        };
        for _ in 0..5 {
            w.tick(now);
        }
        assert!((w.measured(now) - 5.0).abs() < 1e-9);
        w.tick(now + Duration::from_secs(2));
        assert!(
            (w.last_rate - 2.5).abs() < 1e-9,
            "5 sends in 2 s: {}",
            w.last_rate
        );
    }

    #[test]
    fn a_limited_throttle_without_retry_after_pauses_one_to_two_intervals() {
        let now = t0();
        // Each roll gets a fresh lane: every throttle cuts again, so the interval is per cut.
        let pause_at = |roll: u64| {
            let lane = Lane::new(Some(10.0), now);
            lane.on_throttle(Admission { generation: 0 }, now, None, 0);
            let interval = 1.0 / 5.95;
            (
                lane.on_throttle(Admission { generation: 1 }, now, None, roll),
                interval,
            )
        };
        let (low, interval) = pause_at(0);
        assert!((low.as_secs_f64() - interval).abs() < 1e-6, "{low:?}");
        let (mid, interval) = pause_at(1 << 63);
        assert!(
            (mid.as_secs_f64() - 1.5 * interval).abs() < 1e-3,
            "mid roll: {mid:?}"
        );
        let (high, interval) = pause_at(u64::MAX);
        assert!(
            (high.as_secs_f64() - 2.0 * interval).abs() < 1e-6,
            "top roll: {high:?}"
        );
        assert!(high <= MAX_PAUSE);
    }

    #[test]
    fn a_throttle_above_the_ceiling_raises_it_and_recovery_aims_at_the_new_level() {
        let now = t0();
        let lane = Lane::new(Some(10.0), now);
        lane.on_throttle(Admission { generation: 0 }, now, None, 0);
        assert_eq!(lane.ceiling(), Some(10.0));
        // Additive growth carries the limited lane past its ceiling.
        for _ in 0..10_000 {
            if lane.rate().unwrap_or(0.0) > 10.0 {
                break;
            }
            lane.on_success(Admission { generation: 1 }, now);
        }
        let pre_cut = lane.rate().unwrap_or(0.0);
        assert!(pre_cut > 10.0, "grew past the ceiling: {pre_cut}");
        lane.on_throttle(Admission { generation: 1 }, now, None, 0);
        assert_eq!(lane.ceiling(), Some(pre_cut), "ceiling is the pre-cut rate");
        assert!((lane.rate().unwrap_or(0.0) - 0.85 * pre_cut).abs() < 1e-9);
        for _ in 0..10_000 {
            if lane.rate().unwrap_or(0.0) >= 0.9 * pre_cut {
                break;
            }
            lane.on_success(Admission { generation: 2 }, now);
        }
        assert!(
            (lane.rate().unwrap_or(0.0) - 0.9 * pre_cut).abs() < 1e-9,
            "recovery caps at 0.9 of the raised ceiling: {:?}",
            lane.rate()
        );
    }

    #[test]
    fn a_throttle_below_the_ceiling_never_lowers_it() {
        let now = t0();
        let lane = Lane::new(Some(10.0), now);
        lane.on_throttle(Admission { generation: 0 }, now, None, 0);
        lane.on_throttle(Admission { generation: 1 }, now, None, 0);
        assert_eq!(lane.ceiling(), Some(10.0));
    }
}
