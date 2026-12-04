//! JSON bodies for awsJson1_0, awsJson1_1 and restJson1.

use crate::base64;
use crate::error::{Result, wire_err};
use crate::generate::V;
use crate::model::{Model, Protocol, target_of};
use crate::time::{format_imf, format_iso};
use crate::wire::{TsFormat, is_body_member, json_key, ts_format};
use serde_json::{Map, Number, Value};

/// Encodes one value of `shape`. `member` carries member-level traits such as `timestampFormat`.
pub(crate) fn value(
    model: &Model,
    proto: Protocol,
    shape: &str,
    member: Option<&Value>,
    v: &V,
) -> Result<Value> {
    Ok(match v {
        V::Str(s) => Value::String(s.clone()),
        V::Int(i) => Value::from(*i),
        V::Float(f) => Value::Number(finite(*f)?),
        V::Bool(b) => Value::Bool(*b),
        V::Ts(micros) => match ts_format(TsFormat::Epoch, member, model.shape_opt(shape)) {
            TsFormat::Epoch => epoch(*micros)?,
            TsFormat::DateTime => Value::String(format_iso(*micros)),
            TsFormat::HttpDate => Value::String(format_imf(*micros)),
        },
        V::Blob(bytes) => Value::String(base64::encode(bytes)),
        V::Doc(doc) => doc.clone(),
        V::Struct(fields) => Value::Object(structure(model, proto, shape, fields)?),
        V::List(items) => {
            let member = model.list_member(shape)?;
            let target = target_of(member)?;
            Value::Array(
                items
                    .iter()
                    .map(|item| value(model, proto, target, Some(member), item))
                    .collect::<Result<_>>()?,
            )
        }
        V::Map(entries) => {
            let (_, value_member) = model.map_members(shape)?;
            let target = target_of(value_member)?;
            let mut obj = Map::new();
            for (k, item) in entries {
                obj.insert(
                    k.clone(),
                    value(model, proto, target, Some(value_member), item)?,
                );
            }
            Value::Object(obj)
        }
    })
}

/// The JSON body of a response. `out` is the output structure of `out_shape`.
pub(crate) fn body(
    model: &Model,
    proto: Protocol,
    out_shape: Option<&str>,
    out: &V,
) -> Result<Vec<u8>> {
    let Some(shape) = out_shape else {
        // restJson1 sends an empty body for an operation without output.
        return Ok(if proto == Protocol::RestJson1 {
            Vec::new()
        } else {
            b"{}".to_vec()
        });
    };
    let V::Struct(fields) = out else {
        return Err(wire_err("output is not a structure"));
    };
    let json = if let Some((payload_name, payload)) = model.payload_member(shape)? {
        let target = target_of(payload)?;
        match fields.iter().find(|(n, _)| n == payload_name) {
            Some((_, v)) => value(model, proto, target, Some(payload), v)?,
            None => Value::Object(Map::new()),
        }
    } else {
        let mut obj = Map::new();
        for (name, member) in model.members(shape)? {
            if !is_body_member(member) {
                continue;
            }
            if let Some((_, v)) = fields.iter().find(|(n, _)| n == name) {
                let target = target_of(member)?;
                obj.insert(
                    json_key(proto, name, member),
                    value(model, proto, target, Some(member), v)?,
                );
            }
        }
        Value::Object(obj)
    };
    serde_json::to_vec(&json).map_err(wire_err)
}

fn structure(
    model: &Model,
    proto: Protocol,
    shape: &str,
    fields: &[(String, V)],
) -> Result<Map<String, Value>> {
    let mut obj = Map::new();
    for (name, v) in fields {
        let member = model.member(shape, name)?;
        let target = target_of(member)?;
        obj.insert(
            json_key(proto, name, member),
            value(model, proto, target, Some(member), v)?,
        );
    }
    Ok(obj)
}

/// Epoch seconds as a JSON number: an integer when whole, else a fraction.
fn epoch(micros: i64) -> Result<Value> {
    if micros % 1_000_000 == 0 {
        Ok(Value::from(micros / 1_000_000))
    } else {
        Ok(Value::Number(finite(micros as f64 / 1e6)?))
    }
}

fn finite(f: f64) -> Result<Number> {
    Number::from_f64(f).ok_or_else(|| wire_err(format!("non-finite number {f}")))
}
