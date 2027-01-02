use futures_util::{TryStreamExt, stream};
use inventory_engine::inventory::{StoreError, WorkCommit, WorkCommitResult};

use crate::{
    backend::Backend,
    batch::Batch,
    error,
    producer::{Delivery, Shared},
    stats::{self, Kind},
};

pub(crate) async fn commit<B: Backend>(
    backend: &B,
    mut batch: Batch,
    shared: &Shared,
) -> Result<(), &'static str> {
    let pages = batch
        .items
        .iter()
        .filter(|item| {
            matches!(
                item,
                WorkCommit::Page(_) | WorkCommit::PageWithExpectedChildren { .. }
            )
        })
        .count();
    stats::maximum(&shared.counters.max_pages, pages);
    stats::maximum(&shared.counters.max_items, batch.items.len());
    stats::maximum(&shared.counters.max_bytes, batch.bytes());
    stats::add(&shared.counters.attempts, 1);
    if batch.items.len() == 1 {
        stats::add(&shared.counters.singletons, 1);
    }
    let result = Box::pin(backend.commit(std::mem::take(&mut batch.items))).await;
    let inner_result = match result {
        Ok(results) => Ok(results),
        Err(failure) => {
            let (items, error) = failure.into_parts();
            batch.items = items;
            Err(error)
        }
    };
    match inner_result {
        Ok(results)
            if results.len() == batch.deliveries.len()
                && batch
                    .deliveries
                    .iter()
                    .zip(&results)
                    .all(|(delivery, matched_result)| {
                        matches_kind(delivery.kind(), matched_result)
                    }) =>
        {
            stats::add(&shared.counters.batches, 1);
            success(batch, results, shared);
            Ok(())
        }
        Ok(_) => {
            ambiguous(batch, shared);
            shared.closing.cancel();
            shared.bytes.close();
            Err("backend returned a mismatched acknowledgement count or kind")
        }
        Err(error) if error::definitely_rejected(&error) => {
            if batch.deliveries.len() == 1 {
                reject_single(batch, error, shared);
                Ok(())
            } else {
                isolate(backend, batch, shared).await
            }
        }
        Err(error) => {
            if backend.verify_durable(&batch.items).await {
                let results = batch.items.iter().map(|item| {
                    let stats = inventory_engine::inventory::ChangeStats::default();
                    match item {
                        WorkCommit::Page(_) | WorkCommit::PageWithExpectedChildren { .. } => {
                            WorkCommitResult::Page { result: inventory_engine::inventory::CommitResult { stats, next_generation: None, repeated_token: false }, kept: None }
                        }
                        WorkCommit::Finish(_) => WorkCommitResult::Finish(stats),
                    }
                }).collect::<Vec<_>>();
                success(batch, results, shared);
                Ok(())
            } else {
                report(&error, batch.deliveries.len());
                ambiguous(batch, shared);
                Ok(())
            }
        }
    }
}

fn success(batch: Batch, results: Vec<WorkCommitResult>, shared: &Shared) {
    for (delivery, result) in batch.deliveries.into_iter().zip(results) {
        let kind = delivery.kind();
        stats::add(&shared.counters.outcomes(kind).committed, 1);
        delivery.send(Ok(result), &shared.counters);
    }
}

fn reject_single(batch: Batch, error: StoreError, shared: &Shared) {
    if let Some(delivery) = batch.deliveries.into_iter().next() {
        let kind = delivery.kind();
        stats::add(&shared.counters.outcomes(kind).rejected, 1);
        delivery.send(Err(error), &shared.counters);
    }
}

fn ambiguous(batch: Batch, shared: &Shared) {
    for delivery in batch.deliveries {
        let kind = delivery.kind();
        stats::add(&shared.counters.outcomes(kind).ambiguous, 1);
        delivery.send(Err(error::unknown()), &shared.counters);
    }
}

async fn isolate<B: Backend>(
    backend: &B,
    batch: Batch,
    shared: &Shared,
) -> Result<(), &'static str> {
    stats::add(&shared.counters.fallback, 1);
    stream::iter(batch.items.into_iter().zip(batch.deliveries).map(Ok))
        .try_for_each(|(item, delivery)| isolate_one(backend, item, delivery, shared))
        .await
}

async fn isolate_one<B: Backend>(
    backend: &B,
    item: WorkCommit,
    delivery: Delivery,
    shared: &Shared,
) -> Result<(), &'static str> {
    stats::add(&shared.counters.attempts, 1);
    stats::add(&shared.counters.singletons, 1);
    let kind = delivery.kind();
    let result = Box::pin(backend.commit(vec![item])).await;
    let inner_result = match result {
        Ok(results) => Ok(results),
        Err(failure) => {
            let (items, error) = failure.into_parts();
            drop(items);
            Err(error)
        }
    };
    match inner_result {
        Ok(mut results)
            if results.len() == 1
                && results
                    .first()
                    .is_some_and(|matched_result| matches_kind(kind, matched_result)) =>
        {
            if let Some(present_result) = results.pop() {
                stats::add(&shared.counters.batches, 1);
                stats::add(&shared.counters.outcomes(kind).committed, 1);
                delivery.send(Ok(present_result), &shared.counters);
            }
            Ok(())
        }
        Ok(_) => {
            stats::add(&shared.counters.outcomes(kind).ambiguous, 1);
            delivery.send(Err(error::unknown()), &shared.counters);
            shared.closing.cancel();
            shared.bytes.close();
            Err("backend returned a mismatched singleton acknowledgement count or kind")
        }
        Err(error) if error::definitely_rejected(&error) => {
            stats::add(&shared.counters.outcomes(kind).rejected, 1);
            delivery.send(Err(error), &shared.counters);
            Ok(())
        }
        Err(error) => {
            report(&error, 1);
            stats::add(&shared.counters.outcomes(kind).ambiguous, 1);
            delivery.send(Err(error::unknown()), &shared.counters);
            Ok(())
        }
    }
}

fn matches_kind(kind: Kind, result: &WorkCommitResult) -> bool {
    matches!(
        (kind, result),
        (Kind::Page, WorkCommitResult::Page { .. }) | (Kind::Finish, WorkCommitResult::Finish(_))
    )
}

fn report(error: &StoreError, pages: usize) {
    let code = if let StoreError::Postgres(postgres_error) = error {
        postgres_error
            .as_database_error()
            .and_then(|pg_error| pg_error.code())
    } else {
        None
    };
    tracing::warn!(
        pages,
        sqlstate = code.as_deref(),
        "group commit outcome is uncertain; no automatic replay"
    );
}
