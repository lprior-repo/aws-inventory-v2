#[cfg(inventory_verus)]
use vstd::prelude::*;

#[cfg(inventory_verus)]
verus! {
    spec fn release_byte(bytes: Seq<u8>, index: int) -> bool {
        0 <= index < bytes.len() && if bytes[index] == b'.' {
            index > 0 && bytes[index - 1] != b'.'
        } else {
            b'0' <= bytes[index] <= b'9'
                && !(index > 0 && bytes[index - 1] == b'0'
                    && (index == 1 || bytes[index - 2] == b'.'))
        }
    }

    #[verifier::opaque]
    spec fn separator_count(bytes: Seq<u8>, end: int) -> int
        decreases end,
    {
        if end <= 0 || end > bytes.len() {
            0
        } else {
            separator_count(bytes, end - 1) + if bytes[end - 1] == b'.' { 1int } else { 0int }
        }
    }

    pub(crate) closed spec fn spec_canonical_shape(bytes: Seq<u8>) -> (usize, bool) {
        let end = bytes.len() as int;
        let dots = separator_count(bytes, end);
        if end > 0 && bytes[end - 1] != b'.' && 0 <= dots <= 2
            && (forall|i: int| 0 <= i < end ==> #[trigger] release_byte(bytes, i))
        {
            ((dots + 1) as usize, true)
        } else {
            (0usize, false)
        }
    }

    proof fn count_next(bytes: Seq<u8>, index: int)
        requires 0 <= index < bytes.len(),
        ensures separator_count(bytes, index + 1)
            == separator_count(bytes, index) + if bytes[index] == b'.' { 1int } else { 0int },
    {
        reveal(separator_count);
    }

    proof fn count_monotone(bytes: Seq<u8>, start: int, end: int)
        requires 0 <= start <= end <= bytes.len(),
        ensures separator_count(bytes, start) <= separator_count(bytes, end),
        decreases end - start,
    {
        if start < end {
            count_monotone(bytes, start, end - 1);
            count_next(bytes, end - 1);
        }
    }

    proof fn reject_byte(bytes: Seq<u8>, index: int)
        requires 0 <= index < bytes.len(), !release_byte(bytes, index),
        ensures spec_canonical_shape(bytes) == (0usize, false),
    {
        assert(!(forall|i: int| 0 <= i < bytes.len() ==> #[trigger] release_byte(bytes, i)));
    }

    pub(super) proof fn lemma_mysql_six_byte_release(bytes: Seq<u8>)
        requires
            bytes.len() == 6,
            b'0' <= bytes[0] <= b'9', bytes[1] == b'.',
            b'0' <= bytes[2] <= b'9', bytes[3] == b'.',
            b'1' <= bytes[4] <= b'9', b'0' <= bytes[5] <= b'9',
        ensures spec_canonical_shape(bytes) == (3usize, true),
    {
        assert(separator_count(bytes, 0) == 0) by { reveal(separator_count); }
        count_next(bytes, 0);
        count_next(bytes, 1);
        count_next(bytes, 2);
        count_next(bytes, 3);
        count_next(bytes, 4);
        count_next(bytes, 5);
        assert(separator_count(bytes, 6) == 2);
        assert forall|i: int| 0 <= i < 6 implies #[trigger] release_byte(bytes, i) by {
            assert(i == 0 || i == 1 || i == 2 || i == 3 || i == 4 || i == 5);
        }
        assert(bytes[5] != b'.');
    }

    pub(crate) proof fn lemma_mysql_8_4_0_1_rejected(bytes: Seq<u8>)
        requires
            bytes.len() == 7,
            bytes[0] == b'8', bytes[1] == b'.', bytes[2] == b'4', bytes[3] == b'.',
            bytes[4] == b'0', bytes[5] == b'.', bytes[6] == b'1',
        ensures spec_canonical_shape(bytes) == (0usize, false),
    {
        assert(separator_count(bytes, 0) == 0) by { reveal(separator_count); }
        count_next(bytes, 0);
        count_next(bytes, 1);
        count_next(bytes, 2);
        count_next(bytes, 3);
        count_next(bytes, 4);
        count_next(bytes, 5);
        count_next(bytes, 6);
        assert(separator_count(bytes, 7) == 3);
    }
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(digit => ensures
    digit == (b'0' <= byte <= b'9'),
))]
const fn decimal_byte(byte: u8) -> bool {
    48 <= byte && byte <= 57
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    result == spec_canonical_shape(bytes@),
    if result.1 { 1 <= result.0 <= 3 } else { result.0 == 0 },
))]
pub(crate) fn canonical_shape(bytes: &[u8]) -> (usize, bool) {
    let mut index = 0usize;
    let mut dots = 0usize;
    let mut part_empty = true;
    let mut zero_part = false;
    #[cfg(inventory_verus)]
    proof! {
        assert(separator_count(bytes@, 0) == 0) by { reveal(separator_count); }
    }
    #[cfg_attr(inventory_verus, verus_spec(
        invariant
            index <= bytes.len(),
            dots <= 2,
            dots as int == separator_count(bytes@, index as int),
            part_empty == (index == 0 || bytes@[(index as int) - 1] == b'.'),
            zero_part == (index > 0 && bytes@[(index as int) - 1] == b'0'
                && (index == 1 || bytes@[(index as int) - 2] == b'.')),
            forall|i: int| 0 <= i < index ==> #[trigger] release_byte(bytes@, i),
        decreases bytes.len() - index,
    ))]
    while index < bytes.len() {
        let Some(byte) = bytes.get(index) else {
            return (0, false);
        };
        let inner_byte = *byte;
        #[cfg(inventory_verus)]
        proof! {
            assert(byte == bytes@[index as int]);
            count_next(bytes@, index as int);
        }
        if inner_byte == b'.' {
            if part_empty || dots == 2 {
                #[cfg(inventory_verus)]
                proof! {
                    if part_empty {
                        reject_byte(bytes@, index as int);
                    } else {
                        count_monotone(bytes@, (index as int) + 1, bytes@.len() as int);
                        assert(separator_count(bytes@, bytes@.len() as int) >= 3);
                    }
                }
                return (0, false);
            }
            dots = dots.saturating_add(1);
            part_empty = true;
            zero_part = false;
        } else {
            if zero_part || !decimal_byte(inner_byte) {
                #[cfg(inventory_verus)]
                proof! {
                    reject_byte(bytes@, index as int);
                }
                return (0, false);
            }
            zero_part = part_empty && inner_byte == b'0';
            part_empty = false;
        }
        #[cfg(inventory_verus)]
        proof! {
            assert(release_byte(bytes@, index as int));
            assert forall|i: int| 0 <= i < (index as int) + 1 implies
                #[trigger] release_byte(bytes@, i) by {
                if i < index {
                    assert(release_byte(bytes@, i));
                } else {
                    assert(i == index as int);
                }
            }
        }
        index = index.saturating_add(1);
    }
    if part_empty {
        (0, false)
    } else {
        (dots.saturating_add(1), true)
    }
}
