use std::sync::atomic::{AtomicU32, AtomicU64, Ordering};
use std::time::Duration;

use tokio::time::Instant;

pub(super) const INITIAL_RATE: u32 = 1_200;
const MIN_RATE: u32 = 300;
const MAX_RATE: u32 = 100_000;
const EPOCH: Duration = Duration::from_millis(250);
const RECOVERY: Duration = Duration::from_secs(1);
const STALL_FLOOR: u32 = 4;
const LOSS_FLOOR: u64 = 32;
const LOSS_PERMILLE: u64 = 8;
const LOSS_EPOCHS: u8 = 2;
const LAG_FLOOR: u32 = 32;
const SOJOURN_EPOCHS: u32 = 5;
const LAG_EPOCHS: u8 = 2;
const PLATEAU_SHARE: u64 = 16;
const PLATEAU_EPOCHS: u8 = 2;
const STARTUP_SHARE: u32 = 16;
const PROBE_SHARE: u32 = 32;
const STEP_FLOOR: u32 = 10;
const PROBE_EPOCHS: u8 = 4;
const OPEN_SHARE: u64 = 16;
const REGAIN_SHARE: u64 = 32;
const NEAR_SHARE: u64 = 64;
const WALL_BAND: u64 = 16;
const CLIMB_SHARE: u32 = 32;
const DROP_SHARE: u32 = 8;
const SNMP_PATH: &str = "/proc/net/snmp";

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct TcpCounters {
    pub out_segments: u64,
    pub retransmitted: u64,
}

#[derive(Debug, Default)]
pub struct Pressure {
    stalled: AtomicU32,
    written: AtomicU64,
}

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub(super) struct Sample {
    pub(super) tcp: Option<TcpCounters>,
    pub(super) stalled: u32,
    pub(super) written: u64,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
enum Verdict {
    Stalled,
    Lossy,
    Behind,
    Clear,
}

pub(super) struct Control {
    rate: u32,
    pinned: bool,
    startup: bool,
    epoch_at: Instant,
    hold_until: Instant,
    base: Option<TcpCounters>,
    primed: bool,
    limited: bool,
    released: u32,
    settled: u32,
    outstanding: u32,
    lagging: u8,
    lossy: u8,
    peak: u64,
    peak_rate: u32,
    flat: u8,
    written: u64,
    goal: u64,
    wall: u64,
    calm: u8,
}

impl Pressure {
    pub fn stalled(&self) {
        self.stalled.fetch_add(1, Ordering::Relaxed);
    }

    pub(crate) fn wrote(&self, bytes: u64) {
        self.written.fetch_add(bytes, Ordering::Relaxed);
    }

    pub(super) fn take(&self) -> u32 {
        self.stalled.swap(0, Ordering::Relaxed)
    }

    pub(super) fn take_written(&self) -> u64 {
        self.written.swap(0, Ordering::Relaxed)
    }
}

pub(super) fn parse_tcp(text: &str) -> Option<TcpCounters> {
    let mut lines = text.lines().filter(|line| line.starts_with("Tcp:"));
    let names = lines.next()?.split_ascii_whitespace();
    let values = lines.next()?.split_ascii_whitespace();
    let mut out_segments = None;
    let mut retransmitted = None;
    for (name, value) in names.zip(values) {
        match name {
            "OutSegs" => out_segments = value.parse::<u64>().ok(),
            "RetransSegs" => retransmitted = value.parse::<u64>().ok(),
            _ => {}
        }
    }
    Some(TcpCounters {
        out_segments: out_segments?,
        retransmitted: retransmitted?,
    })
}

pub(super) fn kernel_counters() -> Option<TcpCounters> {
    parse_tcp(&std::fs::read_to_string(SNMP_PATH).ok()?)
}

impl Control {
    pub(super) fn new(rate: u32, pinned: bool, now: Instant) -> Self {
        Self {
            rate: rate.clamp(1, MAX_RATE),
            pinned,
            startup: true,
            epoch_at: now,
            hold_until: now,
            base: None,
            primed: false,
            limited: false,
            released: 0,
            settled: 0,
            outstanding: 0,
            lagging: 0,
            lossy: 0,
            peak: 0,
            peak_rate: 0,
            flat: 0,
            written: 0,
            goal: 0,
            wall: 0,
            calm: 0,
        }
    }

    pub(super) fn rate(&self) -> u32 {
        self.rate
    }

    pub(super) fn interval(&self) -> Duration {
        Duration::from_nanos(
            1_000_000_000_u64
                .checked_div(u64::from(self.rate))
                .unwrap_or(1),
        )
    }

    pub(super) fn limited(&mut self) {
        self.limited = true;
    }

    pub(super) fn released(&mut self) {
        self.released = self.released.saturating_add(1);
        self.outstanding = self.outstanding.saturating_add(1);
    }

    pub(super) fn settled(&mut self) {
        self.settled = self.settled.saturating_add(1);
        self.outstanding = self.outstanding.saturating_sub(1);
    }

    pub(super) fn resume(&mut self, now: Instant) {
        self.base = None;
        self.primed = false;
        self.epoch_at = now;
        self.released = 0;
        self.settled = 0;
        self.lagging = 0;
        self.lossy = 0;
        self.written = 0;
        self.calm = 0;
    }

    pub(super) fn due(&self, now: Instant) -> bool {
        !self.primed || now.saturating_duration_since(self.epoch_at) >= EPOCH
    }

    fn cut(&mut self, now: Instant, flow: u64, numerator: u32, denominator: u32) {
        let floor = (self.peak_rate / 2).max(MIN_RATE).min(self.rate);
        self.rate = scale(self.rate, numerator, denominator).max(floor);
        let reached = if self.goal == 0 { flow } else { self.goal };
        self.wall = reached;
        self.goal = share(reached, numerator, denominator);
        self.calm = 0;
        self.startup = false;
        self.hold_until = now.checked_add(RECOVERY).unwrap_or(now);
    }

    fn grow(&mut self) {
        let step = if self.startup {
            self.rate / STARTUP_SHARE
        } else {
            self.rate / PROBE_SHARE
        };
        self.rate = self.rate.saturating_add(step.max(STEP_FLOOR)).min(MAX_RATE);
    }

    fn observe(&mut self, written: u64) -> u64 {
        let flow = written.saturating_add(self.written) / 2;
        self.written = written;
        flow
    }

    fn probe(&mut self, flow: u64) {
        self.calm = self.calm.saturating_add(1);
        if self.calm < PROBE_EPOCHS || flow.saturating_mul(8) < self.goal.saturating_mul(7) {
            return;
        }
        self.calm = 0;
        let band = self.wall / WALL_BAND;
        let step = if self.wall == 0 || self.goal > self.wall.saturating_add(band) {
            self.goal / OPEN_SHARE
        } else if self.goal < self.wall.saturating_sub(band) {
            self.goal / REGAIN_SHARE
        } else {
            self.goal / NEAR_SHARE
        };
        self.goal = self.goal.saturating_add(step.max(1));
    }

    fn steer(&mut self, flow: u64) {
        if self.goal == 0 {
            self.goal = flow;
        }
        self.probe(flow);
        let target = u64::from(self.rate)
            .saturating_mul(self.goal)
            .checked_div(flow)
            .and_then(|target| u32::try_from(target).ok())
            .unwrap_or(MAX_RATE);
        let correction = target.abs_diff(self.rate) / 2;
        let rate = if target > self.rate {
            self.rate
                .saturating_add(correction.min(self.rate / CLIMB_SHARE))
        } else {
            self.rate
                .saturating_sub(correction.min(self.rate / DROP_SHARE))
        };
        self.rate = rate.clamp(MIN_RATE.min(self.rate), MAX_RATE);
    }

    fn saturated(&mut self, delta: Option<&TcpCounters>) -> bool {
        let Some(present_delta) = delta else {
            return false;
        };
        let sent = present_delta
            .out_segments
            .saturating_sub(present_delta.retransmitted);
        if sent > self.peak.saturating_add(self.peak / PLATEAU_SHARE) {
            self.peak = sent;
            self.peak_rate = self.rate;
            self.flat = 0;
            return false;
        }
        self.flat = self.flat.saturating_add(1);
        self.peak > 0 && self.flat >= PLATEAU_EPOCHS
    }

    fn verdict(&mut self, stalled: u32, lossy: bool) -> Verdict {
        let behind = self.released >= LAG_FLOOR
            && self.outstanding > self.released.saturating_mul(SOJOURN_EPOCHS);
        self.lagging = if behind {
            self.lagging.saturating_add(1)
        } else {
            0
        };
        self.lossy = if lossy {
            self.lossy.saturating_add(1)
        } else {
            0
        };
        self.verdict_from_counters(stalled)
    }

    fn verdict_from_counters(&self, stalled: u32) -> Verdict {
        if stalled >= STALL_FLOOR {
            return Verdict::Stalled;
        }
        if self.lossy >= LOSS_EPOCHS {
            return Verdict::Lossy;
        }
        if self.lagging >= LAG_EPOCHS {
            return Verdict::Behind;
        }
        Verdict::Clear
    }

    fn adjust_clear(&mut self, flow: u64, delta: Option<&TcpCounters>) {
        if self.startup && self.saturated(delta) {
            let reached = self.peak_rate.max(MIN_RATE.min(self.rate));
            self.goal = share(flow, reached, self.rate);
            self.startup = false;
            self.rate = reached;
        } else if self.startup || flow == 0 {
            self.grow();
        } else {
            self.steer(flow);
        }
    }

    pub(super) fn adjust(&mut self, now: Instant, sample: Sample, waiting: usize) {
        let previous = self.rate;
        let delta = self.base.zip(sample.tcp).map(|(base, tcp)| TcpCounters {
            out_segments: tcp.out_segments.saturating_sub(base.out_segments),
            retransmitted: tcp.retransmitted.saturating_sub(base.retransmitted),
        });
        let first = !self.primed;
        self.base = sample.tcp;
        self.primed = true;
        self.epoch_at = now;
        if first {
            self.released = 0;
            self.settled = 0;
            self.written = sample.written;
            return;
        }
        let flow = self.observe(sample.written);
        let lossy = delta.is_some_and(|inner_delta| {
            inner_delta.retransmitted >= LOSS_FLOOR
                && inner_delta.retransmitted.saturating_mul(1_000)
                    >= inner_delta.out_segments.saturating_mul(LOSS_PERMILLE)
        });
        let verdict = self.verdict(sample.stalled, lossy);
        let recovered = now >= self.hold_until;
        if !self.pinned {
            self.apply_verdict(now, flow, delta.as_ref(), recovered, verdict);
        }
        tracing::trace!(target: "inventory_sched", kind = "send_rate", rate = self.rate,
            previous, startup = self.startup, limited = self.limited, verdict = ?verdict,
            released = self.released, settled = self.settled,
            outstanding = self.outstanding, waiting, stalled = sample.stalled,
            peak = self.peak, peak_rate = self.peak_rate,
            flow, goal = self.goal, wall = self.wall,
            out_segments = delta.map_or(0, |inner_delta| inner_delta.out_segments),
            retransmitted = delta.map_or(0, |inner_delta| inner_delta.retransmitted));
        self.limited = false;
        self.released = 0;
        self.settled = 0;
    }

    fn apply_verdict(
        &mut self,
        now: Instant,
        flow: u64,
        delta: Option<&TcpCounters>,
        recovered: bool,
        verdict: Verdict,
    ) {
        match verdict {
            Verdict::Stalled if recovered => self.cut(now, flow, 4, 5),
            Verdict::Lossy if recovered => self.cut(now, flow, 7, 8),
            Verdict::Behind => self.startup = false,
            Verdict::Clear if recovered && self.limited => self.adjust_clear(flow, delta),
            Verdict::Stalled | Verdict::Lossy | Verdict::Clear => {}
        }
    }
}

fn share(amount: u64, numerator: u32, denominator: u32) -> u64 {
    let scaled = u128::from(amount)
        .saturating_mul(u128::from(numerator))
        .checked_div(u128::from(denominator))
        .unwrap_or(0);
    u64::try_from(scaled).unwrap_or(u64::MAX)
}

fn scale(rate: u32, numerator: u32, denominator: u32) -> u32 {
    let scaled = u64::from(rate)
        .saturating_mul(u64::from(numerator))
        .checked_div(u64::from(denominator))
        .unwrap_or(0);
    u32::try_from(scaled).unwrap_or(u32::MAX)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[derive(Clone, Copy, Default)]
    struct Epoch {
        released: u32,
        settled: u32,
        stalled: u32,
        written: u64,
        tcp: Option<TcpCounters>,
    }

    fn counters(out_segments: u64, retransmitted: u64) -> Option<TcpCounters> {
        Some(TcpCounters {
            out_segments,
            retransmitted,
        })
    }

    fn primed(rate: u32, pinned: bool) -> (Control, Instant) {
        let start = Instant::now();
        let mut control = Control::new(rate, pinned, start);
        control.adjust(start, Sample::default(), 0);
        (control, start)
    }

    fn keeping_up() -> Epoch {
        Epoch {
            released: 250,
            settled: 250,
            ..Epoch::default()
        }
    }

    fn step(control: &mut Control, at: Instant, epoch: Epoch) -> u32 {
        (0..epoch.released).for_each(|_| control.released());
        (0..epoch.settled).for_each(|_| control.settled());
        control.limited();
        control.adjust(
            at,
            Sample {
                tcp: epoch.tcp,
                stalled: epoch.stalled,
                written: epoch.written,
            },
            1,
        );
        control.rate()
    }

    #[test]
    fn kernel_table_yields_both_counters_by_column_name() {
        let text = "Ip: Forwarding DefaultTTL\nIp: 1 64\n\
            Tcp: RtoAlgorithm ActiveOpens OutSegs RetransSegs InErrs\n\
            Tcp: 1 77 182102 20331 0\nUdp: InDatagrams\nUdp: 5\n";
        assert_eq!(parse_tcp(text), counters(182_102, 20_331));
        assert_eq!(parse_tcp("Tcp: OutSegs\nTcp: 4\n"), None);
        assert_eq!(parse_tcp("Udp: InDatagrams\nUdp: 5\n"), None);
    }

    #[test]
    fn pressure_counts_stalls_and_written_bytes_and_empties_on_reading() {
        let pressure = Pressure::default();
        pressure.stalled();
        pressure.stalled();
        pressure.wrote(700);
        pressure.wrote(300);
        assert_eq!(pressure.take(), 2);
        assert_eq!(pressure.take(), 0);
        assert_eq!(pressure.take_written(), 1_000);
        assert_eq!(pressure.take_written(), 0);
    }

    #[tokio::test(start_paused = true)]
    async fn a_clean_backlog_grows_startup_by_a_sixteenth_and_an_idle_gate_holds() {
        let (mut control, start) = primed(1_600, false);
        assert_eq!(step(&mut control, start + EPOCH, keeping_up()), 1_700);
        control.adjust(start + EPOCH * 2, Sample::default(), 0);
        assert_eq!(control.rate(), 1_700);
    }

    #[tokio::test(start_paused = true)]
    async fn loss_in_two_epochs_running_cuts_an_eighth_once_per_recovery() {
        let (mut control, start) = primed(2_000, false);
        let lossy = |out, retransmitted| Epoch {
            tcp: counters(out, retransmitted),
            ..keeping_up()
        };
        assert_eq!(step(&mut control, start + EPOCH, lossy(0, 0)), 2_125);
        assert_eq!(
            step(&mut control, start + EPOCH * 2, lossy(4_000, 31)),
            2_257
        );
        assert_eq!(
            step(&mut control, start + EPOCH * 3, lossy(8_000, 63)),
            2_398
        );
        assert_eq!(
            step(&mut control, start + EPOCH * 4, lossy(12_000, 147)),
            2_098
        );
        assert_eq!(
            step(&mut control, start + EPOCH * 5, lossy(16_000, 247)),
            2_098
        );
        assert_eq!(
            step(
                &mut control,
                start + EPOCH * 4 + RECOVERY,
                lossy(20_000, 347)
            ),
            1_835
        );
    }

    #[tokio::test(start_paused = true)]
    async fn one_lossy_epoch_between_clean_ones_is_not_a_cut() {
        let (mut control, start) = primed(2_000, false);
        let sent = |out, retransmitted| Epoch {
            tcp: counters(out, retransmitted),
            ..keeping_up()
        };
        assert_eq!(step(&mut control, start + EPOCH, sent(0, 0)), 2_125);
        assert_eq!(
            step(&mut control, start + EPOCH * 2, sent(4_000, 400)),
            2_257
        );
        assert_eq!(
            step(&mut control, start + EPOCH * 3, sent(9_000, 400)),
            2_398
        );
        assert_eq!(
            step(&mut control, start + EPOCH * 4, sent(13_000, 800)),
            2_547
        );
    }

    #[tokio::test(start_paused = true)]
    async fn setup_stalls_outrank_loss_and_cut_harder() {
        let (mut control, start) = primed(1_000, false);
        let few = Epoch {
            stalled: 3,
            tcp: counters(0, 0),
            ..keeping_up()
        };
        let many = Epoch {
            stalled: 4,
            tcp: counters(1_000, 500),
            ..keeping_up()
        };
        assert_eq!(step(&mut control, start + EPOCH, few), 1_062);
        assert_eq!(step(&mut control, start + EPOCH * 2, many), 849);
    }

    fn cruising(written: u64) -> Epoch {
        Epoch {
            written,
            ..keeping_up()
        }
    }

    fn settled_at(rate: u32, written: u64) -> (Control, Instant) {
        let (mut control, start) = primed(rate, false);
        control.startup = false;
        control.written = written;
        (control, start)
    }

    #[tokio::test(start_paused = true)]
    async fn after_startup_the_rate_follows_the_bytes_each_request_costs() {
        let (mut control, at) = settled_at(1_600, 1_000_000);
        let rate = control.rate();
        assert_eq!(step(&mut control, at + EPOCH, cruising(1_000_000)), rate);
        let heavier = step(&mut control, at + EPOCH * 2, cruising(1_500_000));
        assert_eq!(heavier, rate - rate / 10);
        let lighter = step(&mut control, at + EPOCH * 3, cruising(500_000));
        assert_eq!(lighter, heavier);
        let lightest = step(&mut control, at + EPOCH * 4, cruising(500_000));
        assert_eq!(lightest, lighter + lighter / 32);
    }

    #[tokio::test(start_paused = true)]
    async fn a_clean_second_at_the_goal_raises_it_a_sixteenth_until_loss_marks_a_wall() {
        let (mut control, at) = settled_at(1_600, 1_000_000);
        let rate = control.rate();
        (1..=3).for_each(|epoch| {
            assert_eq!(
                step(&mut control, at + EPOCH * epoch, cruising(1_000_000)),
                rate
            );
        });
        let probed = step(&mut control, at + EPOCH * 4, cruising(1_000_000));
        assert_eq!(probed, rate + rate / 32);
        assert_eq!(control.goal, 1_062_500);
        let stalled = Epoch {
            stalled: 4,
            ..cruising(1_062_500)
        };
        let cut = step(&mut control, at + EPOCH * 5, stalled);
        assert_eq!(cut, scale(probed, 4, 5));
        assert_eq!((control.wall, control.goal), (1_062_500, 850_000));
        let after = at + EPOCH * 5 + RECOVERY;
        (0..4).for_each(|epoch| {
            step(&mut control, after + EPOCH * epoch, cruising(850_000));
        });
        assert_eq!(control.goal, 850_000 + 850_000 / 32);
    }

    #[tokio::test(start_paused = true)]
    async fn the_goal_holds_while_fewer_bytes_than_seven_eighths_of_it_are_sent() {
        let (mut control, at) = settled_at(1_600, 1_000_000);
        (1..=3).for_each(|epoch| {
            step(&mut control, at + EPOCH * epoch, cruising(1_000_000));
        });
        (4..=12).for_each(|epoch| {
            step(&mut control, at + EPOCH * epoch, cruising(700_000));
        });
        assert_eq!(control.goal, 1_000_000);
    }

    #[tokio::test(start_paused = true)]
    async fn a_backlog_over_five_epochs_deep_twice_ends_startup_and_stops_growth() {
        let (mut control, start) = primed(1_600, false);
        let epoch = |released, settled| Epoch {
            released,
            settled,
            ..Epoch::default()
        };
        assert_eq!(step(&mut control, start + EPOCH, epoch(2_000, 0)), 1_700);
        assert_eq!(
            step(&mut control, start + EPOCH * 2, epoch(400, 399)),
            1_806
        );
        assert_eq!(
            step(&mut control, start + EPOCH * 3, epoch(400, 400)),
            1_806
        );
        assert_eq!(
            step(&mut control, start + EPOCH * 4, epoch(400, 400)),
            1_806
        );
        assert_eq!(
            step(&mut control, start + EPOCH * 5, epoch(400, 401)),
            1_862
        );
    }

    #[tokio::test(start_paused = true)]
    async fn a_send_plateau_ends_startup_at_the_rate_that_reached_it_and_halves_the_floor() {
        let (mut control, start) = primed(1_600, false);
        let sent = |out| Epoch {
            tcp: counters(out, 0),
            ..keeping_up()
        };
        let stalled = |out| Epoch {
            stalled: 9,
            ..sent(out)
        };
        assert_eq!(step(&mut control, start + EPOCH, sent(0)), 1_700);
        assert_eq!(step(&mut control, start + EPOCH * 2, sent(4_000)), 1_806);
        assert_eq!(step(&mut control, start + EPOCH * 3, sent(8_100)), 1_918);
        assert_eq!(step(&mut control, start + EPOCH * 4, sent(12_200)), 1_700);
        assert_eq!(step(&mut control, start + EPOCH * 5, sent(16_300)), 1_753);
        let cut = start + EPOCH * 6;
        assert_eq!(step(&mut control, cut, stalled(20_400)), 1_402);
        assert_eq!(step(&mut control, cut + RECOVERY, stalled(24_500)), 1_121);
        assert_eq!(step(&mut control, cut + RECOVERY * 2, stalled(28_600)), 896);
        assert_eq!(step(&mut control, cut + RECOVERY * 3, stalled(32_700)), 850);
    }

    #[tokio::test(start_paused = true)]
    async fn a_send_plateau_sets_the_goal_to_the_bytes_the_reaching_rate_sent() {
        let (mut control, start) = primed(1_600, false);
        let sent = |out, written| Epoch {
            tcp: counters(out, 0),
            written,
            ..keeping_up()
        };
        step(&mut control, start + EPOCH, sent(0, 900_000));
        step(&mut control, start + EPOCH * 2, sent(4_000, 1_000_000));
        step(&mut control, start + EPOCH * 3, sent(8_100, 1_000_000));
        assert_eq!(
            step(&mut control, start + EPOCH * 4, sent(12_200, 1_000_000)),
            1_700
        );
        assert_eq!(control.goal, share(1_000_000, 1_700, 1_918));
    }

    #[tokio::test(start_paused = true)]
    async fn startup_without_any_sent_segments_never_reads_as_a_plateau() {
        let (mut control, start) = primed(1_600, false);
        let silent = Epoch {
            tcp: counters(0, 0),
            ..keeping_up()
        };
        assert_eq!(step(&mut control, start + EPOCH, silent), 1_700);
        assert_eq!(step(&mut control, start + EPOCH * 2, silent), 1_806);
        assert_eq!(step(&mut control, start + EPOCH * 3, silent), 1_918);
    }

    #[tokio::test(start_paused = true)]
    async fn a_pinned_rate_never_moves() {
        let (mut control, start) = primed(750, true);
        let worst = Epoch {
            released: 400,
            settled: 0,
            stalled: 9,
            written: 1_000_000,
            tcp: None,
        };
        assert_eq!(step(&mut control, start + EPOCH, keeping_up()), 750);
        assert_eq!(step(&mut control, start + EPOCH * 2, worst), 750);
    }

    #[tokio::test(start_paused = true)]
    async fn cuts_stop_at_the_floor_and_resume_discards_the_idle_window() {
        let (mut control, start) = primed(310, false);
        let stalled = Epoch {
            stalled: 9,
            ..keeping_up()
        };
        assert_eq!(step(&mut control, start + EPOCH, stalled), 300);
        control.resume(start + EPOCH * 40);
        assert!(control.due(start + EPOCH * 40));
        control.adjust(
            start + EPOCH * 40,
            Sample {
                tcp: None,
                stalled: 9,
                written: 1_000_000,
            },
            3,
        );
        assert_eq!(control.rate(), 300);
    }
}
