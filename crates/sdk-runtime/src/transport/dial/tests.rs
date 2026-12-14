use std::sync::Arc;
use std::time::Duration;

use tokio::time::Instant;

use super::{BURST, DialGate, EPOCH, HOLD, HTTP2_HANDOFF, MAX_RATE, MIN_RATE, PARALLEL_DIALS};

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
        "HTTP/1 origin did not admit its parallel dial limit",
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
    // A replacement that fails must not leave later requests in single file.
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
