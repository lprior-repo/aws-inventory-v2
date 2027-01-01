use super::{MAX_PAGE_ITEMS, SweepError, item_view, path_value};
use inventory_core::{
    catalog::runtime::{ItemPlan, SelectionKind},
    record::{Key, KeyRef, ListRef, MapRef, Record, RecordView, Value, ValueRef},
};
use std::collections::BTreeMap;

enum Source<'a> {
    Empty,
    Root(&'a Record),
    Single(ValueRef<'a>),
    List(ListRef<'a>),
    Map(MapRef<'a>, SelectionKind),
    Nested(Vec<RecordView<'a>>),
}

pub(crate) fn items<'a>(
    record: &'a Record,
    plan: &ItemPlan,
) -> Result<
    (
        usize,
        impl Iterator<Item = Result<RecordView<'a>, SweepError>> + 'a + use<'a>,
    ),
    SweepError,
> {
    let source = source(record, plan)?;
    let count = source.count()?;
    Ok((count, records(source)?))
}

impl Source<'_> {
    fn count(&self) -> Result<usize, SweepError> {
        let count = match self {
            Source::Empty => 0,
            Source::Root(_) | Source::Single(_) => 1,
            Source::List(list) => list.count()?,
            Source::Map(map, _) => map.count()?,
            Source::Nested(records) => records.len(),
        };
        if count > MAX_PAGE_ITEMS {
            return Err(SweepError::Operation(
                "page exceeds the atomic observation bound",
            ));
        }
        Ok(count)
    }
}

fn records<'a>(
    source: Source<'a>,
) -> Result<impl Iterator<Item = Result<RecordView<'a>, SweepError>> + 'a + use<'a>, SweepError> {
    let (root, single, list, map, owned) = match source {
        Source::Empty => (None, None, None, None, None),
        Source::Root(record) => (Some(record), None, None, None, None),
        Source::Single(value) => (None, Some(value), None, None, None),
        Source::List(list) => (None, None, Some(list), None, None),
        Source::Map(map, kind) => (None, None, None, Some((map, kind)), None),
        Source::Nested(records) => (None, None, None, None, Some(records)),
    };
    let roots = root.into_iter().map(|record| Ok(record.into()));
    let singles = single.into_iter().map(item_view);
    let lists = list
        .map(|item_list| item_list.try_iter())
        .transpose()?
        .into_iter()
        .flatten()
        .map(|value| item_view(value?));
    let maps = map_records(map)?;
    let owned_iter = owned.into_iter().flatten().map(Ok);
    Ok(roots
        .chain(singles)
        .chain(lists)
        .chain(maps)
        .chain(owned_iter))
}

fn map_records<'a>(
    map: Option<(MapRef<'a>, SelectionKind)>,
) -> Result<impl Iterator<Item = Result<RecordView<'a>, SweepError>> + 'a + use<'a>, SweepError> {
    Ok(map
        .map(|(item_map, kind)| {
            item_map.try_iter().map(|entries| {
                entries.map(move |entry| {
                    let (key, value) = entry?;
                    map_record(kind, key, value)
                })
            })
        })
        .transpose()?
        .into_iter()
        .flatten())
}

fn source<'a>(record: &'a Record, plan: &ItemPlan) -> Result<Source<'a>, SweepError> {
    let (path, kind) = match plan {
        ItemPlan::Root => return Ok(Source::Root(record)),
        ItemPlan::Path(path) => (path.as_ref(), None),
        ItemPlan::Select { path, kind } => (path.as_ref(), Some(*kind)),
        ItemPlan::Nested {
            parents,
            items,
            owner,
        } => {
            return Ok(Source::Nested(nested_records(
                record, parents, *items, *owner,
            )?));
        }
    };
    let value = if kind.is_some() && path.is_empty() {
        Some(ValueRef::Map(record.root()))
    } else {
        path_value(record.root(), path)?
    };
    let Some(present_value) = value else {
        return Ok(Source::Empty);
    };
    if matches!(present_value, ValueRef::Null) {
        return Ok(Source::Empty);
    }
    selected_source(kind, present_value)
}
fn nested_records<'a>(
    record: &'a Record,
    parents_path: &[inventory_core::record::FieldId],
    items_field: inventory_core::record::FieldId,
    owner_field: inventory_core::record::FieldId,
) -> Result<Vec<RecordView<'a>>, SweepError> {
    let parents = match path_value(record.root(), parents_path)? {
        None | Some(ValueRef::Null) => return Ok(Vec::new()),
        Some(ValueRef::List(parents)) => parents,
        Some(_) => {
            return Err(SweepError::Operation(
                "nested item parent path is not a list",
            ));
        }
    };
    parents.try_iter()?.try_fold(Vec::new(), |rows, parent| {
        nested_parent(rows, parent?, items_field, owner_field)
    })
}

fn nested_parent<'a>(
    rows: Vec<RecordView<'a>>,
    parent: ValueRef<'a>,
    items_field: inventory_core::record::FieldId,
    owner_field: inventory_core::record::FieldId,
) -> Result<Vec<RecordView<'a>>, SweepError> {
    let ValueRef::Map(map_parent) = parent else {
        return Err(SweepError::Operation(
            "nested item parent is not a structure",
        ));
    };
    let owner = match map_parent.get_field(owner_field)? {
        Some(ValueRef::Text(owner)) => owner,
        _ => {
            return Err(SweepError::Operation(
                "nested item owner is missing or invalid",
            ));
        }
    };
    inventory_core::inventory::AccountId::parse(owner)
        .map_err(|_| SweepError::Operation("nested item owner is invalid"))?;
    let items = match map_parent.get_field(items_field)? {
        None | Some(ValueRef::Null) => return Ok(rows),
        Some(ValueRef::List(items)) => items,
        Some(_) => return Err(SweepError::Operation("nested item member is not a list")),
    };
    items.try_iter()?.try_fold(rows, |mut item_rows, item| {
        if item_rows.len() >= MAX_PAGE_ITEMS {
            return Err(SweepError::Operation(
                "page exceeds the atomic observation bound",
            ));
        }
        item_rows.try_reserve(1)?;
        item_rows.push(nested_item(item?, owner_field, owner)?);
        Ok(item_rows)
    })
}

fn nested_item<'a>(
    item: ValueRef<'a>,
    owner_field: inventory_core::record::FieldId,
    owner: &str,
) -> Result<RecordView<'a>, SweepError> {
    let ValueRef::Map(map_item) = item else {
        return Err(SweepError::Operation("nested item is not a structure"));
    };
    match map_item.get_field(owner_field)? {
        Some(ValueRef::Text(value)) if value == owner => Ok(RecordView::from_map_ref(map_item)?),
        Some(_) => Err(SweepError::Operation(
            "nested item owner conflicts with parent",
        )),
        None => Ok(Record::from_map_ref_with_text_field(map_item, owner_field, owner)?.into()),
    }
}

fn selected_source(
    kind: Option<SelectionKind>,
    value: ValueRef<'_>,
) -> Result<Source<'_>, SweepError> {
    match (kind, value) {
        (None | Some(SelectionKind::Structure), structure @ ValueRef::Map(_)) => {
            Ok(Source::Single(structure))
        }
        (None | Some(SelectionKind::List), ValueRef::List(list)) => Ok(Source::List(list)),
        (Some(SelectionKind::Scalar), present_value)
            if !matches!(present_value, ValueRef::Map(_) | ValueRef::List(_)) =>
        {
            Ok(Source::Single(present_value))
        }
        (Some(present_kind), ValueRef::Map(map)) => map_source(map, present_kind),
        (None, _) => Err(SweepError::Operation(
            "compiled enumeration item path is neither a list nor a structure",
        )),
        _ => Err(SweepError::Operation(
            "response value does not match its compiled item selector",
        )),
    }
}

fn map_source(map: MapRef<'_>, kind: SelectionKind) -> Result<Source<'_>, SweepError> {
    match kind {
        SelectionKind::MapKeys | SelectionKind::MapValues | SelectionKind::MapEntries => {
            Ok(Source::Map(map, kind))
        }
        SelectionKind::List | SelectionKind::Structure | SelectionKind::Scalar => Err(
            SweepError::Operation("response value does not match its compiled item selector"),
        ),
    }
}

fn map_record<'a>(
    kind: SelectionKind,
    key: KeyRef<'a>,
    value: ValueRef<'a>,
) -> Result<RecordView<'a>, SweepError> {
    let KeyRef::Name(name_key) = key else {
        return Err(SweepError::Operation("modeled map has a non-text key"));
    };
    match kind {
        SelectionKind::MapKeys => {
            Ok(inventory_core::record::scalar_record(ValueRef::Text(name_key))?.into())
        }
        SelectionKind::MapValues => item_view(value),
        SelectionKind::MapEntries => Ok(Record::encode(&Value::Map(BTreeMap::from([
            (
                Key::Name("$key".to_owned()),
                Value::Text(name_key.to_owned()),
            ),
            (Key::Name("$value".to_owned()), value.to_value()?),
        ])))?
        .into()),
        SelectionKind::List | SelectionKind::Structure | SelectionKind::Scalar => {
            Err(SweepError::Operation("invalid map selector"))
        }
    }
}

#[cfg(test)]
#[path = "selection/tests.rs"]
mod tests;
