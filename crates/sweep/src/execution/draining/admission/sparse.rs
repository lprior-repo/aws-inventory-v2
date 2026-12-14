//! Keep a read-only, empty EC2 token walk moving while a receipt is pending.
//! A single writer consumes the staged prefix. Only its returned lease can
//! authorize the next write or heartbeat. Dropping this future drops all reads.
use super::*;
use crate::execution::page::{PageStage, Paged};
use std::{collections::VecDeque, pin::Pin};

#[cfg(test)]
#[path = "sparse/limits.rs"]
mod limits;
#[cfg(test)]
#[path = "sparse/replay.rs"]
mod replay;
#[cfg(test)]
#[path = "sparse/tests.rs"]
mod tests;

// This is a per-chain buffer, not a request pool. Only one AWS call is live
// on this chain. Each cursor is bounded by 64 KiB and at most one result
// can carry observations, since a nonempty page stops speculation.
const DEPTH: usize = 4;

fn empty_cursor(stage: &PageStage) -> Option<(&WorkLease, [u8; 32])> {
    let PageStage::Commit {
        commit,
        keep: true,
        rows: 0,
        skipped: 0,
    } = stage
    else {
        return None;
    };
    if commit.done
        || commit.next_token.is_none()
        || !commit.observations.is_empty()
        || !commit.children.is_empty()
        || !commit.tags.is_empty()
        || !commit.edges.is_empty()
        || !commit.unresolved.is_empty()
    {
        return None;
    }
    Some((&commit.lease, commit.continuation_digest?))
}

pub(super) fn eligible(state: &PageState, slots: Option<&PagePermitPools>) -> bool {
    let scope = state.lease.scope();
    slots.is_none()
        && state.permit.is_none()
        && scope.service().as_str() == "ec2"
        && scope.operation().as_str() == "DescribeReplaceRootVolumeTasks"
        && empty_cursor(&state.stage).is_some()
}

struct Window<F> {
    ready: VecDeque<(WorkLease, PageStage)>,
    reading: Option<(WorkLease, Pin<Box<F>>)>,
    issued: u16,
    digests: Vec<[u8; 32]>,
}

impl<F: Future<Output = PageStage>> Window<F> {
    fn new() -> Result<Self, SweepError> {
        let mut ready = VecDeque::new();
        ready.try_reserve_exact(DEPTH)?;
        let mut digests = Vec::new();
        digests.try_reserve_exact(usize::from(MAX_PAGES_PER_CLAIM))?;
        Ok(Self {
            ready,
            reading: None,
            issued: 1,
            digests,
        })
    }

    fn start(
        &mut self,
        incoming: Option<&PageStage>,
        stage_page: &mut impl FnMut(WorkLease, bool) -> F,
    ) {
        if self.issued >= MAX_PAGES_PER_CLAIM || self.ready.len() >= DEPTH || self.reading.is_some()
        {
            return;
        }
        let Some(tail) = incoming.or_else(|| self.ready.back().map(|(_, stage)| stage)) else {
            return;
        };
        let Some((lease, digest)) = empty_cursor(tail) else {
            return;
        };
        // Stop locally visible cycles immediately. The store still owns the
        // cross-claim token history and decides the durable partial outcome.
        if self.digests.contains(&digest) {
            return;
        }
        let Some(next) = tail.provisional_next(lease) else {
            return;
        };
        self.digests.push(digest);
        self.issued = self.issued.saturating_add(1);
        let read = stage_page(next.clone(), self.issued < MAX_PAGES_PER_CLAIM);
        self.reading = Some((next, Box::pin(read)));
    }

    async fn write(
        &mut self,
        write: impl Future<Output = Result<Paged, SweepError>>,
        may_keep: &impl Fn() -> bool,
        stage_page: &mut impl FnMut(WorkLease, bool) -> F,
    ) -> Result<Paged, SweepError> {
        tokio::pin!(write);
        while let Some((cursor, mut read)) = self.reading.take() {
            match race_page(write.as_mut(), read.as_mut()).await {
                PageRace::Commit(result, _) => {
                    self.reading = Some((cursor, read));
                    return result;
                }
                PageRace::Staged(stage, _) => {
                    if self.ready.len().saturating_add(1) < DEPTH && may_keep() {
                        self.start(Some(&stage), stage_page);
                    }
                    self.ready.push_back((cursor, stage));
                }
            }
        }
        write.await
    }

    async fn take<R: Future<Output = Result<(), SweepError>>>(
        &mut self,
        lease: &WorkLease,
        heartbeat: std::time::Duration,
        renew: &mut impl FnMut(WorkLease) -> R,
    ) -> Result<PageStage, SweepError> {
        if let Some((cursor, stage)) = self.ready.pop_front() {
            check_receipt(&cursor, lease)?;
            return Ok(stage);
        }
        let (cursor, read) = self.reading.take().ok_or(SweepError::Operation(
            "store retained an unexpected empty-page continuation",
        ))?;
        check_receipt(&cursor, lease)?;
        stage_with_heartbeat(read, lease, heartbeat, renew).await
    }
}

fn check_receipt(expected: &WorkLease, actual: &WorkLease) -> Result<(), SweepError> {
    if actual.token() != expected.token()
        || actual.scope() != expected.scope()
        || actual.sweep() != expected.sweep()
    {
        return Err(SweepError::Operation(
            "empty-page continuation receipt mismatch",
        ));
    }
    Ok(())
}

pub(super) async fn advance<S, C, R, SF, CF, RF>(
    owned: &Owned,
    id: u64,
    mut state: PageState,
    may_keep: &impl Fn() -> bool,
    actions: &mut PageActions<'_, S, C, R>,
) -> Result<Option<(u16, PageState)>, SweepError>
where
    S: FnMut(WorkLease, bool) -> SF,
    SF: Future<Output = PageStage>,
    C: FnMut(PageStage, WorkLease) -> CF,
    CF: Future<Output = Result<Paged, SweepError>>,
    R: FnMut(WorkLease) -> RF,
    RF: Future<Output = Result<(), SweepError>>,
{
    let mut window = Window::new()?;
    for page in 1..=MAX_PAGES_PER_CLAIM {
        let continuing = may_keep();
        // A receipt may have retained this successor before the stop signal.
        // Settle it without retaining another lease, even on a data page.
        if !continuing && let PageStage::Commit { keep, .. } = &mut state.stage {
            *keep = false;
        }
        if empty_cursor(&state.stage).is_none() {
            // The producer never reads past a data page, error or final page.
            return Ok(Some((page, state)));
        }
        window.start(
            window.ready.is_empty().then_some(&state.stage),
            actions.stage_page,
        );
        if window.ready.is_empty()
            && window.reading.is_none()
            && let PageStage::Commit { keep, .. } = &mut state.stage
        {
            *keep = false;
        }
        let write = (actions.commit_page)(state.stage, state.lease);
        let receipt = window.write(write, may_keep, actions.stage_page).await?;
        owned.collect(id, actions.total, &receipt)?;
        let Some(lease) = receipt.next else {
            return Ok(None);
        };
        let stage = window
            .take(&lease, actions.heartbeat, actions.renew)
            .await?;
        state = PageState {
            lease,
            stage,
            permit: None,
        };
    }
    Err(SweepError::Operation(
        "empty-page claim exceeded page budget",
    ))
}
