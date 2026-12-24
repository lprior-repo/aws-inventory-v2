use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::Arc;
use std::time::Duration;

use tokio::time::Instant;

use super::{
    BURST, CONGESTION_HOLD, DialGate, EPOCH, HOLD, HTTP2_HANDOFF, INITIAL_RATE, MAX_ORIGINS,
    MAX_RATE, MIN_RATE, PARALLEL_DIALS,
};

type TestResult<T = ()> = Result<T, Box<dyn std::error::Error>>;

fn ensure(condition: bool, message: &str) -> TestResult {
    if condition {
        Ok(())
    } else {
        Err(message.into())
    }
}

fn ensure_eq<T: std::fmt::Debug + PartialEq>(
    actual: T,
    expected: T,
    message: &str,
) -> TestResult {
    if actual == expected {
        Ok(())
    } else {
        Err(format!("{message}: expected {expected:?}, got {actual:?}").into())
    }
}

async fn settled() {
    for _ in 0..64 {
        tokio::task::yield_now().await;
    }
}

async fn fill_pace(gate: &DialGate) {
    for index in 0..=BURST {
        gate.enter(&format!("https://prefill-{index}.test")).await;
    }
}

#[tokio::test(start_paused = true)]
async fn cancelled_head_and_tail_leave_the_oldest_survivor_after_origin_reuse() -> TestResult {
    let turn = Arc::new(super::Turnstile::default());
    let ticket = async |name: &'static str| turn.register(name.into()).await.enqueue().await;
    let owner = ticket("released").await;
    owner.wait().await;
    let head = ticket("busy").await;
    let other = ticket("other").await;
    let survivor = ticket("busy").await;
    let tail = ticket("busy").await;
    let last = ticket("busy").await;
    drop(tail);
    drop(head);
    drop(owner);
    for ticket in [other, survivor, last] {
        tokio::time::timeout(Duration::from_secs(1), ticket.wait()).await?;
        ticket.finish();
    }
    ensure(
        turn.waiting() == 0,
        "cancelled turns consumed queue capacity",
    )
}

#[tokio::test]
async fn ordered_index_dispatches_eight_thousand_tickets_across_four_thousand_origins() -> TestResult
{
    let turn = Arc::new(super::Turnstile::default());
    let mut tickets = Vec::with_capacity(8_000);
    for sequence in 0..8_000_u64 {
        let origin = Arc::<str>::from(format!("origin-{}", sequence % 4_000));
        let demand = turn.register(origin).await;
        tickets.push(demand.enqueue().await);
        demand.finish();
    }
    let mut observed = Vec::with_capacity(8_000);
    for ticket in tickets {
        ticket.wait().await;
        observed.push(ticket.sequence);
        ticket.finish();
    }
    let expected = (0..8_000_u64).collect::<Vec<_>>();
    ensure(
        observed == expected,
        "tickets were not ordered by backlog, FIFO and arrival",
    )
}

#[tokio::test]
async fn cancellation_preserves_registration_accounting_and_reuses_origin_slots() -> TestResult {
    let turn = Arc::new(super::Turnstile::default());
    let blocker = turn.register("blocker".into()).await.enqueue().await;
    let demand = turn.register(Arc::<str>::from("cancelled")).await;
    let queued = demand.enqueue().await;
    drop(queued);
    ensure(
        super::lock(&turn.state).demand_total == 1,
        "ticket cancellation changed live registration accounting",
    )?;
    demand.finish();
    blocker.finish();
    let live = turn.register(Arc::<str>::from("live")).await;
    let served = live.enqueue().await;
    served.wait().await;
    ensure(
        super::lock(&turn.state).demand_total == 1,
        "dispatch changed live registration accounting",
    )?;
    served.finish();
    live.finish();
    for index in 0..4_000 {
        let demand = turn
            .register(Arc::<str>::from(format!("churn-{index}")))
            .await;
        demand.finish();
    }
    let state = super::lock(&turn.state);
    ensure(
        state.demand_total == 0,
        "registration accounting did not return to zero",
    )?;
    ensure(
        state.interned.is_empty(),
        "completed origins remained interned",
    )?;
    ensure(
        state.origins.len() == 1,
        "origin slots grew with historical churn",
    )?;
    ensure(
        state.vacant.len() == 1,
        "released origin slots were not reusable",
    )
}

#[tokio::test(start_paused = true)]
async fn deep_origin_backlog_precedes_a_single_waiting_origin() -> TestResult {
    let gate = Arc::new(DialGate::with_rate(MIN_RATE));
    gate.enter("https://origin-a.test")
        .await
        .connected(false, Duration::ZERO);
    gate.enter("https://origin-b.test")
        .await
        .connected(false, Duration::ZERO);
    fill_pace(&gate).await;
    let blocker = {
        let gate = Arc::clone(&gate);
        tokio::spawn(async move { gate.enter("https://blocker.test").await })
    };
    settled().await;
    let (sender, mut receiver) = tokio::sync::mpsc::unbounded_channel();
    let a = {
        let gate = Arc::clone(&gate);
        let sender = sender.clone();
        tokio::spawn(async move {
            let slot = gate.enter("https://origin-a.test").await;
            let sent = sender.send('A').is_ok();
            slot.connected(false, Duration::ZERO);
            sent
        })
    };
    let b = (0..20)
        .map(|_| {
            let gate = Arc::clone(&gate);
            let sender = sender.clone();
            tokio::spawn(async move {
                let slot = gate.enter("https://origin-b.test").await;
                let sent = sender.send('B').is_ok();
                slot.connected(false, Duration::ZERO);
                sent
            })
        })
        .collect::<Vec<_>>();
    drop(sender);
    settled().await;
    blocker.await?;
    tokio::time::advance(Duration::from_secs(5)).await;
    let a_sent = a.await?;
    let b_results = futures_util::future::join_all(b).await;
    let mut order = Vec::new();
    while let Ok(origin) = receiver.try_recv() {
        order.push(origin);
    }
    ensure(
        order.len() == 21,
        "not every waiting dial left the turnstile",
    )?;
    ensure(
        order
            .iter()
            .take(PARALLEL_DIALS)
            .all(|origin| *origin == 'B'),
        "single-request origin took a departure before the deep backlog",
    )?;
    ensure(
        a_sent
            && b_results
                .iter()
                .all(|result| result.as_ref().is_ok_and(|sent| *sent)),
        "a waiting dial failed to report departure",
    )
}

#[tokio::test(start_paused = true)]
async fn dropping_queued_dials_removes_all_turnstile_demand() -> TestResult {
    let gate = Arc::new(DialGate::with_rate(MIN_RATE));
    gate.enter("https://origin-a.test")
        .await
        .connected(false, Duration::ZERO);
    fill_pace(&gate).await;
    let blocker = {
        let gate = Arc::clone(&gate);
        tokio::spawn(async move { gate.enter("https://blocker.test").await })
    };
    settled().await;
    let queued = (0..12)
        .map(|index| {
            let gate = Arc::clone(&gate);
            tokio::spawn(async move {
                let name = if index < 4 {
                    "https://origin-a.test"
                } else {
                    "https://origin-b.test"
                };
                gate.enter(name).await.connected(false, Duration::ZERO);
            })
        })
        .collect::<Vec<_>>();
    settled().await;
    queued
        .iter()
        .take(4)
        .for_each(tokio::task::JoinHandle::abort);
    settled().await;
    blocker.await?;
    tokio::time::advance(Duration::from_secs(1)).await;
    let completed = futures_util::future::join_all(queued.into_iter().skip(4)).await;
    ensure(
        completed.iter().all(Result::is_ok),
        "a surviving queued dial failed to finish",
    )?;
    let state = super::lock(&gate.turn.state);
    ensure(
        state.queued == 0 && state.order.is_empty(),
        "cancelled dials remained queued",
    )?;
    ensure(state.demand_total == 0, "cancelled dials left stale demand")?;
    ensure(state.owner.is_none(), "a departure slot remained occupied")
}

#[tokio::test(start_paused = true)]
async fn dial_queue_wait_is_outside_the_connection_timeout() -> TestResult {
    let gate = Arc::new(DialGate::with_rate(MIN_RATE));
    fill_pace(&gate).await;
    let blocker = {
        let gate = Arc::clone(&gate);
        tokio::spawn(async move { gate.enter("https://blocker.test").await })
    };
    settled().await;
    let queued = {
        let gate = Arc::clone(&gate);
        tokio::spawn(async move {
            let slot = gate.enter("https://queued.test").await;
            let result =
                crate::transport::deadline::connect_timed(Duration::from_millis(1), async {
                    Ok::<(), std::io::Error>(())
                })
                .await;
            drop(slot);
            result.is_ok()
        })
    };
    tokio::time::advance(Duration::from_secs(1)).await;
    blocker.await?;
    ensure(queued.await?, "queue time consumed the connection timeout")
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
    probe.connected(false, Duration::from_millis(100));
    for _ in 0..PARALLEL_DIALS.saturating_add(1) {
        tokio::time::advance(Duration::from_millis(1)).await;
        settled().await;
    }
    let admitted = queued.iter().filter(|dial| dial.is_finished()).count();
    ensure(
        admitted == PARALLEL_DIALS,
        "HTTP/1 origin did not admit its parallel dial limit",
    )?;
    for dial in queued {
        dial.abort();
    }
    Ok(())
}

#[tokio::test(start_paused = true)]
async fn sparse_http1_demand_can_reuse_the_probe_without_blocking_other_hosts() -> TestResult {
    let gate = DialGate::with_rate(MAX_RATE);
    let name = "https://sparse.test";
    gate.enter(name)
        .await
        .connected(false, Duration::from_secs(1));
    let start = Instant::now();
    {
        let replacement = gate.enter(name);
        tokio::pin!(replacement);
        tokio::select! {
            biased;
            _ = &mut replacement => return Err("spare socket left before reuse".into()),
            other = gate.enter("https://other.test") => drop(other),
        }
        ensure(
            start.elapsed() < Duration::from_millis(10),
            "handoff took the global turn",
        )?;
    }
    tokio::time::advance(Duration::from_millis(300)).await;
    let replacement = gate.enter(name).await;
    ensure(
        (Duration::from_millis(400)..Duration::from_millis(410)).contains(&start.elapsed()),
        "replacement did not use the original bounded reuse deadline",
    )?;
    replacement.connected(false, Duration::from_millis(20));
    let next = Instant::now();
    let _slot = gate.enter(name).await;
    ensure(
        (Duration::from_millis(40)..Duration::from_millis(50)).contains(&next.elapsed()),
        "nearby hosts paid the maximum reuse delay",
    )
}

#[tokio::test(start_paused = true)]
async fn http1_burst_dials_wait_the_reuse_grace_instead_of_dialing_again() -> TestResult {
    let gate = Arc::new(DialGate::with_rate(MAX_RATE));
    let name = "https://burst.test";
    let probe = gate.enter(name).await;
    let queued: Vec<_> = (0..3)
        .map(|_| {
            let gate = Arc::clone(&gate);
            tokio::spawn(async move { gate.enter(name).await })
        })
        .collect();
    settled().await;
    ensure(
        queued.iter().all(|dial| !dial.is_finished()),
        "a dial to a pending probe left before it settled",
    )?;
    probe.connected(false, Duration::from_millis(100));
    tokio::time::advance(Duration::from_millis(1)).await;
    settled().await;
    let left = queued.iter().filter(|dial| dial.is_finished()).count();
    ensure(
        left == 1,
        "a burst HTTP/1 should start exactly one overflow dial while the rest wait for reuse",
    )?;
    for _ in 0..9 {
        tokio::time::advance(Duration::from_millis(30)).await;
        settled().await;
    }
    let admitted = queued.iter().filter(|dial| dial.is_finished()).count();
    ensure(
        admitted == 3,
        "queued HTTP/1 dials did not depart after the reuse grace",
    )?;
    for dial in queued {
        dial.abort();
    }
    Ok(())
}

#[tokio::test(start_paused = true)]
async fn http1_fanout_dials_in_parallel_instead_of_waiting_the_reuse_grace() -> TestResult {
    let gate = Arc::new(DialGate::with_rate(MAX_RATE));
    let name = "https://fanout.test";
    let probe = gate.enter(name).await;
    let queued: Vec<_> = (0..16)
        .map(|_| {
            let gate = Arc::clone(&gate);
            tokio::spawn(async move { gate.enter(name).await })
        })
        .collect();
    settled().await;
    probe.connected(false, Duration::from_millis(200));
    for _ in 0..6 {
        tokio::time::advance(Duration::from_millis(25)).await;
        settled().await;
    }
    let departed = queued.iter().filter(|dial| dial.is_finished()).count();
    ensure(
        departed >= PARALLEL_DIALS,
        "an HTTP/1 fan-out beyond reuse capacity waited the grace instead of dialing",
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
    gate.enter("https://two.test")
        .await
        .connected(true, Duration::ZERO);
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
    // The pool served the first request. Hyper drops its queued dial.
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
    slot.failed();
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
    probe.failed();
    for _ in 0..3 {
        tokio::time::advance(Duration::from_millis(1)).await;
        settled().await;
    }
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
    probe.connected(true, Duration::ZERO);
    waiting.abort();
    Ok(())
}

#[tokio::test(start_paused = true)]
async fn departures_are_spaced_after_the_burst() -> TestResult {
    let gate = DialGate::with_rate(MIN_RATE);
    let dials = BURST.saturating_add(50);
    let started = Instant::now();
    for index in 0..dials {
        gate.enter(&format!("https://host-{index}.test")).await;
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
async fn delayed_feedback_does_not_multiply_cold_origin_starts() -> TestResult {
    let gate = DialGate::with_rate(500);
    let start = Instant::now();
    let mut starts = 0_u32;
    for index in 0..1_000_u32 {
        if start.elapsed() >= Duration::from_secs(1) {
            break;
        }
        let host = format!("service-{index}.us-east-1.amazonaws.com");
        let slot = gate.enter(&host).await;
        starts = starts.saturating_add(1);
        if start.elapsed() >= Duration::from_millis(100) {
            gate.sample_tcp(
                &host,
                Duration::from_millis(50),
                Duration::from_millis(50),
                false,
            );
        }
        slot.connected(false, Duration::from_millis(50));
    }
    ensure(
        starts <= 560 && gate.rate() > 500,
        "initial clean samples amplified the backlog before a stalled dial could report back",
    )
}

#[tokio::test(start_paused = true)]
async fn cancelled_replacement_preserves_the_negotiated_http2_handoff() -> TestResult {
    let gate = DialGate::with_rate(MAX_RATE);
    let host = "https://multiplexed.test";
    gate.enter(host).await.connected(true, Duration::ZERO);
    drop(gate.enter(host).await);
    let start = Instant::now();
    let _slot = gate.enter(host).await;
    ensure(
        start.elapsed() >= HTTP2_HANDOFF,
        "a cancelled replacement let a new dial bypass HTTP/2 reuse",
    )
}

#[tokio::test(start_paused = true)]
async fn slow_connects_halve_the_rate_and_clean_demand_restores_it() -> TestResult {
    let gate = DialGate::with_rate(2_000);
    for _ in 0..40 {
        gate.sample(false);
    }
    gate.sample(true);
    gate.sample(true);
    tokio::time::advance(EPOCH).await;
    gate.sample(false);
    ensure(
        gate.rate() == 1_000,
        "two slow connects did not halve the rate",
    )?;

    // Demand above the pace during the hold must not raise it yet.
    for index in 0..400_u32 {
        gate.enter(&format!("https://a-{index}.test")).await;
    }
    ensure(gate.rate() == 1_000, "the rate rose during the hold")?;

    tokio::time::advance(HOLD).await;
    for index in 0..4_000_u32 {
        gate.enter(&format!("https://b-{index}.test")).await;
        gate.sample_tcp(
            "service.us-east-1.amazonaws.com",
            Duration::from_millis(20),
            Duration::ZERO,
            false,
        );
    }
    ensure(
        gate.rate() > 1_000,
        "sustained clean demand did not raise the rate",
    )
}

#[tokio::test(start_paused = true)]
async fn one_slow_connect_among_many_is_tolerated_and_bounds_hold() -> TestResult {
    let gate = DialGate::with_rate(MIN_RATE);
    for _ in 0..200 {
        gate.sample(false);
    }
    gate.sample(true);
    tokio::time::advance(EPOCH).await;
    gate.sample(false);
    ensure(
        gate.rate() == MIN_RATE,
        "a single slow connect cut the rate",
    )?;
    for _ in 0..8 {
        gate.sample(true);
    }
    tokio::time::advance(EPOCH).await;
    gate.sample(false);
    ensure(gate.rate() == MIN_RATE, "the rate fell below its floor")?;
    ensure(
        DialGate::with_rate(u32::MAX).rate() == MAX_RATE,
        "the starting rate exceeded its ceiling",
    )
}

#[tokio::test(start_paused = true)]
async fn abandoned_dial_hands_its_departure_to_the_next_one() -> TestResult {
    let gate = Arc::new(DialGate::with_rate(MIN_RATE));
    for index in 0..=BURST {
        gate.enter(&format!("https://burst-{index}.test")).await;
    }
    let interval = Duration::from_secs(1)
        .checked_div(MIN_RATE)
        .ok_or("zero rate")?;
    let started = Instant::now();
    let queue = |name: &'static str| {
        let gate = Arc::clone(&gate);
        tokio::spawn(async move { gate.enter(name).await })
    };
    let abandoned = queue("https://abandoned.test");
    settled().await;
    let later: Vec<_> = ["https://second.test", "https://third.test"]
        .into_iter()
        .map(queue)
        .collect();
    settled().await;
    abandoned.abort();
    settled().await;
    ensure(
        later.iter().all(|dial| !dial.is_finished()),
        "a queued dial left before a departure was due",
    )?;
    let mut left = Vec::new();
    for dial in later {
        dial.await?;
        left.push(started.elapsed());
    }
    ensure(
        left == [interval, interval.saturating_mul(2)],
        "the abandoned departure did not pass to the next dial in line",
    )
}

#[tokio::test(start_paused = true)]
async fn a_lower_rate_reaches_dials_that_are_already_queued() -> TestResult {
    let gate = Arc::new(DialGate::with_rate(1_000));
    for index in 0..=BURST {
        gate.enter(&format!("https://burst-{index}.test")).await;
    }
    let started = Instant::now();
    let queued: Vec<_> = (0..2_000_u32)
        .map(|index| {
            let gate = Arc::clone(&gate);
            tokio::spawn(async move { gate.enter(&format!("https://q-{index}.test")).await })
        })
        .collect();
    settled().await;
    for _ in 0..8 {
        gate.sample(true);
    }
    for dial in queued {
        dial.await?;
    }
    ensure(
        started.elapsed() >= Duration::from_secs(3),
        "queued dials left at the rate in force when they queued",
    )
}

#[tokio::test(start_paused = true)]
async fn incomplete_connect_cannot_lower_the_regional_baseline() -> TestResult {
    use super::super::deadline::{Phase, SetupFailure, Timing};
    let host = "service.us-east-1.amazonaws.com";
    let gate = DialGate::with_rate(1_000);
    gate.failed(
        host,
        SetupFailure {
            phase: Phase::Tcp,
            timing: Timing {
                dns: Duration::from_millis(2990),
                tcp: Duration::from_millis(10),
                tls: Duration::ZERO,
                cached_dns: false,
            },
        },
    );
    for _ in 0..4 {
        gate.sample_tcp(host, Duration::from_millis(150), Duration::ZERO, false);
    }
    let pace = super::lock(&gate.pace);
    ensure(pace.slow == 1, "timeout did not count as a failure")?;
    ensure(
        pace.regions.get("us-east-1").is_some_and(|region| {
            region.base == Duration::from_millis(150) && region.current == Some(region.base)
        }) && pace.regional_pressure().is_lt(),
        "unfinished TCP connect lowered the latency floor",
    )
}

#[tokio::test(start_paused = true)]
async fn measured_tcp_minimums_drive_congestion_and_recovery() -> TestResult {
    let gate = DialGate::with_rate(1_000);
    gate.enter("https://warm.us-east-1.amazonaws.com").await;
    gate.enter("https://warm.us-east-1.amazonaws.com").await;
    let host = "service.us-east-1.amazonaws.com";
    for _ in 0..4 {
        gate.sample_tcp(host, Duration::from_millis(50), Duration::ZERO, false);
    }
    tokio::time::advance(EPOCH).await;
    gate.enter("https://warm.us-east-1.amazonaws.com").await;
    gate.enter("https://warm.us-east-1.amazonaws.com").await;
    let baseline_rate = gate.rate();
    for _ in 0..4 {
        gate.sample_tcp(host, Duration::from_millis(200), Duration::ZERO, false);
    }
    tokio::time::advance(EPOCH).await;
    gate.sample_tcp(host, Duration::from_millis(200), Duration::ZERO, false);
    let reduced = gate.rate();
    ensure(
        reduced < baseline_rate,
        "a 150 ms regional minimum increase did not cut the rate",
    )?;

    tokio::time::advance(CONGESTION_HOLD + EPOCH).await;
    gate.enter("https://warm.us-east-1.amazonaws.com").await;
    gate.enter("https://warm.us-east-1.amazonaws.com").await;
    for _ in 0..4 {
        gate.sample_tcp(host, Duration::from_millis(50), Duration::ZERO, false);
    }
    tokio::time::advance(EPOCH).await;
    gate.sample_tcp(host, Duration::from_millis(50), Duration::ZERO, false);
    ensure(
        gate.rate() > reduced,
        "a recovered regional minimum did not raise the rate",
    )
}

#[tokio::test(start_paused = true)]
async fn mixed_regions_keep_independent_minima_and_unknown_hosts_are_sparse() -> TestResult {
    let gate = DialGate::with_rate(1_000);
    gate.enter("https://warm.us-east-1.amazonaws.com").await;
    gate.enter("https://warm.us-east-1.amazonaws.com").await;
    for _ in 0..4 {
        gate.sample_tcp(
            "service.us-east-1.amazonaws.com",
            Duration::from_millis(50),
            Duration::ZERO,
            false,
        );
        gate.sample_tcp(
            "service.eu-west-1.amazonaws.com",
            Duration::from_millis(200),
            Duration::ZERO,
            false,
        );
    }
    tokio::time::advance(EPOCH).await;
    gate.sample_tcp(
        "service.eu-west-1.amazonaws.com",
        Duration::from_millis(200),
        Duration::ZERO,
        false,
    );
    ensure(
        gate.rate() >= 1_000,
        "a region change was mistaken for added delay",
    )?;
    let baseline_rate = gate.rate();

    tokio::time::advance(EPOCH).await;
    gate.enter("https://warm.us-east-1.amazonaws.com").await;
    gate.enter("https://warm.us-east-1.amazonaws.com").await;
    for _ in 0..4 {
        gate.sample_tcp(
            "service.us-east-1.amazonaws.com",
            Duration::from_millis(200),
            Duration::ZERO,
            false,
        );
        gate.sample_tcp(
            "service.eu-west-1.amazonaws.com",
            Duration::from_millis(350),
            Duration::ZERO,
            false,
        );
    }
    tokio::time::advance(EPOCH).await;
    gate.sample_tcp(
        "service.us-east-1.amazonaws.com",
        Duration::from_millis(200),
        Duration::ZERO,
        false,
    );
    let reduced = gate.rate();
    ensure(
        reduced < baseline_rate,
        "regional queueing hid sustained delay",
    )?;

    let unknown = DialGate::with_rate(1_000);
    unknown.enter("https://unknown.example").await;
    unknown.enter("https://unknown.example").await;
    for _ in 0..8 {
        unknown.sample_tcp(
            "unknown.example",
            Duration::from_millis(400),
            Duration::ZERO,
            false,
        );
    }
    tokio::time::advance(EPOCH).await;
    unknown.sample_tcp(
        "unknown.example",
        Duration::from_millis(400),
        Duration::ZERO,
        false,
    );
    ensure(
        unknown.rate() == 1_000,
        "unknown-host samples fabricated regional congestion",
    )
}

#[tokio::test(start_paused = true)]
async fn a_single_slow_region_does_not_pin_clean_backlogged_regions_at_the_floor() -> TestResult {
    let gate = DialGate::with_rate(MIN_RATE);
    let hosts = [
        "service.us-east-1.amazonaws.com",
        "service.us-west-2.amazonaws.com",
        "service.eu-west-1.amazonaws.com",
    ];
    for remote_ms in [40, 190] {
        gate.enter("https://queued.test").await;
        gate.enter("https://queued.test").await;
        for host in hosts {
            let millis = if host.contains("eu-west-1") {
                remote_ms
            } else {
                40
            };
            for _ in 0..4 {
                gate.sample_tcp(host, Duration::from_millis(millis), Duration::ZERO, false);
            }
        }
        let prior = gate.rate();
        tokio::time::advance(EPOCH).await;
        gate.sample(false);
        ensure(
            gate.rate() > prior,
            "a minority path stalled the global queue",
        )?;
    }
    Ok(())
}

#[tokio::test(start_paused = true)]
async fn sparse_regional_samples_do_not_drive_rate_adjustment() -> TestResult {
    let gate = DialGate::with_rate(1_000);
    gate.enter("https://warm.us-east-1.amazonaws.com").await;
    gate.enter("https://warm.us-east-1.amazonaws.com").await;
    let host = "service.us-east-1.amazonaws.com";
    for _ in 0..4 {
        gate.sample_tcp(host, Duration::from_millis(50), Duration::ZERO, false);
    }
    tokio::time::advance(EPOCH).await;
    gate.sample_tcp(host, Duration::from_millis(50), Duration::ZERO, false);
    let baseline_rate = gate.rate();

    gate.enter("https://warm.us-east-1.amazonaws.com").await;
    gate.enter("https://warm.us-east-1.amazonaws.com").await;
    for _ in 0..2 {
        gate.sample_tcp(host, Duration::from_millis(200), Duration::ZERO, false);
    }
    tokio::time::advance(EPOCH).await;
    gate.sample_tcp(host, Duration::from_millis(200), Duration::ZERO, false);
    ensure(
        gate.rate() == baseline_rate,
        "a sparse regional window changed the rate",
    )
}

#[tokio::test(start_paused = true)]
async fn pinned_rate_neither_falls_nor_climbs() -> TestResult {
    let gate = DialGate::pinned(1_000);
    for _ in 0..8 {
        gate.sample_tcp(
            "service.us-east-1.amazonaws.com",
            Duration::from_secs(1),
            Duration::ZERO,
            true,
        );
    }
    gate.sample_tcp(
        "service.us-east-1.amazonaws.com",
        Duration::from_millis(50),
        Duration::from_secs(1),
        false,
    );
    tokio::time::advance(EPOCH).await;
    gate.sample(false);
    ensure(gate.rate() == 1_000, "slow connects cut a pinned rate")?;
    for index in 0..3_000_u32 {
        gate.enter(&format!("https://p-{index}.test")).await;
    }
    ensure(gate.rate() == 1_000, "demand raised a pinned rate")
}

#[tokio::test(start_paused = true)]
async fn one_retransmit_sample_halves_once_during_the_congestion_hold() -> TestResult {
    let gate = DialGate::with_rate(2_000);
    for _ in 0..8 {
        gate.sample_tcp(
            "service.us-east-1.amazonaws.com",
            Duration::from_secs(1),
            Duration::ZERO,
            true,
        );
    }
    ensure(
        gate.rate() == 1_000,
        "slow samples halved the rate repeatedly",
    )?;
    tokio::time::advance(HOLD).await;
    gate.sample_tcp(
        "service.us-east-1.amazonaws.com",
        Duration::from_secs(1),
        Duration::ZERO,
        true,
    );
    ensure(
        gate.rate() == 500,
        "a new slow sample after hold did not halve the rate",
    )
}

#[tokio::test(start_paused = true)]
async fn stalled_handshakes_cut_the_rate_and_slow_paths_do_not() -> TestResult {
    let gate = DialGate::with_rate(2_000);
    let host = "service.us-east-1.amazonaws.com";
    let tcp = Duration::from_millis(50);
    for _ in 0..40 {
        gate.sample(false);
        gate.sample_tcp(host, tcp, Duration::from_millis(249), false);
    }
    tokio::time::advance(EPOCH).await;
    gate.sample(false);
    ensure(
        gate.rate() == 2_000,
        "a handshake of two round trips cut the rate",
    )?;
    gate.sample_tcp(host, tcp, Duration::from_millis(250), false);
    gate.sample_tcp(host, tcp, Duration::from_millis(900), false);
    tokio::time::advance(EPOCH).await;
    gate.sample(false);
    ensure(
        gate.rate() == 1_000,
        "stalled handshakes did not halve the rate",
    )
}

#[tokio::test(start_paused = true)]
async fn departure_abandoned_long_ago_is_not_reused() -> TestResult {
    let gate = Arc::new(DialGate::with_rate(MIN_RATE));
    for index in 0..=BURST {
        gate.enter(&format!("https://burst-{index}.test")).await;
    }
    let abandoned = {
        let gate = Arc::clone(&gate);
        tokio::spawn(async move { gate.enter("https://abandoned.test").await })
    };
    settled().await;
    abandoned.abort();
    settled().await;
    // After a long idle spell the burst allowance alone decides. A stale
    // departure adds no extra dial on top of it.
    tokio::time::sleep(Duration::from_secs(5)).await;
    let started = Instant::now();
    let burst = usize::try_from(BURST).unwrap_or(0);
    for (index, ()) in std::iter::repeat_n((), burst).enumerate() {
        gate.enter(&format!("https://fresh-{index}.test")).await;
    }
    ensure(
        started.elapsed() == Duration::ZERO,
        "an idle pace did not restore the burst",
    )?;
    // One more dial may leave at the present instant. The next must wait.
    gate.enter("https://edge.test").await;
    gate.enter("https://beyond.test").await;
    ensure(
        started.elapsed() > Duration::ZERO,
        "a stale departure let a dial exceed the burst",
    )
}

#[test]
fn rate_policy_is_decided_from_explicit_inputs() -> TestResult {
    let configured = super::rate_policy(Some(1_000), false);
    ensure(
        configured.rate == 1_000 && configured.pinned,
        "a configured pin was not honored",
    )?;
    let ceiling = DialGate::new(super::rate_policy(Some(u32::MAX), false), None);
    ensure(
        ceiling.rate() == MAX_RATE,
        "a configured pin escaped its ceiling",
    )?;
    let upstream = super::rate_policy(None, true);
    ensure(
        upstream.rate == MAX_RATE && upstream.pinned,
        "an upstream pressure source did not pin the ceiling rate",
    )?;
    let adapt = super::rate_policy(None, false);
    ensure(
        adapt.rate == INITIAL_RATE && !adapt.pinned,
        "the default policy did not adapt from the initial rate",
    )?;
    Ok(())
}

#[tokio::test(start_paused = true)]
async fn a_configured_policy_pins_the_gate_without_reading_the_environment() -> TestResult {
    let gate = DialGate::new(super::rate_policy(Some(1_500), false), None);
    ensure(gate.rate() == 1_500, "the configured rate did not set the initial pace")?;
    for _ in 0..8 {
        gate.sample(true);
    }
    tokio::time::advance(EPOCH).await;
    gate.sample(false);
    ensure(gate.rate() == 1_500, "a pinned policy adjusted with demand")?;
    let adapt = DialGate::new(super::rate_policy(None, false), None);
    ensure(
        adapt.rate() == INITIAL_RATE,
        "the default policy did not start at the initial rate",
    )?;
    Ok(())
}

#[tokio::test(start_paused = true)]
async fn origin_map_stays_bounded_when_every_admission_is_live() -> TestResult {
    let gate = Arc::new(DialGate::with_rate(MAX_RATE));
    let total = MAX_ORIGINS.saturating_add(256);
    let completed = Arc::new(AtomicUsize::new(0));
    let handles: Vec<_> = (0..total)
        .map(|index| {
            let gate = Arc::clone(&gate);
            let completed = Arc::clone(&completed);
            tokio::spawn(async move {
                let slot = gate.enter(&format!("https://origin-{index}.test")).await;
                completed.fetch_add(1, Ordering::Relaxed);
                slot
            })
        })
        .collect();
    // Departures are paced one ticket per ~31.25us and the turnstile releases
    // exactly one ticket per finished dial, so admissions complete strictly in
    // sequence: each advance of one pace interval wakes the next ticket, which
    // departs immediately, releases, and hands the turn to its successor. Drain
    // until every admission has completed; the cap bounds a stalled chain so the
    // completion assertion fails fast instead of hanging.
    let step = Duration::from_nanos(1_000_000_000_u64 / u64::from(MAX_RATE) + 1);
    let mut iterations = 0_usize;
    while completed.load(Ordering::Relaxed) < total {
        ensure(
            iterations < 2 * total + 512,
            "the admission chain stalled before every admission completed",
        )?;
        tokio::time::advance(step).await;
        for _ in 0..2 {
            tokio::task::yield_now().await;
        }
        ensure(
            super::lock(&gate.origins).len() <= MAX_ORIGINS,
            "the origin map exceeded its bound",
        )?;
        iterations += 1;
    }
    ensure_eq(
        completed.load(Ordering::Relaxed),
        total,
        "not every admission completed",
    )?;
    let mut slots = Vec::with_capacity(total);
    for handle in handles {
        let slot = handle.await?;
        ensure(
            super::lock(&gate.origins).len() <= MAX_ORIGINS,
            "the origin map exceeded its bound",
        )?;
        slots.push(slot);
    }
    ensure_eq(
        super::lock(&gate.origins).len(),
        MAX_ORIGINS,
        "the origin map did not reach its bound",
    )?;
    for slot in slots.drain(..256) {
        slot.failed();
    }
    for index in 0..256 {
        let name = format!("https://fresh-{index}.test");
        let key = name.clone();
        let gate_task = Arc::clone(&gate);
        let handle = tokio::spawn(async move { gate_task.enter(&name).await });
        tokio::time::advance(Duration::from_millis(20)).await;
        let slot = handle.await?;
        let origins = super::lock(&gate.origins);
        ensure(
            origins.len() <= MAX_ORIGINS,
            "fresh admissions exceeded the origin bound",
        )?;
        ensure(
            origins.contains_key(key.as_str()),
            "a fresh origin was not interned after capacity was released",
        )?;
        drop(origins);
        slot.failed();
    }
    Ok(())
}
