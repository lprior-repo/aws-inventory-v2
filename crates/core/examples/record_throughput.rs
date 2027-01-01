use inventory_core::record::{
    FieldId, KeyRef, MAX_DEPTH, MAX_RECORD_BYTES, Record, RecordBuilder, ValueRef,
};
use std::{error::Error, hint::black_box, time::Instant};

type Outcome<T> = Result<T, Box<dyn Error>>;

fn build(count: u32, value: &ValueRef<'_>) -> Outcome<Record> {
    let mut builder = RecordBuilder::new(MAX_RECORD_BYTES, MAX_RECORD_BYTES, MAX_DEPTH)?;
    builder.begin_map(None)?;
    for id in 1..=count {
        builder.scalar(Some(KeyRef::Field(FieldId::new(id)?)), *value)?;
    }
    builder.end()?;
    Ok(builder.finish()?)
}

fn sample(label: &str, count: u32, value: &ValueRef<'_>) -> Outcome<()> {
    let iterations = 262_144_u32.checked_div(count).ok_or("zero fields")?;
    let reference = build(count, value)?;
    let start = Instant::now();
    for _ in 0..iterations {
        black_box(build(black_box(count), black_box(value))?);
    }
    let elapsed_ns = start.elapsed().as_nanos();
    if build(count, value)? != reference {
        return Err("inconsistent record encoding".into());
    }
    println!(
        "{label} {count} {iterations} {} {elapsed_ns}",
        reference.as_bytes().len()
    );
    Ok(())
}

fn main() -> Outcome<()> {
    for count in [16, 256, 4096] {
        sample("int", count, &ValueRef::Int(65_536))?;
        sample("small", count, &ValueRef::Text("us-east-1"))?;
        sample("large", count, &ValueRef::Bytes(&[42; 128]))?;
    }
    Ok(())
}
