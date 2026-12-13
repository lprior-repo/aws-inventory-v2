//! A view can include subsequent siblings and structurally valid but unselected
//! CBOR. Prove that the selected prefix is exactly what Record::encode emits.
//! The decoder advances once per item, including nested containers.
use super::{KeyRef, MAX_DEPTH, MAX_RECORD_BYTES, MapRef, ValueRef, readers};
use minicbor::{Decoder, data::Type, len};

pub(super) fn canonical_bytes(map: MapRef<'_>) -> Option<&[u8]> {
    let mut decoder = Decoder::new(map.bytes);
    if decoder.datatype().ok()? != Type::Map {
        return None;
    }
    check(&mut decoder, 0)?;
    map.bytes
        .get(..decoder.position())
        .filter(|bytes| bytes.len() <= MAX_RECORD_BYTES)
}

fn check(d: &mut Decoder<'_>, depth: usize) -> Option<()> {
    let start = d.position();
    let kind = d.datatype().ok()?;
    if matches!(kind, Type::Map | Type::Array) {
        let child = depth.checked_add(1).filter(|depth| *depth <= MAX_DEPTH)?;
        let count = if kind == Type::Map {
            d.map()
        } else {
            d.array()
        }
        .ok()??;
        // CBOR major types use the same shortest length header as unsigned integers.
        width(d, start, len(count))?;
        let mut previous = None;
        for _ in 0..count {
            if kind == Type::Map {
                let offset = d.position();
                let key = readers::read_key(d).ok()?;
                if previous.is_some_and(|prior| prior >= key) {
                    return None;
                }
                let size = match key {
                    KeyRef::Field(id) => len(id.value()),
                    KeyRef::Name(name) => len(name),
                };
                width(d, offset, size)?;
                previous = Some(key);
            }
            check(d, child)?;
        }
        return Some(());
    }
    let size = match readers::read_value(d).ok()? {
        ValueRef::Null | ValueRef::Bool(_) => 1,
        ValueRef::Int(n) => len(n),
        ValueRef::Float(n) => {
            // The reader canonicalizes all NaNs, including alternate sign bits.
            if n.to_f64().is_nan()
                && d.input().get(start.checked_add(1)?..d.position())? != n.bits().to_be_bytes()
            {
                return None;
            }
            9
        }
        ValueRef::Text(text) => len(text),
        ValueRef::Bytes(bytes) => len(bytes.len()).checked_add(bytes.len())?,
        ValueRef::Time(time) if depth < MAX_DEPTH => {
            // Tag 1, array of two, signed seconds, unsigned nanos.
            2_usize
                .checked_add(len(time.seconds()))?
                .checked_add(len(time.nanoseconds()))?
        }
        _ => return None,
    };
    width(d, start, size)
}

fn width(d: &Decoder<'_>, start: usize, size: usize) -> Option<()> {
    (d.position().checked_sub(start)? == size).then_some(())
}
