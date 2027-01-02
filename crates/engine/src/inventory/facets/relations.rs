mod encode;

pub(in crate::inventory) use encode::encode;

use super::super::StoreError;
use super::merge::{Path, dependency_paths, encode_paths};
use inventory_core::inventory::{Relation, ResourceId, ResourceKey, UnresolvedReference};
use inventory_core::record::{FieldId, Key, Record, Value, ValueRef};
use std::{collections::BTreeMap, sync::Arc};

pub(in crate::inventory) struct RelationDecode<'a> {
    pub record: &'a Record,
    pub from: &'a ResourceKey,
    pub facet: usize,
    pub owners: &'a BTreeMap<Path, usize>,
    pub source_facet: &'a Arc<[u8]>,
    pub source_authority: Option<&'a [u8; 32]>,
}

pub(in crate::inventory) fn decode(
    decode: RelationDecode<'_>,
) -> Result<
    Vec<(
        UnresolvedReference,
        Option<ResourceId>,
        super::super::relation_permissions::ReferenceProvenance,
    )>,
    StoreError,
> {
    let RelationDecode {
        record,
        from,
        facet,
        owners,
        source_facet,
        source_authority,
    } = decode;
    list(record, 2)?
        .try_iter()?
        .map(|entry| {
            let values = values(&entry?)?;
            let authority = match values.get(7) {
                Some(ValueRef::Bytes(bytes)) => <[u8; 32]>::try_from(*bytes).map_err(|_| {
                    StoreError::Invalid("checked facet source authority is not 32 bytes")
                })?,
                Some(ValueRef::Null)
                | Some(ValueRef::Bool(_))
                | Some(ValueRef::Int(_))
                | Some(ValueRef::Float(_))
                | Some(ValueRef::Text(_))
                | Some(ValueRef::Time(_))
                | Some(ValueRef::List(_))
                | Some(ValueRef::Map(_))
                | None => {
                    return Err(StoreError::Invalid(
                        "checked facet source authority is absent or invalid",
                    ));
                }
            };
            let inner_source_authority = *source_authority.ok_or(StoreError::Invalid(
                "checked SQL facet source authority is absent",
            ))?;
            if !owns_dependencies(values.get(4), facet, owners)? {
                return Ok(None);
            }
            let target = key(&values)?;
            let target_path = target_path(values.get(3))?;
            let candidates = candidate_kinds(values.get(5))?;
            let inner_target = super::super::reference_candidates::decode_target(
                super::super::reference_candidates::TypedTarget {
                    account: target.account,
                    region: target.region,
                    kind: target.kind,
                    bytes: &target_path,
                    value: target.id,
                },
            )?;
            let inner_target_2 = if let Some(present_candidates) = candidates {
                inner_target.with_candidate_kinds(present_candidates)?
            } else {
                inner_target
            };
            let pin = target_pin(values.get(6))?;
            let provenance = super::super::relation_permissions::ReferenceProvenance {
                authority,
                source_facet: Arc::clone(source_facet),
                source_authority: inner_source_authority,
            };
            Ok(Some((
                UnresolvedReference {
                    from: from.clone(),
                    relation: relation(&values)?,
                    source: source(&values)?,
                    target: inner_target_2,
                },
                pin,
                provenance,
            )))
        })
        .filter_map(Result::transpose)
        .collect::<Result<Vec<_>, StoreError>>()
}

fn target_path(value: Option<&ValueRef<'_>>) -> Result<Vec<u8>, StoreError> {
    match value {
        Some(ValueRef::Bytes(bytes)) => Ok(bytes.to_vec()),
        Some(ValueRef::List(path)) => {
            let fields = path
                .try_iter()?
                .map(|entry| target_field(&entry?))
                .collect::<Result<Vec<_>, StoreError>>()?;
            Ok(super::super::commit::reference_path(&fields))
        }
        Some(ValueRef::Null)
        | Some(ValueRef::Bool(_))
        | Some(ValueRef::Int(_))
        | Some(ValueRef::Float(_))
        | Some(ValueRef::Text(_))
        | Some(ValueRef::Time(_))
        | Some(ValueRef::Map(_))
        | None => Err(StoreError::Invalid("facet target path is absent")),
    }
}

fn target_field(value: &ValueRef<'_>) -> Result<FieldId, StoreError> {
    let ValueRef::Int(int_value) = *value else {
        return Err(StoreError::Invalid("facet target path is invalid"));
    };
    let id = u32::try_from(int_value)
        .map_err(|_| StoreError::Invalid("facet target path exceeds bounds"))?;
    Ok(FieldId::new(id)?)
}

fn candidate_kinds(
    value: Option<&ValueRef<'_>>,
) -> Result<Option<Vec<inventory_core::inventory::Kind>>, StoreError> {
    let list = match value {
        Some(ValueRef::List(list)) if list.count()? <= 64 => list,
        None | Some(ValueRef::Null) => return Ok(None),
        Some(ValueRef::Bool(_))
        | Some(ValueRef::Int(_))
        | Some(ValueRef::Float(_))
        | Some(ValueRef::Text(_))
        | Some(ValueRef::Bytes(_))
        | Some(ValueRef::Time(_))
        | Some(ValueRef::Map(_))
        | Some(ValueRef::List(_)) => {
            return Err(StoreError::Invalid(
                "facet reference candidates are absent or excessive",
            ));
        }
    };
    list.try_iter()?
        .map(|candidate| {
            let ValueRef::Text(kind) = candidate? else {
                return Err(StoreError::Invalid("facet reference candidate is invalid"));
            };
            Ok(inventory_core::inventory::Kind::parse(kind)?)
        })
        .collect::<Result<Vec<_>, StoreError>>()
        .map(Some)
}

fn target_pin(value: Option<&ValueRef<'_>>) -> Result<Option<ResourceId>, StoreError> {
    match value {
        Some(ValueRef::Null) => Ok(None),
        Some(ValueRef::Text(id)) => Ok(Some(ResourceId::parse(id)?)),
        Some(ValueRef::Bool(_))
        | Some(ValueRef::Int(_))
        | Some(ValueRef::Float(_))
        | Some(ValueRef::Bytes(_))
        | Some(ValueRef::Time(_))
        | Some(ValueRef::List(_))
        | Some(ValueRef::Map(_))
        | None => Err(StoreError::Invalid(
            "checked facet target pin is absent or invalid",
        )),
    }
}

fn encode_dependencies(dependencies: Option<Vec<Vec<Vec<FieldId>>>>) -> Result<Value, StoreError> {
    let Some(groups) = dependencies else {
        return Ok(Value::Null);
    };
    Ok(Value::List(
        groups
            .into_iter()
            .map(|item_dependencies| {
                let paths = item_dependencies
                    .into_iter()
                    .map(|path| path.into_iter().map(Key::Field).collect::<Vec<_>>())
                    .collect::<Vec<_>>();
                Ok(Value::Bytes(
                    encode_paths(paths.iter().map(Vec::as_slice))?.into_bytes(),
                ))
            })
            .collect::<Result<Vec<_>, StoreError>>()?,
    ))
}

fn owns_dependencies(
    value: Option<&ValueRef<'_>>,
    facet: usize,
    owners: &BTreeMap<Path, usize>,
) -> Result<bool, StoreError> {
    match value {
        Some(ValueRef::Null) => Ok(true),
        Some(ValueRef::Bytes(bytes)) => {
            let paths = dependency_paths(&Record::from_bytes(bytes.to_vec())?)?;
            Ok(paths.iter().any(|path| owns_path(path, facet, owners)))
        }
        Some(ValueRef::List(groups)) if (1..=64).contains(&groups.count()?) => {
            groups.try_iter()?.try_fold(false, |owned, group| {
                let ValueRef::Bytes(bytes) = group? else {
                    return Err(StoreError::Invalid("checked dependency group is invalid"));
                };
                let paths = dependency_paths(&Record::from_bytes(bytes.to_vec())?)?;
                if paths.is_empty() {
                    return Err(StoreError::Invalid("checked dependency group is empty"));
                }
                Ok(owned || paths.iter().all(|path| owns_path(path, facet, owners)))
            })
        }
        Some(ValueRef::Bool(_))
        | Some(ValueRef::Int(_))
        | Some(ValueRef::Float(_))
        | Some(ValueRef::Text(_))
        | Some(ValueRef::Time(_))
        | Some(ValueRef::Map(_))
        | Some(ValueRef::List(_))
        | None => Err(StoreError::Invalid(
            "checked facet relationship dependencies are absent",
        )),
    }
}

fn owns_path(dependency: &[Key], facet: usize, owners: &BTreeMap<Path, usize>) -> bool {
    let mut covered = owners
        .range::<[Key], _>((
            std::ops::Bound::Included(dependency),
            std::ops::Bound::Unbounded,
        ))
        .take_while(|(path, _)| path.starts_with(dependency))
        .peekable();
    if covered.peek().is_some() {
        return covered.all(|(_, owner)| *owner == facet);
    }
    (0..dependency.len())
        .rev()
        .find_map(|length| {
            dependency
                .get(..length)
                .and_then(|prefix| owners.get(prefix))
        })
        .is_some_and(|owner| *owner == facet)
}

fn list(record: &Record, field: u32) -> Result<inventory_core::record::ListRef<'_>, StoreError> {
    match record.root().get_field(FieldId::new(field)?)? {
        Some(ValueRef::List(list)) => Ok(list),
        Some(ValueRef::Null)
        | Some(ValueRef::Bool(_))
        | Some(ValueRef::Int(_))
        | Some(ValueRef::Float(_))
        | Some(ValueRef::Text(_))
        | Some(ValueRef::Bytes(_))
        | Some(ValueRef::Time(_))
        | Some(ValueRef::Map(_))
        | None => Err(StoreError::Invalid("facet relations list is absent")),
    }
}
fn values<'a>(value: &ValueRef<'a>) -> Result<Vec<ValueRef<'a>>, StoreError> {
    let ValueRef::List(list) = value else {
        return Err(StoreError::Invalid("facet relation is not a list"));
    };
    Ok(list.try_iter()?.collect::<Result<Vec<_>, _>>()?)
}
fn key(values: &[ValueRef<'_>]) -> Result<ResourceKey, StoreError> {
    match values.first() {
        Some(ValueRef::Bytes(bytes)) => {
            super::super::work::decode_resource(bytes).map_err(StoreError::from)
        }
        Some(ValueRef::Null)
        | Some(ValueRef::Bool(_))
        | Some(ValueRef::Int(_))
        | Some(ValueRef::Float(_))
        | Some(ValueRef::Text(_))
        | Some(ValueRef::Time(_))
        | Some(ValueRef::List(_))
        | Some(ValueRef::Map(_))
        | None => Err(StoreError::Invalid("facet relation target is absent")),
    }
}
fn relation(values: &[ValueRef<'_>]) -> Result<Relation, StoreError> {
    match values.get(1) {
        Some(ValueRef::Text(text)) => Ok(Relation::parse(text)?),
        Some(ValueRef::Null)
        | Some(ValueRef::Bool(_))
        | Some(ValueRef::Int(_))
        | Some(ValueRef::Float(_))
        | Some(ValueRef::Bytes(_))
        | Some(ValueRef::Time(_))
        | Some(ValueRef::List(_))
        | Some(ValueRef::Map(_))
        | None => Err(StoreError::Invalid("facet relation label is absent")),
    }
}
fn source(values: &[ValueRef<'_>]) -> Result<inventory_core::inventory::EdgeSource, StoreError> {
    match values.get(2) {
        Some(ValueRef::Text("model")) => Ok(inventory_core::inventory::EdgeSource::Model),
        Some(ValueRef::Text("reviewed-rule")) => {
            Ok(inventory_core::inventory::EdgeSource::ReviewedRule)
        }
        Some(ValueRef::Text("inferred-exact")) => {
            Ok(inventory_core::inventory::EdgeSource::InferredExact)
        }
        Some(ValueRef::Text(_))
        | Some(ValueRef::Null)
        | Some(ValueRef::Bool(_))
        | Some(ValueRef::Int(_))
        | Some(ValueRef::Float(_))
        | Some(ValueRef::Bytes(_))
        | Some(ValueRef::Time(_))
        | Some(ValueRef::List(_))
        | Some(ValueRef::Map(_))
        | None => Err(StoreError::Invalid("facet relation source is absent")),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use inventory_core::inventory::{AccountId, Kind, Region};

    fn path(parts: &[&str]) -> Path {
        parts
            .iter()
            .map(|part| Key::Name((*part).to_owned()))
            .collect()
    }

    #[test]
    fn lower_facet_owns_its_child_under_a_higher_facet_container() {
        let owners = BTreeMap::from([(path(&["a"]), 1), (path(&["a", "b"]), 0)]);
        assert!(owns_path(&path(&["a", "b"]), 0, &owners));
        assert!(!owns_path(&path(&["a", "b"]), 1, &owners));
        assert!(!owns_path(&path(&["a"]), 1, &owners));
        assert!(!owns_path(&path(&["a"]), 0, &owners));
        let shadowed = BTreeMap::from([(path(&["a"]), 1)]);
        assert!(owns_path(&path(&["a", "b"]), 1, &shadowed));
        assert!(!owns_path(&path(&["a", "b"]), 0, &shadowed));
        assert!(!owns_path(&path(&["z"]), 0, &shadowed));
    }

    #[test]
    fn given_a_shadowed_dependency_when_source_authority_is_missing_or_malformed_then_decode_rejects()
    -> Result<(), Box<dyn std::error::Error>> {
        let from = ResourceKey {
            account: AccountId::parse("123456789012")?,
            region: Region::parse("us-east-1")?,
            kind: Kind::parse("AWS::Example::Thing")?,
            id: ResourceId::parse("source")?,
        };
        let source = Arc::<[u8]>::from([]);
        for authority in [
            None,
            Some(Value::Null),
            Some(Value::Bytes(vec![0; 31])),
            Some(Value::Text("untrusted".to_owned())),
        ] {
            let mut entry = vec![Value::Null; 7];
            if let Some(present_authority) = authority {
                entry.push(present_authority);
            }
            let record = Record::encode(&Value::Map(BTreeMap::from([(
                Key::Field(FieldId::new(2)?),
                Value::List(vec![Value::List(entry)]),
            )])))?;
            assert!(matches!(
                decode(RelationDecode {
                    record: &record,
                    from: &from,
                    facet: 0,
                    owners: &BTreeMap::new(),
                    source_facet: &source,
                    source_authority: Some(&[0; 32]),
                }),
                Err(StoreError::Invalid(
                    "checked facet source authority is not 32 bytes"
                        | "checked facet source authority is absent or invalid"
                ))
            ));
        }
        Ok(())
    }
}
