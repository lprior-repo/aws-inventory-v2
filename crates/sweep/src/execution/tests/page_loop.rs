use super::support::{Fixture, TestResult};
use super::*;
use draining::admission::{MAX_PAGES_PER_CLAIM, Owned};
use inventory_core::inventory::ScopeOutcome;
use inventory_engine::inventory::{PageCommit, WorkLease};
use std::cell::{Cell, RefCell};

struct Pager<'a> {
    fixture: &'a Fixture,
    pages: u16,
    fail_at: Option<u16>,
    calls: Cell<u16>,
    keeps: RefCell<Vec<bool>>,
    wakes: RefCell<Vec<bool>>,
    committing: Cell<bool>,
    overlap: Cell<bool>,
}

impl<'a> Pager<'a> {
    fn new(fixture: &'a Fixture, pages: u16, fail_at: Option<u16>) -> Self {
        Self {
            fixture,
            pages,
            fail_at,
            calls: Cell::new(0),
            keeps: RefCell::new(Vec::new()),
            wakes: RefCell::new(Vec::new()),
            committing: Cell::new(false),
            overlap: Cell::new(false),
        }
    }

    fn page_commit(&self, lease: WorkLease, call: u16) -> PageCommit {
        let byte = u8::try_from(call).map_or(u8::MAX, |value| value);
        let next = (call < self.pages).then(|| vec![byte]);
        PageCommit {
            lease,
            observations: Vec::new(),
            edges: Vec::new(),
            unresolved: Vec::new(),
            tags: Vec::new(),
            continuation_digest: next.as_ref().map(|_| [byte; 32]),
            done: next.is_none(),
            next_token: next,
            children: Vec::new(),
            observed_at_ms: self.fixture.now.saturating_add(i64::from(call)),
        }
    }

    fn stage(&self, lease: WorkLease, keep: bool) -> page::PageStage {
        let call = self.calls.get().saturating_add(1);
        self.calls.set(call);
        if call > 1 && self.committing.get() {
            self.overlap.set(true);
        }
        self.keeps.borrow_mut().push(keep);
        if self.fail_at == Some(call) {
            return page::PageStage::Failure {
                error: SweepError::Operation("page fault"),
                output_shape: None,
            };
        }
        page::PageStage::Commit {
            commit: Box::new(self.page_commit(lease, call)),
            keep,
            rows: 1,
            skipped: 0,
        }
    }

    async fn commit(
        &self,
        stage: page::PageStage,
        lease: WorkLease,
    ) -> Result<page::Paged, SweepError> {
        let (mut commit, keep, rows) = match stage {
            page::PageStage::Commit {
                commit, keep, rows, ..
            } => (commit, keep, rows),
            page::PageStage::Failure { error, .. } => return Err(error),
            page::PageStage::Finalize { .. } => {
                return Err(SweepError::Operation("unexpected finalize stage"));
            }
        };
        commit.lease = lease;
        let done = commit.done;
        let store = &self.fixture.store;
        self.committing.set(true);
        tokio::task::yield_now().await;
        let result = if keep {
            store
                .commit_page_keeping(*commit, self.fixture.lease_ms)
                .await
                .map(|(_, next)| next)
        } else {
            store.commit_page(*commit).await.map(|_| None)
        };
        self.committing.set(false);
        let next = result?;
        let summary = SweepSummary {
            resource_writes: rows,
            ..SweepSummary::default()
        };
        let paged = page::Paged::committed(summary, next, done, false);
        self.wakes.borrow_mut().push(paged.work_available);
        Ok(paged)
    }
}

async fn settle(
    owned: &Owned,
    pager: &Pager<'_>,
    may_keep: bool,
    page_slots: Option<std::sync::Arc<tokio::sync::Semaphore>>,
) -> TestResult<Result<SweepSummary, SweepError>> {
    let lease = pager.fixture.seed().await?;
    let id = owned.admit_batch(std::slice::from_ref(&lease))?.start;
    let permit = page_slots
        .as_ref()
        .and_then(|slots| std::sync::Arc::clone(slots).try_acquire_owned().ok());
    Ok(owned
        .settle(
            draining::admission::SettleRequest {
                id,
                lease,
                heartbeat: std::time::Duration::from_secs(60),
                permit,
                page_slots,
            },
            || may_keep,
            |lease, keep| async move { pager.stage(lease, keep) },
            |stage, lease| pager.commit(stage, lease),
            |_| std::future::ready(Ok(())),
        )
        .await)
}

async fn reclaim(fixture: &Fixture) -> TestResult<WorkLease> {
    Ok(fixture
        .store
        .claim(&fixture.sweep, now_ms()?, fixture.lease_ms)
        .await?
        .ok_or("the scope did not return to the queue")?)
}

#[tokio::test]
#[ignore = "requires INVENTORY_POSTGRES_URL"]
async fn given_three_pages_when_one_claim_is_settled_then_all_three_are_fetched_and_the_scope_completes()
-> TestResult {
    let fixture = Fixture::new("page-loop-three").await?;
    let pager = Pager::new(&fixture, 3, None);
    let owned = Owned::default();
    let total = settle(&owned, &pager, true, None).await??;
    assert_eq!(pager.calls.get(), 3);
    assert_eq!(total.resource_writes, 3);
    assert_eq!(pager.wakes.take(), vec![false, false, false]);
    assert!(owned.take().is_empty());
    fixture.outcome(ScopeOutcome::Complete).await?;
    fixture.finish().await
}

#[tokio::test]
#[ignore = "requires INVENTORY_POSTGRES_URL"]
async fn given_an_endless_scope_when_one_claim_is_settled_then_it_stops_at_the_page_bound_and_requeues()
-> TestResult {
    let fixture = Fixture::new("page-loop-bound").await?;
    let pager = Pager::new(&fixture, u16::MAX, None);
    let owned = Owned::default();
    let total = settle(&owned, &pager, true, None).await??;
    assert_eq!(pager.calls.get(), MAX_PAGES_PER_CLAIM);
    assert_eq!(total.resource_writes, u64::from(MAX_PAGES_PER_CLAIM));
    let keeps = pager.keeps.take();
    assert_eq!(keeps.last(), Some(&false));
    assert_eq!(keeps.iter().filter(|keep| **keep).count(), 63);
    let wakes = pager.wakes.take();
    assert_eq!(wakes.last(), Some(&true));
    assert_eq!(wakes.iter().filter(|wake| **wake).count(), 1);
    assert!(owned.take().is_empty());
    let resumed = reclaim(&fixture).await?;
    assert_eq!(resumed.token(), Some([64_u8].as_slice()));
    fixture.finish().await
}

#[tokio::test]
#[ignore = "requires INVENTORY_POSTGRES_URL"]
async fn given_the_drain_may_not_claim_when_a_page_has_a_successor_then_the_lease_is_not_kept()
-> TestResult {
    let fixture = Fixture::new("page-loop-refused").await?;
    let pager = Pager::new(&fixture, 3, None);
    let owned = Owned::default();
    settle(&owned, &pager, false, None).await??;
    assert_eq!(*pager.keeps.borrow(), vec![false]);
    assert_eq!(pager.wakes.take(), vec![true]);
    assert!(owned.take().is_empty());
    let resumed = reclaim(&fixture).await?;
    assert_eq!(resumed.token(), Some([1_u8].as_slice()));
    fixture.finish().await
}

#[tokio::test]
#[ignore = "requires INVENTORY_POSTGRES_URL"]
async fn given_a_kept_lease_when_the_next_page_fails_then_the_kept_lease_is_the_one_still_owned()
-> TestResult {
    let fixture = Fixture::new("page-loop-fault").await?;
    let pager = Pager::new(&fixture, 3, Some(2));
    let owned = Owned::default();
    let result = settle(&owned, &pager, true, None).await?;
    assert!(matches!(result, Err(SweepError::Operation("page fault"))));
    let mut left = owned.take();
    assert_eq!(left.len(), 1);
    let kept = left.pop().ok_or("no lease left owned")?;
    assert_eq!(kept.token(), Some([1_u8].as_slice()));
    fixture.store.release_lease(kept).await?;
    let resumed = reclaim(&fixture).await?;
    assert_eq!(resumed.token(), Some([1_u8].as_slice()));
    fixture.finish().await
}
#[tokio::test]
#[ignore = "requires INVENTORY_POSTGRES_URL"]
async fn given_one_page_slot_when_a_successor_is_staged_then_staging_waits_for_commit() -> TestResult
{
    let fixture = Fixture::new("page-loop-one-slot").await?;
    let pager = Pager::new(&fixture, 2, None);
    let owned = Owned::default();
    let slots = std::sync::Arc::new(tokio::sync::Semaphore::new(1));

    settle(&owned, &pager, true, Some(std::sync::Arc::clone(&slots))).await??;

    assert!(!pager.overlap.get());
    assert_eq!(slots.available_permits(), 1);
    fixture.finish().await
}

#[tokio::test]
#[ignore = "requires INVENTORY_POSTGRES_URL"]
async fn given_two_page_slots_when_a_successor_is_staged_then_staging_overlaps_commit() -> TestResult
{
    let fixture = Fixture::new("page-loop-two-slots").await?;
    let pager = Pager::new(&fixture, 2, None);
    let owned = Owned::default();
    let slots = std::sync::Arc::new(tokio::sync::Semaphore::new(2));

    settle(&owned, &pager, true, Some(std::sync::Arc::clone(&slots))).await??;

    assert!(pager.overlap.get());
    assert_eq!(slots.available_permits(), 2);
    fixture.finish().await
}
