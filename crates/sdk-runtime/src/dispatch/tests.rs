#![allow(
    clippy::panic_in_result_fn,
    reason = "tests assert, then propagate dispatch errors with `?`"
)]

use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use tokio::sync::oneshot;
use tokio::task::JoinHandle;
use tokio::time::Instant;

use super::{Gate, Lane, Outcome, TcpCounters, family, region};

type TestResult = Result<(), Box<dyn std::error::Error>>;
type Order = Arc<Mutex<Vec<&'static str>>>;

const STEP: Duration = Duration::from_millis(10);

#[track_caller]
fn check<T: std::fmt::Debug + PartialEq>(actual: T, expected: T) -> TestResult {
    Ok(crate::check_eq(actual, expected)?)
}

struct Queued {
    task: JoinHandle<()>,
    admitted: oneshot::Receiver<()>,
    verdict: oneshot::Sender<Outcome>,
}

impl Queued {
    async fn settle(self, outcome: Outcome) -> TestResult {
        self.admitted.await?;
        self.verdict
            .send(outcome)
            .map_err(|_| "ticket holder left")?;
        Ok(self.task.await?)
    }

    async fn release(self) -> TestResult {
        self.admitted.await?;
        drop(self.verdict);
        Ok(self.task.await?)
    }
}

fn paced() -> Gate {
    Gate::with_signals(100, true, Arc::default(), Box::new(|| None))
}

fn key(name: &str) -> u64 {
    family(name, "List")
}

async fn queue(
    gate: &Gate,
    order: &Order,
    label: &'static str,
    name: &str,
    lane: Lane,
    outcome: Option<Outcome>,
) -> Queued {
    queue_in(gate, order, label, (name, "here"), lane, outcome).await
}

async fn queue_in(
    gate: &Gate,
    order: &Order,
    label: &'static str,
    (name, place): (&str, &str),
    lane: Lane,
    outcome: Option<Outcome>,
) -> Queued {
    let gate_copy = gate.clone();
    let order_copy = Arc::clone(order);
    let family = key(name);
    let inner_place = region(place);
    let (announce, admitted) = oneshot::channel();
    let (verdict, decided) = oneshot::channel();
    let task = tokio::spawn(async move {
        let ticket = gate_copy.admit(family, inner_place, lane).await;
        if let Ok(mut resolved_order) = order_copy.lock() {
            resolved_order.push(label);
        }
        if announce.send(()).is_err() {
            return;
        }
        match outcome {
            Some(present_outcome) => ticket.settle(present_outcome),
            None => match decided.await {
                Ok(resolved_outcome) => ticket.settle(resolved_outcome),
                Err(_) => drop(ticket),
            },
        }
    });
    tokio::task::yield_now().await;
    Queued {
        task,
        admitted,
        verdict,
    }
}

fn seen(order: &Order) -> Vec<&'static str> {
    order
        .lock()
        .map_or_else(|_| Vec::new(), |item_order| item_order.clone())
}

type Held = (JoinHandle<()>, oneshot::Sender<Outcome>);

async fn drain(handles: Vec<Queued>) -> Result<Vec<Held>, oneshot::error::RecvError> {
    let mut held = Vec::with_capacity(handles.len());
    for handle in handles {
        handle.admitted.await?;
        held.push((handle.task, handle.verdict));
    }
    Ok(held)
}

#[tokio::test(start_paused = true)]
async fn unpaced_gate_admits_everything_at_once() -> TestResult {
    let gate = Gate::unpaced();
    let started = Instant::now();
    for _ in 0..10_000 {
        gate.admit(key("a"), region("here"), Lane::Normal)
            .await
            .settle(Outcome::Empty);
    }
    check(started.elapsed(), Duration::ZERO)?;
    check(gate.paces(), false)?;
    check(gate.rate(), None)
}

#[tokio::test(start_paused = true)]
async fn immediate_admission_follows_the_departure_boundary() -> TestResult {
    tokio::time::sleep(Duration::from_millis(100)).await;
    let gate = paced();
    let inner = gate.inner.as_ref().ok_or("missing paced gate")?;
    let now = Instant::now();
    let mut state = super::lock(&inner.state);
    state.next_departure = now.checked_add(Duration::from_millis(10)).unwrap_or(now);
    check(super::immediate_admission(&state, now), false)?;
    state.next_departure = now;
    check(super::immediate_admission(&state, now), true)?;
    state.next_departure = now.checked_sub(Duration::from_millis(10)).unwrap_or(now);
    check(super::immediate_admission(&state, now), true)?;
    Ok(())
}

#[tokio::test(start_paused = true)]
async fn departures_are_spaced_by_the_rate_after_the_first() -> TestResult {
    let gate = paced();
    let order = Order::default();
    let started = Instant::now();
    let mut handles = Vec::new();
    for label in ["0", "1", "2", "3", "4"] {
        handles.push(
            queue(
                &gate,
                &order,
                label,
                "a",
                Lane::Normal,
                Some(Outcome::Unknown),
            )
            .await,
        );
    }
    check(seen(&order), vec!["0"])?;
    drain(handles).await?;
    check(started.elapsed(), STEP * 4)?;
    check(seen(&order), vec!["0", "1", "2", "3", "4"])
}

#[tokio::test(start_paused = true)]
async fn idle_time_earns_no_more_than_the_burst_allowance() -> TestResult {
    let gate = Gate::with_signals(1_000, true, Arc::default(), Box::new(|| None));
    gate.admit(key("a"), region("here"), Lane::Normal)
        .await
        .settle(Outcome::Unknown);
    tokio::time::sleep(Duration::from_secs(5)).await;
    let order = Order::default();
    let started = Instant::now();
    let mut handles = Vec::new();
    for _ in 0..26 {
        handles.push(
            queue(
                &gate,
                &order,
                "x",
                "a",
                Lane::Normal,
                Some(Outcome::Unknown),
            )
            .await,
        );
    }
    check(seen(&order).len(), 6)?;
    drain(handles).await?;
    check(started.elapsed(), Duration::from_millis(20))
}

#[tokio::test(start_paused = true)]
async fn continuations_then_home_then_probes_leave_before_the_backlog() -> TestResult {
    let gate = paced();
    let order = Order::default();
    let handles = vec![
        queue(&gate, &order, "a0", "a", Lane::Normal, None).await,
        queue(&gate, &order, "a1", "a", Lane::Normal, None).await,
        queue(&gate, &order, "a2", "a", Lane::Normal, None).await,
        queue(&gate, &order, "b0", "b", Lane::Normal, None).await,
        queue(&gate, &order, "lead", "c", Lane::Lead, None).await,
        queue(&gate, &order, "home", "a", Lane::Home, None).await,
        queue(&gate, &order, "next", "a", Lane::Continuation, None).await,
    ];
    let held = drain(handles).await?;
    check(held.len(), 7)?;
    check(
        seen(&order),
        vec!["a0", "next", "lead", "home", "a1", "b0", "a2"],
    )
}

#[tokio::test(start_paused = true)]
async fn a_yield_moves_the_family_backlog_ahead_of_other_probes() -> TestResult {
    let gate = paced();
    let order = Order::default();
    let first = queue(&gate, &order, "a0", "a", Lane::Normal, None).await;
    let handles = vec![
        queue(&gate, &order, "u1", "b", Lane::Normal, None).await,
        queue(&gate, &order, "u2", "b", Lane::Normal, None).await,
        queue(&gate, &order, "a1", "a", Lane::Normal, None).await,
        queue(&gate, &order, "a2", "a", Lane::Normal, None).await,
        queue(&gate, &order, "a3", "a", Lane::Normal, None).await,
        queue(&gate, &order, "b3", "b", Lane::Normal, None).await,
    ];
    first.settle(Outcome::Yielded).await?;
    drain(handles).await?;
    check(seen(&order), vec!["a0", "a1", "a2", "a3", "u1", "u2", "b3"])
}

#[tokio::test(start_paused = true)]
async fn two_empty_answers_send_the_family_last_except_in_the_home_region() -> TestResult {
    let gate = paced();
    let order = Order::default();
    let first = queue(&gate, &order, "e0", "e", Lane::Normal, None).await;
    let handles = vec![
        queue(&gate, &order, "e1", "e", Lane::Normal, Some(Outcome::Empty)).await,
        queue(&gate, &order, "x1", "x", Lane::Normal, None).await,
        queue(&gate, &order, "e2", "e", Lane::Normal, None).await,
        queue(&gate, &order, "e-home", "e", Lane::Home, None).await,
        queue(&gate, &order, "x2", "x", Lane::Normal, None).await,
        queue(&gate, &order, "x3", "x", Lane::Normal, None).await,
        queue(&gate, &order, "e3", "e", Lane::Normal, None).await,
    ];
    first.settle(Outcome::Empty).await?;
    drain(handles).await?;
    check(
        seen(&order),
        vec!["e0", "e-home", "e1", "x1", "x2", "x3", "e2", "e3"],
    )
}

#[tokio::test(start_paused = true)]
async fn a_late_yield_rescues_a_family_already_judged_empty() -> TestResult {
    let gate = paced();
    let order = Order::default();
    for label in ["f0", "f1"] {
        queue(
            &gate,
            &order,
            label,
            "f",
            Lane::Normal,
            Some(Outcome::Empty),
        )
        .await
        .release()
        .await?;
        tokio::time::sleep(STEP).await;
    }
    let home = queue(&gate, &order, "home", "f", Lane::Home, None).await;
    let handles = vec![
        queue(&gate, &order, "y1", "y", Lane::Normal, None).await,
        queue(&gate, &order, "f2", "f", Lane::Normal, None).await,
        queue(&gate, &order, "f3", "f", Lane::Normal, None).await,
    ];
    home.settle(Outcome::Yielded).await?;
    drain(handles).await?;
    check(seen(&order), vec!["f0", "f1", "home", "f2", "f3", "y1"])
}

#[tokio::test(start_paused = true)]
async fn an_abandoned_waiter_spends_no_departure_and_frees_its_probe() -> TestResult {
    let gate = paced();
    let order = Order::default();
    let started = Instant::now();
    let first = queue(&gate, &order, "a0", "a", Lane::Normal, None).await;
    let abandoned = queue(&gate, &order, "q1", "q", Lane::Normal, None).await;
    let handles = vec![
        first,
        queue(&gate, &order, "q2", "q", Lane::Normal, None).await,
        queue(&gate, &order, "z1", "z", Lane::Normal, None).await,
        queue(&gate, &order, "z2", "z", Lane::Normal, None).await,
        queue(&gate, &order, "z3", "z", Lane::Normal, None).await,
        queue(&gate, &order, "q3", "q", Lane::Normal, None).await,
    ];
    abandoned.task.abort();
    check(abandoned.task.await.is_err(), true)?;
    drain(handles).await?;
    check(started.elapsed(), STEP * 5)?;
    check(seen(&order), vec!["a0", "q2", "z1", "z2", "q3", "z3"])
}

#[tokio::test(start_paused = true)]
async fn a_dropped_ticket_passes_its_probe_to_the_next_waiter() -> TestResult {
    let gate = paced();
    let order = Order::default();
    let first = queue(&gate, &order, "p0", "p", Lane::Normal, None).await;
    let handles = vec![
        queue(&gate, &order, "p1", "p", Lane::Normal, None).await,
        queue(&gate, &order, "z1", "z", Lane::Normal, None).await,
        queue(&gate, &order, "z2", "z", Lane::Normal, None).await,
        queue(&gate, &order, "z3", "z", Lane::Normal, None).await,
        queue(&gate, &order, "p2", "p", Lane::Normal, None).await,
    ];
    first.release().await?;
    drain(handles).await?;
    check(seen(&order), vec!["p0", "p1", "z1", "z2", "p2", "z3"])
}

#[tokio::test(start_paused = true)]
async fn one_empty_answer_from_the_home_region_sends_the_family_last() -> TestResult {
    let gate = paced();
    let order = Order::default();
    let home = queue(&gate, &order, "e-home", "e", Lane::Home, None).await;
    let handles = vec![
        queue(&gate, &order, "e1", "e", Lane::Normal, None).await,
        queue(&gate, &order, "x1", "x", Lane::Normal, None).await,
        queue(&gate, &order, "e2", "e", Lane::Normal, None).await,
        queue(&gate, &order, "x2", "x", Lane::Normal, None).await,
        queue(&gate, &order, "x3", "x", Lane::Normal, None).await,
    ];
    home.settle(Outcome::Empty).await?;
    drain(handles).await?;
    check(seen(&order), vec!["e-home", "x1", "x2", "x3", "e1", "e2"])
}

#[tokio::test(start_paused = true)]
async fn an_empty_home_preserves_one_probe_in_a_known_productive_region() -> TestResult {
    let gate = paced();
    let order = Order::default();
    gate.admit(key("prior"), region("west"), Lane::Normal)
        .await
        .settle(Outcome::Yielded);
    gate.admit(key("prior"), region("home"), Lane::Home)
        .await
        .settle(Outcome::Empty);
    let home = queue_in(&gate, &order, "home", ("new", "home"), Lane::Home, None).await;
    let handles = vec![
        queue_in(&gate, &order, "north", ("new", "north"), Lane::Normal, None).await,
        queue_in(&gate, &order, "west", ("new", "west"), Lane::Normal, None).await,
        queue_in(&gate, &order, "east", ("new", "east"), Lane::Normal, None).await,
        queue(&gate, &order, "peer", "other", Lane::Normal, None).await,
    ];
    home.settle(Outcome::Empty).await?;
    drain(handles).await?;
    check(seen(&order), vec!["home", "west", "peer", "north", "east"])
}

#[tokio::test(start_paused = true)]
async fn a_region_where_a_selective_family_yields_leads_the_empty_backlog() -> TestResult {
    let gate = paced();
    let order = Order::default();
    let yielded = Some(Outcome::Yielded);
    let empty = Some(Outcome::Empty);
    let handles = vec![
        queue_in(
            &gate,
            &order,
            "m-west",
            ("m", "west"),
            Lane::Normal,
            yielded,
        )
        .await,
        queue_in(&gate, &order, "m-east", ("m", "east"), Lane::Normal, empty).await,
        queue_in(&gate, &order, "e-home", ("e", "home"), Lane::Home, empty).await,
        queue_in(&gate, &order, "e-east", ("e", "east"), Lane::Normal, None).await,
        queue_in(&gate, &order, "e-north", ("e", "north"), Lane::Normal, None).await,
        queue_in(&gate, &order, "e-west", ("e", "west"), Lane::Normal, None).await,
    ];
    drain(handles).await?;
    check(
        seen(&order),
        vec!["m-west", "e-home", "m-east", "e-west", "e-east", "e-north"],
    )
}

#[tokio::test(start_paused = true)]
async fn a_yield_from_a_family_judged_empty_promotes_its_region() -> TestResult {
    let gate = paced();
    let order = Order::default();
    let yielded = Some(Outcome::Yielded);
    let empty = Some(Outcome::Empty);
    let handles = vec![
        queue_in(&gate, &order, "f-home", ("f", "home"), Lane::Home, empty).await,
        queue_in(&gate, &order, "g-home", ("g", "home"), Lane::Home, empty).await,
        queue_in(
            &gate,
            &order,
            "f-west",
            ("f", "west"),
            Lane::Normal,
            yielded,
        )
        .await,
        queue_in(&gate, &order, "g-east", ("g", "east"), Lane::Normal, None).await,
        queue_in(&gate, &order, "g-west", ("g", "west"), Lane::Normal, None).await,
    ];
    drain(handles).await?;
    check(
        seen(&order),
        vec!["f-home", "g-home", "f-west", "g-west", "g-east"],
    )
}

#[tokio::test(start_paused = true)]
async fn repeated_pages_of_one_family_credit_a_region_once() -> TestResult {
    let gate = paced();
    let order = Order::default();
    let yielded = Some(Outcome::Yielded);
    let empty = Some(Outcome::Empty);
    let handles = vec![
        queue_in(&gate, &order, "m-east", ("m", "east"), Lane::Normal, empty).await,
        queue_in(
            &gate,
            &order,
            "m-west",
            ("m", "west"),
            Lane::Normal,
            yielded,
        )
        .await,
        queue_in(
            &gate,
            &order,
            "m-west-2",
            ("m", "west"),
            Lane::Lead,
            yielded,
        )
        .await,
        queue_in(&gate, &order, "n-east", ("n", "east"), Lane::Normal, empty).await,
        queue_in(
            &gate,
            &order,
            "n-north",
            ("n", "north"),
            Lane::Normal,
            yielded,
        )
        .await,
        queue_in(
            &gate,
            &order,
            "o-north",
            ("o", "north"),
            Lane::Normal,
            yielded,
        )
        .await,
        queue_in(&gate, &order, "o-east", ("o", "east"), Lane::Normal, empty).await,
        queue_in(&gate, &order, "e-home", ("e", "home"), Lane::Home, empty).await,
        queue_in(&gate, &order, "e-west", ("e", "west"), Lane::Normal, None).await,
        queue_in(&gate, &order, "e-north", ("e", "north"), Lane::Normal, None).await,
    ];
    drain(handles).await?;
    let seen = seen(&order);
    check(seen.last().copied(), Some("e-west"))?;
    check(seen.iter().rev().nth(1).copied(), Some("e-north"))
}

fn counting(out_step: u64, retransmit_step: u64) -> super::Feedback {
    let calls = AtomicU64::new(0);
    Box::new(move || {
        let call = calls.fetch_add(1, Ordering::Relaxed);
        Some(TcpCounters {
            out_segments: call.saturating_mul(out_step),
            retransmitted: call.saturating_mul(retransmit_step),
        })
    })
}

async fn flood(gate: &Gate, requests: usize) -> Result<Duration, oneshot::error::RecvError> {
    let order = Order::default();
    let started = Instant::now();
    let mut handles = Vec::with_capacity(requests);
    for _ in 0..requests {
        handles.push(queue(gate, &order, "x", "a", Lane::Normal, Some(Outcome::Empty)).await);
    }
    drain(handles).await?;
    Ok(started.elapsed())
}

#[tokio::test(start_paused = true)]
async fn a_clean_backlog_raises_the_rate_and_finishes_sooner() -> TestResult {
    let gate = Gate::with_signals(1_000, false, Arc::default(), Box::new(|| None));
    let elapsed = flood(&gate, 2_000).await?;
    check(gate.rate().is_some_and(|rate| rate >= 1_351), true)?;
    check(elapsed < Duration::from_millis(1_800), true)?;
    check(elapsed > Duration::from_millis(1_500), true)
}

#[tokio::test(start_paused = true)]
async fn stalled_connection_setups_lower_the_rate_under_a_backlog() -> TestResult {
    let pressure = Arc::new(super::Pressure::default());
    let reported = Arc::clone(&pressure);
    let gate = Gate::with_signals(
        1_000,
        false,
        pressure,
        Box::new(move || {
            (0..4).for_each(|_| reported.stalled());
            None
        }),
    );
    let elapsed = flood(&gate, 900).await?;
    check(gate.rate().is_some_and(|rate| rate < 1_000), true)?;
    check(elapsed > Duration::from_secs(1), true)
}

#[tokio::test(start_paused = true)]
async fn retransmissions_lower_the_rate_under_a_backlog() -> TestResult {
    let gate = Gate::with_signals(1_000, false, Arc::default(), counting(1_000, 400));
    let elapsed = flood(&gate, 1_200).await?;
    check(gate.rate().is_some_and(|rate| rate < 1_000), true)?;
    check(elapsed > Duration::from_millis(1_200), true)
}

#[tokio::test(start_paused = true)]
async fn only_one_late_candidate_from_a_productive_region_precedes_the_peer() -> TestResult {
    for (place, expected) in [
        (
            "west",
            vec!["home", "first", "peer", "later-peer", "second"],
        ),
        ("north", vec!["home", "peer", "first", "second"]),
    ] {
        let gate = paced();
        let order = Order::default();
        gate.admit(key("prior"), region("west"), Lane::Normal)
            .await
            .settle(Outcome::Yielded);
        gate.admit(key("prior"), region("home"), Lane::Home)
            .await
            .settle(Outcome::Empty);
        let home = queue_in(&gate, &order, "home", ("new", "home"), Lane::Home, None).await;
        home.settle(Outcome::Empty).await?;
        let first = queue_in(&gate, &order, "first", ("new", place), Lane::Normal, None).await;
        let peer = queue(&gate, &order, "peer", "other", Lane::Normal, None).await;
        if place == "west" {
            let first_held = drain(vec![first]).await?;
            let second =
                queue_in(&gate, &order, "second", ("new", place), Lane::Normal, None).await;
            let later_peer =
                queue(&gate, &order, "later-peer", "another", Lane::Normal, None).await;
            let remaining_held = drain(vec![peer, later_peer, second]).await?;
            check(seen(&order), expected)?;
            drop((first_held, remaining_held));
        } else {
            let second =
                queue_in(&gate, &order, "second", ("new", place), Lane::Normal, None).await;
            let held = drain(vec![first, peer, second]).await?;
            check(seen(&order), expected)?;
            drop(held);
        }
    }
    Ok(())
}

#[tokio::test(start_paused = true)]
async fn cancelled_regional_candidate_does_not_spend_the_only_probe() -> TestResult {
    let gate = paced();
    let order = Order::default();
    gate.admit(key("prior"), region("west"), Lane::Normal)
        .await
        .settle(Outcome::Yielded);
    gate.admit(key("prior"), region("home"), Lane::Home)
        .await
        .settle(Outcome::Empty);
    let home = queue_in(&gate, &order, "home", ("new", "home"), Lane::Home, None).await;
    home.settle(Outcome::Empty).await?;

    let mut cancelled = Vec::with_capacity(8);
    for _ in 0..8 {
        cancelled.push(
            queue_in(
                &gate,
                &order,
                "cancelled",
                ("new", "west"),
                Lane::Normal,
                None,
            )
            .await,
        );
    }
    let replacement = queue_in(
        &gate,
        &order,
        "replacement",
        ("new", "west"),
        Lane::Normal,
        None,
    )
    .await;
    let peer = queue(&gate, &order, "peer", "other", Lane::Normal, None).await;
    for handle in &cancelled {
        handle.task.abort();
    }
    for handle in cancelled {
        assert!(handle.task.await.is_err_and(|error| error.is_cancelled()));
    }
    {
        let inner = gate.inner.as_ref().ok_or("missing paced gate")?;
        let mut state = super::lock(&inner.state);
        let id = state.interned.get(&key("new")).copied();
        let waiting = &state.family_mut(id).ok_or("missing family")?.waiting;
        let first = *waiting.keys().next().ok_or("missing cancelled probe")?;
        let last = *waiting.keys().next_back().ok_or("missing replacement")?;
        assert!(state.refresh_probe(id, first));
        check(
            state.family_mut(id).ok_or("missing family")?.regional_probe,
            super::RegionalProbe::Queued(last),
        )?;
    }
    let held = drain(vec![peer, replacement]).await?;
    check(seen(&order), vec!["home", "replacement", "peer"])?;
    drop(held);
    Ok(())
}

#[tokio::test(start_paused = true)]
async fn idle_direct_regional_release_spends_the_probe_before_its_outcome() -> TestResult {
    let gate = paced();
    let order = Order::default();
    gate.admit(key("prior"), region("west"), Lane::Normal)
        .await
        .settle(Outcome::Yielded);
    gate.admit(key("prior"), region("home"), Lane::Home)
        .await
        .settle(Outcome::Empty);
    gate.admit(key("new"), region("home"), Lane::Home)
        .await
        .settle(Outcome::Empty);

    tokio::time::sleep(STEP * 2).await;
    let inner = gate.inner.as_ref().ok_or("missing paced gate")?;
    let now = Instant::now();
    {
        let state = super::lock(&inner.state);
        assert!(state.queue.is_empty() && !state.driving && state.next_departure <= now);
    }
    let direct = gate.admit(key("new"), region("west"), Lane::Normal).await;
    check(Instant::now(), now)?;
    {
        let state = super::lock(&inner.state);
        assert!(state.queue.is_empty() && !state.driving && state.next_departure > now);
    }

    let later = queue_in(
        &gate,
        &order,
        "later-west",
        ("new", "west"),
        Lane::Normal,
        None,
    )
    .await;
    let peer = queue(&gate, &order, "peer", "other", Lane::Normal, None).await;
    {
        let state = super::lock(&inner.state);
        check(state.queue.len(), 2)?;
    }
    let held = drain(vec![later, peer]).await?;
    check(seen(&order), vec!["peer", "later-west"])?;
    drop(held);
    direct.settle(Outcome::Unknown);
    Ok(())
}
