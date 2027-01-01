use super::super::StoreError;
use inventory_core::record::{FieldId, Key, Record, Value, ValueRef};
use std::collections::{BTreeMap, BTreeSet};

pub(in crate::inventory) type Path = Vec<Key>;
pub(in crate::inventory) type Fields = BTreeMap<Path, Value>;
const MAX_FIELDS: usize = 65_536;

pub(in crate::inventory) fn fields(record: &Record) -> Result<Fields, StoreError> {
    let pending = vec![(Vec::new(), ValueRef::Map(record.root()))];
    let result = (0..MAX_FIELDS).try_fold(
        (pending, BTreeMap::new()),
        |(mut item_pending, mut result), _| {
            let Some((path, value)) = item_pending.pop() else {
                return std::ops::ControlFlow::Break(Ok(result));
            };
            let step = visit(&mut item_pending, &mut result, path, &value);
            match step {
                Ok(()) => std::ops::ControlFlow::Continue((item_pending, result)),
                Err(error) => std::ops::ControlFlow::Break(Err(error)),
            }
        },
    );
    let mut inner_result = match result {
        std::ops::ControlFlow::Break(break_result) => break_result?,
        std::ops::ControlFlow::Continue((matched_pending, matched_result))
            if matched_pending.is_empty() =>
        {
            matched_result
        }
        std::ops::ControlFlow::Continue(_) => {
            return Err(StoreError::Invalid("facet field count exceeds bounds"));
        }
    };
    inner_result.remove(&Vec::new());
    Ok(inner_result)
}

fn visit<'a>(
    pending: &mut Vec<(Path, ValueRef<'a>)>,
    result: &mut Fields,
    path: Path,
    value: &ValueRef<'a>,
) -> Result<(), StoreError> {
    let ValueRef::Map(map) = value else {
        result.insert(path, value.to_value()?);
        return Ok(());
    };
    result.insert(path.clone(), Value::Map(BTreeMap::new()));
    map.try_iter()?
        .try_for_each(|entry| -> Result<(), StoreError> {
            let (key, child) = entry?;
            if pending.len().saturating_add(result.len()) >= MAX_FIELDS {
                return Err(StoreError::Invalid("facet field count exceeds bounds"));
            }
            let mut child_path = path.clone();
            child_path.push(key.to_key());
            pending.push((child_path, child));
            Ok(())
        })
}

pub(in crate::inventory) fn owned(
    previous: Option<&Record>,
    current: &Fields,
) -> Result<Record, StoreError> {
    let mut paths = match previous {
        Some(record) => paths(record)?,
        None => BTreeSet::new(),
    };
    paths.extend(current.keys().cloned());
    if paths.len() > MAX_FIELDS {
        return Err(StoreError::Invalid("facet ownership exceeds bounds"));
    }
    let next = paths.iter().skip(1).map(Some).chain(std::iter::once(None));
    encode_paths(paths.iter().zip(next).filter_map(|(path, item_next)| {
        let scalar = current
            .get(path)
            .is_some_and(|value| !matches!(value, Value::Map(_)));
        (scalar || !item_next.is_some_and(|following_path| following_path.starts_with(path)))
            .then_some(path.as_slice())
    }))
}

pub(in crate::inventory) fn encode_paths<'a>(
    paths: impl IntoIterator<Item = &'a [Key]>,
) -> Result<Record, StoreError> {
    let mut set = BTreeSet::new();
    for path in paths {
        if path.len() > inventory_core::record::MAX_DEPTH {
            return Err(StoreError::Invalid("facet path depth exceeds bounds"));
        }
        set.insert(path.to_vec());
    }
    if set.len() > MAX_FIELDS {
        return Err(StoreError::Invalid("facet ownership exceeds bounds"));
    }
    let values = set
        .into_iter()
        .map(|path| {
            Value::List(
                path.iter()
                    .map(|key| match key {
                        Key::Field(field) => Value::Int(i64::from(field.value())),
                        Key::Name(name) => Value::Text(name.clone()),
                    })
                    .collect(),
            )
        })
        .collect::<Vec<_>>();
    Ok(Record::encode(&Value::Map(BTreeMap::from([(
        Key::Field(FieldId::new(1)?),
        Value::List(values),
    )])))?)
}

pub(in crate::inventory) fn paths(record: &Record) -> Result<BTreeSet<Path>, StoreError> {
    decode_paths(record, false)
}

pub(in crate::inventory) fn dependency_paths(
    record: &Record,
) -> Result<BTreeSet<Path>, StoreError> {
    decode_paths(record, true)
}

fn decode_paths(record: &Record, allow_root: bool) -> Result<BTreeSet<Path>, StoreError> {
    let Some(ValueRef::List(list)) = record.root().get_field(FieldId::new(1)?)? else {
        return Err(StoreError::Invalid("facet path list is absent"));
    };
    list.try_iter()?
        .map(|entry| {
            let ValueRef::List(path) = entry? else {
                return Err(StoreError::Invalid("facet path is not a list"));
            };
            let inner_path = path
                .try_iter()?
                .map(|key| match key? {
                    ValueRef::Int(value) => {
                        Ok(Key::Field(FieldId::new(u32::try_from(value).map_err(
                            |_| StoreError::Invalid("facet field identifier exceeds bounds"),
                        )?)?))
                    }
                    ValueRef::Text(value) => Ok(Key::Name(value.to_owned())),
                    ValueRef::Null
                    | ValueRef::Bool(_)
                    | ValueRef::Float(_)
                    | ValueRef::Bytes(_)
                    | ValueRef::Time(_)
                    | ValueRef::List(_)
                    | ValueRef::Map(_) => {
                        Err(StoreError::Invalid("facet path component is invalid"))
                    }
                })
                .collect::<Result<Vec<_>, StoreError>>()?;
            if (!allow_root && inner_path.is_empty())
                || inner_path.len() > inventory_core::record::MAX_DEPTH
            {
                return Err(StoreError::Invalid("facet path depth exceeds bounds"));
            }
            Ok(inner_path)
        })
        .collect()
}

pub(in crate::inventory) fn overlay(
    merged: &mut Fields,
    owners: &mut BTreeMap<Path, usize>,
    owned: &Record,
    current: Fields,
    facet: usize,
) -> Result<(), StoreError> {
    paths(owned)?
        .iter()
        .filter(|path| !current.contains_key(*path))
        .for_each(|path| {
            remove_prefix(merged, path);
            remove_prefix(owners, path);
        });
    current.into_iter().for_each(|(path, value)| {
        if !matches!(value, Value::Map(_)) {
            remove_prefix(merged, &path);
            remove_prefix(owners, &path);
        }
        merged.insert(path.clone(), value);
        owners.insert(path, facet);
    });
    Ok(())
}

fn remove_prefix<V>(map: &mut BTreeMap<Path, V>, prefix: &[Key]) {
    let keys = map
        .range::<[Key], _>((
            std::ops::Bound::Included(prefix),
            std::ops::Bound::Unbounded,
        ))
        .take_while(|(candidate, _)| candidate.starts_with(prefix))
        .map(|(candidate, _)| candidate.clone())
        .collect::<Vec<_>>();
    keys.into_iter().for_each(|key| {
        drop(map.remove(&key));
    });
}

pub(in crate::inventory) fn record(fields: Fields) -> Result<Record, StoreError> {
    let mut entries = fields.into_iter().collect::<Vec<_>>();
    entries.sort_unstable_by(|(left, _), (right, _)| {
        right.len().cmp(&left.len()).then(left.cmp(right))
    });
    let mut nodes = BTreeMap::<Path, Value>::new();
    entries
        .into_iter()
        .try_for_each(|(mut path, value)| -> Result<(), StoreError> {
            let inner_value = match nodes.remove(&path) {
                Some(children) => children,
                None => value,
            };
            let key = path
                .pop()
                .ok_or(StoreError::Invalid("facet has an empty field path"))?;
            let Value::Map(parent) = nodes
                .entry(path)
                .or_insert_with(|| Value::Map(BTreeMap::new()))
            else {
                return Err(StoreError::Invalid(
                    "facet has conflicting container fields",
                ));
            };
            parent.insert(key, inner_value);
            Ok(())
        })?;
    let root = match nodes.remove(&Vec::new()) {
        Some(value) => value,
        None => Value::Map(BTreeMap::new()),
    };
    Ok(Record::encode(&root)?)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn path(parts: &[&str]) -> Path {
        parts
            .iter()
            .map(|part| Key::Name((*part).to_owned()))
            .collect()
    }

    fn field(parts: &[&str], value: &str) -> (Path, Value) {
        (path(parts), Value::Text(value.to_owned()))
    }

    #[test]
    fn prefix_removal_keeps_adjacent_nonmatching_paths() {
        let mut fields = BTreeMap::from([
            field(&["a"], "container"),
            field(&["a", "b"], "child"),
            field(&["a", "b", "c"], "nested"),
            field(&["aa"], "adjacent"),
            field(&["b"], "later"),
        ]);
        remove_prefix(&mut fields, &path(&["a"]));
        assert_eq!(
            fields.keys().cloned().collect::<Vec<_>>(),
            [path(&["aa"]), path(&["b"])]
        );
    }

    #[test]
    fn scalar_overlay_removes_existing_descendants_and_ownership() -> Result<(), StoreError> {
        let mut merged = BTreeMap::from([
            (path(&["a"]), Value::Map(BTreeMap::new())),
            field(&["a", "b"], "old child"),
            field(&["a", "c"], "old sibling"),
            field(&["z"], "unrelated"),
        ]);
        let mut owners = BTreeMap::from([
            (path(&["a"]), 0),
            (path(&["a", "b"]), 0),
            (path(&["a", "c"]), 0),
            (path(&["z"]), 0),
        ]);
        let owned = encode_paths(std::iter::empty::<&[Key]>())?;
        overlay(
            &mut merged,
            &mut owners,
            &owned,
            BTreeMap::from([field(&["a"], "new scalar")]),
            1,
        )?;
        assert_eq!(
            merged.get(&path(&["a"])),
            Some(&Value::Text("new scalar".into()))
        );
        assert!(!merged.contains_key(&path(&["a", "b"])));
        assert!(!merged.contains_key(&path(&["a", "c"])));
        assert_eq!(owners.get(&path(&["a"])), Some(&1));
        assert!(!owners.contains_key(&path(&["a", "b"])));
        assert!(!owners.contains_key(&path(&["a", "c"])));
        assert!(merged.contains_key(&path(&["z"])));
        Ok(())
    }

    #[test]
    fn tombstone_removes_only_the_owned_subtree() -> Result<(), StoreError> {
        let mut merged = BTreeMap::from([
            (path(&["a"]), Value::Map(BTreeMap::new())),
            field(&["a", "b"], "removed"),
            field(&["a", "c"], "retained"),
            field(&["z"], "unrelated"),
        ]);
        let mut owners = BTreeMap::from([
            (path(&["a"]), 0),
            (path(&["a", "b"]), 0),
            (path(&["a", "c"]), 0),
            (path(&["z"]), 0),
        ]);
        let removed = path(&["a", "b"]);
        let owned = encode_paths([removed.as_slice()])?;
        overlay(&mut merged, &mut owners, &owned, Fields::new(), 1)?;
        assert!(!merged.contains_key(&removed));
        assert!(!owners.contains_key(&removed));
        assert_eq!(
            merged.get(&path(&["a", "c"])),
            Some(&Value::Text("retained".into()))
        );
        assert_eq!(owners.get(&path(&["a", "c"])), Some(&0));
        assert!(merged.contains_key(&path(&["a"])));
        assert!(merged.contains_key(&path(&["z"])));
        Ok(())
    }

    #[test]
    fn scalar_replacing_a_previous_container_stays_owned() -> Result<(), StoreError> {
        let previous = encode_paths([path(&["a", "b"]).as_slice()])?;
        let owned = owned(Some(&previous), &BTreeMap::from([field(&["a"], "s")]))?;
        assert!(paths(&owned)?.contains(&path(&["a"])));
        let mut merged = BTreeMap::from([field(&["a"], "s"), field(&["z"], "other")]);
        let mut owners = BTreeMap::from([(path(&["a"]), 1), (path(&["z"]), 0)]);
        overlay(&mut merged, &mut owners, &owned, Fields::new(), 1)?;
        assert!(!merged.contains_key(&path(&["a"])));
        assert!(!owners.contains_key(&path(&["a"])));
        assert!(merged.contains_key(&path(&["z"])));
        Ok(())
    }

    #[test]
    fn container_overlay_preserves_lower_facet_children() -> Result<(), StoreError> {
        let mut merged = BTreeMap::from([field(&["a", "b"], "child")]);
        let mut owners = BTreeMap::from([(path(&["a", "b"]), 0)]);
        let owned = encode_paths(std::iter::empty::<&[Key]>())?;
        overlay(
            &mut merged,
            &mut owners,
            &owned,
            BTreeMap::from([(path(&["a"]), Value::Map(BTreeMap::new()))]),
            1,
        )?;
        assert!(matches!(merged.get(&path(&["a"])), Some(Value::Map(fields)) if fields.is_empty()));
        assert_eq!(
            merged.get(&path(&["a", "b"])),
            Some(&Value::Text("child".into()))
        );
        assert_eq!(owners.get(&path(&["a"])), Some(&1));
        assert_eq!(owners.get(&path(&["a", "b"])), Some(&0));
        Ok(())
    }
}
