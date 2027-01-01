use futures_util::{FutureExt, StreamExt, stream::FuturesUnordered};
use std::future::Future;

use super::{SweepError, SweepSummary, add_writes};

mod claim_capacity;
pub(super) use claim_capacity::MAX_CLAIM;
use claim_capacity::{claim_limit, has_claim_capacity};

const EMPTY_CLAIM_RECHECK_INTERVAL: std::time::Duration = std::time::Duration::from_millis(250);

#[derive(Clone, Copy, PartialEq, Eq)]
enum ClaimAvailability {
    MayHaveWork,
    Empty {
        generation: u64,
        claimed_at: tokio::time::Instant,
    },
}

pub(super) trait PageOutcome {
    fn into_parts(self) -> (SweepSummary, bool);
    fn work_available(&self) -> bool;
}

impl PageOutcome for SweepSummary {
    fn into_parts(self) -> (SweepSummary, bool) {
        (self, false)
    }

    fn work_available(&self) -> bool {
        false
    }
}

impl PageOutcome for (SweepSummary, bool) {
    fn into_parts(self) -> (SweepSummary, bool) {
        self
    }

    fn work_available(&self) -> bool {
        self.1
    }
}

struct ScheduleState {
    availability: ClaimAvailability,
    first_error: Option<SweepError>,
    summary: SweepSummary,
    work_version: u64,
}

impl Default for ScheduleState {
    fn default() -> Self {
        Self {
            availability: ClaimAvailability::MayHaveWork,
            first_error: None,
            summary: SweepSummary::default(),
            work_version: 0,
        }
    }
}

impl ScheduleState {
    fn can_claim(&self) -> bool {
        self.first_error.is_none() && self.availability == ClaimAvailability::MayHaveWork
    }

    fn next_probe(&mut self, generation: u64, force_final: bool) -> Option<bool> {
        self.refresh_generation(generation);
        let final_probe = force_final && !self.failed();
        (self.can_claim() || final_probe).then_some(final_probe)
    }

    fn refresh_generation(&mut self, generation: u64) {
        if matches!(
            self.availability,
            ClaimAvailability::Empty {
                generation: claimed_generation,
                ..
            } if claimed_generation != generation
        ) {
            self.availability = ClaimAvailability::MayHaveWork;
        }
    }

    fn record_page(
        &mut self,
        result: Result<impl PageOutcome, SweepError>,
        generation: u64,
        now: tokio::time::Instant,
        pages_remain: bool,
    ) {
        self.refresh_generation(generation);
        if let Ok(page) = result.as_ref() {
            if page.work_available() {
                self.work_version = self.work_version.saturating_add(1);
                self.availability = ClaimAvailability::MayHaveWork;
            } else if pages_remain
                && matches!(
                    self.availability,
                    ClaimAvailability::Empty { claimed_at, .. }
                        if now.saturating_duration_since(claimed_at)
                            >= EMPTY_CLAIM_RECHECK_INTERVAL
                )
            {
                self.availability = ClaimAvailability::MayHaveWork;
            }
        }
        if self.first_error.is_none()
            && let Err(error) = result
                .map(PageOutcome::into_parts)
                .and_then(|(page, _)| add_writes(&mut self.summary, page))
        {
            self.first_error = Some(error);
        }
    }

    fn failed(&self) -> bool {
        self.first_error.is_some()
    }

    fn record_claim(
        &mut self,
        empty: bool,
        generation: u64,
        work_version: u64,
        now: tokio::time::Instant,
    ) {
        self.availability = if empty && self.work_version == work_version {
            ClaimAvailability::Empty {
                generation,
                claimed_at: now,
            }
        } else {
            ClaimAvailability::MayHaveWork
        };
    }

    fn fail(&mut self, error: SweepError) {
        if self.first_error.is_none() {
            self.first_error = Some(error);
        }
    }

    fn into_result(self) -> Result<SweepSummary, SweepError> {
        match self.first_error {
            None => Ok(self.summary),
            Some(error) => Err(error),
        }
    }
}

fn drain_ready<PageFut, Page>(
    in_flight: &mut FuturesUnordered<PageFut>,
    state: &mut ScheduleState,
    generation: &mut impl FnMut() -> u64,
    now: &mut impl FnMut() -> tokio::time::Instant,
    completed: &mut impl FnMut(usize),
) where
    PageFut: Future<Output = Result<Page, SweepError>>,
    Page: PageOutcome,
{
    for _ in 0..in_flight.len() {
        let Some(Some(result)) = in_flight.next().now_or_never() else {
            break;
        };
        let pages_remain = !in_flight.is_empty();
        state.record_page(result, generation(), now(), pages_remain);
        completed(in_flight.len());
    }
}

struct ClaimLoop<'a, MayClaim, Gen, Clock, ClaimF, ProcessF, CompletedF> {
    concurrency: usize,
    state: &'a mut ScheduleState,
    may_claim: &'a mut MayClaim,
    generation: &'a mut Gen,
    now: &'a mut Clock,
    force_final: bool,
    claim: &'a mut ClaimF,
    process: &'a mut ProcessF,
    completed: &'a mut CompletedF,
}

async fn await_claim<T, F: Future>(
    pending_claim: impl Future<Output = T>,
    in_flight: &mut FuturesUnordered<F>,
    mut record: impl FnMut(F::Output, usize),
) -> T {
    tokio::pin!(pending_claim);
    for _ in 0..in_flight.len() {
        tokio::select! {
            biased;
            result = &mut pending_claim => return result,
            Some(page) = in_flight.next() => record(page, in_flight.len()),
        }
    }
    pending_claim.await
}

async fn try_claim<L, ClaimFut, PageFut, Page, MayClaim, Gen, Clock, ClaimF, ProcessF, CompletedF>(
    in_flight: &mut FuturesUnordered<PageFut>,
    ctx: ClaimLoop<'_, MayClaim, Gen, Clock, ClaimF, ProcessF, CompletedF>,
) where
    ClaimFut: Future<Output = Result<Vec<L>, SweepError>>,
    PageFut: Future<Output = Result<Page, SweepError>>,
    Page: PageOutcome,
    MayClaim: FnMut() -> bool,
    Gen: FnMut() -> u64,
    Clock: FnMut() -> tokio::time::Instant,
    ClaimF: FnMut(u16) -> ClaimFut,
    ProcessF: FnMut(L) -> PageFut,
    CompletedF: FnMut(usize),
{
    let ClaimLoop {
        concurrency,
        state,
        may_claim,
        generation,
        now,
        force_final,
        claim,
        process,
        completed,
    } = ctx;
    let mut final_claimed = false;
    while let Some(final_probe) = state.next_probe(generation(), force_final && !final_claimed) {
        if !has_claim_capacity(concurrency, in_flight.len()) || !may_claim() {
            break;
        }
        let before = in_flight.len();
        let claim_generation = generation();
        let work_version = state.work_version;
        let want = claim_limit(concurrency, before);
        let claimed = await_claim(claim(want), in_flight, |result, remaining| {
            state.record_page(result, generation(), now(), remaining != 0);
            completed(remaining);
        })
        .await;
        match claimed {
            Err(error) => state.fail(error),
            Ok(_) if state.first_error.is_some() => break,
            Ok(leases) => {
                let no_completion = in_flight.len() == before;
                state.record_claim(
                    leases.is_empty() && (no_completion || !in_flight.is_empty()),
                    claim_generation,
                    work_version,
                    now(),
                );
                final_claimed |= final_probe;
                let poll_pages = before > 0 && no_completion && !leases.is_empty();
                for lease in leases {
                    in_flight.push(process(lease));
                }
                if poll_pages {
                    drain_ready(in_flight, state, generation, now, completed);
                }
            }
        }
    }
}

pub(super) async fn run<L, ClaimFut, PageFut, Page>(
    concurrency: usize,
    mut may_claim: impl FnMut() -> bool,
    mut generation: impl FnMut() -> u64,
    mut now: impl FnMut() -> tokio::time::Instant,
    mut claim: impl FnMut(u16) -> ClaimFut,
    mut process: impl FnMut(L) -> PageFut,
    mut completed: impl FnMut(usize),
) -> Result<SweepSummary, SweepError>
where
    ClaimFut: Future<Output = Result<Vec<L>, SweepError>>,
    PageFut: Future<Output = Result<Page, SweepError>>,
    Page: PageOutcome,
{
    let mut in_flight = FuturesUnordered::new();
    let mut state = ScheduleState::default();

    loop {
        let force_final = in_flight.is_empty();
        try_claim(
            &mut in_flight,
            ClaimLoop {
                concurrency,
                state: &mut state,
                may_claim: &mut may_claim,
                generation: &mut generation,
                now: &mut now,
                force_final,
                claim: &mut claim,
                process: &mut process,
                completed: &mut completed,
            },
        )
        .await;

        if in_flight.is_empty() {
            break;
        }

        if let Some(result) = in_flight.next().await {
            let pages_remain = !in_flight.is_empty();
            state.record_page(result, generation(), now(), pages_remain);
            completed(in_flight.len());
            drain_ready(
                &mut in_flight,
                &mut state,
                &mut generation,
                &mut now,
                &mut completed,
            );
        }
    }

    state.into_result()
}

#[cfg(test)]
#[path = "scheduler/benchmarks.rs"]
mod benchmarks;
#[cfg(test)]
#[path = "scheduler/latch.rs"]
mod latch;
#[cfg(test)]
#[path = "scheduler/ready.rs"]
mod ready;
#[cfg(test)]
#[path = "scheduler/tests.rs"]
mod tests;
#[cfg(test)]
#[path = "scheduler/writer_handoff.rs"]
mod writer_handoff;
