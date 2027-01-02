use super::{
    KindMap, KindMapError, RelationMapping, RelationPath, RelationSource, RelationTarget,
    fingerprint, operations, rows, validation::row_error,
};
use crate::smithy::fields::publish::read_bytes;
use std::{collections::BTreeSet, path::Path};

type RelationRow = super::ReviewedRelation;
type RowKey<'a> = (
    &'a str,
    &'a super::ReviewedRelationSource,
    &'a super::ReviewedTargetKinds,
    &'a super::ReviewedRelationTarget,
    &'a str,
    &'a str,
);

fn key(row: &RelationRow) -> RowKey<'_> {
    (
        row.source_kind.as_str(),
        &row.source,
        &row.target_kinds,
        &row.target,
        row.relation.as_str(),
        row.scope.as_str(),
    )
}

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
        let mut added: Vec<(usize, RelationRow)> = Vec::new();
        for_each_parsed(
            bytes,
            "relation row requires seven tab-separated columns",
            |index, held, row| {
                if held {
                    return Err(row_error(index, "hand relation must use the relation tag"));
                }
                if !matches!(
                    row.scope.as_str(),
                    "account_region" | "account" | "home_region" | "arn_region"
                ) {
                    return Err(row_error(index, "hand relation has an unsupported scope"));
                }
                let duplicate = self
                    .relations
                    .iter()
                    .chain(added.iter().map(|(_, row)| row))
                    .any(|reviewed| {
                        reviewed.source_kind == row.source_kind && reviewed.source == row.source
                    });
                if duplicate {
                    return Err(row_error(index, "duplicate hand relation source"));
                }
                added.push((index, row));
                Ok(())
            },
        )?;
        for (_, row) in added {
            if self.relations.len() >= super::MAX_ROWS {
                return Err(KindMapError::TooManyRows);
            }
            self.relations.push(row);
        }
        finish(self)
    }

    pub fn with_generated_relations(mut self, bytes: &[u8]) -> Result<Self, KindMapError> {
        let mut accepted: Vec<(usize, RelationRow)> = Vec::new();
        for_each_parsed(
            bytes,
            "generated relation requires seven tab-separated columns",
            |index, held, row| {
                if held {
                    return Ok(());
                }
                let from_hand = self.relations.iter().any(|reviewed| {
                    reviewed.source_kind == row.source_kind && reviewed.source == row.source
                });
                if from_hand {
                    return Ok(());
                }
                accepted.push((index, row));
                Ok(())
            },
        )?;
        {
            let mut seen: BTreeSet<RowKey<'_>> = BTreeSet::new();
            for (index, row) in &accepted {
                if !seen.insert(key(row)) {
                    return Err(row_error(*index, "duplicate generated relation"));
                }
            }
        }
        for (_, row) in accepted {
            if self.relations.len() >= super::MAX_ROWS {
                return Err(KindMapError::TooManyRows);
            }
            self.relations.push(row);
        }
        finish(self)
    }
}

fn for_each_parsed(
    bytes: &[u8],
    context: &'static str,
    mut apply: impl FnMut(usize, bool, RelationRow) -> Result<(), KindMapError>,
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
        let (held, row) = parse(line, index, context)?;
        apply(index, held, row)?;
    }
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
    context: &'static str,
) -> Result<(bool, RelationRow), KindMapError> {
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
            Ok((tag == "relation-held", row))
        }
        _ => Err(row_error(index, context)),
    }
}

#[cfg(test)]
mod tests;
