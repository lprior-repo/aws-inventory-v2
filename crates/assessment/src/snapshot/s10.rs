#[path = "s10/decision.rs"]
mod decision;
#[cfg(kani)]
mod proofs;
#[cfg(test)]
mod tests;

use super::s04::{TagPair, tag_pair_admitted, validate_timestamps};
use inventory_core::inventory::{ResourceKey, TagCoverage};
use inventory_read::model::StoredResource;
use inventory_read::native::{NativeFilter, NativePageBudget, NativeReadError, NativeSnapshot};

#[derive(Debug)]
pub struct NativeResourcePage {
    pub rows: Vec<StoredResource>,
    pub next: Option<ResourceKey>,
    pub retained_bytes: usize,
}

#[derive(Debug, thiserror::Error)]
pub enum NativePageError {
    #[error("native page exceeds byte budget {budget}")]
    Budget { budget: usize },
    #[error("native page contains incomplete or mismatched evidence")]
    Incomplete,
    #[error(transparent)]
    Native(#[from] NativeReadError),
}

pub async fn read_page(
    snapshot: &mut NativeSnapshot,
    filter: &NativeFilter,
    after: Option<&ResourceKey>,
    limit: usize,
    byte_budget: usize,
) -> Result<NativeResourcePage, NativePageError> {
    let max_rows = u16::try_from(limit).map_err(|_| NativeReadError::PageBudget)?;
    let header_page = snapshot
        .page(
            filter,
            after,
            NativePageBudget {
                max_rows,
                max_bytes: byte_budget,
            },
        )
        .await
        .map_err(|error| map_read_error(error, byte_budget))?;
    let (keys, metadata): (Vec<_>, Vec<_>) = header_page
        .rows
        .into_iter()
        .map(|header| {
            (
                header.key,
                (
                    header.name,
                    header.content_hash,
                    header.first_seen_ms,
                    header.last_changed_ms,
                ),
            )
        })
        .unzip();
    let details = snapshot
        .details(filter, &keys, byte_budget, byte_budget)
        .await
        .map_err(|error| map_read_error(error, byte_budget))?;
    let retained_bytes = page_bytes(&details, byte_budget)?;
    let evidence = retained_bytes <= byte_budget
        && details.iter().zip(&keys).zip(&metadata).all(
            |((row, key), (name, hash, first, changed))| {
                decision::row_admitted(
                    key_identity(key),
                    key_identity(&row.key),
                    row.name == *name
                        && row.content_hash == *hash
                        && row.first_seen_ms == *first
                        && row.last_changed_ms == *changed,
                    row.tags_truncated,
                    row.tag_observation
                        .as_ref()
                        .is_some_and(|obs| obs.coverage == TagCoverage::Complete),
                    valid_tag_evidence(row),
                )
            },
        );
    publish(
        details,
        keys.len(),
        header_page.next,
        retained_bytes,
        byte_budget,
        evidence,
    )
}

fn publish(
    rows: Vec<StoredResource>,
    expected: usize,
    next: Option<ResourceKey>,
    retained_bytes: usize,
    budget: usize,
    evidence: bool,
) -> Result<NativeResourcePage, NativePageError> {
    if !decision::page_admitted(rows.len(), expected, retained_bytes, budget, evidence) {
        return Err(if retained_bytes > budget {
            NativePageError::Budget { budget }
        } else {
            NativePageError::Incomplete
        });
    }
    Ok(NativeResourcePage {
        rows,
        next,
        retained_bytes,
    })
}

fn map_read_error(error: NativeReadError, budget: usize) -> NativePageError {
    match error {
        NativeReadError::ResourceBudget => NativePageError::Budget { budget },
        NativeReadError::Contract => NativePageError::Incomplete,
        other @ (NativeReadError::Options
        | NativeReadError::Backend
        | NativeReadError::Filter
        | NativeReadError::PageBudget
        | NativeReadError::SnapshotExpired
        | NativeReadError::View(_)
        | NativeReadError::Sql(_)) => NativePageError::Native(other),
    }
}

fn page_bytes(rows: &[StoredResource], budget: usize) -> Result<usize, NativePageError> {
    rows.iter()
        .try_fold(0usize, |total, row| total.checked_add(retained_bytes(row)?))
        .ok_or(NativePageError::Budget { budget })
}

fn retained_bytes(row: &StoredResource) -> Option<usize> {
    let base = decision::row_bytes(
        row.record.as_bytes().len(),
        row.key.account.as_str().len(),
        row.key.region.as_str().len(),
        row.key.kind.as_str().len(),
        row.key.id.as_str().len(),
        row.name.as_ref().map_or(0, String::len),
    )?;
    row.tags.iter().try_fold(base, |total, tag| {
        decision::with_tag(total, tag.key.len(), tag.value.len())
    })
}

fn key_identity(key: &ResourceKey) -> decision::Identity<'_> {
    decision::Identity {
        account: key.account.as_str(),
        region: key.region.as_str(),
        kind: key.kind.as_str(),
        id: key.id.as_str(),
    }
}

fn valid_tag_evidence(row: &StoredResource) -> bool {
    let Some(observation) = row.tag_observation.as_ref() else {
        return false;
    };
    validate_timestamps(
        observation.coverage,
        observation.observed_at_ms,
        observation.last_complete_at_ms,
    )
    .is_ok()
        && row.tags.iter().all(|tag| {
            tag_pair_admitted(&TagPair {
                key: &tag.key,
                value: &tag.value,
            })
        })
        && row
            .tags
            .windows(2)
            .all(|pair| matches!(pair, [left, right] if left.key < right.key))
}
