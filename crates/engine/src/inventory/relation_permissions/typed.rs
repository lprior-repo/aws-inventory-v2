use super::{PermissionError, matches_reference, scalar};
use crate::inventory::WorkLease;
use inventory_core::{
    catalog::runtime::{RelationPathMode, RelationSource, RelationTargetMode, RelationshipPlan},
    inventory::{
        Edge, Observation, ReferenceComponent, ReferenceTarget, ReferenceTargetInput, ResourceId,
        UnresolvedReference,
    },
    record::{FieldId, MapRef, ValueRef},
};
use std::borrow::Cow;

fn request_root<'a>(bindings: &'a [u8]) -> Result<MapRef<'a>, PermissionError> {
    if bindings.is_empty() {
        return Ok(MapRef::from_bytes_bounded(&[0xA0])?);
    }
    Ok(MapRef::from_bytes_bounded(bindings)?)
}

pub(super) fn source_value<'a>(
    source_mode: RelationSource,
    path_mode: RelationPathMode,
    path: &[FieldId],
    lease: &'a WorkLease,
    source: &'a Observation,
) -> Result<Option<Cow<'a, str>>, PermissionError> {
    if source_mode == RelationSource::Parent {
        return Ok(lease
            .scope()
            .parent()
            .map(|parent| Cow::Borrowed(parent.id.as_str())));
    }
    let root = match source_mode {
        RelationSource::SelectedOutput => source.record().root(),
        RelationSource::Request => request_root(lease.bindings())?,
        RelationSource::Parent => return Ok(None),
    };
    if (path_mode == RelationPathMode::RootText) != path.is_empty() {
        return Ok(None);
    }
    Ok(match scalar(root, path)? {
        Some(ValueRef::Text(value)) => Some(Cow::Borrowed(value)),
        Some(ValueRef::Int(value)) if source_mode == RelationSource::SelectedOutput => {
            Some(Cow::Owned(value.to_string()))
        }
        Some(ValueRef::Int(_))
        | Some(ValueRef::Null)
        | Some(ValueRef::Bool(_))
        | Some(ValueRef::Float(_))
        | Some(ValueRef::Bytes(_))
        | Some(ValueRef::Time(_))
        | Some(ValueRef::List(_))
        | Some(ValueRef::Map(_))
        | None => None,
    })
}

fn primary_matches(
    rule: &RelationshipPlan,
    lease: &WorkLease,
    source: &Observation,
    value: &str,
) -> Result<bool, PermissionError> {
    if rule.source != RelationSource::Parent {
        if (rule.source_path_mode == RelationPathMode::RootText) != rule.source_path.is_empty()
            || rule.source_path.len() > 8
        {
            return Ok(false);
        }
        let root = match rule.source {
            RelationSource::SelectedOutput => source.record().root(),
            RelationSource::Request => request_root(lease.bindings())?,
            RelationSource::Parent => return Ok(false),
        };
        if rule.source_path.is_empty() {
            return Ok(source_value(
                rule.source,
                rule.source_path_mode,
                &rule.source_path,
                lease,
                source,
            )?
            .is_some_and(|actual| actual == value));
        }
        return nested_path_matches(NestedPathMatch {
            root,
            path: &rule.source_path,
            expected: value,
            allow_integer: rule.source == RelationSource::SelectedOutput,
            allow_text_list: rule.components.is_empty(),
        });
    }
    Ok(source_value(
        rule.source,
        rule.source_path_mode,
        &rule.source_path,
        lease,
        source,
    )?
    .is_some_and(|actual| actual == value))
}

struct NestedPathMatch<'a> {
    root: MapRef<'a>,
    path: &'a [FieldId],
    expected: &'a str,
    allow_integer: bool,
    allow_text_list: bool,
}

fn nested_path_matches(NestedPathMatch { root, path, expected, allow_integer, allow_text_list }: NestedPathMatch<'_>) -> Result<bool, PermissionError> {
    nested_value_matches(NestedValueMatch {
        current: &ValueRef::Map(root),
        path,
        expected,
        allow_integer,
        allow_text_list,
    })
}

struct NestedValueMatch<'a> {
    current: &'a ValueRef<'a>,
    path: &'a [FieldId],
    expected: &'a str,
    allow_integer: bool,
    allow_text_list: bool,
}

fn nested_value_matches(NestedValueMatch { current, path, expected, allow_integer, allow_text_list }: NestedValueMatch<'_>) -> Result<bool, PermissionError> {
    let Some((&field, remaining)) = path.split_first() else {
        return terminal_value_matches(current, expected, allow_integer, allow_text_list);
    };
    match current {
        ValueRef::Map(map) => match map.get_field(field)? {
            Some(value) => {
                nested_value_matches(NestedValueMatch {
                    current: &value,
                    path: remaining,
                    expected,
                    allow_integer,
                    allow_text_list,
                })
            }
            None => Ok(false),
        },
        ValueRef::List(values) => {
            let mut found = false;
            for member in values.try_iter()? {
                let resolved_member = member?;
                match resolved_member {
                    ValueRef::Null => {}
                    ValueRef::Map(_) => {
                        found |= nested_value_matches(NestedValueMatch {
                            current: &resolved_member,
                            path,
                            expected,
                            allow_integer,
                            allow_text_list,
                        })?;
                    }
                    ValueRef::Bool(_)
                    | ValueRef::Int(_)
                    | ValueRef::Float(_)
                    | ValueRef::Text(_)
                    | ValueRef::Bytes(_)
                    | ValueRef::Time(_)
                    | ValueRef::List(_) => {
                        return Err(PermissionError::Invalid(
                            "relationship source list element is not modeled structure",
                        ));
                    }
                }
            }
            Ok(found)
        }
        ValueRef::Null => Ok(false),
        ValueRef::Bool(_)
        | ValueRef::Int(_)
        | ValueRef::Float(_)
        | ValueRef::Text(_)
        | ValueRef::Bytes(_)
        | ValueRef::Time(_) => Err(PermissionError::Invalid(
            "relationship source path intermediate is not modeled structure",
        )),
    }
}

fn terminal_value_matches(
    current: &ValueRef<'_>,
    expected: &str,
    allow_integer: bool,
    allow_text_list: bool,
) -> Result<bool, PermissionError> {
    match current {
        ValueRef::Text(value) => Ok(*value == expected),
        ValueRef::Int(value) if allow_integer => Ok(value.to_string() == expected),
        ValueRef::List(values) if allow_text_list => text_list_matches(*values, expected),
        ValueRef::Null
        | ValueRef::Bool(_)
        | ValueRef::Int(_)
        | ValueRef::Float(_)
        | ValueRef::Bytes(_)
        | ValueRef::Time(_)
        | ValueRef::List(_)
        | ValueRef::Map(_) => Ok(false),
    }
}

fn text_list_matches(
    values: inventory_core::record::ListRef<'_>,
    expected: &str,
) -> Result<bool, PermissionError> {
    let mut found = false;
    for member in values.try_iter()? {
        match member? {
            ValueRef::Null => {}
            ValueRef::Text(value) => found |= !value.is_empty() && value == expected,
            ValueRef::Bool(_)
            | ValueRef::Int(_)
            | ValueRef::Float(_)
            | ValueRef::Bytes(_)
            | ValueRef::Time(_)
            | ValueRef::List(_)
            | ValueRef::Map(_) => {
                return Err(PermissionError::Invalid(
                    "relationship source list element is not modeled text",
                ));
            }
        }
    }
    Ok(found)
}

pub(super) fn source_matches(
    rule: &RelationshipPlan,
    lease: &WorkLease,
    source: &Observation,
    reference: &UnresolvedReference,
) -> Result<bool, PermissionError> {
    if rule.source == RelationSource::Parent
        && !lease.scope().parent().is_some_and(|parent| {
            parent.account == *reference.target.account()
                && parent.region == *reference.target.region()
                && parent.kind == *reference.target.kind()
                && parent.id == *reference.target.value()
        })
    {
        return Ok(false);
    }
    if let Some(guard) = &rule.guard
        && !source_value(guard.source, guard.path_mode, &guard.path, lease, source)?
            .is_some_and(|value| value == guard.equals)
    {
        return Ok(false);
    }
    if !primary_matches(rule, lease, source, reference.target.value().as_str())? {
        return Ok(false);
    }
    rule.components
        .iter()
        .zip(reference.target.components())
        .try_fold(true, |matches, (item_rule, term)| {
            if !matches {
                return Ok(false);
            }
            if item_rule.source == RelationSource::Parent
                && !lease.scope().parent().is_some_and(|parent| {
                    parent.account == *reference.target.account()
                        && parent.region == *reference.target.region()
                        && parent.kind == *reference.target.kind()
                        && parent.id == term.value
                })
            {
                return Ok(false);
            }
            Ok(source_value(
                item_rule.source,
                item_rule.source_path_mode,
                &item_rule.source_path,
                lease,
                source,
            )?
            .is_some_and(|value| value == term.value.as_str()))
        })
}

fn reference_components(
    rule: &RelationshipPlan,
    lease: &WorkLease,
    source: &Observation,
) -> Result<Option<Vec<ReferenceComponent>>, PermissionError> {
    rule.components
        .iter()
        .map(|term| {
            source_value(
                term.source,
                term.source_path_mode,
                &term.source_path,
                lease,
                source,
            )?
            .map(|item_value| {
                Ok(ReferenceComponent {
                    mode: term.target_mode,
                    path: term.target_path.clone(),
                    value: ResourceId::parse(&item_value)?,
                })
            })
            .transpose()
        })
        .collect::<Result<Option<Vec<_>>, PermissionError>>()
}

pub(super) fn rule_reference(
    rule: &RelationshipPlan,
    lease: &WorkLease,
    source: &Observation,
    target: &Observation,
    edge: &Edge,
) -> Result<Option<UnresolvedReference>, PermissionError> {
    let kind_matches = if rule.source == RelationSource::Parent {
        rule.target_kinds.contains(&edge.to.kind)
    } else {
        rule.target_kind == edge.to.kind && rule.target_kinds.len() == 1
    };
    if rule.source_kind != edge.from.kind || rule.relation != edge.relation || !kind_matches {
        return Ok(None);
    }
    let Some(value) = target_value(
        rule.target_mode,
        &rule.target_path,
        target,
        lease.bindings(),
    )?
    else {
        return Ok(None);
    };
    let Some(present_components) = reference_components(rule, lease, source)? else {
        return Ok(None);
    };
    let next_target = ReferenceTarget::typed(ReferenceTargetInput {
        account: edge.to.account.clone(),
        region: edge.to.region.clone(),
        kind: edge.to.kind.clone(),
        path: rule.target_path.to_vec(),
        value: ResourceId::parse(value)?,
        mode: rule.target_mode,
    })?
    .with_components(present_components)?;
    let inner_target = if rule.target_kinds.len() > 1 {
        next_target.with_candidate_kinds(rule.target_kinds.to_vec())?
    } else {
        next_target
    };
    let reference = UnresolvedReference {
        from: edge.from.clone(),
        relation: edge.relation.clone(),
        source: edge.source,
        target: inner_target,
    };
    if matches_reference(rule, &reference) && source_matches(rule, lease, source, &reference)? {
        Ok(Some(reference))
    } else {
        Ok(None)
    }
}

fn target_value<'a>(
    mode: RelationTargetMode,
    path: &[FieldId],
    target: &'a Observation,
    request: &'a [u8],
) -> Result<Option<&'a str>, PermissionError> {
    let root = match mode {
        RelationTargetMode::CanonicalId => return Ok(Some(target.key().id.as_str())),
        RelationTargetMode::SelectedFields | RelationTargetMode::SelectedRootText => {
            target.record().root()
        }
        RelationTargetMode::BoundContextFields | RelationTargetMode::BoundContextRootText => {
            request_root(request)?
        }
    };
    Ok(match scalar(root, path)? {
        Some(ValueRef::Text(value)) => Some(value),
        Some(ValueRef::Null)
        | Some(ValueRef::Bool(_))
        | Some(ValueRef::Int(_))
        | Some(ValueRef::Float(_))
        | Some(ValueRef::Bytes(_))
        | Some(ValueRef::Time(_))
        | Some(ValueRef::List(_))
        | Some(ValueRef::Map(_))
        | None => None,
    })
}

pub(super) fn reference_matches_observation(
    reference: &UnresolvedReference,
    target: &Observation,
    request: &[u8],
) -> Result<bool, PermissionError> {
    let primary = (
        reference.target.mode(),
        reference.target.path(),
        reference.target.value(),
    );
    std::iter::once(primary)
        .chain(
            reference
                .target
                .components()
                .iter()
                .map(|term| (term.mode, term.path.as_ref(), &term.value)),
        )
        .try_fold(true, |matches, (mode, path, value)| {
            if !matches {
                return Ok(false);
            }
            Ok(target_value(mode, path, target, request)?
                .is_some_and(|text| text == value.as_str()))
        })
}

#[cfg(test)]
#[path = "typed_tests.rs"]
mod typed_tests;
