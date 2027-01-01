use super::{CfnMapping, KindMap, KindMapError, MappingSource};
use crate::names::Exceptions;
use std::collections::BTreeMap;

pub(super) fn compile<'a>(
    sources: impl Iterator<Item = MappingSource<'a>> + Clone,
    cfn_source: &[u8],
) -> Result<KindMap, KindMapError> {
    let mut map = reviewed(sources)?;
    super::complete_cfn(&mut map, cfn_source)?;
    map.source_sha256 = super::fingerprint::digest(&map);
    Ok(map)
}

pub(super) fn reviewed<'a>(
    sources: impl Iterator<Item = MappingSource<'a>> + Clone,
) -> Result<KindMap, KindMapError> {
    let cfn = collect(sources.clone(), |source| source.cfn, cfn_key)?;
    let api_only = collect(sources.clone(), |source| source.api_only, |row| row.kind)?;
    let operations = collect(
        sources.clone(),
        |source| source.operations,
        |row| (row.service, row.operation),
    )?;
    let relation_targets = collect(
        sources.clone(),
        |source| source.relation_targets,
        |row| (row.source_kind, row.source, row.relation),
    )?;
    let relations = collect(
        sources.clone(),
        |source| source.relations,
        |row| {
            (
                row.source_kind,
                row.source,
                row.target_kind,
                row.target,
                row.relation,
                row.scope,
                row.guard.map(|guard| (guard.source, guard.equals)),
            )
        },
    )?;
    let parent_relations = collect(
        sources.clone(),
        |source| source.parent_relations,
        |row| (row.source_kind, row.target_kinds, row.relation, row.scope),
    )?;
    let compound_relations = collect(
        sources.clone(),
        |source| source.compound_relations,
        |row| (row.source_kind, row.target_kind, row.relation, row.scope),
    )?;
    let additional_emissions = collect(
        sources,
        |source| source.additional_emissions,
        |row| (row.service, row.operation, row.emitter_key),
    )?;
    let source = MappingSource {
        cfn: &cfn,
        api_only: &api_only,
        operations: &operations,
        relations: &relations,
        relation_targets: &relation_targets,
        parent_relations: &parent_relations,
        compound_relations: &compound_relations,
        additional_emissions: &additional_emissions,
        reviewer: "Automated pinned-model review; embedded native service families; no human approval",
        reviewed: "2026-11-15",
        ..super::builtin::SOURCE
    };
    source.compile(&Exceptions::builtin())
}

fn collect<'a, T: Copy + PartialEq + 'a, K: Ord + std::fmt::Debug>(
    sources: impl Iterator<Item = MappingSource<'a>>,
    rows: impl Fn(MappingSource<'a>) -> &'a [T],
    key: impl Fn(&T) -> K,
) -> Result<Vec<T>, KindMapError> {
    unique(sources.flat_map(|source| rows(source).iter().copied()), key)
}

fn cfn_key<'a>(row: &CfnMapping<'a>) -> &'a str {
    match row {
        CfnMapping::Mapped { cfn_type, .. } | CfnMapping::Unmapped { cfn_type, .. } => cfn_type,
    }
}

fn unique<T: Copy + PartialEq, K: Ord + std::fmt::Debug>(
    rows: impl Iterator<Item = T>,
    key: impl Fn(&T) -> K,
) -> Result<Vec<T>, KindMapError> {
    let mut entries = BTreeMap::new();
    rows.into_iter().try_for_each(|row| {
        let inner_key = key(&row);
        if let Some(previous) = entries.get(&inner_key) {
            return if *previous == row {
                Ok(())
            } else {
                Err(KindMapError::Duplicate(format!("{inner_key:?}")))
            };
        }
        entries.insert(inner_key, row);
        Ok(())
    })?;
    Ok(entries.into_values().collect())
}
