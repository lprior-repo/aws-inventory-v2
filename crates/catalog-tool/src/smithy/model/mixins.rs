mod size;
use super::{Member, ModelFile, Shape, ShapeKind};
use size::{reserve, shape_size};
use std::collections::{BTreeMap, BTreeSet};
use thiserror::Error;
const MAX_MIXIN_DEPTH: usize = 128;
const MAX_MIXIN_STEPS: usize = 1_000_000;

#[derive(Debug, Error)]
pub(in crate::smithy) enum Error {
    #[error("missing resolution for {id}")]
    MissingResolution { id: String },
    #[error("mixin target is missing: {id}")]
    MissingTarget { id: String },
    #[error("mixin depth exceeds {limit}: {id}")]
    DepthExceeded { limit: usize, id: String },
    #[error("mixin traversal exceeds {limit} steps")]
    StepLimit { limit: usize },
    #[error("mixin cycle includes {id}")]
    Cycle { id: String },
    #[error("mixin depth overflow")]
    DepthOverflow,
    #[error("mixin target is not a mixin: {target}")]
    NotMixin { target: String },
    #[error("mixin shape kind differs: {id}")]
    KindMismatch { id: String },
    #[error("mixin member expansion exceeds {limit}: {id}")]
    MemberExpansion { limit: usize, id: String },
    #[error("conflicting mixin member targets: {name}")]
    ConflictingMember { name: String },
    #[error("mixin trait must be an object")]
    TraitNotObject,
    #[error("mixin localTraits must be an array")]
    LocalTraitsNotArray,
    #[error("mixin localTraits entries must be strings")]
    LocalTraitNotString,
    #[error("mixin members target non-aggregate shape: {id}")]
    NonAggregateMembers { id: String },
    #[error("mixin expansion exceeds 268435456 bytes")]
    ByteLimit,
}

struct Resolved {
    traits: BTreeMap<String, serde_json::Value>,
    members: BTreeMap<String, Member>,
    kind: std::mem::Discriminant<ShapeKind>,
    bytes: usize,
}

struct Traversal<'a> {
    resolved: &'a mut BTreeMap<String, Resolved>,
    steps: &'a mut usize,
    bytes: &'a mut usize,
    stack: Vec<(String, bool, usize)>,
    active: BTreeSet<String>,
}

struct Inheritance<'a> {
    resolved: &'a BTreeMap<String, Resolved>,
    budget: &'a mut usize,
    output: &'a mut Resolved,
}

pub(in crate::smithy) fn expand(mut model: ModelFile) -> Result<ModelFile, Error> {
    if model
        .shapes
        .values()
        .all(|shape| shape.mixins.is_empty() && !shape.traits.contains_key("smithy.api#mixin"))
    {
        return Ok(model);
    }
    let mut resolved = BTreeMap::new();
    let mut steps = 0;
    let mut bytes = 0;
    for id in model.shapes.keys() {
        resolve(id, &model, &mut resolved, &mut steps, &mut bytes)?;
    }
    install_all(&mut model, resolved, &mut bytes)?;
    Ok(model)
}

fn install_all(
    model: &mut ModelFile,
    mut resolved: BTreeMap<String, Resolved>,
    budget: &mut usize,
) -> Result<(), Error> {
    for (id, shape) in &mut model.shapes {
        let value = resolved
            .remove(id)
            .ok_or_else(|| Error::MissingResolution { id: id.clone() })?;
        reserve(budget, value.bytes)?;
        install(id, shape, value)?;
    }
    Ok(())
}

#[cfg(test)]
#[path = "mixins/tests.rs"]
mod tests;
fn resolve(
    root: &str,
    model: &ModelFile,
    resolved: &mut BTreeMap<String, Resolved>,
    steps: &mut usize,
    bytes: &mut usize,
) -> Result<(), Error> {
    let mut traversal = Traversal {
        resolved,
        steps,
        bytes,
        stack: vec![(root.to_owned(), false, 0usize)],
        active: BTreeSet::new(),
    };
    while let Some(node) = traversal.stack.pop() {
        visit(node, model, &mut traversal)?;
    }
    Ok(())
}

fn visit(
    (id, done, depth): (String, bool, usize),
    model: &ModelFile,
    traversal: &mut Traversal<'_>,
) -> Result<(), Error> {
    check_depth(depth, &id)?;
    if traversal.resolved.contains_key(&id) {
        return Ok(());
    }
    count_step(traversal.steps)?;
    let shape = source_shape(model, &id)?;
    if done {
        let value = resolved_shape(&id, shape, model, traversal.resolved, traversal.bytes)?;
        traversal.resolved.insert(id.clone(), value);
        traversal.active.remove(&id);
    } else {
        schedule(&id, shape, depth, traversal)?;
    }
    Ok(())
}

fn source_shape<'a>(model: &'a ModelFile, id: &str) -> Result<&'a Shape, Error> {
    model
        .shapes
        .get(id)
        .ok_or_else(|| Error::MissingTarget { id: id.to_owned() })
}

fn check_depth(depth: usize, id: &str) -> Result<(), Error> {
    if depth > MAX_MIXIN_DEPTH {
        return Err(Error::DepthExceeded {
            limit: MAX_MIXIN_DEPTH,
            id: id.to_owned(),
        });
    }
    Ok(())
}

fn count_step(steps: &mut usize) -> Result<(), Error> {
    *steps = steps
        .checked_add(1)
        .filter(|count| *count <= MAX_MIXIN_STEPS)
        .ok_or(Error::StepLimit {
            limit: MAX_MIXIN_STEPS,
        })?;
    Ok(())
}

fn schedule(
    id: &str,
    shape: &Shape,
    depth: usize,
    traversal: &mut Traversal<'_>,
) -> Result<(), Error> {
    if !traversal.active.insert(id.to_owned()) {
        return Err(Error::Cycle { id: id.to_owned() });
    }
    traversal.stack.push((id.to_owned(), true, depth));
    let next_depth = depth.checked_add(1).ok_or(Error::DepthOverflow)?;
    for mixin in shape.mixins.iter().rev() {
        count_step(traversal.steps)?;
        if traversal.active.contains(&mixin.target) {
            return Err(Error::Cycle {
                id: mixin.target.clone(),
            });
        }
        traversal
            .stack
            .push((mixin.target.clone(), false, next_depth));
    }
    Ok(())
}

fn resolved_shape(
    id: &str,
    shape: &Shape,
    model: &ModelFile,
    resolved: &BTreeMap<String, Resolved>,
    budget: &mut usize,
) -> Result<Resolved, Error> {
    let base = shape_size(shape)?.checked_mul(2).ok_or(Error::ByteLimit)?;
    reserve(budget, base)?;
    let mut output = Resolved {
        traits: BTreeMap::new(),
        members: BTreeMap::new(),
        kind: std::mem::discriminant(&shape.kind),
        bytes: base,
    };
    let mut inheritance = Inheritance {
        resolved,
        budget,
        output: &mut output,
    };
    for mixin in &shape.mixins {
        inherit(id, mixin, shape, model, &mut inheritance)?;
    }
    merge_local(id, shape, &mut output)?;
    Ok(output)
}

fn inherit(
    id: &str,
    mixin: &super::Target,
    shape: &Shape,
    model: &ModelFile,
    inheritance: &mut Inheritance<'_>,
) -> Result<(), Error> {
    let source_shape = source_shape(model, &mixin.target)?;
    validate_mixin(id, shape, source_shape, &mixin.target)?;
    let source = inheritance
        .resolved
        .get(&mixin.target)
        .ok_or_else(|| Error::MissingTarget {
            id: mixin.target.clone(),
        })?;
    reserve(inheritance.budget, source.bytes)?;
    inheritance.output.bytes = inheritance
        .output
        .bytes
        .checked_add(source.bytes)
        .ok_or(Error::ByteLimit)?;
    merge_members(&mut inheritance.output.members, &source.members)?;
    inheritance.output.traits.extend(source.traits.clone());
    Ok(())
}

fn validate_mixin(id: &str, shape: &Shape, source: &Shape, target: &str) -> Result<(), Error> {
    if !source.traits.contains_key("smithy.api#mixin") {
        return Err(Error::NotMixin {
            target: target.to_owned(),
        });
    }
    if std::mem::discriminant(&shape.kind) != std::mem::discriminant(&source.kind) {
        return Err(Error::KindMismatch { id: id.to_owned() });
    }
    Ok(())
}

fn merge_local(id: &str, shape: &Shape, output: &mut Resolved) -> Result<(), Error> {
    if let Some(members) = shape.aggregate_members() {
        merge_members(&mut output.members, members)?;
    }
    output.traits.extend(shape.traits.clone());
    exclude_local_traits(shape, &mut output.traits)?;
    if output.members.len() > MAX_MIXIN_STEPS {
        return Err(Error::MemberExpansion {
            limit: MAX_MIXIN_STEPS,
            id: id.to_owned(),
        });
    }
    Ok(())
}

fn merge_members(
    target: &mut BTreeMap<String, Member>,
    source: &BTreeMap<String, Member>,
) -> Result<(), Error> {
    source
        .iter()
        .try_for_each(|(name, member)| match target.get_mut(name) {
            Some(previous) => merge_member(name, previous, member),
            None => {
                target.insert(name.clone(), member.clone());
                Ok(())
            }
        })
}

fn merge_member(name: &str, target: &mut Member, source: &Member) -> Result<(), Error> {
    if target.target != source.target {
        return Err(Error::ConflictingMember {
            name: name.to_owned(),
        });
    }
    source.traits.iter().for_each(|(key, value)| {
        target.traits.insert(key.clone(), value.clone());
    });
    Ok(())
}

fn exclude_local_traits(
    shape: &Shape,
    traits: &mut BTreeMap<String, serde_json::Value>,
) -> Result<(), Error> {
    let Some(value) = shape.traits.get("smithy.api#mixin") else {
        return Ok(());
    };
    traits.remove("smithy.api#mixin");
    let mixin = value.as_object().ok_or(Error::TraitNotObject)?;
    let Some(local) = mixin.get("localTraits") else {
        return Ok(());
    };
    let values = local.as_array().ok_or(Error::LocalTraitsNotArray)?;
    values.iter().try_for_each(|item_value| {
        let name = item_value.as_str().ok_or(Error::LocalTraitNotString)?;
        traits.remove(name);
        Ok(())
    })
}

fn install(id: &str, shape: &mut Shape, resolved: Resolved) -> Result<(), Error> {
    if std::mem::discriminant(&shape.kind) != resolved.kind {
        return Err(Error::KindMismatch { id: id.to_owned() });
    }
    let direct = std::mem::take(&mut shape.traits);
    shape.traits = resolved.traits;
    shape.traits.extend(direct);
    if let ShapeKind::Structure { members } | ShapeKind::Union { members } = &mut shape.kind {
        *members = resolved.members;
    } else if !resolved.members.is_empty() {
        return Err(Error::NonAggregateMembers { id: id.to_owned() });
    }
    shape.mixins.clear();
    Ok(())
}
