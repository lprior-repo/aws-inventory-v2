use super::{KeyRef, MAX_DEPTH, MAX_RECORD_BYTES, MapRef, ValueRef, readers};
use minicbor::{Decoder, data::Type, len};

pub(super) fn canonical_bytes(map: MapRef<'_>) -> Option<&[u8]> {
    let mut decoder = Decoder::new(map.bytes);
    let Ok(Type::Map) = decoder.datatype() else {
        return None;
    };
    check(&mut decoder, 0)?;
    map.bytes
        .get(..decoder.position())
        .filter(|bytes| bytes.len() <= MAX_RECORD_BYTES)
}

#[derive(Clone, Copy, Default)]
struct Frame<'a> {
    remaining: u64,
    is_map: bool,
    previous: Option<KeyRef<'a>>,
}

impl<'a> Frame<'a> {
    fn next_value(&mut self, d: &mut Decoder<'a>) -> Option<bool> {
        let Some(left) = self.remaining.checked_sub(1) else {
            return Some(false);
        };
        if self.is_map {
            check_key(d, &mut self.previous)?;
        }
        self.remaining = left;
        Some(true)
    }
}

fn check(d: &mut Decoder<'_>, depth: usize) -> Option<()> {
    let mut stack = [Frame::default(); MAX_DEPTH];
    let mut level = depth;
    let steps = d.input().len().checked_sub(d.position())?.checked_mul(2)?;
    for _ in 0..=steps {
        if advance(d, &mut stack, depth, &mut level)? {
            return Some(());
        }
    }
    None
}

fn advance<'a>(
    d: &mut Decoder<'a>,
    stack: &mut [Frame<'a>; MAX_DEPTH],
    depth: usize,
    level: &mut usize,
) -> Option<bool> {
    if *level != depth {
        let parent = stack.get_mut((*level).checked_sub(1)?)?;
        if !parent.next_value(d)? {
            *level = (*level).checked_sub(1)?;
            return Some(*level == depth);
        }
    }
    let Ok(kind) = d.datatype() else {
        return None;
    };
    if matches!(kind, Type::Map | Type::Array) {
        let slot = stack.get_mut(*level)?;
        *slot = container(d, kind == Type::Map)?;
        *level = (*level).checked_add(1)?;
        return Some(false);
    }
    check_scalar(d, *level)?;
    Some(*level == depth)
}

fn container<'a>(d: &mut Decoder<'a>, is_map: bool) -> Option<Frame<'a>> {
    let start = d.position();
    let Ok(Some(remaining)) = (if is_map { d.map() } else { d.array() }) else {
        return None;
    };
    width(d, start, len(remaining))?;
    Some(Frame {
        remaining,
        is_map,
        previous: None,
    })
}

fn check_key<'a>(d: &mut Decoder<'a>, previous: &mut Option<KeyRef<'a>>) -> Option<()> {
    let offset = d.position();
    let Ok(key) = readers::read_key(d) else {
        return None;
    };
    if previous.is_some_and(|prior| prior >= key) {
        return None;
    }
    let size = match key {
        KeyRef::Field(id) => len(id.value()),
        KeyRef::Name(name) => len(name),
    };
    width(d, offset, size)?;
    *previous = Some(key);
    Some(())
}

fn check_scalar(d: &mut Decoder<'_>, depth: usize) -> Option<()> {
    let start = d.position();
    let size = match readers::read_value(d) {
        Ok(ValueRef::Null | ValueRef::Bool(_)) => 1,
        Ok(ValueRef::Int(n)) => len(n),
        Ok(ValueRef::Float(n)) => {
            if n.to_f64().is_nan()
                && d.input().get(start.checked_add(1)?..d.position())? != n.bits().to_be_bytes()
            {
                return None;
            }
            9
        }
        Ok(ValueRef::Text(text)) => len(text),
        Ok(ValueRef::Bytes(bytes)) => len(bytes.len()).checked_add(bytes.len())?,
        Ok(ValueRef::Time(time)) if depth < MAX_DEPTH => 2_usize
            .checked_add(len(time.seconds()))?
            .checked_add(len(time.nanoseconds()))?,
        Ok(ValueRef::Time(_) | ValueRef::List(_) | ValueRef::Map(_)) | Err(_) => return None,
    };
    width(d, start, size)
}

fn width(d: &Decoder<'_>, start: usize, size: usize) -> Option<()> {
    (d.position().checked_sub(start)? == size).then_some(())
}

#[cfg(test)]
mod tests {
    use super::{Decoder, MAX_DEPTH, MapRef, canonical_bytes, check};

    #[test]
    fn depth_counts_empty_containers_and_time_but_not_scalars() {
        let mut nested = [0x81; MAX_DEPTH + 1];
        if let Some(last) = nested.last_mut() {
            *last = 0xf6;
        }
        assert_eq!(check(&mut Decoder::new(&nested), 0), Some(()));
        assert_eq!(check(&mut Decoder::new(&nested), 1), None);
        for leaf in [&[0x80][..], &[0xa0], &[0xc1, 0x82, 0, 0]] {
            assert_eq!(check(&mut Decoder::new(leaf), MAX_DEPTH - 1), Some(()));
            assert_eq!(check(&mut Decoder::new(leaf), MAX_DEPTH), None);
        }
    }

    #[test]
    fn nested_map_restores_parent_order_and_stops_before_bad_value() {
        let bytes = &[0xa2, 2, 0x81, 0xa1, 9, 0, 3, 0, 0xff];
        assert_eq!(canonical_bytes(MapRef { bytes }), bytes.get(..8));
        for key in [1, 2] {
            let invalid = [0xa2, 2, 0x81, 0xa1, 1, 0, key, 0xff];
            let mut decoder = Decoder::new(&invalid);
            assert_eq!(check(&mut decoder, 0), None);
            assert_eq!(decoder.position(), 7);
        }
    }

    #[test]
    fn rejects_truncated_indefinite_and_noncanonical_encodings() {
        for bytes in [
            &[0xa1, 1, 0x82, 0][..],
            &[0xa1, 1, 0x9f, 0xff],
            &[0xb8, 0],
            &[0xa1, 0x18, 1, 0],
            &[0xa1, 1, 0x98, 0],
            &[0xa1, 1, 0x18, 0],
            &[0xa1, 1, 0xc1, 0x82, 0, 0x18, 0],
            &[0xa1, 1, 0xfb, 0x7f, 0xf8, 0, 0, 0, 0, 0, 1],
        ] {
            assert_eq!(canonical_bytes(MapRef { bytes }), None);
        }
        let nan = &[0xa1, 1, 0xfb, 0x7f, 0xf8, 0, 0, 0, 0, 0, 0];
        assert_eq!(canonical_bytes(MapRef { bytes: nan }), Some(nan.as_slice()));
    }
}
