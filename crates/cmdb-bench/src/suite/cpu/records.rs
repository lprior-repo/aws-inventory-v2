use super::{
    Observation, Position, RecordOperation, Shape, SuiteResult, ensure, fixtures, iterations,
    measure,
};
use inventory_core::record::{
    Exclusions, FieldId, Key, KeyRef, MAX_DEPTH, MAX_RECORD_BYTES, MapRef, Record, RecordBuilder,
    Value, ValueRef,
};
use std::hint::black_box;

pub(super) fn run(
    operation: RecordOperation,
    fields: u16,
    payload: u16,
    shape: Shape,
    seed: u64,
) -> SuiteResult<Observation> {
    let fixture = fixtures::record(fields, payload, shape, seed)?;
    let bytes = fixture.record.as_bytes().len();
    let repeats = iterations(bytes)?;
    match operation {
        RecordOperation::Encode => measure(
            repeats,
            bytes,
            || Ok(Record::encode(black_box(&fixture.value))?),
            |actual| {
                ensure(
                    ValueRef::Map(actual.root()).to_value()? == fixture.value,
                    "record encoder round-trip mismatch",
                )?;
                Ok(1)
            },
        ),
        RecordOperation::Validate => measure(
            repeats,
            bytes,
            || {
                Ok(MapRef::from_bytes_bounded(black_box(
                    fixture.record.as_bytes(),
                ))?)
            },
            |actual| {
                ensure(
                    actual.count()? == usize::from(fields),
                    "borrowed record field count mismatch",
                )?;
                ensure(
                    ValueRef::Map(*actual).to_value()? == fixture.value,
                    "borrowed validator value mismatch",
                )?;
                Ok(2)
            },
        ),
        RecordOperation::Materialize => measure(
            repeats,
            bytes,
            || Ok(ValueRef::Map(black_box(fixture.record.root())).to_value()?),
            |actual| {
                ensure(actual == &fixture.value, "record materialization mismatch")?;
                Ok(1)
            },
        ),
        RecordOperation::RejectTruncated => truncated(&fixture, repeats),
        RecordOperation::Hash
        | RecordOperation::HashExcludeOne
        | RecordOperation::HashExcludeHalf => hash(&fixture, fields, operation, repeats),
    }
}

fn truncated(fixture: &fixtures::RecordFixture, repeats: u32) -> SuiteResult<Observation> {
    let bytes = fixture.record.as_bytes();
    let length = bytes.len().checked_sub(1).ok_or("empty encoded fixture")?;
    let truncated = bytes.get(..length).ok_or("truncated fixture range")?;
    measure(
        repeats,
        truncated.len(),
        || Ok(MapRef::from_bytes_bounded(black_box(truncated)).is_err()),
        |rejected| {
            ensure(*rejected, "truncated record was accepted")?;
            Ok(1)
        },
    )
}

fn hash(
    fixture: &fixtures::RecordFixture,
    fields: u16,
    operation: RecordOperation,
    repeats: u32,
) -> SuiteResult<Observation> {
    let excluded = match operation {
        RecordOperation::HashExcludeOne => 1,
        RecordOperation::HashExcludeHalf => fields.checked_div(2).ok_or("exclusion divisor")?,
        RecordOperation::Encode
        | RecordOperation::Validate
        | RecordOperation::Materialize
        | RecordOperation::Hash
        | RecordOperation::RejectTruncated => 0,
    };
    let mask = Exclusions::new(
        (1..=excluded)
            .map(|id| Ok(vec![FieldId::new(u32::from(id))?]))
            .collect::<SuiteResult<Vec<_>>>()?,
    )?;
    let expected = golden_hash(&fixture.value, excluded)?;
    measure(
        repeats,
        fixture.record.as_bytes().len(),
        || Ok(fixture.record.content_hash(black_box(&mask))?),
        |actual| {
            ensure(
                actual.as_bytes() == &expected,
                "record hash differs from explicitly pruned oracle",
            )?;
            Ok(1)
        },
    )
}

fn golden_hash(value: &Value, excluded: u16) -> SuiteResult<[u8; 32]> {
    let mut bytes = vec![1];
    golden_value(&mut bytes, value, excluded, true)?;
    Ok(*blake3::hash(&bytes).as_bytes())
}

fn golden_value(bytes: &mut Vec<u8>, value: &Value, excluded: u16, root: bool) -> SuiteResult {
    match value {
        Value::Null => bytes.push(0xf6),
        Value::Bool(bool_value) => bytes.push(if *bool_value { 0xf5 } else { 0xf4 }),
        Value::Int(int_value) => golden_int(bytes, *int_value)?,
        Value::Float(float_value) => {
            bytes.push(0xfb);
            bytes.extend_from_slice(&float_value.bits().to_be_bytes());
        }
        Value::Text(text_value) => golden_bytes(bytes, 3, text_value.as_bytes())?,
        Value::Bytes(bytes_value) => golden_bytes(bytes, 2, bytes_value)?,
        Value::Time(time_value) => {
            bytes.push(0xc1);
            bytes.push(0x82);
            golden_int(bytes, time_value.seconds())?;
            golden_uint(bytes, u64::from(time_value.nanoseconds()))?;
        }
        Value::List(values) => {
            bytes.push(0x9f);
            for current_value in values {
                golden_value(bytes, current_value, 0, false)?;
            }
            bytes.push(0xff);
        }
        Value::Map(values) => {
            bytes.push(0xbf);
            let entries = values.iter().filter(|(key, _)| {
                !(root && matches!(key, Key::Field(id) if id.value() <= u32::from(excluded)))
            });
            for (key, current_value) in entries {
                golden_key(bytes, key)?;
                golden_value(bytes, current_value, 0, false)?;
            }
            bytes.push(0xff);
        }
    }
    Ok(())
}

fn golden_key(bytes: &mut Vec<u8>, key: &Key) -> SuiteResult {
    match key {
        Key::Field(id) => golden_uint(bytes, u64::from(id.value())),
        Key::Name(name) => golden_bytes(bytes, 3, name.as_bytes()),
    }
}

fn golden_int(bytes: &mut Vec<u8>, value: i64) -> SuiteResult {
    if value >= 0 {
        golden_uint(bytes, u64::try_from(value)?)?;
    } else {
        let encoded = u64::try_from(!value)?;
        golden_header_u64(bytes, 1, encoded)?;
    }
    Ok(())
}

fn golden_uint(bytes: &mut Vec<u8>, value: u64) -> SuiteResult {
    golden_header_u64(bytes, 0, value)
}

fn golden_bytes(bytes: &mut Vec<u8>, major: u8, value: &[u8]) -> SuiteResult {
    golden_header(bytes, major, value.len())?;
    bytes.extend_from_slice(value);
    Ok(())
}

fn golden_header(bytes: &mut Vec<u8>, major: u8, value: usize) -> SuiteResult {
    golden_header_u64(bytes, major, u64::try_from(value)?)
}

fn golden_header_u64(bytes: &mut Vec<u8>, major: u8, value: u64) -> SuiteResult {
    let prefix = major << 5;
    match value {
        0..=23 => bytes.push(prefix | u8::try_from(value)?),
        24..=255 => bytes.extend_from_slice(&[prefix | 24, u8::try_from(value)?]),
        256..=65_535 => {
            bytes.push(prefix | 25);
            bytes.extend_from_slice(&u16::try_from(value)?.to_be_bytes());
        }
        65_536..=4_294_967_295 => {
            bytes.push(prefix | 26);
            bytes.extend_from_slice(&u32::try_from(value)?.to_be_bytes());
        }
        _ => {
            bytes.push(prefix | 27);
            bytes.extend_from_slice(&value.to_be_bytes());
        }
    }
    Ok(())
}

pub(super) fn builder(fields: u16, payload: u16, seed: u64) -> SuiteResult<Observation> {
    let fixture = fixtures::record(fields, payload, Shape::Text, seed)?;
    let entries = fixture
        .record
        .root()
        .try_iter()?
        .collect::<Result<Vec<_>, _>>()?;
    let nodes = usize::from(fields)
        .checked_add(1)
        .ok_or("builder node count overflow")?;
    measure(
        iterations(fixture.record.as_bytes().len())?,
        fixture.record.as_bytes().len(),
        || build(&entries, nodes),
        |actual| {
            ensure(
                actual.as_bytes() == fixture.record.as_bytes(),
                "builder differs from canonical record encoder",
            )?;
            Ok(1)
        },
    )
}

fn build(entries: &[(KeyRef<'_>, ValueRef<'_>)], nodes: usize) -> SuiteResult<Record> {
    let mut builder = RecordBuilder::new(MAX_RECORD_BYTES, nodes, MAX_DEPTH)?;
    builder.begin_map(None)?;
    for (key, value) in black_box(entries) {
        builder.scalar(Some(*key), *value)?;
    }
    builder.end()?;
    Ok(builder.finish()?)
}

pub(super) fn lookup(
    fields: u16,
    payload: u16,
    position: Position,
    seed: u64,
) -> SuiteResult<Observation> {
    let fixture = fixtures::record(fields, payload, Shape::Text, seed)?;
    let id = lookup_id(fields, position)?;
    let Value::Map(expected) = &fixture.value else {
        return Err("lookup fixture is not a map".into());
    };
    let inner_expected = expected.get(&Key::Field(id));
    let mut observation = measure(
        2048,
        0,
        || Ok(black_box(fixture.record.root()).get_field(black_box(id))?),
        |actual| {
            let owned = actual.map(|value| value.to_value()).transpose()?;
            ensure(
                owned.as_ref() == inner_expected,
                "record field lookup differs from owned map",
            )?;
            Ok(1)
        },
    )?;
    observation.counters.insert(
        "fixture_record_bytes".into(),
        u64::try_from(fixture.record.as_bytes().len())?,
    );
    Ok(observation)
}

fn lookup_id(fields: u16, position: Position) -> SuiteResult<FieldId> {
    let ordinal = match position {
        Position::First => 1,
        Position::Middle => fields.checked_div(2).ok_or("lookup divisor")?.max(1),
        Position::Last => fields,
        Position::Missing => fields.checked_add(1).ok_or("lookup ordinal overflow")?,
    };
    Ok(FieldId::new(u32::from(ordinal))?)
}
