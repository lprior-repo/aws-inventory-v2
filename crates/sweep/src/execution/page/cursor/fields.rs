use super::{CURRENT, Exclusions, FieldId, Key, PAGES, PARTIAL, Record, SweepError, Value};

pub(super) fn encode(pages: u32, current: &[u8], partial: bool) -> Result<Record, SweepError> {
    let mut map = std::collections::BTreeMap::new();
    map.insert(
        Key::Field(FieldId::new(PAGES)?),
        Value::Int(i64::from(pages)),
    );
    map.insert(
        Key::Field(FieldId::new(CURRENT)?),
        Value::Bytes(current.to_vec()),
    );
    map.insert(Key::Field(FieldId::new(PARTIAL)?), Value::Bool(partial));
    Record::encode(&Value::Map(map)).map_err(SweepError::from)
}

pub(super) fn token_digest(request: &Record) -> Result<[u8; 32], SweepError> {
    Ok(*request.content_hash(&Exclusions::none())?.as_bytes())
}
