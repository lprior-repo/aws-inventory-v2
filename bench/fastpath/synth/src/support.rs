//! Operation-level support check. Constructs that this crate would otherwise emit wrongly are
//! rejected up front with [`Error::Unsupported`], for both synthesis and the oracle.

use crate::error::{Error, Result};
use crate::model::{Kind, Model, Operation, target_of, trait_of};
use std::collections::BTreeSet;

/// Fails when the operation's output uses an unsupported construct.
pub(crate) fn check_operation(model: &Model, op: &Operation) -> Result<()> {
    let Some(out) = model.output_shape(op)? else {
        return Ok(());
    };
    if let Some((name, member)) = model.payload_member(&out)? {
        let kind = model.kind(target_of(member)?)?;
        if !matches!(kind, Kind::Structure | Kind::Union) {
            return Err(unsupported(
                &op.name,
                &format!("raw httpPayload member {name}"),
            ));
        }
    }
    let mut seen = BTreeSet::new();
    walk(model, &op.name, &out, &mut seen)
}

fn walk(model: &Model, op: &str, shape: &str, seen: &mut BTreeSet<String>) -> Result<()> {
    if !seen.insert(shape.to_owned()) {
        return Ok(());
    }
    let xml = model.protocol().is_xml();
    match model.kind(shape)? {
        Kind::Structure | Kind::Union => {
            for (name, member) in model.members(shape)? {
                reject_member(op, name, member)?;
                walk(model, op, target_of(member)?, seen)?;
            }
            Ok(())
        }
        Kind::List => {
            let member = model.list_member(shape)?;
            reject_member(op, "member", member)?;
            walk(model, op, target_of(member)?, seen)
        }
        Kind::Map => {
            let (key, value) = model.map_members(shape)?;
            reject_member(op, "key", key)?;
            reject_member(op, "value", value)?;
            walk(model, op, target_of(key)?, seen)?;
            walk(model, op, target_of(value)?, seen)
        }
        Kind::Document if xml => Err(unsupported(op, "document inside an XML body")),
        _ => Ok(()),
    }
}

fn reject_member(op: &str, name: &str, member: &serde_json::Value) -> Result<()> {
    if trait_of(member, "smithy.api#xmlAttribute").is_some() {
        return Err(unsupported(op, &format!("xmlAttribute on {name}")));
    }
    if trait_of(member, "smithy.api#xmlNamespace").is_some() {
        return Err(unsupported(op, &format!("member xmlNamespace on {name}")));
    }
    Ok(())
}

fn unsupported(op: &str, what: &str) -> Error {
    Error::Unsupported(format!("{op}: {what}"))
}
