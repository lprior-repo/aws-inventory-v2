use super::super::{ReviewDecision, ReviewDisposition};
use super::{RuntimeCatalogError, integer_value, list_value, lookup, map, text_value};
use crate::record::{FieldId, KeyRef, ListRef, MapRef, ValueRef};
use std::collections::BTreeSet;
mod relations;
pub(super) use relations::read as relations;

pub(super) const MAX_ITEMS: usize = 65_536;
pub(super) const MAX_COLUMNS: usize = 4096;

const _: () = assert!(MAX_ITEMS >= MAX_COLUMNS);
const _: () = assert!(MAX_COLUMNS >= crate::inventory::MAX_INVENTORY_COLUMNS);

#[derive(Clone, Copy)]
pub(super) struct IndexedFields<'a, const N: usize> {
    map: MapRef<'a>,
    positions: [u32; N],
    has_other_key: bool,
    has_out_of_range_field: bool,
}

impl<'a, const N: usize> IndexedFields<'a, N> {
    pub(super) fn new(map: MapRef<'a>) -> Result<Self, RuntimeCatalogError> {
        let mut positions = [0; N];
        let mut has_other_key = false;
        let mut has_out_of_range_field = false;
        for entry in map.field_positions()? {
            let (key, position) = entry?;
            let KeyRef::Field(id) = key else {
                has_other_key = true;
                continue;
            };
            let Some(index) = Self::field_index(id.value()) else {
                has_out_of_range_field = true;
                continue;
            };
            *positions
                .get_mut(index)
                .ok_or(RuntimeCatalogError::Bounds)? =
                u32::try_from(position).map_err(|_| RuntimeCatalogError::Bounds)?;
        }
        Ok(Self {
            map,
            positions,
            has_other_key,
            has_out_of_range_field,
        })
    }

    pub(super) const fn map(self) -> MapRef<'a> {
        self.map
    }

    fn field_index(key: u32) -> Option<usize> {
        let Ok(index) = usize::try_from(key.checked_sub(1)?) else {
            return None;
        };
        (index < N).then_some(index)
    }

    pub(super) fn get(self, key: u32) -> Result<Option<ValueRef<'a>>, RuntimeCatalogError> {
        if let Some(index) = Self::field_index(key) {
            let position = *self
                .positions
                .get(index)
                .ok_or(RuntimeCatalogError::Bounds)?;
            if position == 0 {
                return Ok(None);
            }
            let converted_position =
                usize::try_from(position).map_err(|_| RuntimeCatalogError::Bounds)?;
            return self
                .map
                .indexed_value(converted_position)
                .map(Some)
                .map_err(Into::into);
        }
        Ok(self.map.get_field(FieldId::new(key)?)?)
    }

    pub(super) fn required(self, key: u32) -> Result<ValueRef<'a>, RuntimeCatalogError> {
        self.get(key)?.ok_or(RuntimeCatalogError::Capability)
    }

    pub(super) fn integer(self, key: u32) -> Result<i64, RuntimeCatalogError> {
        integer_value(&self.required(key)?)
    }

    pub(super) fn text(self, key: u32) -> Result<String, RuntimeCatalogError> {
        text_value(&self.required(key)?)
    }

    pub(super) fn list(self, key: u32) -> Result<ListRef<'a>, RuntimeCatalogError> {
        list_value(&self.required(key)?)
    }

    pub(super) fn map_field(self, key: u32) -> Result<MapRef<'a>, RuntimeCatalogError> {
        map(&self.required(key)?)
    }

    pub(super) fn only_fields(self, allowed: &[u32]) -> Result<(), RuntimeCatalogError> {
        if self.has_other_key || self.has_out_of_range_field {
            return Err(RuntimeCatalogError::Capability);
        }
        self.positions
            .iter()
            .enumerate()
            .filter(|(_, position)| **position != 0)
            .try_for_each(|(index, _)| {
                let id = u32::try_from(index.checked_add(1).ok_or(RuntimeCatalogError::Bounds)?)
                    .map_err(|_| RuntimeCatalogError::Bounds)?;
                if allowed.contains(&id) {
                    Ok(())
                } else {
                    Err(RuntimeCatalogError::Capability)
                }
            })
    }
}

pub(super) fn integer(map_value: MapRef<'_>, key: u32) -> Result<i64, RuntimeCatalogError> {
    integer_value(&lookup(map_value, key)?)
}

pub(super) fn text(map_value: MapRef<'_>, key: u32) -> Result<String, RuntimeCatalogError> {
    text_value(&lookup(map_value, key)?)
}

pub(super) fn list(map_value: MapRef<'_>, key: u32) -> Result<ListRef<'_>, RuntimeCatalogError> {
    list_value(&lookup(map_value, key)?)
}

pub(super) fn map_field(
    map_value: MapRef<'_>,
    key: u32,
) -> Result<MapRef<'_>, RuntimeCatalogError> {
    map(&lookup(map_value, key)?)
}

pub(super) fn field(map_value: MapRef<'_>, key: u32) -> Result<ValueRef<'_>, RuntimeCatalogError> {
    lookup(map_value, key)
}

pub(super) fn choose<T: Copy>(value: i64, choices: &[(i64, T)]) -> Result<T, RuntimeCatalogError> {
    choices
        .iter()
        .find(|(tag, _)| *tag == value)
        .map(|(_, chosen)| *chosen)
        .ok_or(RuntimeCatalogError::Capability)
}

pub(super) fn optional_bool(map_value: MapRef<'_>, key: u32) -> Result<bool, RuntimeCatalogError> {
    match map_value.get_field(FieldId::new(key)?)? {
        None => Ok(false),
        Some(ValueRef::Bool(value)) => Ok(value),
        Some(ValueRef::Bool(_)) | Some(ValueRef::Bytes(_)) | Some(ValueRef::Float(_)) | Some(ValueRef::Int(_)) | Some(ValueRef::List(_)) | Some(ValueRef::Map(_)) | Some(ValueRef::Null) | Some(ValueRef::Text(_)) | Some(ValueRef::Time(_)) | None => Err(RuntimeCatalogError::Capability),
    }
}

pub(super) fn optional_choose<T: Copy>(
    map_value: MapRef<'_>,
    key: u32,
    default: T,
    choices: &[(i64, T)],
) -> Result<T, RuntimeCatalogError> {
    match map_value.get_field(FieldId::new(key)?)? {
        None => Ok(default),
        Some(ValueRef::Int(value)) => choose(value, choices),
        Some(ValueRef::Bool(_)) | Some(ValueRef::Bytes(_)) | Some(ValueRef::Float(_)) | Some(ValueRef::Int(_)) | Some(ValueRef::List(_)) | Some(ValueRef::Map(_)) | Some(ValueRef::Null) | Some(ValueRef::Text(_)) | Some(ValueRef::Time(_)) | None => Err(RuntimeCatalogError::Capability),
    }
}

pub(super) fn optional_id_list(
    map_value: MapRef<'_>,
    key: u32,
) -> Result<Option<Box<[FieldId]>>, RuntimeCatalogError> {
    match map_value.get_field(FieldId::new(key)?)? {
        Some(ValueRef::List(path)) => Ok(Some(id_path(path)?)),
        Some(ValueRef::Null) | None => Ok(None),
        Some(ValueRef::Bool(_)) | Some(ValueRef::Bytes(_)) | Some(ValueRef::Float(_)) | Some(ValueRef::Int(_)) | Some(ValueRef::List(_)) | Some(ValueRef::Map(_)) | Some(ValueRef::Null) | Some(ValueRef::Text(_)) | Some(ValueRef::Time(_)) | None => Err(RuntimeCatalogError::Capability),
    }
}
pub(super) fn bounded<T>(
    list: ListRef<'_>,
    mut parse: impl FnMut(&ValueRef<'_>) -> Result<T, RuntimeCatalogError>,
    limit: usize,
) -> Result<Vec<T>, RuntimeCatalogError> {
    let mut values = Vec::new();
    list.try_iter()?.try_for_each(|entry| {
        if values.len() >= limit {
            return Err(RuntimeCatalogError::Bounds);
        }
        values.push(parse(&entry?)?);
        Ok::<_, RuntimeCatalogError>(())
    })?;
    Ok(values)
}

pub(super) fn only_fields(
    map_value: MapRef<'_>,
    allowed: &[u32],
) -> Result<(), RuntimeCatalogError> {
    map_value.field_positions()?.try_for_each(|entry| {
        let (key, _) = entry?;
        match key {
            KeyRef::Field(id) if allowed.contains(&id.value()) => Ok(()),
            KeyRef::Field(_) | KeyRef::Name(_) => Err(RuntimeCatalogError::Capability),
        }
    })
}

pub(super) fn optional_id_path(
    fields: MapRef<'_>,
    key: u32,
) -> Result<Option<Box<[FieldId]>>, RuntimeCatalogError> {
    match fields.get_field(FieldId::new(key)?)? {
        Some(ValueRef::Null) | None => Ok(None),
        Some(value) => Ok(Some(id_path(list_value(&value)?)?)),
    }
}

pub(super) fn id_path(list: ListRef<'_>) -> Result<Box<[FieldId]>, RuntimeCatalogError> {
    let fields = selected_path(list)?;
    if fields.is_empty() {
        return Err(RuntimeCatalogError::Capability);
    }
    Ok(fields)
}

pub(super) fn selected_path(list: ListRef<'_>) -> Result<Box<[FieldId]>, RuntimeCatalogError> {
    let fields = bounded(
        list,
        |value| {
            let raw = integer_value(value)?;
            let number = u32::try_from(raw).map_err(|_| RuntimeCatalogError::Capability)?;
            FieldId::new(number).map_err(RuntimeCatalogError::Record)
        },
        8,
    )?;
    Ok(fields.into_boxed_slice())
}

mod relation_modes;

pub(super) fn coverage(
    list: ListRef<'_>,
) -> Result<Vec<super::super::KindCoverage>, RuntimeCatalogError> {
    let entries = bounded(list, coverage_entry, MAX_ITEMS)?;
    let mut names = BTreeSet::new();
    let unique = entries.iter().all(|entry| {
        entry
            .cfn_type
            .as_ref()
            .is_none_or(|name| names.insert(name))
    });
    if !unique {
        return Err(RuntimeCatalogError::Capability);
    }
    Ok(entries)
}

fn coverage_entry(value: &ValueRef<'_>) -> Result<super::super::KindCoverage, RuntimeCatalogError> {
    let fields = map(value)?;
    let cfn_type = optional_text(&fields, 1)?;
    let kind = optional_text(&fields, 2)?
        .map(|item_value| crate::inventory::Kind::parse(&item_value))
        .transpose()?;
    let mapped = boolean(&fields, 3)?;
    let reason = optional_text(&fields, 4)?;
    let api_only = boolean(&fields, 5)?;
    only_fields(fields, &[1, 2, 3, 4, 5])?;
    if mapped != kind.is_some() || mapped == reason.is_some() || api_only != cfn_type.is_none() {
        return Err(RuntimeCatalogError::Capability);
    }
    Ok(super::super::KindCoverage {
        cfn_type,
        kind,
        mapped,
        reason,
        api_only,
    })
}
pub(super) fn decisions_parsed(
    list: ListRef<'_>,
    services: &super::services::Services<'_>,
) -> Result<Vec<ReviewDecision>, RuntimeCatalogError> {
    let decisions = bounded(list, |entry| decision(entry), MAX_ITEMS)?;
    decisions
        .iter()
        .map(decision_key)
        .try_for_each(|(service, operation)| services.operation(service, operation).map(|_| ()))?;
    Ok(decisions)
}

pub(super) fn validate_decision_plans(
    decisions: &[ReviewDecision],
    plans: &[super::super::CallablePlan<'_>],
) -> Result<(), RuntimeCatalogError> {
    let plan_keys = plans
        .iter()
        .map(|plan| (plan.service_name(), plan.operation_name()))
        .collect::<Vec<_>>();
    if decisions_match_plan_keys(decisions, &plan_keys) {
        Ok(())
    } else {
        Err(RuntimeCatalogError::Capability)
    }
}

fn decisions_match_plan_keys(decisions: &[ReviewDecision], plan_keys: &[(&str, &str)]) -> bool {
    let decision_keys = decisions.iter().map(decision_key).collect::<BTreeSet<_>>();
    let callable_keys = decisions
        .iter()
        .filter(|value| value.disposition == ReviewDisposition::Callable)
        .map(decision_key)
        .collect::<BTreeSet<_>>();
    let callable_count = decisions
        .iter()
        .filter(|value| value.disposition == ReviewDisposition::Callable)
        .count();
    let plan_key_set = plan_keys.iter().copied().collect::<BTreeSet<_>>();
    decision_keys.len() == decisions.len()
        && callable_keys.len() == callable_count
        && plan_key_set.len() == plan_keys.len()
        && plan_key_set == callable_keys
}

const fn decision_key(value: &ReviewDecision) -> (&str, &str) {
    (value.service.as_str(), value.operation.as_str())
}

fn decision<'a>(
    value_input: impl std::borrow::Borrow<ValueRef<'a>>,
) -> Result<ReviewDecision, RuntimeCatalogError> {
    let value = value_input.borrow();
    let fields = IndexedFields::<4>::new(map(value)?)?;
    fields.only_fields(&[1, 2, 3, 4])?;
    let kind = fields.integer(3)?;
    let reason = match fields.get(4)? {
        Some(ValueRef::Null) | None => None,
        Some(reason_value) => Some(text_value(&reason_value)?),
    };
    let disposition = match kind {
        0 if reason.is_none() => ReviewDisposition::Callable,
        1 => ReviewDisposition::Denied {
            reason: reason.ok_or(RuntimeCatalogError::Capability)?,
        },
        2 => ReviewDisposition::Deferred {
            reason: reason.ok_or(RuntimeCatalogError::Capability)?,
        },
        3 if reason.is_none() => ReviewDisposition::Unclassified,
        4.. => return Err(RuntimeCatalogError::Capability),
    };
    Ok(ReviewDecision {
        service: fields.text(1)?,
        operation: fields.text(2)?,
        disposition,
    })
}

fn optional_text(map_value: &MapRef<'_>, key: u32) -> Result<Option<String>, RuntimeCatalogError> {
    match map_value.get_field(FieldId::new(key)?)? {
        Some(ValueRef::Null) | None => Ok(None),
        Some(value) => text_value(&value).map(Some),
    }
}

fn boolean(map_value: &MapRef<'_>, key: u32) -> Result<bool, RuntimeCatalogError> {
    match map_value.get_field(FieldId::new(key)?)? {
        Some(ValueRef::Bool(value)) => Ok(value),
        Some(ValueRef::Bool(_)) | Some(ValueRef::Bytes(_)) | Some(ValueRef::Float(_)) | Some(ValueRef::Int(_)) | Some(ValueRef::List(_)) | Some(ValueRef::Map(_)) | Some(ValueRef::Null) | Some(ValueRef::Text(_)) | Some(ValueRef::Time(_)) | None => Err(RuntimeCatalogError::Capability),
    }
}
#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn callable_plan_keys_must_equal_callable_decision_keys() {
        let decisions = [
            ReviewDecision {
                service: "svc".to_owned(),
                operation: "A".to_owned(),
                disposition: ReviewDisposition::Callable,
            },
            ReviewDecision {
                service: "svc".to_owned(),
                operation: "B".to_owned(),
                disposition: ReviewDisposition::Callable,
            },
            ReviewDecision {
                service: "svc".to_owned(),
                operation: "C".to_owned(),
                disposition: ReviewDisposition::Denied {
                    reason: "denied".to_owned(),
                },
            },
        ];
        assert!(!decisions_match_plan_keys(
            &decisions,
            &[("svc", "A"), ("svc", "C")]
        ));
    }

    #[test]
    fn duplicate_plan_keys_are_rejected() {
        let decisions = [
            ReviewDecision {
                service: "svc".to_owned(),
                operation: "A".to_owned(),
                disposition: ReviewDisposition::Callable,
            },
            ReviewDecision {
                service: "svc".to_owned(),
                operation: "B".to_owned(),
                disposition: ReviewDisposition::Callable,
            },
        ];
        assert!(!decisions_match_plan_keys(
            &decisions,
            &[("svc", "A"), ("svc", "A")]
        ));
    }

    #[test]
    fn decision_reason_must_match_disposition() -> Result<(), RuntimeCatalogError> {
        use crate::record::{Key, Record, Value};
        let encode = |entries: Vec<(u32, Value)>| -> Result<ReviewDecision, RuntimeCatalogError> {
            let map = entries
                .into_iter()
                .map(|(k, v)| Ok((Key::Field(FieldId::new(k)?), v)))
                .collect::<Result<_, RuntimeCatalogError>>()?;
            let record = Record::encode(&Value::Map(map))?;
            decision(ValueRef::Map(record.root()))
        };
        let base = |d: i64, r: Option<&str>| {
            let mut v = vec![
                (1, Value::Text("s3".into())),
                (2, Value::Text("ListBuckets".into())),
                (3, Value::Int(d)),
            ];
            if let Some(reason) = r {
                v.push((4, Value::Text(reason.into())));
            }
            v
        };
        assert!(matches!(
            encode(base(0, None))?.disposition,
            ReviewDisposition::Callable
        ));
        assert!(matches!(
            encode(base(3, None))?.disposition,
            ReviewDisposition::Unclassified
        ));
        assert!(matches!(
            encode(base(1, Some("unsafe")))?.disposition,
            ReviewDisposition::Denied { .. }
        ));
        assert!(matches!(
            encode(base(2, Some("later")))?.disposition,
            ReviewDisposition::Deferred { .. }
        ));
        for bad in [
            base(0, Some("unexpected")),
            base(3, Some("unexpected")),
            base(1, None),
            base(2, None),
        ] {
            assert!(matches!(encode(bad), Err(RuntimeCatalogError::Capability)));
        }
        Ok(())
    }
}

#[cfg(test)]
mod invariant_tests;
