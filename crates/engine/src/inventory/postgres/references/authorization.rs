use super::selection::Reference;
use crate::inventory::relation_permissions::provenance::proof;
use crate::inventory::{SchemaRegistry, StoreError};
use futures_util::TryStreamExt;
use inventory_core::inventory::ResourceId;
use sqlx::{Postgres, Row, Transaction};

const GRANTS: &str = "SELECT DISTINCT i.ordinal,e.target_id FROM UNNEST($1::bytea[]) WITH ORDINALITY i(proof,ordinal) JOIN reviewed_reference_evidence e ON e.proof=i.proof JOIN resource_facets f ON (f.account,f.region,f.kind,f.id,f.source_key,f.source_authority)=(e.from_account,e.from_region,e.from_kind,e.from_id,e.source_facet,e.source_authority) WHERE e.authority IS NOT NULL ORDER BY i.ordinal,e.target_id";

pub(super) async fn load(
    tx: &mut Transaction<'_, Postgres>,
    registry: &SchemaRegistry,
    references: &mut [Reference],
) -> Result<(), StoreError> {
    let proof_indexes = references.iter().enumerate().fold(
        std::collections::BTreeMap::<[u8; 32], Vec<usize>>::new(),
        |mut indexes, (index, reference)| {
            indexes
                .entry(proof(registry, &reference.value))
                .or_default()
                .push(index);
            indexes
        },
    );
    let proofs: Vec<_> = proof_indexes.keys().copied().collect();
    let bytes: Vec<_> = proofs.iter().map(|proof| proof.as_slice()).collect();
    let mut rows = sqlx::query(GRANTS).bind(bytes).fetch(&mut **tx);
    while let Some(row) = rows.try_next().await? {
        let index = ordinal(&row)?;
        let proof = proofs
            .get(index)
            .ok_or(StoreError::Invalid("reference index exceeds bounds"))?;
        let targets = proof_indexes
            .get(proof)
            .ok_or(StoreError::Invalid("reference proof is absent"))?;
        let target = row.try_get("target_id")?;
        for current_index in targets {
            let reference = references
                .get_mut(*current_index)
                .ok_or(StoreError::Invalid("reference index exceeds bounds"))?;
            insert(reference, target)?;
        }
    }
    for reference in references.iter().filter(|row| !row.grants.is_empty()) {
        registry.permissions.validate_reference(&reference.value)?;
    }
    Ok(())
}

fn ordinal(row: &sqlx::postgres::PgRow) -> Result<usize, StoreError> {
    usize::try_from(row.try_get::<i64, _>("ordinal")?)
        .ok()
        .and_then(|index| index.checked_sub(1))
        .ok_or(StoreError::Invalid("reference index exceeds bounds"))
}

fn insert(reference: &mut Reference, target: Option<&str>) -> Result<(), StoreError> {
    let parsed_target = target.map(ResourceId::parse).transpose()?;
    reference.grants.insert(parsed_target);
    if reference.grants.len() > 4096 {
        return Err(StoreError::Invalid("reference grant count exceeds bounds"));
    }
    Ok(())
}
