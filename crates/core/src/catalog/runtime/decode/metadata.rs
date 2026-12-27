use super::super::{ReviewDecision, ReviewDisposition};
use super::{RuntimeCatalogError, integer_value, list_value, lookup, map, text_value};
use crate::record::{FieldId, KeyRef, ListRef, MapRef, ValueRef};
use std::collections::BTreeSet;
mod relations;
pub(super) use relations::read as relations;

pub(super) const MAX_ITEMS: usize = 65_536;
pub(super) const MAX_COLUMNS: usize = 4096;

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
            match key {
                KeyRef::Field(id) => {
                    let Some(index) = id
                        .value()
                        .checked_sub(1)
                        .and_then(|index| usize::try_from(index).ok().filter(|index| *index < N))
                    else {
                        has_out_of_range_field = true;
                        continue;
                    };
                    *positions
                        .get_mut(index)
                        .ok_or(RuntimeCatalogError::Bounds)? =
                        u32::try_from(position).map_err(|_| RuntimeCatalogError::Bounds)?;
                }
                KeyRef::Name(_) => has_other_key = true,
            }
        }
        Ok(Self {
            map,
            positions,
            has_other_key,
            has_out_of_range_field,
        })
    }

    pub(super) fn map(self) -> MapRef<'a> {
        self.map
    }

    pub(super) fn get(self, key: u32) -> Result<Option<ValueRef<'a>>, RuntimeCatalogError> {
        if let Some(index) = key
            .checked_sub(1)
            .and_then(|index| usize::try_from(index).ok().filter(|index| *index < N))
        {
            let position = *self
                .positions
                .get(index)
                .ok_or(RuntimeCatalogError::Bounds)?;
            if position == 0 {
                return Ok(None);
            }
            let position = usize::try_from(position).map_err(|_| RuntimeCatalogError::Bounds)?;
            return self
                .map
                .indexed_value(position)
                .map(Some)
                .map_err(Into::into);
        }
        Ok(self.map.get_field(FieldId::new(key)?)?)
    }

    pub(super) fn required(self, key: u32) -> Result<ValueRef<'a>, RuntimeCatalogError> {
        self.get(key)?.ok_or(RuntimeCatalogError::Capability)
    }

    pub(super) fn integer(self, key: u32) -> Result<i64, RuntimeCatalogError> {
        integer_value(self.required(key)?)
    }

    pub(super) fn text(self, key: u32) -> Result<String, RuntimeCatalogError> {
        text_value(self.required(key)?)
    }

    pub(super) fn list(self, key: u32) -> Result<ListRef<'a>, RuntimeCatalogError> {
        list_value(self.required(key)?)
    }

    pub(super) fn map_field(self, key: u32) -> Result<MapRef<'a>, RuntimeCatalogError> {
        map(self.required(key)?)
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
    integer_value(lookup(map_value, key)?)
}

pub(super) fn text(map_value: MapRef<'_>, key: u32) -> Result<String, RuntimeCatalogError> {
    text_value(lookup(map_value, key)?)
}

pub(super) fn list(map_value: MapRef<'_>, key: u32) -> Result<ListRef<'_>, RuntimeCatalogError> {
    list_value(lookup(map_value, key)?)
}

pub(super) fn map_field(
    map_value: MapRef<'_>,
    key: u32,
) -> Result<MapRef<'_>, RuntimeCatalogError> {
    map(lookup(map_value, key)?)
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
        _ => Err(RuntimeCatalogError::Capability),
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
        _ => Err(RuntimeCatalogError::Capability),
    }
}

pub(super) fn optional_id_list(
    map_value: MapRef<'_>,
    key: u32,
) -> Result<Option<Box<[FieldId]>>, RuntimeCatalogError> {
    match map_value.get_field(FieldId::new(key)?)? {
        Some(ValueRef::List(path)) => Ok(Some(id_path(path)?)),
        Some(ValueRef::Null) | None => Ok(None),
        _ => Err(RuntimeCatalogError::Capability),
    }
}
pub(super) fn bounded<T>(
    list: ListRef<'_>,
    mut parse: impl FnMut(ValueRef<'_>) -> Result<T, RuntimeCatalogError>,
    limit: usize,
) -> Result<Vec<T>, RuntimeCatalogError> {
    let mut values = Vec::new();
    list.iter()?.try_for_each(|entry| {
        if values.len() >= limit {
            return Err(RuntimeCatalogError::Bounds);
        }
        values.push(parse(entry?)?);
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
            _ => Err(RuntimeCatalogError::Capability),
        }
    })
}

pub(super) fn optional_id_path(
    fields: MapRef<'_>,
    key: u32,
) -> Result<Option<Box<[FieldId]>>, RuntimeCatalogError> {
    match fields.get_field(FieldId::new(key)?)? {
        Some(ValueRef::Null) | None => Ok(None),
        Some(value) => Ok(Some(id_path(list_value(value)?)?)),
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
            .is_none_or(|name| names.insert(name.clone()))
    });
    if !unique {
        return Err(RuntimeCatalogError::Capability);
    }
    Ok(entries)
}

fn coverage_entry(value: ValueRef<'_>) -> Result<super::super::KindCoverage, RuntimeCatalogError> {
    let fields = map(value)?;
    let cfn_type = optional_text(&fields, 1)?;
    let kind = optional_text(&fields, 2)?
        .map(|value| crate::inventory::Kind::parse(&value))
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
pub(super) fn decisions(
    list: ListRef<'_>,
    plans: &[super::super::CallablePlan<'_>],
    services: &super::services::Services<'_>,
) -> Result<Vec<ReviewDecision>, RuntimeCatalogError> {
    let decisions = bounded(list, decision, MAX_ITEMS)?;
    decisions
        .iter()
        .map(decision_key)
        .try_for_each(|(service, operation)| services.operation(service, operation).map(|_| ()))?;
    validate_decision_plans(&decisions, plans)?;
    Ok(decisions)
}

fn validate_decision_plans(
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

fn decision_key(value: &ReviewDecision) -> (&str, &str) {
    (value.service.as_str(), value.operation.as_str())
}

fn decision(value: ValueRef<'_>) -> Result<ReviewDecision, RuntimeCatalogError> {
    let fields = map(value)?;
    let disposition = match integer(fields, 3)? {
        0 => ReviewDisposition::Callable,
        1 => ReviewDisposition::Denied {
            reason: required_reason(fields)?,
        },
        2 => ReviewDisposition::Deferred {
            reason: required_reason(fields)?,
        },
        3 => ReviewDisposition::Unclassified,
        _ => return Err(RuntimeCatalogError::Capability),
    };
    if matches!(
        disposition,
        ReviewDisposition::Callable | ReviewDisposition::Unclassified
    ) && optional_text(&fields, 4)?.is_some()
    {
        return Err(RuntimeCatalogError::Capability);
    }
    only_fields(fields, &[1, 2, 3, 4])?;
    Ok(ReviewDecision {
        service: text(fields, 1)?,
        operation: text(fields, 2)?,
        disposition,
    })
}

fn required_reason(fields: MapRef<'_>) -> Result<String, RuntimeCatalogError> {
    optional_text(&fields, 4)?.ok_or(RuntimeCatalogError::Capability)
}

fn optional_text(map_value: &MapRef<'_>, key: u32) -> Result<Option<String>, RuntimeCatalogError> {
    match map_value.get_field(FieldId::new(key)?)? {
        Some(ValueRef::Text(value)) if !value.is_empty() && value.len() <= 16_384 => {
            Ok(Some(value.to_owned()))
        }
        Some(ValueRef::Null) | None => Ok(None),
        _ => Err(RuntimeCatalogError::Capability),
    }
}

fn boolean(map_value: &MapRef<'_>, key: u32) -> Result<bool, RuntimeCatalogError> {
    match map_value.get_field(FieldId::new(key)?)? {
        Some(ValueRef::Bool(value)) => Ok(value),
        _ => Err(RuntimeCatalogError::Capability),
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
}
