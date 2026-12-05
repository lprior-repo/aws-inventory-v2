use super::{
    Observation, Position, RecordOperation, Shape, SuiteResult, ensure, fixtures, iterations,
    measure,
};
use inventory_core::record::{
    Exclusions, FieldId, Key, KeyRef, MAX_DEPTH, MAX_RECORD_BYTES, MapRef, Record, RecordBuilder,
    Value, ValueRef,
};
use std::{collections::BTreeMap, hint::black_box};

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
        _ => 0,
    };
    let mask = Exclusions::new(
        (1..=excluded)
            .map(|id| Ok(vec![FieldId::new(u32::from(id))?]))
            .collect::<SuiteResult<Vec<_>>>()?,
    )?;
    let expected_value = pruned(&fixture.value, excluded)?;
    let expected = Record::encode(&expected_value)?.content_hash(&Exclusions::none())?;
    measure(
        repeats,
        fixture.record.as_bytes().len(),
        || Ok(fixture.record.content_hash(black_box(&mask))?),
        |actual| {
            ensure(
                actual == &expected,
                "record hash differs from explicitly pruned oracle",
            )?;
            Ok(1)
        },
    )
}

fn pruned(value: &Value, excluded: u16) -> SuiteResult<Value> {
    let Value::Map(entries) = value else {
        return Err("record fixture root is not a map".into());
    };
    let retained = entries
        .iter()
        .filter(|(key, _)| match key {
            Key::Field(id) => id.value() > u32::from(excluded),
            Key::Name(_) => true,
        })
        .map(|(key, value)| (key.clone(), value.clone()))
        .collect::<BTreeMap<_, _>>();
    Ok(Value::Map(retained))
}

pub(super) fn builder(fields: u16, payload: u16, seed: u64) -> SuiteResult<Observation> {
    let fixture = fixtures::record(fields, payload, Shape::Text, seed)?;
    let entries = fixture
        .record
        .root()
        .iter()?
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
    let expected = expected.get(&Key::Field(id));
    let mut observation = measure(
        2048,
        0,
        || Ok(black_box(fixture.record.root()).get_field(black_box(id))?),
        |actual| {
            let owned = actual.map(|value| value.to_value()).transpose()?;
            ensure(
                owned.as_ref() == expected,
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
