use super::{BuildError, Frame};
use crate::record::{Key, Time, ValueRef};
use minicbor::{Encoder, encode::Write};

struct Bounded<'a> {
    bytes: &'a mut Vec<u8>,
    start: usize,
    limit: usize,
    aggregate_limit: usize,
    existing: usize,
}

impl<'a> Bounded<'a> {
    const fn new(
        bytes: &'a mut Vec<u8>,
        limit: usize,
        aggregate_limit: usize,
        existing: usize,
    ) -> Self {
        Self {
            start: bytes.len(),
            bytes,
            limit,
            aggregate_limit,
            existing,
        }
    }
}

impl Write for Bounded<'_> {
    type Error = BuildError;

    #[inline]
    fn write_all(&mut self, bytes: &[u8]) -> Result<(), Self::Error> {
        let next = self
            .bytes
            .len()
            .checked_sub(self.start)
            .and_then(|n| n.checked_add(bytes.len()))
            .filter(|size| *size <= self.limit)
            .ok_or(BuildError::Limit("bytes"))?;
        self.existing
            .checked_add(next)
            .filter(|size| *size <= self.aggregate_limit)
            .ok_or(BuildError::Limit("buffer"))?;
        self.bytes.try_reserve(bytes.len())?;
        self.bytes.extend_from_slice(bytes);
        Ok(())
    }
}

#[inline]
pub(super) fn scalar(
    output: &mut Vec<u8>,
    value: &ValueRef<'_>,
    max_bytes: usize,
    buffer_limit: usize,
    buffered: usize,
) -> Result<(), BuildError> {
    let mut encoder = Encoder::new(Bounded::new(output, max_bytes, buffer_limit, buffered));
    match value {
        ValueRef::Null => encode(encoder.null())?,
        ValueRef::Bool(item) => encode(encoder.bool(*item))?,
        ValueRef::Int(item) => encode(encoder.i64(*item))?,
        ValueRef::Float(item) => encode(encoder.f64(item.to_f64()))?,
        ValueRef::Text(item) => encode(encoder.str(item))?,
        ValueRef::Bytes(item) => encode(encoder.bytes(item))?,
        ValueRef::Time(item) => write_time(&mut encoder, *item)?,
        ValueRef::Map(_) | ValueRef::List(_) => {
            return Err(BuildError::State("container passed as scalar"));
        }
    }
    Ok(())
}

pub(super) fn container(
    output: &mut Vec<u8>,
    frame: &Frame,
    max_bytes: usize,
    aggregate_limit: usize,
    existing: usize,
) -> Result<(), BuildError> {
    let payload = existing
        .checked_sub(frame.initial_buffered)
        .ok_or(BuildError::State("buffer accounting"))?;
    let size = payload
        .checked_add(header_size(frame.entries.len()))
        .ok_or(BuildError::Limit("bytes"))?;
    if size <= max_bytes
        && existing
            .checked_add(size)
            .is_some_and(|n| n <= aggregate_limit)
    {
        output.try_reserve(size)?;
    }
    let mut encoder = Encoder::new(Bounded::new(output, max_bytes, aggregate_limit, existing));
    let count = u64::try_from(frame.entries.len()).map_err(|_| BuildError::Limit("nodes"))?;
    if frame.map {
        encode(encoder.map(count))?;
    } else {
        encode(encoder.array(count))?;
    }
    for entry in &frame.entries {
        match entry.key.as_ref() {
            Some(Key::Field(field)) => encode(encoder.u32(field.value()))?,
            Some(Key::Name(name)) => encode(encoder.str(name))?,
            None => (),
        }
        let bytes = frame
            .arena
            .get(entry.range.start..entry.range.end)
            .ok_or(BuildError::State("invalid entry range"))?;
        encoder.writer_mut().write_all(bytes)?;
    }
    Ok(())
}

fn write_time(encoder: &mut Encoder<Bounded<'_>>, time: Time) -> Result<(), BuildError> {
    encode(encoder.tag(minicbor::data::Tag::new(1)))?;
    encode(encoder.array(2))?;
    encode(encoder.i64(time.seconds()))?;
    encode(encoder.u32(time.nanoseconds()))?;
    Ok(())
}

fn encode<T>(result: Result<T, minicbor::encode::Error<BuildError>>) -> Result<(), BuildError> {
    result.map(|_| ()).map_err(|error| {
        if let Some(source) = error.into_write() {
            return source;
        }
        BuildError::Record(crate::record::RecordError::Encode)
    })
}
pub(super) const fn header_size(length: usize) -> usize {
    match length {
        0..=23 => 1,
        24..=255 => 2,
        256..=65_535 => 3,
        65_536..=4_294_967_295 => 5,
        _ => 9,
    }
}

pub(super) const fn unsigned_size(value: u32) -> usize {
    match value {
        0..=23 => 1,
        24..=255 => 2,
        256..=65_535 => 3,
        _ => 5,
    }
}
