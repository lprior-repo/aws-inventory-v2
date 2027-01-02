#![cfg_attr(inventory_verus, feature(proc_macro_hygiene))]

#[cfg(inventory_verus)]
use vstd::{prelude::*, string::StringSliceAdditionalSpecFns};

#[cfg(inventory_verus)]
verus! {
    spec fn byte_or_zero(bytes: Seq<u8>, i: int) -> u8 {
        if 0 <= i < bytes.len() { bytes[i] } else { 0 }
    }

    spec fn step(bytes: Seq<u8>, i: int) -> Option<(int, bool)> {
        let first = byte_or_zero(bytes, i);
        let second = byte_or_zero(bytes, i + 1);
        let third = byte_or_zero(bytes, i + 2);
        if !(0 <= i < bytes.len()) || first < 32 || first == 127
            || (first == 0xc2 && 0x80 <= second <= 0x9f) {
            None
        } else if first == 32 {
            Some((1, false))
        } else if first == 0xc2 && second == 0xa0 {
            Some((2, false))
        } else if (first == 0xe1 && second == 0x9a && third == 0x80)
            || (first == 0xe2 && second == 0x80
                && (0x80 <= third <= 0x8a || third == 0xa8 || third == 0xa9 || third == 0xaf))
            || (first == 0xe2 && second == 0x81 && third == 0x9f)
            || (first == 0xe3 && second == 0x80 && third == 0x80) {
            Some((3, false))
        } else {
            Some((1, true))
        }
    }

    spec fn visible_suffix(bytes: Seq<u8>, i: int, visible: bool) -> bool
        decreases bytes.len() - i,
    {
        if 0 <= i < bytes.len() {
            match step(bytes, i) {
                Some((width, found)) => visible_suffix(bytes, i + width, visible || found),
                None => false,
            }
        } else {
            visible && i == bytes.len()
        }
    }

    pub(crate) closed spec fn visible_identity(text: &str) -> bool {
        visible_suffix(text.spec_bytes(), 0, false)
    }
}

#[inline]
#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(byte => ensures byte == byte_or_zero(bytes@, i as int),))]
fn byte_at(bytes: &[u8], i: usize) -> u8 {
    match bytes.get(i) {
        Some(&byte) => byte,
        None => 0,
    }
}

#[inline]
#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(next =>
    requires i < bytes.len(), bytes.len() <= super::MAX_IDENTITY_BYTES,
    ensures
        match next {
            Some((width, found)) =>
                step(bytes@, i as int) == Some((width as int, found)) && 0 < width <= bytes.len() - i,
            None => step(bytes@, i as int).is_none(),
        },
))]
fn identity_step(bytes: &[u8], i: usize) -> Option<(usize, bool)> {
    let byte = byte_at(bytes, i);
    if matches!(byte, b' '..=b'~') {
        return Some((1, byte != b' '));
    }
    match byte {
        0..=0x1f | 0x7f => None,
        0xc2 => match byte_at(bytes, i.saturating_add(1)) {
            0x80..=0x9f => None,
            0xa0 => Some((2, false)),
            _ => Some((1, true)),
        },
        first @ 0xe1..=0xe3 => {
            let second = byte_at(bytes, i.saturating_add(1));
            let third = byte_at(bytes, i.saturating_add(2));
            match (first, second, third) {
                (0xe1, 0x9a, 0x80)
                | (0xe2, 0x80, 0x80..=0x8a | 0xa8 | 0xa9 | 0xaf)
                | (0xe2, 0x81, 0x9f)
                | (0xe3, 0x80, 0x80) => Some((3, false)),
                _ => Some((1, true)),
            }
        }
        _ => Some((1, true)),
    }
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(valid =>
    requires text.len() <= super::MAX_IDENTITY_BYTES,
    ensures valid == visible_identity(text),
))]
pub(super) fn has_visible_identity(text: &str) -> bool {
    let bytes = text.as_bytes();
    let mut i = 0usize;
    let mut visible = false;
    #[cfg_attr(inventory_verus, verus_spec(
        invariant
            i <= bytes.len(),
            bytes.len() <= super::MAX_IDENTITY_BYTES,
            bytes@ == text.spec_bytes(),
            visible_identity(text) == visible_suffix(bytes@, i as int, visible),
        decreases bytes.len() - i,
    ))]
    while bytes.get(i).is_some() {
        let next = identity_step(bytes, i);
        #[cfg(inventory_verus)]
        proof! {
            reveal_with_fuel(visible_suffix, 2);
            assert(visible_suffix(bytes@, i as int, visible) == match next {
                Some((width, found)) => visible_suffix(bytes@, i as int + width as int, visible || found),
                None => false,
            });
        }
        let Some((width, found)) = next else {
            return false;
        };
        i = i.saturating_add(width);
        visible = visible || found;
    }
    #[cfg(inventory_verus)]
    proof! {
        reveal_with_fuel(visible_suffix, 2);
        assert(visible_suffix(bytes@, i as int, visible) == visible);
    }
    visible
}
