use super::{
    Error, Model,
    model::{required, target, trait_value},
};
use crate::classes::{Class, DenyList, classify};
use serde_json::Value;
use std::collections::BTreeMap;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[non_exhaustive]
pub enum ExpansionReason {
    NotInResource,

    RequiredMemberNotIdentifier,
}

#[derive(Debug, Clone, PartialEq, Eq)]
#[non_exhaustive]
pub enum Expansion<'a> {
    Modeled {
        resource: &'a str,
        identifiers: BTreeMap<&'a str, &'a str>,
        list_source: bool,
        ambiguous_resource: bool,
    },

    NeedsOverlay(ExpansionReason),
}

pub fn expansion<'a>(
    model: &Model<'a>,
    id: &str,
    deny: &DenyList<'_>,
) -> Result<Expansion<'a>, Error> {
    let members = model.members(id, "input")?;
    let resources = model
        .of_type("resource")
        .filter(|(_, resource)| references(resource).any(|operation| operation == id));
    select(model, deny, members, resources)
}

pub(super) fn indexed<'a>(
    model: &Model<'a>,
    id: &str,
    deny: &DenyList<'_>,
    resources: &std::cell::OnceCell<ResourceIndex<'a>>,
) -> Result<Expansion<'a>, Error> {
    let members = model.members(id, "input")?;
    let index = resources.get_or_init(|| resource_index(model));
    select(
        model,
        deny,
        members,
        index.get(id).into_iter().flatten().copied(),
    )
}

fn select<'a>(
    model: &Model<'a>,
    deny: &DenyList<'_>,
    members: Option<&'a serde_json::Map<String, Value>>,
    mut resources: impl Iterator<Item = (&'a str, &'a Value)>,
) -> Result<Expansion<'a>, Error> {
    let candidates = resources.try_fold(Candidates::default(), |mut c, (rid, r)| {
        c.record(rid, r, members)?;
        Ok::<_, Error>(c)
    })?;
    let Some((resource, shape)) = candidates.selected else {
        return Ok(Expansion::NeedsOverlay(candidates.reason()));
    };
    let identifiers = bindings(shape, members);
    Ok(Expansion::Modeled {
        resource,
        identifiers,
        list_source: list_source(model, shape, deny)?,
        ambiguous_resource: candidates.qualifying > 1,
    })
}

#[derive(Default)]
struct Candidates<'a> {
    references: u64,
    qualifying: u64,
    selected: Option<(&'a str, &'a Value)>,
}
impl<'a> Candidates<'a> {
    fn reason(&self) -> ExpansionReason {
        if self.references == 0 {
            ExpansionReason::NotInResource
        } else {
            ExpansionReason::RequiredMemberNotIdentifier
        }
    }
    fn record(
        &mut self,
        id: &'a str,
        resource: &'a Value,
        members: Option<&serde_json::Map<String, Value>>,
    ) -> Result<(), Error> {
        self.references = self.references.checked_add(1).ok_or(Error::CountMismatch)?;
        let binds = members.is_none_or(|m| {
            m.iter()
                .filter(|(_, v)| required(v))
                .all(|(k, v)| identifier(resource, k, v).is_some())
        });
        if binds {
            self.qualifying = self.qualifying.checked_add(1).ok_or(Error::CountMismatch)?;
            if self.selected.is_none_or(|(old, _)| id < old) {
                self.selected = Some((id, resource));
            }
        }
        Ok(())
    }
}
fn bindings<'a>(
    resource: &'a Value,
    members: Option<&'a serde_json::Map<String, Value>>,
) -> BTreeMap<&'a str, &'a str> {
    members
        .into_iter()
        .flat_map(|m| m.iter())
        .filter(|(_, v)| required(v))
        .filter_map(|(k, v)| identifier(resource, k, v).map(|i| (k.as_str(), i)))
        .collect()
}

pub(super) type ResourceIndex<'a> = std::collections::HashMap<&'a str, Vec<(&'a str, &'a Value)>>;

fn references(resource: &Value) -> impl Iterator<Item = &str> {
    let singles = ["read", "list"]
        .into_iter()
        .filter_map(|key| resource.get(key));
    let many = ["operations", "collectionOperations"]
        .into_iter()
        .filter_map(|key| resource.get(key).and_then(Value::as_array))
        .flatten();
    singles.chain(many).filter_map(target)
}

fn resource_index<'a>(model: &Model<'a>) -> ResourceIndex<'a> {
    let mut index = ResourceIndex::new();
    for (id, resource) in model.of_type("resource") {
        for operation in references(resource) {
            let resources = index.entry(operation).or_default();
            // All references from one resource arrive together. Count a
            // repeated reference only once when deciding ambiguity.
            if resources.last().is_none_or(|(previous, _)| *previous != id) {
                resources.push((id, resource));
            }
        }
    }
    index
}

fn identifier<'a>(resource: &'a Value, member: &'a str, value: &Value) -> Option<&'a str> {
    let identifiers = resource.get("identifiers")?.as_object()?;
    if identifiers.contains_key(member) {
        return Some(member);
    }
    let key = trait_value(value, "smithy.api#resourceIdentifier")?.as_str()?;
    identifiers.get_key_value(key).map(|(k, _)| k.as_str())
}
fn list_source(model: &Model<'_>, resource: &Value, deny: &DenyList<'_>) -> Result<bool, Error> {
    let Some(id) = resource.get("list").and_then(target) else {
        return Ok(false);
    };
    let Some((id, _)) = model.shapes.get_key_value(id) else {
        return Err(model.invalid(id, "resource list"));
    };
    Ok(matches!(
        classify(&model.facts(id)?, deny),
        Class::Enumerate | Class::Expand
    ))
}
