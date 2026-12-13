use futures_util::{FutureExt, StreamExt, stream::FuturesUnordered};
use std::future::Future;

use super::{SweepError, SweepSummary, add_writes};

mod claim_capacity;
pub(super) use claim_capacity::MAX_CLAIM;
use claim_capacity::{claim_limit, has_claim_capacity};

#[derive(Clone, Copy, PartialEq, Eq)]
enum ClaimAvailability {
    MayHaveWork,
    Empty,
}

enum ScheduleOutcome {
    Running,
    Failed(SweepError),
}

struct ScheduleState {
    availability: ClaimAvailability,
    outcome: ScheduleOutcome,
    summary: SweepSummary,
}

impl Default for ScheduleState {
    fn default() -> Self {
        Self {
            availability: ClaimAvailability::MayHaveWork,
            outcome: ScheduleOutcome::Running,
            summary: SweepSummary::default(),
        }
    }
}

impl ScheduleState {
    fn can_claim(&self) -> bool {
        matches!(&self.outcome, ScheduleOutcome::Running)
            && self.availability == ClaimAvailability::MayHaveWork
    }

    fn failed(&self) -> bool {
        matches!(&self.outcome, ScheduleOutcome::Failed(_))
    }

    fn record_page(&mut self, result: Result<SweepSummary, SweepError>) {
        self.availability = ClaimAvailability::MayHaveWork;
        if matches!(&self.outcome, ScheduleOutcome::Running)
            && let Err(error) = result.and_then(|page| add_writes(&mut self.summary, page))
        {
            self.outcome = ScheduleOutcome::Failed(error);
        }
    }

    fn record_claim(&mut self, empty: bool) {
        self.availability = if empty {
            ClaimAvailability::Empty
        } else {
            ClaimAvailability::MayHaveWork
        };
    }

    fn fail(&mut self, error: SweepError) {
        if matches!(&self.outcome, ScheduleOutcome::Running) {
            self.outcome = ScheduleOutcome::Failed(error);
        }
    }

    fn into_result(self) -> Result<SweepSummary, SweepError> {
        match self.outcome {
            ScheduleOutcome::Running => Ok(self.summary),
            ScheduleOutcome::Failed(error) => Err(error),
        }
    }
}

fn drain_ready<PageFut>(
    in_flight: &mut FuturesUnordered<PageFut>,
    state: &mut ScheduleState,
    completed: &mut impl FnMut(usize),
) where
    PageFut: Future<Output = Result<SweepSummary, SweepError>>,
{
    // Free the currently ready slots before sizing the next claim. Each probe
    // retains pending pages; the starting length bounds the work in this pass.
    for _ in 0..in_flight.len() {
        let Some(Some(result)) = in_flight.next().now_or_never() else {
            break;
        };
        state.record_page(result);
        completed(in_flight.len());
    }
}

async fn try_claim<L, ClaimFut, PageFut>(
    in_flight: &mut FuturesUnordered<PageFut>,
    concurrency: usize,
    state: &mut ScheduleState,
    may_claim: &mut impl FnMut() -> bool,
    claim: &mut impl FnMut(u16) -> ClaimFut,
    process: &mut impl FnMut(L) -> PageFut,
    completed: &mut impl FnMut(usize),
) where
    ClaimFut: Future<Output = Result<Vec<L>, SweepError>>,
    PageFut: Future<Output = Result<SweepSummary, SweepError>>,
{
    while state.can_claim() && has_claim_capacity(concurrency, in_flight.len()) && may_claim() {
        let before = in_flight.len();
        let want = claim_limit(concurrency, before);
        let claim = claim(want);
        tokio::pin!(claim);
        let claimed = loop {
            tokio::select! {
                biased;
                result = &mut claim => break result,
                Some(result) = in_flight.next(), if !in_flight.is_empty() => {
                    state.record_page(result);
                    completed(in_flight.len());
                }
            }
        };
        match claimed {
            Err(error) => state.fail(error),
            Ok(_) if state.failed() => break,
            Ok(leases) => {
                let no_completion = in_flight.len() == before;
                state.record_claim(leases.is_empty() && no_completion);
                // Start the next store request alongside the first batch. If a
                // ready claim keeps winning select, give those pages (including
                // woken continuations) a turn before claiming yet another batch.
                let poll_pages = before > 0 && no_completion && !leases.is_empty();
                for lease in leases {
                    in_flight.push(process(lease));
                }
                if poll_pages {
                    drain_ready(in_flight, state, completed);
                }
            }
        }
    }
}

pub(super) async fn run<L, ClaimFut, PageFut>(
    concurrency: usize,
    mut may_claim: impl FnMut() -> bool,
    mut claim: impl FnMut(u16) -> ClaimFut,
    mut process: impl FnMut(L) -> PageFut,
    mut completed: impl FnMut(usize),
) -> Result<SweepSummary, SweepError>
where
    ClaimFut: Future<Output = Result<Vec<L>, SweepError>>,
    PageFut: Future<Output = Result<SweepSummary, SweepError>>,
{
    let mut in_flight = FuturesUnordered::new();
    let mut state = ScheduleState::default();

    loop {
        try_claim(
            &mut in_flight,
            concurrency,
            &mut state,
            &mut may_claim,
            &mut claim,
            &mut process,
            &mut completed,
        )
        .await;

        if in_flight.is_empty() {
            break;
        }

        if let Some(result) = in_flight.next().await {
            state.record_page(result);
            completed(in_flight.len());
            drain_ready(&mut in_flight, &mut state, &mut completed);
        }
    }

    state.into_result()
}

#[cfg(test)]
#[path = "scheduler/benchmarks.rs"]
mod benchmarks;
#[cfg(test)]
#[path = "scheduler/ready.rs"]
mod ready;
#[cfg(test)]
#[path = "scheduler/tests.rs"]
mod tests;
#[cfg(test)]
#[path = "scheduler/writer_handoff.rs"]
mod writer_handoff;
