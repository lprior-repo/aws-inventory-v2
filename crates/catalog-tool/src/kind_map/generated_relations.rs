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
        let known = operations::known_kinds(&self.entries, &self.api_only);
        let mut seen = std::collections::BTreeSet::new();
        for (index, held, row) in parse_rows(bytes, "relation row requires seven tab-separated columns").map_err(|error| match error {
            KindMapError::InvalidRow { line, reason } => KindMapError::HandRelation {
                file: crate::relations::HAND_PATH,
                line,
                column: "row",
                reason,
            },
            other => other,
        })? {
            if held {
                return Err(KindMapError::HandRelation {
                    file: crate::relations::HAND_PATH,
                    line: index,
                    column: "tag",
                    reason: "hand relation must use the relation tag",
                });
            }
            if !matches!(
                row.scope.as_str(),
                "account_region" | "account" | "home_region" | "arn_region"
            ) {
                return Err(KindMapError::HandRelation {
                    file: crate::relations::HAND_PATH,
                    line: index,
                    column: "scope",
                    reason: "hand relation has an unsupported scope",
                });
            }
            if !known.contains(row.source_kind.as_str()) {
                return Err(KindMapError::HandRelation {
                    file: crate::relations::HAND_PATH,
                    line: index,
                    column: "source kind",
                    reason: "unknown source kind",
                });
            }
            if !known.contains(row.target_kinds.primary()) {
                return Err(KindMapError::HandRelation {
                    file: crate::relations::HAND_PATH,
                    line: index,
                    column: "target kind",
                    reason: "unknown target kind",
                });
            }
            let key = (row.source_kind.clone(), row.source.clone());
            if !seen.insert(key.clone()) || self.relations.iter().any(|reviewed| {
                reviewed.source_kind == row.source_kind && reviewed.source == row.source
            }) {
                return Err(KindMapError::HandRelation {
                    file: crate::relations::HAND_PATH,
                    line: index,
                    column: "source",
                    reason: "duplicate hand relation source",
                });
            }
            push_row(&mut self.relations, row)?;
        }
        finish(self)
    }

    pub fn with_generated_relations(mut self, bytes: &[u8]) -> Result<Self, KindMapError> {
        let hand = self
            .relations
            .iter()
            .map(|row| (&row.source_kind, &row.source))
            .collect::<BTreeSet<_>>();
        let mut seen = BTreeSet::new();
        let mut added = Vec::new();
        for (index, held, row) in parse_rows(
            bytes,
            "generated relation requires seven tab-separated columns",
        )? {
            if held || hand.contains(&(&row.source_kind, &row.source)) {
                continue;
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
            if self.relations.len().saturating_add(added.len()) >= super::MAX_ROWS {
                return Err(KindMapError::TooManyRows);
            }
            added.push(row);
        }
        self.relations.extend(added);
        finish(self)
    }
}

fn parse_rows(
    bytes: &[u8],
    context: &'static str,
) -> Result<Vec<(usize, bool, super::ReviewedRelation)>, KindMapError> {
    if bytes.len() > super::MAX_BYTES {
        return Err(KindMapError::TooLarge);
    }
    let text = std::str::from_utf8(bytes).map_err(|_| row_error(0, "invalid UTF-8"))?;
    let mut rows = Vec::new();
    for (index, line) in text.lines().enumerate() {
        if index >= super::MAX_ROWS {
            return Err(KindMapError::TooManyRows);
        }
        if line.is_empty() || line.starts_with('#') {
            continue;
        }
        if let Some((held, row)) = parse(line, index, context)? {
            rows.push((index, held, row));
        }
    }
    Ok(rows)
}

fn push_row(
    rows: &mut Vec<super::ReviewedRelation>,
    row: super::ReviewedRelation,
) -> Result<(), KindMapError> {
    if rows.len() >= super::MAX_ROWS {
        return Err(KindMapError::TooManyRows);
    }
    rows.push(row);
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
        _ => Err(row_error(index, context)),
    }
}

#[cfg(test)]
mod tests;
