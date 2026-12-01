use crate::inventory::work::transitions::encode_scope;
use crate::inventory::{MAX_TOKEN_BYTES, PageCommit, SchemaRegistry, StoreError};
use sqlx::{Postgres, Transaction};
use std::collections::BTreeSet;

const LEASE: &str = "SELECT state IN(1,2) AND generation=$3 AND authority_generation=generation AND lease_until>$4 AND token IS NOT DISTINCT FROM $5 FROM work_queue WHERE sweep_id=$1 AND scope_key=$2 FOR UPDATE";

pub(super) fn page(registry: &SchemaRegistry, page: &PageCommit) -> Result<(), StoreError> {
    bounds(page)?;
    continuation(page)?;
    identity(page)?;
    for child in &page.children {
        child.validate_context()?;
        if child.sweep() != page.lease.sweep()
            || child.scope().account() != page.lease.scope().account()
            || !registry.allows(child.scope())
        {
            return Err(StoreError::Invalid(
                "child work is not in this sweep, account, or bound catalog",
            ));
        }
    }
    registry.permissions.validate_page(page)
}

fn bounds(page: &PageCommit) -> Result<(), StoreError> {
    let tag_count = page.tags.iter().try_fold(0_usize, |count, tags| {
        count
            .checked_add(tags.tags().len())
            .ok_or(StoreError::Invalid("tag count overflow"))
    })?;
    if page.observed_at_ms < 0
        || page.observations.len() > 100_000
        || page.edges.len() > 10_000
        || page.unresolved.len() > 10_000
        || page.tags.len() > 50_000
        || page.children.len() > 10_000
        || tag_count > 50_000
    {
        return Err(StoreError::Invalid("page exceeds storage bounds"));
    }
    unique_tags(page)
}

fn unique_tags(page: &PageCommit) -> Result<(), StoreError> {
    let unique = page
        .tags
        .iter()
        .map(|tags| tags.resource())
        .collect::<BTreeSet<_>>();
    if unique.len() != page.tags.len() {
        return Err(StoreError::Invalid(
            "page contains duplicate resource tag observations",
        ));
    }
    Ok(())
}

fn continuation(page: &PageCommit) -> Result<(), StoreError> {
    if page.done != page.continuation_digest.is_none()
        || page.done != page.next_token.is_none()
        || page
            .next_token
            .as_ref()
            .is_some_and(|token| token.len() > MAX_TOKEN_BYTES)
    {
        return Err(StoreError::Invalid(
            "page continuation token and digest are inconsistent or out of bounds",
        ));
    }
    Ok(())
}

fn identity(page: &PageCommit) -> Result<(), StoreError> {
    let scope = page.lease.scope();
    let keys = page
        .observations
        .iter()
        .map(|item| item.key())
        .chain(page.edges.iter().map(|edge| &edge.from))
        .chain(page.unresolved.iter().map(|reference| &reference.from))
        .chain(page.tags.iter().map(|tags| tags.resource()));
    if keys
        .into_iter()
        .any(|key| &key.account != scope.account() || &key.region != scope.region())
    {
        return Err(StoreError::Invalid(
            "page contains data outside its leased account and region",
        ));
    }
    Ok(())
}

pub(super) async fn lease(
    tx: &mut Transaction<'_, Postgres>,
    page: &PageCommit,
) -> Result<(), StoreError> {
    let valid: Option<bool> = sqlx::query_scalar(LEASE)
        .bind(page.lease.sweep().as_str())
        .bind(encode_scope(page.lease.scope())?)
        .bind(page.lease.generation())
        .bind(page.observed_at_ms)
        .bind(page.lease.token())
        .fetch_optional(&mut **tx)
        .await?;
    if valid != Some(true) {
        return Err(StoreError::StaleLease);
    }
    Ok(())
}
