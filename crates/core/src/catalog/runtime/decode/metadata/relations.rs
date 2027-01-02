use super::{
    MAX_ITEMS, RuntimeCatalogError, bounded, choose, integer, list, map, only_fields,
    optional_choose, relation_modes, selected_path, text, text_value,
};
use crate::{
    catalog::runtime::{RelationScope, RelationSource, RelationshipPlan},
    inventory::Kind,
    record::{FieldId, ListRef, MapRef, ValueRef},
};

pub(in crate::catalog::runtime::decode) fn read(
    list: ListRef<'_>,
) -> Result<Vec<RelationshipPlan>, RuntimeCatalogError> {
    bounded(list, |entry| relation(entry), MAX_ITEMS)
}

fn relation<'a>(
    value_input: impl std::borrow::Borrow<ValueRef<'a>>,
) -> Result<RelationshipPlan, RuntimeCatalogError> {
    let value = value_input.borrow();
    let fields = map(value)?;
    let target_kind = Kind::parse(&text(fields, 3)?)?;
    let target_kinds = target_kinds(fields, &target_kind)?;
    let result = RelationshipPlan {
        source_kind: Kind::parse(&text(fields, 1)?)?,
        source_path: selected_path(list(fields, 2)?)?,
        source_path_mode: relation_modes::source_mode(fields)?,
        json_doc: relation_modes::json_doc(fields)?,
        target_mode: relation_modes::target_mode(fields)?,
        guard: relation_modes::guard(fields)?,
        components: relation_modes::components(fields)?,
        source: source(fields)?,
        edge_source: edge_source(fields)?,
        target_kind,
        target_kinds: target_kinds.into_boxed_slice(),
        target_path: selected_path(list(fields, 4)?)?,
        relation: crate::inventory::Relation::parse(&text(fields, 5)?)?,
        scope: scope(fields)?,
        owner: super::super::owners::read_owner(fields)?,
    };
    relation_modes::validate(&result)?;
    only_fields(fields, &[1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12, 13, 14, 15])?;
    Ok(result)
}

fn target_kinds(fields: MapRef<'_>, target: &Kind) -> Result<Vec<Kind>, RuntimeCatalogError> {
    let kinds = match fields.get_field(FieldId::new(9)?)? {
        None => vec![target.clone()],
        Some(ValueRef::List(values)) => bounded(
            values,
            |value| Kind::parse(&text_value(value)?).map_err(RuntimeCatalogError::from),
            64,
        )?,
        Some(_) => return Err(RuntimeCatalogError::Capability),
    };
    if kinds.is_empty()
        || !kinds.contains(target)
        || kinds
            .iter()
            .enumerate()
            .any(|(index, kind)| kinds.iter().take(index).any(|prior| prior == kind))
    {
        return Err(RuntimeCatalogError::Capability);
    }
    Ok(kinds)
}

fn source(fields: MapRef<'_>) -> Result<RelationSource, RuntimeCatalogError> {
    optional_choose(
        fields,
        10,
        RelationSource::SelectedOutput,
        &[
            (0, RelationSource::SelectedOutput),
            (1, RelationSource::Request),
            (2, RelationSource::Parent),
        ],
    )
}

fn edge_source(fields: MapRef<'_>) -> Result<crate::inventory::EdgeSource, RuntimeCatalogError> {
    use crate::inventory::EdgeSource;
    match fields.get_field(FieldId::new(7)?)? {
        Some(ValueRef::Int(value)) => choose(
            value,
            &[(0, EdgeSource::Model), (1, EdgeSource::ReviewedRule)],
        ),
        None | Some(_) => Err(RuntimeCatalogError::Capability),
    }
}

pub(super) fn scope(fields: MapRef<'_>) -> Result<RelationScope, RuntimeCatalogError> {
    choose(
        integer(fields, 6)?,
        &[
            (0, RelationScope::AccountRegion),
            (1, RelationScope::Account),
            (2, RelationScope::HomeRegion),
            (3, RelationScope::ArnRegion),
            (4, RelationScope::UrlRegion),
        ],
    )
}

#[cfg(test)]
mod tests;
