mod query;

use super::selection::Reference;
use crate::inventory::{SchemaRegistry, StoreError};
use futures_util::{TryStreamExt, stream};
use inventory_core::catalog::runtime::RelationTargetMode;
use inventory_core::inventory::{Kind, KindSchema, ReferenceTarget, ResourceId, ResourceKey};
use inventory_core::record::{FieldId, MapRef, ValueRef};
use sqlx::{Postgres, Row, Transaction};
use std::collections::{BTreeMap, BTreeSet};

pub(super) struct Resolution {
    pub targets: BTreeSet<ResourceKey>,
    pub ambiguous: bool,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(super) enum Status {
    Ambiguous,
    Resolved,
    Unresolved,
}

impl Resolution {
    pub(super) fn status(&self) -> Status {
        match (self.ambiguous, self.targets.is_empty()) {
            (true, _) => Status::Ambiguous,
            (false, true) => Status::Unresolved,
            (false, false) => Status::Resolved,
        }
    }
}

const BOUND_PAGE: i64 = 128;

struct FacetCursor {
    id: String,
    service: String,
    operation: String,
    source_key: Vec<u8>,
}

type Cursors = BTreeMap<usize, FacetCursor>;

struct Request<'a> {
    reference: &'a Reference,
    expected: Option<&'a ResourceId>,
    owner: usize,
    matched: Option<ResourceKey>,
    ambiguous: bool,
}

type Signature<'a> = (&'a Kind, Vec<(u8, &'a [FieldId])>);

pub(super) async fn resolve(
    tx: &mut Transaction<'_, Postgres>,
    registry: &SchemaRegistry,
    references: &[Reference],
) -> Result<Vec<Resolution>, StoreError> {
    let mut requests = requests(references)?;
    let groups = groups(registry, &requests)?;
    for ((kind, _), indexes) in groups {
        let schema = registry.schema(kind.as_str()).ok_or(StoreError::Invalid(
            "referenced kind is absent from schema registry",
        ))?;
        resolve_group(tx, schema, &mut requests, indexes).await?;
    }
    resolutions(references.len(), requests)
}

async fn resolve_group(
    tx: &mut Transaction<'_, Postgres>,
    schema: &KindSchema,
    requests: &mut [Request<'_>],
    indexes: Vec<usize>,
) -> Result<(), StoreError> {
    let pages = stream::try_unfold(
        (tx, requests, indexes, Cursors::new()),
        |(item_tx, item_requests, item_indexes, after)| async move {
            if item_indexes.is_empty() {
                return Ok::<_, StoreError>(None);
            }
            let Some(mut query) = query::build(schema, item_requests, &item_indexes, &after)?
            else {
                return Ok(None);
            };
            let next = query
                .build()
                .fetch(&mut **item_tx)
                .map_err(StoreError::from)
                .try_fold(Cursors::new(), |mut cursors, row| {
                    let result = collect(item_requests, schema.kind(), &row, &mut cursors);
                    std::future::ready(result.map(|()| cursors))
                })
                .await?;
            let collected_indexes = next.keys().copied().collect();
            Ok(Some((
                (),
                (item_tx, item_requests, collected_indexes, next),
            )))
        },
    );
    pages.try_for_each(|()| std::future::ready(Ok(()))).await
}

fn requests(references: &[Reference]) -> Result<Vec<Request<'_>>, StoreError> {
    let mut requests = Vec::new();
    for (owner, reference) in references.iter().enumerate() {
        push_grants(&mut requests, reference, owner)?;
    }
    Ok(requests)
}

fn push_grants<'a>(
    requests: &mut Vec<Request<'a>>,
    reference: &'a Reference,
    owner: usize,
) -> Result<(), StoreError> {
    for expected in &reference.grants {
        if requests.len() >= 65_536 {
            return Err(StoreError::Invalid(
                "reference matching input exceeds bounds",
            ));
        }
        push_request(requests, reference, expected.as_ref(), owner);
    }
    Ok(())
}

fn push_request<'a>(
    requests: &mut Vec<Request<'a>>,
    reference: &'a Reference,
    expected: Option<&'a ResourceId>,
    owner: usize,
) {
    requests.push(Request {
        reference,
        expected,
        owner,
        matched: None,
        ambiguous: false,
    });
}

fn groups<'a>(
    registry: &SchemaRegistry,
    requests: &[Request<'a>],
) -> Result<BTreeMap<Signature<'a>, Vec<usize>>, StoreError> {
    let mut groups = BTreeMap::<_, Vec<_>>::new();
    let mut count = 0_usize;
    for (index, request) in requests.iter().enumerate() {
        let reference = request.reference;
        let target = &reference.value.target;
        let parent = registry.permissions.is_parent_reference(&reference.value);
        for kind in target
            .candidate_kinds()
            .iter()
            .filter(|kind| !parent || *kind == target.kind())
        {
            increment(&mut count)?;
            let signature = signature(target);
            groups.entry((kind, signature)).or_default().push(index);
        }
    }
    Ok(groups)
}

fn increment(count: &mut usize) -> Result<(), StoreError> {
    *count = count.checked_add(1).ok_or(StoreError::Invalid(
        "reference matching input exceeds bounds",
    ))?;
    if *count > 65_536 {
        return Err(StoreError::Invalid(
            "reference matching input exceeds bounds",
        ));
    }
    Ok(())
}

fn signature(target: &ReferenceTarget) -> Vec<(u8, &[FieldId])> {
    terms(target)
        .map(|(mode, path, _)| {
            (
                crate::inventory::reference_candidates::mode_code(mode),
                path,
            )
        })
        .collect()
}

fn collect(
    requests: &mut [Request<'_>],
    kind: &Kind,
    row: &sqlx::postgres::PgRow,
    next: &mut Cursors,
) -> Result<(), StoreError> {
    let index = usize::try_from(row.try_get::<i64, _>("reference_index")?)
        .map_err(|_| StoreError::Invalid("reference index exceeds bounds"))?;
    let request = requests
        .get_mut(index)
        .ok_or(StoreError::Invalid("reference index exceeds bounds"))?;
    if !request.ambiguous
        && matches_bound(
            &request.reference.value.target,
            row.try_get("bound_request")?,
        )?
    {
        record(request, kind, row.try_get("id")?)?;
    }
    if request.ambiguous {
        next.remove(&index);
    } else if row.try_get::<i64, _>("position")? == BOUND_PAGE {
        next.insert(
            index,
            FacetCursor {
                id: row.try_get("id")?,
                service: row.try_get("service")?,
                operation: row.try_get("operation")?,
                source_key: row.try_get("source_key")?,
            },
        );
    }
    Ok(())
}

fn record(request: &mut Request<'_>, kind: &Kind, id: &str) -> Result<(), StoreError> {
    if let Some(first) = &request.matched {
        request.ambiguous = first.kind != *kind || first.id.as_str() != id;
    } else {
        request.matched = Some(ResourceKey {
            account: request.reference.value.target.account().clone(),
            region: request.reference.value.target.region().clone(),
            kind: kind.clone(),
            id: ResourceId::parse(id)?,
        });
    }
    Ok(())
}

fn resolutions(count: usize, requests: Vec<Request<'_>>) -> Result<Vec<Resolution>, StoreError> {
    let mut resolutions: Vec<_> = (0..count)
        .map(|_| Resolution {
            targets: BTreeSet::new(),
            ambiguous: false,
        })
        .collect();
    for request in requests {
        apply_request(&mut resolutions, request)?;
    }
    Ok(resolutions)
}

fn apply_request(resolutions: &mut [Resolution], request: Request<'_>) -> Result<(), StoreError> {
    let resolution = resolutions
        .get_mut(request.owner)
        .ok_or(StoreError::Invalid("reference index exceeds bounds"))?;
    if request.ambiguous {
        resolution.ambiguous = true;
    } else if let Some(target) = request.matched {
        resolution.targets.insert(target);
    }
    Ok(())
}

fn terms(
    target: &ReferenceTarget,
) -> impl Iterator<Item = (RelationTargetMode, &[FieldId], &ResourceId)> {
    std::iter::once((target.mode(), target.path(), target.value())).chain(
        target
            .components()
            .iter()
            .map(|term| (term.mode, term.path.as_ref(), &term.value)),
    )
}

fn bound(mode: RelationTargetMode) -> bool {
    matches!(
        mode,
        RelationTargetMode::BoundContextFields | RelationTargetMode::BoundContextRootText
    )
}

fn matches_bound(target: &ReferenceTarget, bytes: Option<&[u8]>) -> Result<bool, StoreError> {
    if !terms(target).any(|(mode, _, _)| bound(mode)) {
        return Ok(true);
    }
    let resolved_bytes = bytes.ok_or(StoreError::Invalid("bound target context is absent"))?;
    let root = MapRef::from_bytes_bounded(resolved_bytes)?;
    terms(target).filter(|(mode, _, _)| bound(*mode)).try_fold(true, |matched, (_, path, value)| {
        Ok(matched && matches!(crate::inventory::relation_permissions::scalar(root, path)?, Some(ValueRef::Text(text)) if text == value.as_str()))
    })
}

#[cfg(test)]
mod tests;
