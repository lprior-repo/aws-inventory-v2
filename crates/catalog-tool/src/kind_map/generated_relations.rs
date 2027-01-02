use super::{
    KindMap, KindMapError, RelationMapping, RelationPath, RelationSource, RelationTarget,
    fingerprint, operations, rows, validation::row_error,
};
use crate::smithy::fields::publish::read_bytes;
use std::{collections::BTreeSet, path::Path};

pub(super) fn load(root: &Path, map: KindMap) -> Result<KindMap, KindMapError> {
    let map = load_hand(root, map)?;
    let bytes = read_bytes(&root.join(crate::relations::ROWS_PATH), 2_097_152)?
        .ok_or(KindMapError::MissingGeneratedRelations)?;
    map.with_generated_relations(&bytes)
}

pub(crate) fn load_hand(root: &Path, map: KindMap) -> Result<KindMap, KindMapError> {
    let Some(bytes) = read_bytes(&root.join(crate::relations::HAND_PATH), 2_097_152)? else {
        return Ok(map);
    };
    map.with_hand_relations(&bytes)
}

impl KindMap {
    pub fn with_hand_relations(mut self, bytes: &[u8]) -> Result<Self, KindMapError> {
        for_each_row(bytes, |index, held, row| {
            if held {
                return Err(row_error(index, "hand relation must use the relation tag"));
            }
            if !matches!(
                row.scope.as_str(),
                "account_region" | "account" | "home_region" | "arn_region"
            ) {
                return Err(row_error(index, "hand relation has an unsupported scope"));
            }
            let duplicate = self.relations.iter().any(|reviewed| {
                reviewed.source_kind == row.source_kind && reviewed.source == row.source
            });
            if duplicate {
                return Err(row_error(index, "duplicate hand relation source"));
            }
            push_row(&mut self, row)
        })?;
        finish(self)
    }

    pub fn with_generated_relations(mut self, bytes: &[u8]) -> Result<Self, KindMapError> {
        let hand = self
            .relations
            .iter()
            .map(|row| (row.source_kind.clone(), row.source.clone()))
            .collect::<BTreeSet<_>>();
        let mut seen = BTreeSet::new();
        for_each_row(bytes, |index, held, row| {
            if held || hand.contains(&(row.source_kind.clone(), row.source.clone())) {
                return Ok(());
            }
            if !seen.insert((
                row.source_kind.clone(),
                row.source.clone(),
                row.target_kinds.clone(),
                row.target.clone(),
                row.relation.clone(),
                row.scope.clone(),
            )) {
                return Err(row_error(index, "duplicate generated relation"));
            }
            push_row(&mut self, row)
        })?;
        finish(self)
    }
}

fn for_each_row(
    bytes: &[u8],
    mut apply: impl FnMut(usize, bool, super::ReviewedRelation) -> Result<(), KindMapError>,
) -> Result<(), KindMapError> {
    if bytes.len() > super::MAX_BYTES {
        return Err(KindMapError::TooLarge);
    }
    let text = std::str::from_utf8(bytes).map_err(|_| row_error(0, "invalid UTF-8"))?;
    for (index, line) in text.lines().enumerate() {
        if index >= super::MAX_ROWS {
            return Err(KindMapError::TooManyRows);
        }
        if line.is_empty() || line.starts_with('#') {
            continue;
        }
        if let Some((held, row)) = parse(line, index)? {
            apply(index, held, row)?;
        }
    }
    Ok(())
}

fn push_row(map: &mut KindMap, row: super::ReviewedRelation) -> Result<(), KindMapError> {
    if map.relations.len() >= super::MAX_ROWS {
        return Err(KindMapError::TooManyRows);
    }
    map.relations.push(row);
    Ok(())
}

fn finish(mut map: KindMap) -> Result<KindMap, KindMapError> {
    let known = operations::known_kinds(&map.entries, &map.api_only);
    operations::validate(
        &known,
        &map.api_only,
        &map.operations,
        &map.relations,
        &map.bootstraps,
    )?;
    super::construct::sort_relations(&mut map.relations);
    map.source_sha256 = fingerprint::digest(&map);
    Ok(map)
}

fn parse(
    line: &str,
    index: usize,
) -> Result<Option<(bool, super::ReviewedRelation)>, KindMapError> {
    let mut cells = line.split('\t');
    let source = (cells.next(), cells.next(), cells.next());
    let target = (cells.next(), cells.next());
    let labels = (cells.next(), cells.next(), cells.next());
    match (source, target, labels) {
        (
            (Some(tag @ ("relation" | "relation-held")), Some(kind), Some(path)),
            (Some(present_target), Some(target_path)),
            (Some(relation), Some(scope), None),
        ) => {
            let row = rows::relation(
                RelationMapping {
                    source_kind: kind,
                    source: RelationSource::SelectedOutput(RelationPath::Fields(path)),
                    target_kind: present_target,
                    target: RelationTarget::SelectedOutput(RelationPath::Fields(target_path)),
                    relation,
                    scope,
                    guard: None,
                },
                index,
            )?;
            Ok(Some((tag == "relation-held", row)))
        }
        _ => Err(row_error(
            index,
            "relation row requires seven tab-separated columns",
        )),
    }
}

#[cfg(test)]
mod tests;
