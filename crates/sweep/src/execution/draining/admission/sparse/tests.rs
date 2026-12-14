use super::super::{Owned, SettleRequest};
use crate::execution::{
    Region, RuntimeCatalog, SweepError, SweepSummary, page, test_catalog,
    test_transport::{TestResult, lease},
};
use inventory_engine::inventory::{PageCommit, WorkLease};
use std::cell::{Cell, RefCell};
use tokio::sync::{Notify, oneshot};

const OPERATION: &str = "DescribeReplaceRootVolumeTasks";
const PAGE_COUNT: usize = 4;
const WAIT: std::time::Duration = std::time::Duration::from_secs(5);

#[derive(Clone, Copy)]
enum FirstReceipt {
    Success,
    Failed,
    Stale,
}

#[derive(Clone)]
struct Receipt {
    page: usize,
    generation: i64,
    token: Option<Vec<u8>>,
}

fn check(condition: bool, reason: impl Into<String>) -> TestResult {
    if condition {
        Ok(())
    } else {
        Err(reason.into().into())
    }
}

fn page_number(lease: &WorkLease) -> Option<usize> {
    match lease.token().and_then(|token| token.first()).copied() {
        None => Some(1),
        Some(previous) => usize::from(previous).checked_add(1),
    }
}

async fn run_case(catalog: &RuntimeCatalog<'_>, first_receipt: FirstReceipt) -> TestResult {
    let plan = catalog
        .lookup("ec2", OPERATION)
        .ok_or("EC2 root volume task operation missing from test catalog")?;
    let (database, store, initial) = lease(catalog, plan, Region::parse("us-east-1")?).await?;
    let owned = Owned::default();
    let id = owned.admit_batch(std::slice::from_ref(&initial))?.start;

    let fourth_polled = &Notify::new();
    let first_commit_started = &Notify::new();
    let (release_sender, release_receiver) = oneshot::channel();
    let stage_count = &Cell::new(0_usize);
    let staged_pages = &RefCell::new(Vec::new());
    let receipts = &RefCell::new(Vec::<Receipt>::new());

    let stage_page = |lease: WorkLease, keep: bool| {
        let current = page_number(&lease);
        async move {
            let Some(current) = current.filter(|page| *page <= PAGE_COUNT) else {
                return page::PageStage::Failure {
                    error: SweepError::Operation("sparse test page token is invalid"),
                    output_shape: None,
                };
            };
            stage_count.set(stage_count.get().saturating_add(1));
            staged_pages.borrow_mut().push(current);
            if current == PAGE_COUNT {
                fourth_polled.notify_one();
            }
            let digest_byte = match u8::try_from(current) {
                Ok(byte) => byte,
                Err(_) => {
                    return page::PageStage::Failure {
                        error: SweepError::Operation("sparse test page number is out of range"),
                        output_shape: None,
                    };
                }
            };
            let next_token = if current < PAGE_COUNT {
                Some(vec![digest_byte])
            } else {
                None
            };
            page::PageStage::Commit {
                commit: Box::new(PageCommit {
                    lease,
                    observations: Vec::new(),
                    edges: Vec::new(),
                    unresolved: Vec::new(),
                    tags: Vec::new(),
                    continuation_digest: next_token.as_ref().map(|_| [digest_byte; 32]),
                    next_token,
                    children: Vec::new(),
                    done: current == PAGE_COUNT,
                    observed_at_ms: 1,
                }),
                keep,
                rows: 0,
                skipped: 0,
            }
        }
    };

    let mut release_first = Some(release_receiver);
    let commit_page = |stage, authoritative: WorkLease| {
        let release = (page_number(&authoritative) == Some(1))
            .then(|| release_first.take())
            .flatten();
        async move {
            let (mut commit, keep) = match stage {
                page::PageStage::Commit { commit, keep, .. } => (*commit, keep),
                page::PageStage::Failure { error, .. } => return Err(error),
                page::PageStage::Finalize { .. } => {
                    return Err(SweepError::Operation("unexpected sparse test finalization"));
                }
            };
            let Some(current) = page_number(&commit.lease) else {
                return Err(SweepError::Operation("sparse test commit token is invalid"));
            };
            if current > PAGE_COUNT
                || commit.lease.generation() != authoritative.generation()
                || commit.lease.token() != authoritative.token()
            {
                return Err(SweepError::Operation(
                    "staged page was not rebound in order",
                ));
            }
            receipts.borrow_mut().push(Receipt {
                page: current,
                generation: authoritative.generation(),
                token: authoritative.token().map(<[u8]>::to_vec),
            });
            commit.lease = authoritative.clone();

            if current == 1 {
                first_commit_started.notify_one();
                if let Some(release) = release {
                    release
                        .await
                        .map_err(|_| SweepError::Operation("first commit release was dropped"))?;
                }
                match first_receipt {
                    FirstReceipt::Failed => {
                        return Err(SweepError::Operation("synthetic first receipt failure"));
                    }
                    FirstReceipt::Stale => {
                        return Ok(page::Paged::committed(
                            SweepSummary::default(),
                            None,
                            true,
                            false,
                        ));
                    }
                    FirstReceipt::Success => {}
                }
            }

            let next = if keep && !commit.done {
                commit
                    .next_token
                    .clone()
                    .map(|token| authoritative.provisional_continuation(token))
            } else {
                None
            };
            Ok(page::Paged::committed(
                SweepSummary::default(),
                next,
                commit.done,
                false,
            ))
        }
    };

    let settlement = owned.settle(
        SettleRequest {
            id,
            lease: initial.clone(),
            heartbeat: std::time::Duration::from_secs(60),
            permit: None,
            page_slots: None,
        },
        || true,
        stage_page,
        commit_page,
        |_| std::future::ready(Ok(())),
    );
    tokio::pin!(settlement);
    let mut saw_first = false;
    let mut saw_fourth = false;
    let milestones = tokio::time::timeout(WAIT, async {
        while !saw_first || !saw_fourth {
            tokio::select! {
                result = &mut settlement => return Some(result),
                _ = first_commit_started.notified(), if !saw_first => saw_first = true,
                _ = fourth_polled.notified(), if !saw_fourth => saw_fourth = true,
            }
        }
        None
    })
    .await;
    release_sender
        .send(())
        .map_err(|()| "first writer dropped its gate")?;
    let (reached_both, settled) = match milestones {
        Ok(None) => (true, settlement.await),
        Ok(Some(result)) => (false, result),
        Err(_) => (false, settlement.await),
    };
    check(
        reached_both,
        "the fourth empty continuation was not polled while commit one was stalled",
    )?;
    check(
        staged_pages.borrow().as_slice() == [1, 2, 3, 4],
        "sparse reader did not poll the four expected page requests",
    )?;

    let committed = receipts.borrow().clone();
    match first_receipt {
        FirstReceipt::Success => {
            if let Err(error) = settled {
                return Err(format!("successful receipts failed to settle: {error}").into());
            }
            check(
                committed.len() == PAGE_COUNT,
                "successful receipts did not commit the complete staged prefix",
            )?;
            for (index, receipt) in committed.iter().enumerate() {
                let expected_page = index.saturating_add(1);
                let expected_token = if index == 0 {
                    None
                } else {
                    Some(vec![u8::try_from(index)?])
                };
                check(
                    receipt.page == expected_page
                        && receipt.generation == initial.generation()
                        && receipt.token == expected_token,
                    format!("receipt {expected_page} was not rebound in durable order"),
                )?;
            }
            check(
                owned.take().is_empty(),
                "successful chain leaked its owned lease",
            )?;
        }
        FirstReceipt::Failed => {
            check(
                matches!(
                    settled,
                    Err(SweepError::Operation("synthetic first receipt failure"))
                ),
                "failed first receipt was not propagated",
            )?;
            check(
                committed.len() == 1 && committed.first().is_some_and(|receipt| receipt.page == 1),
                "speculative pages committed after the first receipt failed",
            )?;
            let mut leftover = owned.take();
            check(
                leftover.len() == 1,
                "failed first receipt lost the owned lease",
            )?;
            let lease = leftover.pop().ok_or("failed first receipt lease missing")?;
            check(
                lease.generation() == initial.generation() && lease.token() == initial.token(),
                "failed first receipt changed the owned lease",
            )?;
            store.release_lease(lease).await?;
        }
        FirstReceipt::Stale => {
            if let Err(error) = settled {
                return Err(format!("stale first receipt was not benign: {error}").into());
            }
            check(
                committed.len() == 1 && committed.first().is_some_and(|receipt| receipt.page == 1),
                "speculative pages committed after the first receipt went stale",
            )?;
            check(
                owned.take().is_empty(),
                "stale first receipt retained an owned lease",
            )?;
        }
    }
    store.close().await;
    database.finish().await?;
    Ok(())
}

#[tokio::test]
#[ignore = "requires INVENTORY_POSTGRES_URL"]
async fn stalled_empty_ec2_chain_reads_ahead_and_discards_speculation_after_failed_or_stale_receipts()
-> TestResult {
    let bytes = test_catalog::compile("ec2", "2016-11-15", &[OPERATION], None, |_, _| Ok(()))?;
    let catalog = RuntimeCatalog::from_bytes(&bytes)?;
    run_case(&catalog, FirstReceipt::Success).await?;
    run_case(&catalog, FirstReceipt::Failed).await?;
    run_case(&catalog, FirstReceipt::Stale).await
}
