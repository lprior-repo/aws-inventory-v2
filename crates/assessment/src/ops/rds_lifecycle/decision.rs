#![cfg_attr(inventory_verus, feature(proc_macro_hygiene))]

#[cfg(flux)]
extern crate flux_core;

#[cfg(inventory_verus)]
use vstd::{prelude::*, string::StringSliceAdditionalSpecFns};

#[path = "decision/release.rs"]
pub(crate) mod release;
#[path = "decision/suffix.rs"]
pub(crate) mod suffix;

#[cfg_attr(inventory_verus, verus_verify)]
pub const MAX_ENGINE_ID_BYTES: usize = 128;
#[cfg_attr(inventory_verus, verus_verify)]
pub const MAX_ENGINE_VERSION_BYTES: usize = 256;

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(admitted => ensures
    admitted == (n <= MAX_ENGINE_ID_BYTES),
))]
#[cfg_attr(flux, flux::sig(fn(n: usize) -> bool[n <= 128]))]
fn admits_engine_bytes_length(n: usize) -> bool {
    n <= MAX_ENGINE_ID_BYTES
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(admitted => ensures
    admitted == (n <= MAX_ENGINE_VERSION_BYTES),
))]
#[cfg_attr(flux, flux::sig(fn(n: usize) -> bool[n <= 256]))]
fn admits_version_bytes_length(n: usize) -> bool {
    n <= MAX_ENGINE_VERSION_BYTES
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(nonempty => ensures
    nonempty == (n > 0),
))]
#[cfg_attr(flux, flux::sig(fn(n: usize) -> bool[n > 0]))]
fn admits_nonempty_bytes(n: usize) -> bool {
    n > 0
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(month => ensures
    month == (n == 2),
))]
#[cfg_attr(flux, flux::sig(fn(n: usize) -> bool[n == 2]))]
fn admits_calendar_month_length(n: usize) -> bool {
    n == 2
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(flux, flux::refined_by(reason: int))]
#[cfg_attr(flux, flux::invariant(0 <= reason && reason <= 2))]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum KeyError {
    #[cfg_attr(flux, flux::variant(KeyError[0]))]
    InvalidEngineId,
    #[cfg_attr(flux, flux::variant(KeyError[1]))]
    AmbiguousEngineVersion,
    #[cfg_attr(flux, flux::variant(KeyError[2]))]
    InvalidEngineVersion,
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(flux, flux::refined_by(kind: int))]
#[cfg_attr(flux, flux::invariant(0 <= kind && kind <= 3))]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum RdsMilestoneKind {
    #[cfg_attr(flux, flux::variant(RdsMilestoneKind[0]))]
    StandardSupportEnd,
    #[cfg_attr(flux, flux::variant(RdsMilestoneKind[1]))]
    ExtendedSupportEnd,
    #[cfg_attr(flux, flux::variant(RdsMilestoneKind[2]))]
    Deprecation,
    #[cfg_attr(flux, flux::variant(RdsMilestoneKind[3]))]
    Block,
}

#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Debug, PartialEq, Eq)]
pub(crate) struct ValidatedEngineKey<'a> {
    engine: &'a str,
    version: &'a str,
}

impl<'a> ValidatedEngineKey<'a> {
    #[cfg_attr(inventory_verus, verus_verify)]
    #[cfg_attr(inventory_verus, verus_spec(value => ensures value == spec_key_engine(self),))]
    pub(crate) fn engine(&self) -> &'a str {
        self.engine
    }

    #[cfg_attr(inventory_verus, verus_verify)]
    #[cfg_attr(inventory_verus, verus_spec(value => ensures value == spec_key_version(self),))]
    pub(crate) fn version(&self) -> &'a str {
        self.version
    }
}

#[cfg(inventory_verus)]
verus! {
    pub(crate) closed spec fn spec_key_engine<'a>(key: &ValidatedEngineKey<'a>) -> &'a str {
        key.engine
    }

    pub(crate) closed spec fn spec_key_version<'a>(key: &ValidatedEngineKey<'a>) -> &'a str {
        key.version
    }

    impl<'a> ValidatedEngineKey<'a> {
        #[verifier::type_invariant]
        spec fn raw_key_valid(self) -> bool {
            spec_raw_engine_key_result(self.engine.spec_bytes(), self.version.spec_bytes()) == Ok(())
        }

    }
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(flux, flux::sig(
    fn(&str, &str, Result<(), KeyError>[@valid])
        -> Result<ValidatedEngineKey, KeyError>[valid]
))]
#[cfg_attr(inventory_verus, verus_spec(result =>
    requires spec_raw_engine_key_result(engine.spec_bytes(), version.spec_bytes()) == Ok(()),
    ensures
        match result {
            Ok(key) => grammar == Ok(())
                && spec_key_engine(&key) == engine && spec_key_version(&key) == version,
            Err(error) => grammar == Err(error),
        },
))]
pub(crate) fn retain_key<'a>(
    engine: &'a str,
    version: &'a str,
    grammar: Result<(), KeyError>,
) -> Result<ValidatedEngineKey<'a>, KeyError> {
    grammar?;
    let key = ValidatedEngineKey { engine, version };
    #[cfg(inventory_verus)]
    proof! {
        assert(spec_key_engine(&key) == engine);
        assert(spec_key_version(&key) == version);
    }
    Ok(key)
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(flux, flux::refined_by(kind: int))]
#[derive(Debug, PartialEq, Eq)]
pub(crate) struct MilestoneDecision<K, D> {
    pub(crate) key: K,
    #[cfg_attr(flux, flux::field(RdsMilestoneKind[kind]))]
    pub(crate) kind: RdsMilestoneKind,
    pub(crate) date: D,
}

#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct PublishedDate<D>(D);

#[cfg(inventory_verus)]
verus! {
    impl<D> PublishedDate<D> {
        pub(crate) closed spec fn value(&self) -> D {
            self.0
        }
    }
}

impl<D: Copy> PublishedDate<D> {
    #[cfg_attr(inventory_verus, verus_verify)]
    #[cfg_attr(inventory_verus, verus_spec(result => ensures result == self.value()))]
    pub(crate) fn date(&self) -> D {
        self.0
    }
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    match observed {
        Some((date, actual)) => if actual == expected {
            match result {
                Some(published) => published.value() == date,
                None => false,
            }
        } else {
            result == None
        },
        None => result == None,
    },
))]
pub(crate) fn publish_date<D>(
    expected: (i32, u8, u8),
    observed: Option<(D, (i32, u8, u8))>,
) -> Option<PublishedDate<D>> {
    match observed {
        Some((date, (year, month, day)))
            if year == expected.0 && month == expected.1 && day == expected.2 =>
        {
            Some(PublishedDate(date))
        }
        _ => None,
    }
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(flux, flux::refined_by(reason: int))]
#[derive(Debug, PartialEq, Eq)]
pub(crate) enum MilestoneDecisionError<E> {
    #[cfg_attr(flux, flux::variant((KeyError[@reason]) -> MilestoneDecisionError<E>[reason]))]
    Key(KeyError),
    #[cfg_attr(flux, flux::variant(MilestoneDecisionError<E>[3]))]
    UnsupportedMilestoneKind,
    #[cfg_attr(flux, flux::variant((E) -> MilestoneDecisionError<E>[4]))]
    InvalidDate(E),
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(flux, flux::sig(
    fn<K, D, E>(
        Result<K, KeyError>[@valid_key],
        Option<RdsMilestoneKind>[@supported_kind],
        Result<D, E>[@valid_date]
    ) -> Result<
        MilestoneDecision<K, D>,
        MilestoneDecisionError<E>{r: if !valid_key { 0 <= r && r <= 2 }
            else { if !supported_kind { r == 3 } else { r == 4 } }}
    >[valid_key && supported_kind && valid_date]
))]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    result == match validation {
        Err(error) => Err(MilestoneDecisionError::Key(error)),
        Ok(key) => match kind {
            None => Err(MilestoneDecisionError::UnsupportedMilestoneKind),
            Some(k) => match date {
                Err(e) => Err(MilestoneDecisionError::InvalidDate(e)),
                Ok(d) => Ok(MilestoneDecision { key, kind: k, date: d }),
            },
        },
    },
))]
pub(crate) fn admit_milestone<K, D, E>(
    validation: Result<K, KeyError>,
    kind: Option<RdsMilestoneKind>,
    date: Result<D, E>,
) -> Result<MilestoneDecision<K, D>, MilestoneDecisionError<E>> {
    let key = match validation {
        Ok(key) => key,
        Err(error) => return Err(MilestoneDecisionError::Key(error)),
    };
    let Some(present_kind) = kind else {
        return Err(MilestoneDecisionError::UnsupportedMilestoneKind);
    };
    match date {
        Ok(resolved_date) => Ok(MilestoneDecision {
            key,
            kind: present_kind,
            date: resolved_date,
        }),
        Err(error) => Err(MilestoneDecisionError::InvalidDate(error)),
    }
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(digit => ensures
    digit == (byte >= 48u8 && byte <= 57u8),
))]
#[cfg_attr(flux, flux::sig(fn(byte: u8) -> bool[byte >= 48 && byte <= 57]))]
pub(crate) const fn digit_byte(byte: u8) -> bool {
    byte >= 48 && byte <= 57
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(lower => ensures
    lower == (byte >= 97u8 && byte <= 122u8),
))]
#[cfg_attr(flux, flux::sig(fn(byte: u8) -> bool[byte >= 97 && byte <= 122]))]
pub(crate) const fn lower_byte(byte: u8) -> bool {
    byte >= 97 && byte <= 122
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(hyphen => ensures hyphen == (byte == 45u8),))]
#[cfg_attr(flux, flux::sig(fn(byte: u8) -> bool[byte == 45]))]
pub(crate) const fn hyphen_byte(byte: u8) -> bool {
    byte == b'-'
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(canonical => ensures canonical == (
    (byte >= 97u8 && byte <= 122u8)
        || (byte >= 48u8 && byte <= 57u8)
        || byte == 45u8
),))]
#[cfg_attr(flux, flux::sig(fn(byte: u8) -> bool[
    (byte >= 97 && byte <= 122) || (byte >= 48 && byte <= 57) || byte == 45
]))]
pub(crate) const fn engine_canonical_byte(byte: u8) -> bool {
    lower_byte(byte) || digit_byte(byte) || hyphen_byte(byte)
}

#[cfg(inventory_verus)]
verus! {
    pub(crate) closed spec fn spec_engine_id_bytes_valid(bytes: Seq<u8>) -> bool {
        bytes.len() > 0 && bytes.len() <= MAX_ENGINE_ID_BYTES
            && forall|i: int| 0 <= i < bytes.len() ==>
                ((97u8 <= (#[trigger] bytes[i]) <= 122u8) || (48u8 <= bytes[i] <= 57u8)
                    || bytes[i] == 45u8)
    }

    pub(crate) closed spec fn spec_engine_key_id_bytes_valid(bytes: Seq<u8>) -> bool {
        if spec_engine_id_bytes_valid(bytes) {
            bytes[0] != 45u8 && bytes[bytes.len() - 1] != 45u8
        } else {
            false
        }
    }

    spec fn spec_disallowed_engine_id_bytes(bytes: Seq<u8>) -> bool {
        bytes == "postgress".spec_bytes()
    }

    pub(super) proof fn reject_postgress(engine: &str, version: Seq<u8>)
        requires engine@ == "postgress"@,
        ensures !spec_admitted_engine_id_bytes(engine.spec_bytes()),
            spec_raw_engine_key_result(engine.spec_bytes(), version) == Err(KeyError::InvalidEngineId),
    {
        assert(engine.spec_bytes() == "postgress".spec_bytes());
    }

    pub(crate) closed spec fn spec_admitted_engine_id_bytes(bytes: Seq<u8>) -> bool {
        spec_engine_key_id_bytes_valid(bytes) && !spec_disallowed_engine_id_bytes(bytes)
    }

    pub(crate) closed spec fn spec_raw_version_bytes_valid(bytes: Seq<u8>) -> bool {
        bytes.len() > 0 && bytes.len() <= MAX_ENGINE_VERSION_BYTES
            && forall|i: int| 0 <= i < bytes.len() ==> 33u8 <= (#[trigger] bytes[i]) <= 126u8
    }

    pub(crate) closed spec fn spec_ambiguous_token_at(bytes: Seq<u8>, index: int) -> bool {
        0 <= index && index < bytes.len() && (
            (((bytes[index] == 120u8 || bytes[index] == 88u8 || bytes[index] == 42u8)
                && (index == 0 || bytes[index - 1] == 46u8)
                && (index + 1 == bytes.len() || bytes[index + 1] == 46u8))
            || ((bytes[index] == 65u8 || bytes[index] == 97u8)
                && index + 2 < bytes.len()
                && (bytes[index + 1] == 78u8 || bytes[index + 1] == 110u8)
                && (bytes[index + 2] == 89u8 || bytes[index + 2] == 121u8)
                && (index == 0 || bytes[index - 1] == 46u8)
                && (index + 3 == bytes.len() || bytes[index + 3] == 46u8)))
        )
    }

    pub(crate) closed spec fn spec_ambiguous_engine_version_bytes(bytes: Seq<u8>) -> bool {
        bytes.len() <= MAX_ENGINE_VERSION_BYTES
            && exists|i: int| 0 <= i < bytes.len() && spec_ambiguous_token_at(bytes, i)
    }

    pub(crate) open spec fn spec_canonical_number_bytes(bytes: Seq<u8>) -> bool {
        0 < bytes.len() <= MAX_ENGINE_VERSION_BYTES
            && forall|i: int| 0 <= i < bytes.len() ==>
                (b'0' <= (#[trigger] bytes[i]) <= b'9'
                    && (i != 0 || bytes.len() == 1 || bytes[i] != b'0'))
    }

    pub(super) closed spec fn spec_aurora_mysql_minor(minor: Seq<u8>) -> bool {
        spec_canonical_number_bytes(minor)
            || (minor.len() == 2 && minor[0] == b'0' && b'1' <= minor[1] <= b'9')
    }

    pub(crate) closed spec fn spec_raw_engine_key_result(
        engine: Seq<u8>, version: Seq<u8>,
    ) -> Result<(), KeyError> {
        if !spec_admitted_engine_id_bytes(engine) {
            Err(KeyError::InvalidEngineId)
        } else if !spec_raw_version_bytes_valid(version) {
            Err(KeyError::InvalidEngineVersion)
        } else if spec_ambiguous_engine_version_bytes(version) {
            Err(KeyError::AmbiguousEngineVersion)
        } else {
            Ok(())
        }
    }
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(valid => ensures
    valid == (bytes@.len() <= MAX_ENGINE_VERSION_BYTES
        && forall|i: int| 0 <= i < bytes@.len() ==> 48u8 <= (#[trigger] bytes@[i]) <= 57u8),
))]
#[cfg_attr(flux, flux::sig(fn(&[u8][@n]) -> bool{v: v => n <= 256}))]
pub(crate) fn ascii_digit_bytes(bytes: &[u8]) -> bool {
    if !admits_version_bytes_length(bytes.len()) {
        return false;
    }
    let mut index = 0usize;
    #[cfg_attr(inventory_verus, verus_spec(
        invariant
            bytes@.len() <= MAX_ENGINE_VERSION_BYTES,
            index <= bytes.len(),
            forall|i: int| 0 <= i < index ==> 48u8 <= (#[trigger] bytes@[i]) <= 57u8,
        decreases bytes.len() - index,
    ))]
    while index < bytes.len() {
        let Some(byte) = bytes.get(index) else {
            return false;
        };
        if !digit_byte(*byte) {
            #[cfg(inventory_verus)]
            proof! {
                assert(0 <= (index as int) < bytes@.len());
                assert(*byte == bytes@[index as int]);
                assert(!(48u8 <= bytes@[index as int] <= 57u8));
                assert(exists|i: int| 0 <= i < bytes@.len()
                    && !(48u8 <= (#[trigger] bytes@[i]) <= 57u8)) by {
                    assert(0 <= (index as int) < bytes@.len());
                    assert(*byte == bytes@[index as int]);
                }
            }
            return false;
        }
        index = index.saturating_add(1);
    }
    true
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(valid => ensures
    valid == spec_canonical_number_bytes(bytes@),
))]
#[cfg_attr(flux, flux::sig(fn(&[u8][@n]) -> bool{v: v => 0 < n && n <= 256}))]
pub(crate) fn canonical_number_bytes(bytes: &[u8]) -> bool {
    if !admits_nonempty_bytes(bytes.len()) || !admits_version_bytes_length(bytes.len()) {
        return false;
    }
    let mut index = 0usize;
    #[cfg_attr(inventory_verus, verus_spec(
        invariant
            bytes@.len() > 0,
            bytes@.len() <= MAX_ENGINE_VERSION_BYTES,
            index <= bytes.len(),
            forall|i: int| 0 <= i < index ==>
                (48u8 <= (#[trigger] bytes@[i]) <= 57u8
                    && (i != 0 || bytes@.len() == 1 || bytes@[i] != 48u8)),
        decreases bytes.len() - index,
    ))]
    while index < bytes.len() {
        let Some(byte) = bytes.get(index) else {
            return false;
        };
        if !digit_byte(*byte) || (index == 0 && bytes.len() > 1 && *byte == b'0') {
            #[cfg(inventory_verus)]
            proof! {
                assert(0 <= (index as int) < bytes@.len());
                assert(*byte == bytes@[index as int]);
                assert(!(48u8 <= bytes@[index as int] <= 57u8
                    && (index as int != 0 || bytes@.len() == 1
                        || bytes@[index as int] != 48u8)));
                assert(exists|i: int| 0 <= i < bytes@.len()
                    && !(48u8 <= (#[trigger] bytes@[i]) <= 57u8
                        && (i != 0 || bytes@.len() == 1 || bytes@[i] != 48u8))) by {
                    assert(0 <= (index as int) < bytes@.len());
                    assert(*byte == bytes@[index as int]);
                }
            }
            return false;
        }
        index = index.saturating_add(1);
    }
    true
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(valid => ensures
    valid == spec_aurora_mysql_minor(minor@),
))]
pub(super) fn aurora_mysql_minor(minor: &[u8]) -> bool {
    canonical_number_bytes(minor)
        || (minor.len() == 2
            && minor.first() == Some(&b'0')
            && match minor.get(1) {
                Some(&byte) => matches!(byte, b'1'..=b'9'),
                None => false,
            })
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(valid => ensures
    valid == spec_engine_id_bytes_valid(bytes@),
))]
#[cfg_attr(flux, flux::sig(fn(&[u8][@n]) -> bool{v: v => 0 < n && n <= 128}))]
pub(crate) fn engine_id_bytes_valid(bytes: &[u8]) -> bool {
    if !admits_nonempty_bytes(bytes.len()) || !admits_engine_bytes_length(bytes.len()) {
        return false;
    }
    let mut index = 0usize;
    #[cfg_attr(inventory_verus, verus_spec(
        invariant
            bytes@.len() > 0,
            bytes@.len() <= MAX_ENGINE_ID_BYTES,
            index <= bytes.len(),
            forall|i: int| 0 <= i < index ==>
                ((97u8 <= (#[trigger] bytes@[i]) <= 122u8) || (48u8 <= (#[trigger] bytes@[i]) <= 57u8)
                    || bytes@[i] == 45u8),
        decreases bytes.len() - index,
    ))]
    while index < bytes.len() {
        let Some(byte) = bytes.get(index) else {
            return false;
        };
        if !engine_canonical_byte(*byte) {
            #[cfg(inventory_verus)]
            proof! {
                assert(0 <= (index as int) < bytes@.len());
                assert(*byte == bytes@[index as int]);
                assert(!((97u8 <= bytes@[index as int] <= 122u8)
                    || (48u8 <= bytes@[index as int] <= 57u8)
                    || bytes@[index as int] == 45u8));
                assert(exists|i: int| 0 <= i < bytes@.len()
                    && !((97u8 <= (#[trigger] bytes@[i]) <= 122u8) || (48u8 <= (#[trigger] bytes@[i]) <= 57u8)
                        || bytes@[i] == 45u8)) by {
                    assert(0 <= (index as int) < bytes@.len());
                    assert(*byte == bytes@[index as int]);
                }
            }
            return false;
        }
        index = index.saturating_add(1);
    }
    true
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(valid => ensures
    valid == spec_engine_key_id_bytes_valid(bytes@),
))]
#[cfg_attr(flux, flux::sig(fn(&[u8][@n]) -> bool{v: v => 0 < n && n <= 128}))]
pub(crate) fn engine_key_id_bytes_valid(bytes: &[u8]) -> bool {
    if !engine_id_bytes_valid(bytes) {
        return false;
    }
    let Some(first) = bytes.first() else {
        return false;
    };
    let Some(last) = bytes.last() else {
        return false;
    };
    *first != b'-' && *last != b'-'
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    result == if spec_admitted_engine_id_bytes(bytes@) {
        Ok(())
    } else {
        Err(KeyError::InvalidEngineId)
    },
))]
#[cfg_attr(flux, flux::sig(fn(bytes: &[u8]) -> Result<(), KeyError>))]
pub(crate) fn validate_raw_engine_id(bytes: &[u8]) -> Result<(), KeyError> {
    if engine_key_id_bytes_valid(bytes)
        && !super::grammar::same_bytes(bytes, "postgress".as_bytes())
    {
        Ok(())
    } else {
        Err(KeyError::InvalidEngineId)
    }
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    result == spec_raw_engine_key_result(engine@, version@),
))]
pub(crate) fn validate_raw_engine_key(engine: &[u8], version: &[u8]) -> Result<(), KeyError> {
    validate_raw_engine_id(engine)?;
    if !raw_version_bytes_valid(version) {
        return Err(KeyError::InvalidEngineVersion);
    }
    if ambiguous_engine_version_bytes(version) {
        return Err(KeyError::AmbiguousEngineVersion);
    }
    Ok(())
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(valid => ensures
    valid == (bytes@.len() > 0 && bytes@.len() <= MAX_ENGINE_VERSION_BYTES
        && forall|i: int| 0 <= i < bytes@.len() ==> 48u8 <= (#[trigger] bytes@[i]) <= 57u8),
))]
#[cfg_attr(flux, flux::sig(fn(&[u8][@n]) -> bool{v: v => 0 < n && n <= 256}))]
pub(crate) fn numeric_part_bytes_valid(bytes: &[u8]) -> bool {
    if !admits_nonempty_bytes(bytes.len()) || !admits_version_bytes_length(bytes.len()) {
        return false;
    }
    admits_digit_run(true, ascii_digit_bytes(bytes))
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(valid => ensures
    valid == spec_raw_version_bytes_valid(bytes@),
))]
#[cfg_attr(flux, flux::sig(fn(&[u8][@n]) -> bool{v: v => 0 < n && n <= 256}))]
pub(crate) fn raw_version_bytes_valid(bytes: &[u8]) -> bool {
    if !admits_nonempty_bytes(bytes.len()) || !admits_version_bytes_length(bytes.len()) {
        return false;
    }
    let mut index = 0usize;
    #[cfg_attr(inventory_verus, verus_spec(
        invariant
            bytes@.len() > 0,
            bytes@.len() <= MAX_ENGINE_VERSION_BYTES,
            index <= bytes.len(),
            forall|i: int| 0 <= i < index ==> 33u8 <= (#[trigger] bytes@[i]) <= 126u8,
        decreases bytes.len() - index,
    ))]
    while index < bytes.len() {
        let Some(byte) = bytes.get(index) else {
            return false;
        };
        if *byte < 33 || *byte > 126 {
            #[cfg(inventory_verus)]
            proof! {
                assert(0 <= (index as int) < bytes@.len());
                assert(*byte == bytes@[index as int]);
                assert(!(33u8 <= bytes@[index as int] <= 126u8));
                assert(exists|i: int| 0 <= i < bytes@.len()
                    && !(33u8 <= (#[trigger] bytes@[i]) <= 126u8)) by {
                    assert(0 <= (index as int) < bytes@.len());
                    assert(*byte == bytes@[index as int]);
                }
            }
            return false;
        }
        index = index.saturating_add(1);
    }
    true
}

#[cfg_attr(flux, flux::sig(fn(&[u8][@n]) -> bool{v: v => n == 2}))]
#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(valid => ensures
    valid == if bytes@.len() == 2 {
        (bytes@[0] == 48u8 && bytes@[1] >= 49u8 && bytes@[1] <= 57u8)
            || (bytes@[0] == 49u8 && bytes@[1] >= 48u8 && bytes@[1] <= 50u8)
    } else {
        false
    },
))]
pub(crate) fn calendar_month_bytes_valid(bytes: &[u8]) -> bool {
    if !admits_calendar_month_length(bytes.len()) {
        return false;
    }
    let Some(first) = bytes.first() else {
        return false;
    };
    let Some(second) = bytes.get(1) else {
        return false;
    };
    (*first == b'0' && *second >= b'1' && *second <= b'9')
        || (*first == b'1' && *second >= b'0' && *second <= b'2')
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    result == spec_ambiguous_token_at(bytes@, index as int),
))]
pub(crate) fn ambiguous_token_at(bytes: &[u8], index: usize) -> bool {
    if index >= bytes.len() {
        return false;
    }
    let Some(first) = bytes.get(index) else {
        return false;
    };
    if index != 0 && bytes.get(index.saturating_sub(1)) != Some(&b'.') {
        return false;
    }
    if *first == b'x' || *first == b'X' || *first == b'*' {
        let Some(end) = index.checked_add(1) else {
            return false;
        };
        return end == bytes.len() || bytes.get(end) == Some(&b'.');
    }
    if *first != b'a' && *first != b'A' {
        return false;
    }
    let Some(second_index) = index.checked_add(1) else {
        return false;
    };
    let Some(second) = bytes.get(second_index) else {
        return false;
    };
    if *second != b'n' && *second != b'N' {
        return false;
    }
    let Some(third_index) = index.checked_add(2) else {
        return false;
    };
    let Some(third) = bytes.get(third_index) else {
        return false;
    };
    if *third != b'y' && *third != b'Y' {
        return false;
    }
    let Some(end) = index.checked_add(3) else {
        return false;
    };
    end == bytes.len() || bytes.get(end) == Some(&b'.')
}

#[cfg_attr(flux, flux::sig(fn(&[u8][@n]) -> bool{v: v => n <= 256}))]
#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(ambiguous => ensures
    ambiguous == spec_ambiguous_engine_version_bytes(bytes@),
))]
pub(crate) fn ambiguous_engine_version_bytes(bytes: &[u8]) -> bool {
    if !admits_version_bytes_length(bytes.len()) {
        return false;
    }
    let mut index = 0usize;
    let mut ambiguous = false;
    #[cfg_attr(inventory_verus, verus_spec(
        invariant
            bytes@.len() <= MAX_ENGINE_VERSION_BYTES,
            index <= bytes.len(),
            ambiguous == exists|i: int| 0 <= i < index
                && spec_ambiguous_token_at(bytes@, i),
        decreases bytes.len() - index,
    ))]
    while index < bytes.len() {
        ambiguous = ambiguous || ambiguous_token_at(bytes, index);
        index = index.saturating_add(1);
    }
    #[cfg(inventory_verus)]
    proof! { assert(ambiguous == (exists|i: int| 0 <= i < bytes@.len()
    && spec_ambiguous_token_at(bytes@, i))); }
    ambiguous
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(admitted => ensures admitted == (nonempty && digits),))]
#[cfg_attr(flux, flux::sig(fn(nonempty: bool, digits: bool) -> bool[nonempty && digits]))]
pub(crate) const fn admits_digit_run(nonempty: bool, digits: bool) -> bool {
    nonempty && digits
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(admitted => ensures admitted == (count >= min && count <= max),))]
#[cfg_attr(flux, flux::sig(fn(count: usize, min: usize, max: usize) -> bool[count >= min && count <= max]))]
pub(crate) const fn admits_part_count(count: usize, min: usize, max: usize) -> bool {
    count >= min && count <= max
}

#[cfg_attr(inventory_verus, verus_spec(result => ensures
    result.is_ok() == (release::spec_canonical_shape(bytes@).1
        && 2 <= release::spec_canonical_shape(bytes@).0 <= 3
        && (!has_revision || release::spec_canonical_shape(bytes@).0 == 3)),
    result.is_ok() ==> result == Ok(()),
    result.is_err() ==> result == Err(KeyError::InvalidEngineVersion),
))]
pub(crate) fn validate_mysql_release(bytes: &[u8], has_revision: bool) -> Result<(), KeyError> {
    let (count, canonical) = release::canonical_shape(bytes);
    mysql_release(count, canonical, has_revision)
}

#[cfg_attr(inventory_verus, verus_spec(result => ensures
    result.is_ok() == (canonical && 2 <= count <= 3 && (!has_revision || count == 3)),
    result.is_ok() ==> result == Ok(()),
    result.is_err() ==> result == Err(KeyError::InvalidEngineVersion),
))]
pub(crate) fn mysql_release(
    count: usize,
    canonical: bool,
    has_revision: bool,
) -> Result<(), KeyError> {
    let minimum = if has_revision { 3 } else { 2 };
    if canonical && admits_part_count(count, minimum, 3) {
        Ok(())
    } else {
        Err(KeyError::InvalidEngineVersion)
    }
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(admitted => ensures admitted == (count == expected),))]
#[cfg_attr(flux, flux::sig(fn(count: usize, expected: usize) -> bool[count == expected]))]
pub(crate) const fn admits_exact_count(count: usize, expected: usize) -> bool {
    count == expected
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(admitted => ensures admitted == (!present || valid),))]
#[cfg_attr(flux, flux::sig(fn(present: bool, valid: bool) -> bool[!present || valid]))]
pub(crate) const fn admits_optional_version_suffix(present: bool, valid: bool) -> bool {
    !present || valid
}
