#![allow(
    warnings,
    clippy::all,
    clippy::panic_in_result_fn,
    clippy::indexing_slicing,
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::arithmetic_side_effects,
    clippy::as_conversions,
    clippy::string_slice,
    clippy::panic,
    clippy::let_underscore_must_use,
    reason = "integration tests are checked for behavior, not production lint policy"
)]

use std::sync::{
    Arc, Mutex,
    atomic::{AtomicUsize, Ordering},
};
use std::time::Duration;

use inventory_engine::inventory::{
    ChangeStats, CommitResult, StoreError, WorkBatchFailure, WorkCommit, WorkCommitResult,
};
use tokio::sync::{Notify, Semaphore};

use super::support::TestResult;
use crate::backend::Backend;

#[derive(Clone, Copy)]
pub enum Mode {
    Success,
    Stale(i64),
    Invalid(i64),
    Ambiguous,
    WrongCount,
    WrongKind,
    BlockSequence(i64),
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Seen {
    pub sequences: Vec<i64>,
    pub keep: Vec<Option<i64>>,
    pub bytes: usize,
}

pub struct Controlled {
    mode: Mode,
    calls: Mutex<Vec<Seen>>,
    durable: Mutex<Vec<i64>>,
    permits: Semaphore,
    changed: Notify,
    active: AtomicUsize,
}

impl Controlled {
    pub fn new(mode: Mode, permits: usize) -> Arc<Self> {
        Arc::new(Self {
            mode,
            calls: Mutex::new(Vec::new()),
            durable: Mutex::new(Vec::new()),
            permits: Semaphore::new(permits),
            changed: Notify::new(),
            active: AtomicUsize::new(0),
        })
    }

    pub fn release(&self, count: usize) {
        self.permits.add_permits(count);
    }
    pub fn active(&self) -> usize {
        self.active.load(Ordering::SeqCst)
    }

    pub fn calls(&self) -> TestResult<Vec<Seen>> {
        Ok(self
            .calls
            .lock()
            .map_err(|_| "fixture calls poisoned")?
            .clone())
    }

    pub fn durable(&self) -> TestResult<Vec<i64>> {
        Ok(self
            .durable
            .lock()
            .map_err(|_| "fixture durable log poisoned")?
            .clone())
    }

    pub async fn started(&self, count: usize) -> TestResult {
        tokio::time::timeout(Duration::from_secs(3), async {
            loop {
                let changed = self.changed.notified();
                if self.calls()?.len() >= count {
                    return Ok(());
                }
                changed.await;
            }
        })
        .await?
    }

    fn enter(&self, items: &[WorkCommit]) -> Result<Flight<'_>, StoreError> {
        let seen = Seen {
            sequences: items.iter().map(sequence).collect(),
            keep: items
                .iter()
                .map(|item| match item {
                    WorkCommit::Page(page_item)
                    | WorkCommit::PageWithExpectedChildren {
                        item: page_item, ..
                    } => page_item.keep_ms,
                    WorkCommit::Finish(_) => None,
                })
                .collect(),
            bytes: items.iter().try_fold(0_usize, |sum, item| {
                sum.checked_add(item.payload_bytes()?)
                    .ok_or(StoreError::Invalid("fixture byte overflow"))
            })?,
        };
        self.calls
            .lock()
            .map_err(|_| StoreError::Invalid("fixture lock poisoned"))?
            .push(seen);
        self.active.fetch_add(1, Ordering::SeqCst);
        self.changed.notify_one();
        Ok(Flight(self))
    }

    fn apply(&self, items: &[WorkCommit]) -> Result<Vec<WorkCommitResult>, StoreError> {
        for item in items {
            match self.mode {
                Mode::Stale(sequence) if self::sequence(item) == sequence => {
                    return Err(StoreError::StaleLease);
                }
                Mode::Invalid(sequence) if self::sequence(item) == sequence => {
                    return Err(StoreError::Invalid("fixture rejection"));
                }
                _ => {}
            }
        }
        self.durable
            .lock()
            .map_err(|_| StoreError::Invalid("fixture lock poisoned"))?
            .extend(items.iter().map(sequence));
        if matches!(self.mode, Mode::Ambiguous) {
            return Err(StoreError::Postgres(sqlx::Error::Io(
                std::io::Error::other("fixture COMMIT acknowledgement lost"),
            )));
        }
        if matches!(self.mode, Mode::WrongCount) {
            return Ok(Vec::new());
        }
        items
            .iter()
            .map(|item| {
                let sequence = u64::try_from(sequence(item))
                    .map_err(|_| StoreError::Invalid("fixture sequence"))?;
                let stats = ChangeStats {
                    resources_inserted: sequence,
                    ..ChangeStats::default()
                };
                if matches!(self.mode, Mode::WrongKind) {
                    return Ok(match item {
                        WorkCommit::Page(_) | WorkCommit::PageWithExpectedChildren { .. } => {
                            WorkCommitResult::Finish(stats)
                        }
                        WorkCommit::Finish(_) => WorkCommitResult::Page {
                            result: CommitResult {
                                stats,
                                next_generation: None,
                                repeated_token: false,
                            },
                            kept: None,
                        },
                    });
                }
                Ok(match item {
                    WorkCommit::Page(page_item)
                    | WorkCommit::PageWithExpectedChildren {
                        item: page_item, ..
                    } => WorkCommitResult::Page {
                        result: CommitResult {
                            stats,
                            next_generation: None,
                            repeated_token: false,
                        },
                        kept: page_item
                            .keep_ms
                            .filter(|_| !page_item.page.done)
                            .map(|_| Box::new(page_item.page.lease.clone())),
                    },
                    WorkCommit::Finish(_) => WorkCommitResult::Finish(stats),
                })
            })
            .collect()
    }
}

impl Backend for Controlled {
    async fn verify_durable(&self, batch: &[WorkCommit]) -> bool {
        let durable = self.durable.lock().map(|guard| guard.clone()).unwrap_or_default();
        batch.iter().all(|item| durable.contains(&sequence(item)))
    }

    async fn commit(
        &self,
        items: Vec<WorkCommit>,
    ) -> Result<Vec<WorkCommitResult>, WorkBatchFailure> {
        let _flight = match self.enter(&items) {
            Ok(flight) => flight,
            Err(error) => return Err(WorkBatchFailure::new(items, error)),
        };
        if !matches!(self.mode, Mode::BlockSequence(blocked) if !items.iter().any(|item| sequence(item) == blocked))
        {
            match self.permits.acquire().await {
                Ok(permit) => permit.forget(),
                Err(_) => {
                    return Err(WorkBatchFailure::new(
                        items,
                        StoreError::Invalid("fixture closed"),
                    ));
                }
            }
        }
        self.apply(&items)
            .map_err(|error| WorkBatchFailure::new(items, error))
    }
}

struct Flight<'a>(&'a Controlled);

impl Drop for Flight<'_> {
    fn drop(&mut self) {
        self.0.active.fetch_sub(1, Ordering::SeqCst);
    }
}

fn sequence(item: &WorkCommit) -> i64 {
    match item {
        WorkCommit::Page(page_item)
        | WorkCommit::PageWithExpectedChildren {
            item: page_item, ..
        } => page_item.page.observed_at_ms,
        WorkCommit::Finish(finish_item) => finish_item.observed_at_ms,
    }
}
