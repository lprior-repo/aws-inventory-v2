use super::{Shape, SuiteResult};
use inventory_core::{
    inventory::{AccountId, Kind, Region, ResourceId, ResourceKey},
    record::{FieldId, Key, Record, Value},
};
use std::collections::BTreeMap;

pub(super) struct RecordFixture {
    pub value: Value,
    pub record: Record,
}

pub(super) fn record(
    fields: u16,
    payload: u16,
    shape: Shape,
    seed: u64,
) -> SuiteResult<RecordFixture> {
    if !(1..=512).contains(&fields) || payload > 4096 {
        return Err("record fixture exceeds 512 fields or 4096-byte payloads".into());
    }
    let entries = (1..=fields)
        .map(|ordinal| {
            let key = Key::Field(FieldId::new(u32::from(ordinal))?);
            let text = text(usize::from(payload), seed.wrapping_add(u64::from(ordinal)))?;
            let value = item(shape, ordinal, text);
            Ok((key, value))
        })
        .collect::<SuiteResult<BTreeMap<_, _>>>()?;
    let value = Value::Map(entries);
    let record = Record::encode(&value)?;
    Ok(RecordFixture { value, record })
}

fn item(shape: Shape, ordinal: u16, text: String) -> Value {
    match shape {
        Shape::Text => Value::Text(text),
        Shape::Mixed => match ordinal.rem_euclid(4) {
            0 => Value::Bool(ordinal.is_multiple_of(8)),
            1 => Value::Text(text),
            2 => Value::Bytes(text.into_bytes()),
            _ => Value::Int(i64::from(ordinal)),
        },
        Shape::Nested => Value::Map(BTreeMap::from([
            (Key::Name("payload".into()), Value::Text(text)),
            (Key::Name("ordinal".into()), Value::Int(i64::from(ordinal))),
            (
                Key::Name("flags".into()),
                Value::List(vec![Value::Bool(true), Value::Bool(false)]),
            ),
        ])),
    }
}

pub(super) fn text(length: usize, seed: u64) -> SuiteResult<String> {
    if length > 4096 {
        return Err("fixture string exceeds 4096 bytes".into());
    }
    let mut text = String::new();
    text.try_reserve_exact(length)?;
    let mut state = seed.wrapping_add(0x9e37_79b9_7f4a_7c15);
    for _ in 0..length {
        state = state
            .wrapping_mul(6_364_136_223_846_793_005)
            .wrapping_add(1);
        let letter = u8::try_from(state.rotate_right(32).rem_euclid(26))?;
        text.push(char::from(b'a'.wrapping_add(letter)));
    }
    Ok(text)
}

pub(super) fn key(length: u16, seed: u64) -> SuiteResult<ResourceKey> {
    if length == 0 || length > 4096 {
        return Err("resource fixture ID length must be 1..4096".into());
    }
    Ok(ResourceKey {
        account: AccountId::parse("123456789012")?,
        region: Region::parse("us-east-1")?,
        kind: Kind::parse("AWS::S3::Bucket")?,
        id: ResourceId::parse(&text(usize::from(length), seed)?)?,
    })
}
