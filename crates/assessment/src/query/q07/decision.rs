#[cfg(inventory_verus)]
use vstd::prelude::*;

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(flux, flux::sig(fn(byte: u8) -> bool[65 <= byte && byte <= 90 || 97 <= byte && byte <= 122]))]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    result == ((65 <= byte && byte <= 90) || (97 <= byte && byte <= 122)),
))]
fn identifier_start_byte(byte: u8) -> bool {
    matches!(byte, 65..=90) || matches!(byte, 97..=122)
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(flux, flux::sig(fn(byte: u8) -> bool[65 <= byte && byte <= 90 || 97 <= byte && byte <= 122 || 48 <= byte && byte <= 57 || byte == 95]))]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    result == ((48 <= byte && byte <= 57) || (65 <= byte && byte <= 90) || (97 <= byte && byte <= 122) || byte == 95),
))]
fn identifier_tail_byte(byte: u8) -> bool {
    matches!(byte, 65..=90) || matches!(byte, 97..=122) || matches!(byte, 48..=57) || byte == 95
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(flux, flux::sig(fn(byte: u8) -> bool[97 <= byte && byte <= 122 || 48 <= byte && byte <= 57 || byte == 45]))]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    result == ((97 <= byte && byte <= 122) || (48 <= byte && byte <= 57) || byte == 45),
))]
fn region_byte(byte: u8) -> bool {
    matches!(byte, 97..=122) || matches!(byte, 48..=57) || byte == 45
}

#[cfg(not(inventory_verus))]
macro_rules! q07_scan_loop {
    (($($condition:tt)*), [$($invariant:tt)*], [$($decreases:tt)*], {$($body:tt)*}) => {
        while $($condition)* { $($body)* }
    };
}

#[cfg(inventory_verus)]
macro_rules! q07_scan_loop {
    (($($condition:tt)*), [$($invariant:tt)*], [$($decreases:tt)*], {$($body:tt)*}) => {
        verus_exec_expr! {
            while $($condition)*
                invariant $($invariant)*
                decreases $($decreases)*
            { $($body)* }
        }
    };
}
#[cfg(inventory_verus)]
verus! {
    pub open spec fn identifier_start_byte_spec(byte: u8) -> bool {
        (65 <= byte && byte <= 90) || (97 <= byte && byte <= 122)
    }

    pub open spec fn identifier_tail_byte_spec(byte: u8) -> bool {
        (48 <= byte && byte <= 57) || (65 <= byte && byte <= 90)
            || (97 <= byte && byte <= 122) || byte == 95
    }

    pub open spec fn region_byte_spec(byte: u8) -> bool {
        (97 <= byte && byte <= 122) || (48 <= byte && byte <= 57) || byte == 45
    }

    pub open spec fn identifier_chars_valid_spec(bytes: Seq<u8>) -> bool {
        bytes.len() > 0 && identifier_start_byte_spec(bytes[0]) &&
            forall|i: int| 1 <= i < bytes.len() ==> identifier_tail_byte_spec(bytes[i])
    }

    pub open spec fn identifier_is_valid_spec(bytes: Seq<u8>, maximum: int) -> bool {
        bytes.len() <= maximum && identifier_chars_valid_spec(bytes)
    }

    pub open spec fn region_chars_valid_spec(bytes: Seq<u8>) -> bool {
        forall|i: int| 0 <= i < bytes.len() ==> region_byte_spec(bytes[i])
    }

    pub open spec fn region_is_valid_spec(bytes: Seq<u8>) -> bool {
        bytes.len() > 0 && bytes.len() <= 64 && region_chars_valid_spec(bytes)
    }
}

#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[cfg_attr(flux, flux::reflect)]
pub enum ParameterValueKind {
    Region,
    Text,
    Integer,
    Boolean,
    TimestampMillis,
}

#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[cfg_attr(flux, flux::reflect)]
pub enum ParameterBindingDecision {
    Missing,
    Unexpected,
    WrongType,
    Bound,
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(flux, flux::sig(fn(left: &[u8], right: &[u8]) -> bool))]
#[cfg_attr(inventory_verus, verus_spec(equal => ensures equal == (left@ == right@),))]
pub(super) fn parameter_names_match(left: &[u8], right: &[u8]) -> bool {
    if left.len() != right.len() {
        return false;
    }
    let mut index = 0usize;
    #[cfg_attr(inventory_verus, verus_spec(
        invariant
            left.len() == right.len(),
            index <= left.len(),
            forall|i: int| 0 <= i < index ==> left@[i] == right@[i],
        decreases left.len() - index,
    ))]
    while index < left.len() {
        if left.get(index) != right.get(index) {
            return false;
        }
        index = index.saturating_add(1);
    }
    #[cfg(inventory_verus)]
    proof! { assert(left@ =~= right@); }
    true
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(flux, flux::sig(fn(expected_present: bool, supplied_present: bool, names_match: bool, types_match: bool) -> ParameterBindingDecision))]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    (!expected_present || (supplied_present && !names_match))
        ==> result == ParameterBindingDecision::Unexpected,
    expected_present && !supplied_present ==> result == ParameterBindingDecision::Missing,
    expected_present && supplied_present && names_match && !types_match
        ==> result == ParameterBindingDecision::WrongType,
    expected_present && supplied_present && names_match && types_match
        ==> result == ParameterBindingDecision::Bound,
))]
pub fn decide_parameter_binding(
    expected_present: bool,
    supplied_present: bool,
    names_match: bool,
    types_match: bool,
) -> ParameterBindingDecision {
    if !expected_present {
        ParameterBindingDecision::Unexpected
    } else if !supplied_present {
        ParameterBindingDecision::Missing
    } else if !names_match {
        ParameterBindingDecision::Unexpected
    } else if !types_match {
        ParameterBindingDecision::WrongType
    } else {
        ParameterBindingDecision::Bound
    }
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(flux, flux::sig(fn(value: u32) -> bool[value > 0]))]
#[cfg_attr(inventory_verus, verus_spec(result => ensures result == (value > 0),))]
pub fn query_id_is_valid(value: u32) -> bool {
    value > 0
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(flux, flux::sig(fn(version: u16) -> bool[version == 1]))]
#[cfg_attr(inventory_verus, verus_spec(result => ensures result == (version == 1),))]
pub fn version_is_supported(version: u16) -> bool {
    version == 1
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(flux, flux::sig(fn(bytes: &[u8]) -> bool))]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    result == identifier_chars_valid_spec(bytes@),
))]
fn identifier_chars_valid(bytes: &[u8]) -> bool {
    let length = bytes.len();
    let Some(first) = bytes.first() else {
        return false;
    };
    #[cfg(inventory_verus)]
    proof! { assert(*first == bytes@[0]); }
    if !identifier_start_byte(*first) {
        #[cfg(inventory_verus)]
        proof! { assert(!identifier_chars_valid_spec(bytes@)); }
        return false;
    }
    let mut index = 1usize;
    q07_scan_loop!(
        (index < length),
        [
            1 <= index <= length,
            length == bytes.len(),
            forall|i: int| 1 <= i < index ==> identifier_tail_byte_spec(#[trigger] bytes@[i]),
        ],
        [length - index],
        {
        #[cfg(inventory_verus)]
        proof! {
            assert(index < length);
            assert(length == bytes.len());
            assert(index < bytes.len());
        }
        let Some(&byte) = bytes.get(index) else { return false; };
        #[cfg(inventory_verus)]
        proof! {
            assert(bytes@[index as int] == byte);
            assert(1 <= (index as int) && (index as int) < bytes@.len());
        }
        if !identifier_tail_byte(byte) {
            #[cfg(inventory_verus)]
            proof! {
                assert(bytes@[index as int] == byte);
                assert(!identifier_tail_byte_spec(bytes@[index as int]));
                assert(!(forall|i: int| 1 <= i < bytes@.len() ==> identifier_tail_byte_spec(bytes@[i]))) by {
                    assert(!identifier_tail_byte_spec(bytes@[index as int]));
                }
                assert(!identifier_chars_valid_spec(bytes@));
            }
            return false;
        }
        #[cfg(inventory_verus)]
        proof! {
            assert forall|i: int| 1 <= i < index as int + 1 implies identifier_tail_byte_spec(#[trigger] bytes@[i]) by {
                if i < index as int {
                    assert(identifier_tail_byte_spec(bytes@[i]));
                } else {
                    assert(i == index as int);
                    assert(bytes@[i] == byte);
                    assert(identifier_tail_byte_spec(bytes@[i]));
                }
            }
        }
        index = index.saturating_add(1);
        }
    );
    true
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(flux, flux::sig(fn(bytes: &[u8][@n], maximum: usize[@m]) -> bool))]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    result == identifier_is_valid_spec(bytes@, maximum as int),
))]
pub fn identifier_is_valid(bytes: &[u8], maximum: usize) -> bool {
    !bytes.is_empty() && bytes.len() <= maximum && identifier_chars_valid(bytes)
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(flux, flux::sig(fn(bytes: &[u8]) -> bool))]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    result == region_chars_valid_spec(bytes@),
))]
fn region_chars_valid(bytes: &[u8]) -> bool {
    let length = bytes.len();
    let mut index = 0usize;
    q07_scan_loop!(
        (index < length),
        [
            index <= length,
            length == bytes.len(),
            forall|i: int| 0 <= i < index ==> region_byte_spec(#[trigger] bytes@[i]),
        ],
        [length - index],
        {
        #[cfg(inventory_verus)]
        proof! {
            assert(index < length);
            assert(length == bytes.len());
            assert(index < bytes.len());
        }
        let Some(&byte) = bytes.get(index) else { return false; };
        #[cfg(inventory_verus)]
        proof! {
            assert(bytes@[index as int] == byte);
            assert((index as int) < bytes@.len());
        }
        if !region_byte(byte) {
            #[cfg(inventory_verus)]
            proof! {
                assert(bytes@[index as int] == byte);
                assert(!region_byte_spec(bytes@[index as int]));
                assert(!(forall|i: int| 0 <= i < bytes@.len() ==> region_byte_spec(bytes@[i]))) by {
                    assert(!region_byte_spec(bytes@[index as int]));
                }
                assert(!region_chars_valid_spec(bytes@));
            }
            return false;
        }
        #[cfg(inventory_verus)]
        proof! {
            assert forall|i: int| 0 <= i < index as int + 1 implies region_byte_spec(#[trigger] bytes@[i]) by {
                if i < index as int {
                    assert(region_byte_spec(bytes@[i]));
                } else {
                    assert(i == index as int);
                    assert(bytes@[i] == byte);
                    assert(region_byte_spec(bytes@[i]));
                }
            }
        }
        index = index.saturating_add(1);
        }
    );
    true
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(flux, flux::sig(fn(bytes: &[u8][@n]) -> bool))]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    result == region_is_valid_spec(bytes@),
))]
pub fn region_is_valid(bytes: &[u8]) -> bool {
    !bytes.is_empty() && bytes.len() <= 64 && region_chars_valid(bytes)
}
