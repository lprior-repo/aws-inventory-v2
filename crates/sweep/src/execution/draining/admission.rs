use super::{
    Future, InventoryStore, SweepError, SweepId, SweepSummary, add_resource_writes, now_ms,
};
use crate::execution::shared::PagePermitPools;
use inventory_engine::inventory::WorkLease;
use std::collections::BTreeMap;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Mutex, MutexGuard};

pub(in crate::execution) async fn claim_some(
    store: &impl InventoryStore,
    sweep: &SweepId,
    lease_ms: i64,
    limit: u16,
    with_depth: bool,
) -> Result<Vec<WorkLease>, SweepError> {
    let now = now_ms()?;
    if with_depth {
        return Ok(store
            .claim_batch_with_depth(sweep, now, lease_ms, limit)
            .await?);
    }
    Ok(store.claim_batch(sweep, now, lease_ms, limit).await?)
}

pub(in crate::execution) fn queue_report(
    depth: Option<u64>,
    in_flight: usize,
    claimed: usize,
) -> (Option<u64>, usize) {
    if claimed == 0 {
        let next_depth = (in_flight != 0).then_some(in_flight);
        return (
            next_depth.and_then(|pages| u64::try_from(pages).ok()),
            in_flight,
        );
    }
    (depth, in_flight.saturating_add(claimed))
}

pub(in crate::execution) const MAX_PAGES_PER_CLAIM: u16 = 64;

#[derive(Default)]
pub(in crate::execution) struct Owned {
    ledger: Mutex<Ledger>,
    in_flight: AtomicUsize,
}

pub(in crate::execution) struct SettleRequest {
    pub(in crate::execution) id: u64,
    pub(in crate::execution) lease: WorkLease,
    pub(in crate::execution) heartbeat: std::time::Duration,
    pub(in crate::execution) permit: Option<tokio::sync::OwnedSemaphorePermit>,
    pub(in crate::execution) page_slots: Option<PagePermitPools>,
}

pub(in crate::execution) struct PageCallbacks<StageFn, CommitFn, RenewFn> {
    pub(in crate::execution) stage_page: StageFn,
    pub(in crate::execution) commit_page: CommitFn,
    pub(in crate::execution) renew: RenewFn,
}

struct NextPage {
    lease: WorkLease,
    keep: bool,
    permit: Option<tokio::sync::OwnedSemaphorePermit>,
}

struct PageState {
    lease: WorkLease,
    stage: crate::execution::page::PageStage,
    permit: Option<tokio::sync::OwnedSemaphorePermit>,
}

struct PageActions<'a, StageFn, CommitFn, RenewFn> {
    heartbeat: std::time::Duration,
    page_slots: Option<&'a PagePermitPools>,
    total: &'a mut SweepSummary,
    stage_page: &'a mut StageFn,
    commit_page: &'a mut CommitFn,
    renew: &'a mut RenewFn,
}

struct SettleContext<'a, 'b, StageFn, CommitFn, RenewFn, KeepFn> {
    id: u64,
    state: PageState,
    may_keep: &'a KeepFn,
    actions: &'a mut PageActions<'b, StageFn, CommitFn, RenewFn>,
}

struct PageAdvance<'a, 'b, StageFn, CommitFn, RenewFn> {
    id: u64,
    state: PageState,
    next: NextPage,
    actions: &'a mut PageActions<'b, StageFn, CommitFn, RenewFn>,
}

#[derive(Default)]
struct Ledger {
    next: u64,
    leases: BTreeMap<u64, WorkLease>,
}

impl Owned {
    fn ledger(&self) -> MutexGuard<'_, Ledger> {
        match self.ledger.lock() {
            Ok(guard) => guard,
            Err(poisoned) => poisoned.into_inner(),
        }
    }

    pub(in crate::execution) fn admit_batch(
        &self,
        batch: &[WorkLease],
    ) -> Result<std::ops::Range<u64>, SweepError> {
        let count = u64::try_from(batch.len())
            .map_err(|_| SweepError::Operation("claim size exceeds lease identifier range"))?;
        // Clone outside the ledger mutex to minimize lock hold time.
        let owned = batch.to_vec();
        let mut ledger = self.ledger();
        let start = ledger.next;
        let end = start
            .checked_add(count)
            .ok_or(SweepError::Operation("lease identifier overflow"))?;
        ledger.leases.extend((start..end).zip(owned));
        ledger.next = end;
        self.set_in_flight(ledger.leases.len());
        Ok(start..end)
    }

    pub(in crate::execution) async fn settle<
        StageFn,
        StageFut,
        CommitFn,
        CommitFut,
        RenewFn,
        RenewFut,
    >(
        &self,
        request: SettleRequest,
        may_keep: impl Fn() -> bool,
        callbacks: PageCallbacks<StageFn, CommitFn, RenewFn>,
    ) -> Result<SweepSummary, SweepError>
    where
        StageFn: FnMut(WorkLease, bool) -> StageFut,
        StageFut: Future<Output = crate::execution::page::PageStage>,
        CommitFn: FnMut(crate::execution::page::PageStage, WorkLease) -> CommitFut,
        CommitFut: Future<Output = Result<crate::execution::page::Paged, SweepError>>,
        RenewFn: FnMut(WorkLease) -> RenewFut,
        RenewFut: Future<Output = Result<(), SweepError>>,
    {
        let PageCallbacks {
            mut stage_page,
            mut commit_page,
            mut renew,
        } = callbacks;
        let SettleRequest {
            id,
            lease,
            heartbeat,
            permit,
            page_slots,
        } = request;
        let mut total = SweepSummary::default();
        let keep = MAX_PAGES_PER_CLAIM > 1 && may_keep();
        let stage = stage_initial(&lease, keep, heartbeat, &mut stage_page, &mut renew).await?;
        let result = {
            let mut actions = PageActions {
                heartbeat,
                page_slots: page_slots.as_ref(),
                total: &mut total,
                stage_page: &mut stage_page,
                commit_page: &mut commit_page,
                renew: &mut renew,
            };
            let state = PageState {
                lease,
                stage,
                permit,
            };
            self.settle_pages(SettleContext {
                id,
                state,
                may_keep: &may_keep,
                actions: &mut actions,
            })
            .await
        };
        result?;
        Ok(total)
    }

    async fn settle_pages<StageFn, StageFut, CommitFn, CommitFut, RenewFn, RenewFut, KeepFn>(
        &self,
        mut context: SettleContext<'_, '_, StageFn, CommitFn, RenewFn, KeepFn>,
    ) -> Result<(), SweepError>
    where
        StageFn: FnMut(WorkLease, bool) -> StageFut,
        StageFut: Future<Output = crate::execution::page::PageStage>,
        CommitFn: FnMut(crate::execution::page::PageStage, WorkLease) -> CommitFut,
        CommitFut: Future<Output = Result<crate::execution::page::Paged, SweepError>>,
        RenewFn: FnMut(WorkLease) -> RenewFut,
        RenewFut: Future<Output = Result<(), SweepError>>,
        KeepFn: Fn() -> bool,
    {
        let mut state = context.state;
        let start = 1;
        for fetched in start..=MAX_PAGES_PER_CLAIM {
            let Some(provisional) = state.stage.provisional_next(&state.lease) else {
                let paged = (context.actions.commit_page)(state.stage, state.lease.clone()).await?;
                self.collect(context.id, context.actions.total, &paged)?;
                return Ok(());
            };
            let next_keep = fetched < MAX_PAGES_PER_CLAIM.saturating_sub(1) && (context.may_keep)();
            let successor = NextPage {
                lease: provisional,
                keep: next_keep,
                permit: context
                    .actions
                    .page_slots
                    .and_then(PagePermitPools::try_acquire_successor),
            };
            let Some(next) = self
                .advance_page(PageAdvance {
                    id: context.id,
                    state,
                    next: successor,
                    actions: &mut *context.actions,
                })
                .await?
            else {
                return Ok(());
            };
            state = next;
        }
        Ok(())
    }

    async fn advance_page<StageFn, StageFut, CommitFn, CommitFut, RenewFn, RenewFut>(
        &self,
        advance: PageAdvance<'_, '_, StageFn, CommitFn, RenewFn>,
    ) -> Result<Option<PageState>, SweepError>
    where
        StageFn: FnMut(WorkLease, bool) -> StageFut,
        StageFut: Future<Output = crate::execution::page::PageStage>,
        CommitFn: FnMut(crate::execution::page::PageStage, WorkLease) -> CommitFut,
        CommitFut: Future<Output = Result<crate::execution::page::Paged, SweepError>>,
        RenewFn: FnMut(WorkLease) -> RenewFut,
        RenewFut: Future<Output = Result<(), SweepError>>,
    {
        if advance.actions.page_slots.is_some() && advance.next.permit.is_none() {
            return self.advance_sequential(advance).await;
        }
        self.advance_parallel(advance).await
    }

    async fn advance_sequential<StageFn, StageFut, CommitFn, CommitFut, RenewFn, RenewFut>(
        &self,
        PageAdvance {
            id,
            state,
            next,
            actions,
        }: PageAdvance<'_, '_, StageFn, CommitFn, RenewFn>,
    ) -> Result<Option<PageState>, SweepError>
    where
        StageFn: FnMut(WorkLease, bool) -> StageFut,
        StageFut: Future<Output = crate::execution::page::PageStage>,
        CommitFn: FnMut(crate::execution::page::PageStage, WorkLease) -> CommitFut,
        CommitFut: Future<Output = Result<crate::execution::page::Paged, SweepError>>,
        RenewFn: FnMut(WorkLease) -> RenewFut,
        RenewFut: Future<Output = Result<(), SweepError>>,
    {
        let paged = (actions.commit_page)(state.stage, state.lease.clone()).await?;
        self.collect(id, actions.total, &paged)?;
        let Some(lease) = paged.next else {
            return Ok(None);
        };
        let stage = stage_with_heartbeat(
            (actions.stage_page)(lease.clone(), next.keep),
            &lease,
            actions.heartbeat,
            actions.renew,
        )
        .await?;
        Ok(Some(PageState {
            lease,
            stage,
            permit: state.permit,
        }))
    }

    async fn advance_parallel<StageFn, StageFut, CommitFn, CommitFut, RenewFn, RenewFut>(
        &self,
        PageAdvance {
            id,
            state,
            next,
            actions,
        }: PageAdvance<'_, '_, StageFn, CommitFn, RenewFn>,
    ) -> Result<Option<PageState>, SweepError>
    where
        StageFn: FnMut(WorkLease, bool) -> StageFut,
        StageFut: Future<Output = crate::execution::page::PageStage>,
        CommitFn: FnMut(crate::execution::page::PageStage, WorkLease) -> CommitFut,
        CommitFut: Future<Output = Result<crate::execution::page::Paged, SweepError>>,
        RenewFn: FnMut(WorkLease) -> RenewFut,
        RenewFut: Future<Output = Result<(), SweepError>>,
    {
        let NextPage {
            lease: provisional,
            keep: next_keep,
            permit: next_permit,
        } = next;
        let next_future = (actions.stage_page)(provisional, next_keep);
        let current_future = (actions.commit_page)(state.stage, state.lease.clone());
        tokio::pin!(next_future);
        tokio::pin!(current_future);
        match race_page(current_future.as_mut(), next_future.as_mut()).await {
            PageRace::Commit(result, future) => {
                let paged = result?;
                self.collect(id, actions.total, &paged)?;
                let Some(lease) = paged.next else {
                    return Ok(None);
                };
                let permit = transfer_permit(state.permit, next_permit);
                let stage =
                    stage_with_heartbeat(future, &lease, actions.heartbeat, actions.renew).await?;
                Ok(Some(PageState {
                    lease,
                    stage,
                    permit,
                }))
            }
            PageRace::Staged(stage, future) => {
                let paged = future.await?;
                self.collect(id, actions.total, &paged)?;
                let Some(lease) = paged.next else {
                    return Ok(None);
                };
                let permit = transfer_permit(state.permit, next_permit);
                Ok(Some(PageState {
                    lease,
                    stage,
                    permit,
                }))
            }
        }
    }

    fn collect(
        &self,
        id: u64,
        total: &mut SweepSummary,
        paged: &crate::execution::page::Paged,
    ) -> Result<(), SweepError> {
        self.track(id, paged.next.as_ref());
        add_resource_writes(total, paged.summary.resource_writes)
    }

    fn track(&self, id: u64, kept: Option<&WorkLease>) {
        let mut ledger = self.ledger();
        match kept {
            Some(lease) => ledger.leases.insert(id, lease.clone()),
            None => ledger.leases.remove(&id),
        };
    }

    pub(in crate::execution) fn set_in_flight(&self, in_flight: usize) {
        self.in_flight.store(in_flight, Ordering::Relaxed);
    }

    pub(in crate::execution) fn in_flight(&self) -> usize {
        self.in_flight.load(Ordering::Relaxed)
    }

    pub(in crate::execution) fn take(&self) -> Vec<WorkLease> {
        std::mem::take(&mut self.ledger().leases)
            .into_values()
            .collect()
    }
}

fn transfer_permit(
    current: Option<tokio::sync::OwnedSemaphorePermit>,
    successor: Option<tokio::sync::OwnedSemaphorePermit>,
) -> Option<tokio::sync::OwnedSemaphorePermit> {
    current.or(successor)
}

enum PageRace<'a, C, S, T, U, E> {
    Commit(Result<T, E>, std::pin::Pin<&'a mut S>),
    Staged(U, std::pin::Pin<&'a mut C>),
}

async fn race_page<'a, C, S, T, U, E>(
    mut current: std::pin::Pin<&'a mut C>,
    mut next: std::pin::Pin<&'a mut S>,
) -> PageRace<'a, C, S, T, U, E>
where
    C: Future<Output = Result<T, E>>,
    S: Future<Output = U>,
{
    tokio::select! {
        biased;
        result = &mut current => PageRace::Commit(result, next),
        staged = &mut next => PageRace::Staged(staged, current),
    }
}

async fn stage_initial<StageFn, StageFut, RenewFn, RenewFut>(
    lease: &WorkLease,
    keep: bool,
    heartbeat: std::time::Duration,
    stage_page: &mut StageFn,
    renew: &mut RenewFn,
) -> Result<crate::execution::page::PageStage, SweepError>
where
    StageFn: FnMut(WorkLease, bool) -> StageFut,
    StageFut: Future<Output = crate::execution::page::PageStage>,
    RenewFn: FnMut(WorkLease) -> RenewFut,
    RenewFut: Future<Output = Result<(), SweepError>>,
{
    stage_with_heartbeat(stage_page(lease.clone(), keep), lease, heartbeat, renew).await
}
async fn stage_with_heartbeat<F, L, R, RFut>(
    future: F,
    lease: &L,
    heartbeat: std::time::Duration,
    renew: &mut R,
) -> Result<F::Output, SweepError>
where
    F: Future,
    L: Clone,
    R: FnMut(L) -> RFut,
    RFut: Future<Output = Result<(), SweepError>>,
{
    let first_tick = tokio::time::Instant::now()
        .checked_add(heartbeat)
        .ok_or(SweepError::Operation("lease heartbeat deadline overflow"))?;
    let mut ticker = tokio::time::interval_at(first_tick, heartbeat);
    tokio::pin!(future);
    let mut staged = None;
    while staged.is_none() {
        tokio::select! {
            biased;
            stage = &mut future => staged = Some(stage),
            _ = ticker.tick() => renew(lease.clone()).await?,
        }
    }
    match staged {
        Some(stage) => Ok(stage),
        None => Ok(future.await),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::AtomicU8;
    use tokio::sync::oneshot;

    #[test]
    fn successor_transfer_releases_old_capacity_once_and_preserves_fallback()
    -> Result<(), Box<dyn std::error::Error>> {
        let slots = crate::execution::shared::PageSlots::from_plan(
            crate::execution::shared::CapacityPlan::partition(2, 1),
        );
        let pools = slots.permit_pools();
        let current = pools
            .try_acquire_primary()
            .ok_or("primary permit missing")?;
        let successor = pools
            .try_acquire_successor()
            .ok_or("successor permit missing")?;
        assert_eq!(slots.available_permits(), 0);
        let transferred = transfer_permit(Some(current), Some(successor));
        assert_eq!(slots.available_permits(), 1);
        let next_successor = pools
            .try_acquire_successor()
            .ok_or("successor reserve was not returned")?;
        let inner_transferred = transfer_permit(transferred, Some(next_successor));
        assert_eq!(slots.available_permits(), 1);
        drop(inner_transferred);
        assert_eq!(slots.available_permits(), 2);

        let next_current = pools
            .try_acquire_primary()
            .ok_or("primary permit missing")?;
        let fallback = transfer_permit(Some(next_current), None);
        assert_eq!(slots.available_permits(), 1);
        drop(fallback);
        assert_eq!(slots.available_permits(), 2);
        Ok(())
    }

    #[test]
    fn cancellation_drop_returns_each_owned_permit() -> Result<(), Box<dyn std::error::Error>> {
        let slots = crate::execution::shared::PageSlots::from_plan(
            crate::execution::shared::CapacityPlan::partition(3, 1),
        );
        let pools = slots.permit_pools();
        let current = pools
            .try_acquire_primary()
            .ok_or("primary permit missing")?;
        let successor = pools
            .try_acquire_successor()
            .ok_or("successor permit missing")?;
        assert_eq!(slots.available_permits(), 1);
        drop((current, successor));
        assert_eq!(slots.available_permits(), 3);
        Ok(())
    }

    #[tokio::test]
    async fn given_a_staged_next_page_when_current_commit_fails_then_next_is_never_committed() {
        let (staged_sender, staged_receiver) = oneshot::channel();
        let current = async move {
            staged_receiver
                .await
                .map_err(|_| SweepError::Operation("next page stage was dropped"))?;
            Err::<(), _>(SweepError::Operation("commit N failed"))
        };
        let next = async move {
            staged_sender
                .send(())
                .map_err(|_| SweepError::Operation("stage signal was dropped"))?;
            Ok::<u8, SweepError>(2)
        };
        let mut inner_current = Box::pin(current);
        let mut inner_next = Box::pin(next);
        let next_commits = AtomicUsize::new(0);
        let (result, staged) = match race_page(inner_current.as_mut(), inner_next.as_mut()).await {
            PageRace::Commit(result, _) => (result, None),
            PageRace::Staged(staged, staged_current) => (staged_current.await, Some(staged)),
        };
        if result.is_ok() && staged.is_some() {
            next_commits.fetch_add(1, Ordering::Relaxed);
        }
        assert!(result.is_err());
        assert_eq!(next_commits.load(Ordering::Relaxed), 0);
    }

    #[tokio::test(start_paused = true)]
    async fn given_commit_n_advances_the_lease_when_staging_next_then_heartbeat_uses_advanced_token()
     {
        let renewed = AtomicU8::new(0);
        let mut renew = |lease: u8| {
            renewed.store(lease, Ordering::Relaxed);
            std::future::ready(Ok::<(), SweepError>(()))
        };
        let mut current = Box::pin(std::future::ready(Ok::<_, SweepError>(9_u8)));
        let mut next = Box::pin(async {
            tokio::time::sleep(std::time::Duration::from_secs(2)).await;
            2_u8
        });
        let operation = async {
            match race_page(current.as_mut(), next.as_mut()).await {
                PageRace::Commit(Ok(advanced), future) => stage_with_heartbeat(
                    future,
                    &advanced,
                    std::time::Duration::from_secs(1),
                    &mut renew,
                )
                .await
                .map(|_| advanced),
                PageRace::Commit(Err(error), _) => Err(error),
                PageRace::Staged(_, future) => future.await,
            }
        };
        tokio::pin!(operation);
        let pending = tokio::select! {
            biased;
            result = &mut operation => Some(result),
            _ = tokio::task::yield_now() => None,
        };
        assert!(pending.is_none());
        tokio::time::advance(std::time::Duration::from_secs(1)).await;
        let still_pending = tokio::select! {
            biased;
            result = &mut operation => Some(result),
            _ = tokio::task::yield_now() => None,
        };
        assert!(still_pending.is_none());
        assert_eq!(renewed.load(Ordering::Relaxed), 9);
        tokio::time::advance(std::time::Duration::from_secs(1)).await;
        assert!(operation.await.is_ok_and(|lease| lease == 9));
    }
}
