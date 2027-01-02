mod typed;
pub(in crate::inventory) use typed::mode_code;
pub(in crate::inventory) use typed::{TypedTarget, decode_target, stored_path};

use super::StoreError;
use inventory_core::inventory::{Kind, ReferenceTarget, ResourceId};
use inventory_core::record::{FieldId, Key, Record, Value, ValueRef};
use std::collections::BTreeMap;

pub(super) fn encode(target: &ReferenceTarget) -> Result<Vec<u8>, StoreError> {
    if target.candidate_kinds().len() == 1 {
        return Ok(Vec::new());
    }
    Ok(Record::encode(&Value::Map(BTreeMap::from([(
        Key::Field(FieldId::new(1)?),
        Value::List(
            target
                .candidate_kinds()
                .iter()
                .map(|kind| Value::Text(kind.as_str().to_owned()))
                .collect(),
        ),
    )])))?
    .into_bytes())
}

pub(super) fn decode(bytes: &[u8], primary: &Kind) -> Result<Vec<Kind>, StoreError> {
    if bytes.is_empty() {
        return Ok(vec![primary.clone()]);
    }
    let record = Record::from_bytes(bytes.to_vec())?;
    match record.root().get_field(FieldId::new(1)?)? {
        Some(ValueRef::List(list)) if list.count()? <= 64 => list
            .try_iter()?
            .map(|value| {
                let ValueRef::Text(text) = value? else {
                    return Err(StoreError::Invalid("reference candidate kind is not text"));
                };
                Ok(Kind::parse(text)?)
            })
            .collect(),
        Some(ValueRef::Null)
        | Some(ValueRef::Bool(_))
        | Some(ValueRef::Int(_))
        | Some(ValueRef::Float(_))
        | Some(ValueRef::Text(_))
        | Some(ValueRef::Bytes(_))
        | Some(ValueRef::Time(_))
        | Some(ValueRef::Map(_))
        | Some(ValueRef::List(_))
        | None => Err(StoreError::Invalid(
            "reference candidate kinds are absent or excessive",
        )),
    }
}
