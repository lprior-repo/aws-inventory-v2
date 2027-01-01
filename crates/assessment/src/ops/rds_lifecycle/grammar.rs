use super::decision::{
    KeyError, MAX_ENGINE_VERSION_BYTES, MilestoneDecision, MilestoneDecisionError,
    RdsMilestoneKind, ValidatedEngineKey, admit_milestone, admits_exact_count,
    admits_optional_version_suffix, admits_part_count, aurora_mysql_minor,
    calendar_month_bytes_valid, canonical_number_bytes, digit_byte, lower_byte,
    numeric_part_bytes_valid, release::canonical_shape, retain_key, suffix::validate_mysql_version,
    validate_raw_engine_id, validate_raw_engine_key,
};

#[cfg(inventory_verus)]
use super::decision::{
    spec_aurora_mysql_minor, spec_key_engine, spec_key_version, spec_raw_engine_key_result,
};
#[cfg(inventory_verus)]
use vstd::{prelude::*, string::StringSliceAdditionalSpecFns};

#[cfg(inventory_verus)]
#[path = "grammar/spec.rs"]
mod spec;
#[cfg(inventory_verus)]
pub(crate) use spec::{
    lemma_revision_stamp, spec_compact_calendar_date, spec_vendor_version_result,
};

#[cfg_attr(inventory_verus, verus_verify)]
const MAX_LEGACY_CEV_VERSION_BYTES: usize = 50;
#[cfg_attr(inventory_verus, verus_verify)]
const MAX_CEV_API_VERSION_BYTES: usize = 60;
#[cfg_attr(inventory_verus, verus_verify)]
const MAX_SQLSERVER_CEV_SUFFIX_BYTES: usize = 50;

#[cfg_attr(inventory_verus, verus_verify)]
enum SqlServerSuffixPolicy {
    Standard,
    Custom,
    Developer,
}

#[cfg(inventory_verus)]
verus! {
    spec fn cev_byte(bytes: Seq<u8>, i: int) -> bool {
        let b = bytes[i];
        (b'a' <= b <= b'z') || (b'0' <= b <= b'9') || b == b'_' || b == b'-'
            || (b == b'.' && i > 0 && bytes[i - 1] != b'.')
    }

    spec fn cev_name(bytes: Seq<u8>) -> bool {
        bytes.len() > 0 && bytes[bytes.len() as int - 1] != b'.'
            && forall|i: int| 0 <= i < bytes.len() ==> #[trigger] cev_byte(bytes, i)
    }

    spec fn spec_oracle_release_tag_at(bytes: Seq<u8>, index: int) -> bool {
        &&& 0 <= index < bytes.len()
        &&& (index == 0 || bytes[index - 1] == b'.')
        &&& {
            let tail = bytes.subrange(index, bytes.len() as int);
            spec::prefix(tail, b"ru-"@) || spec::prefix(tail, b"rur-"@)
                || spec::prefix(tail, b"mrp-"@) || spec::prefix(tail, b"spb-"@)
        }
    }

    spec fn spec_contains_oracle_release_tag(bytes: Seq<u8>) -> bool {
        exists|i: int| #[trigger] spec_oracle_release_tag_at(bytes, i)
    }

    spec fn spec_has_oracle_release_tail(name: Seq<u8>) -> bool {
        let (minor, rest) = spec::split(name, b'.');
        let (patch, rest) = spec::next_part(rest);
        let (build, rest) = spec::next_part(rest);
        match (patch, build, rest) {
            (Some(patch), Some(build), Some(tail)) => spec::digits(minor)
                && spec::digits(patch) && spec::digits(build) && spec_contains_oracle_release_tag(tail),
            _ => false,
        }
    }

    spec fn custom_oracle(bytes: Seq<u8>) -> bool {
        let (major, rest) = spec::split(bytes, b'.');
        bytes.len() <= MAX_LEGACY_CEV_VERSION_BYTES && spec::canonical(major) && match rest {
            None => false,
            Some(name) => !spec_has_oracle_release_tail(name) && cev_name(name),
        }
    }

    spec fn spec_aurora_mysql(bytes: Seq<u8>) -> bool {
        if bytes == b"3.05.0.1"@ || bytes == b"2.12.0.1"@ {
            true
        } else {
            let (major, rest) = spec::split(bytes, b'.');
            let (minor, rest) = spec::next_part(rest);
            let (third, rest) = spec::next_part(rest);
            spec::canonical(major) && match (minor, third) {
                (None, _) => true,
                (Some(minor), None) => spec_aurora_mysql_minor(minor),
                (Some(minor), Some(third)) => {
                    if third == b"mysql_aurora"@ {
                        spec::canonical(minor) && spec_aurora_mysql_suffix(major, minor, rest)
                    } else {
                        spec::canonical(third) && match rest {
                            None => spec_aurora_mysql_minor(minor),
                            Some(revision) => major == b"8"@ && minor == b"4"@
                                && spec::positive(revision),
                        }
                    }
                },
            }
        }
    }

    spec fn spec_aurora_mysql_suffix(
        major: Seq<u8>, minor: Seq<u8>, input: Option<Seq<u8>>,
    ) -> bool {
        let (inner_major, rest) = spec::next_part(input);
        let (inner_minor, rest) = spec::next_part(rest);
        let (patch, revision) = spec::next_part(rest);
        let compatible =
            (major == b"5"@ && minor == b"7"@ && inner_major == Some(b"2"@))
            || (major == b"8"@ && minor == b"0"@ && inner_major == Some(b"3"@))
            || (major == b"8"@ && minor == b"4"@
                && inner_major == Some(b"8"@) && inner_minor == Some(b"4"@));
        let release = match (inner_major, inner_minor, patch) {
            (Some(a), Some(b), Some(c)) => spec::canonical(a) && spec::canonical(c)
                && revision.is_none() && spec_aurora_mysql_minor(b),
            _ => false,
        };
        (compatible && release)
            || (major == b"8"@ && minor == b"0"@ && input == Some(b"3.05.0.1"@))
            || (major == b"5"@ && minor == b"7"@ && input == Some(b"2.12.0.1"@))
    }
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    match result {
        Ok(decision) => spec_key_engine(&decision.key)@ == engine@
            && spec_key_version(&decision.key)@ == version@
            && spec_raw_engine_key_result(engine.spec_bytes(), version.spec_bytes()) == Ok(())
            && spec_vendor_version_result(engine@, version.spec_bytes()) == Ok(())
            && match (kind, date) {
                (Some(expected_kind), Ok(expected_date)) =>
                    decision.kind == expected_kind && decision.date == expected_date,
                _ => false,
            },
        Err(_) => true,
    },
    match spec_raw_engine_key_result(engine.spec_bytes(), version.spec_bytes()) {
        Err(error) => result == Err(MilestoneDecisionError::Key(error)),
        Ok(()) => match spec_vendor_version_result(engine@, version.spec_bytes()) {
            Err(error) => result == Err(MilestoneDecisionError::Key(error)),
            Ok(()) => (kind.is_some() && date.is_ok()) ==> result.is_ok(),
        },
    },
    match result {
        Err(MilestoneDecisionError::UnsupportedMilestoneKind) => kind.is_none(),
        Err(MilestoneDecisionError::InvalidDate(error)) => kind.is_some() && date == Err(error),
        _ => true,
    },
    engine@ == "postgress"@ ==> result == Err(MilestoneDecisionError::Key(KeyError::InvalidEngineId)),
))]
pub(crate) fn classify_milestone<'a, D, E>(
    engine: &'a str,
    version: &'a str,
    kind: Option<RdsMilestoneKind>,
    date: Result<D, E>,
) -> Result<MilestoneDecision<ValidatedEngineKey<'a>, D>, MilestoneDecisionError<E>> {
    admit_milestone(validate_engine_key(engine, version), kind, date)
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    engine@ == "postgress"@ ==> result == Err(KeyError::InvalidEngineId),
))]
pub(crate) fn validate_engine(engine: &str) -> Result<(), KeyError> {
    #[cfg(inventory_verus)]
    proof! {
        if engine@ == "postgress"@ {
            super::decision::reject_postgress(engine, Seq::empty());
        }
    }
    validate_raw_engine_id(engine.as_bytes())
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    result == spec_vendor_version_result(engine@, version@),
))]
fn validate_engine_version(engine: &str, version: &[u8]) -> Result<(), KeyError> {
    if version.len() > MAX_ENGINE_VERSION_BYTES {
        return Err(KeyError::InvalidEngineVersion);
    }
    if engine == "postgres" {
        version_result(validate_postgres_version(version))
    } else if engine == "aurora-postgresql" {
        version_result(validate_aurora_postgres(version))
    } else if engine == "mysql" {
        validate_mysql_version(version)
    } else if engine == "mariadb" {
        version_result(canonical_parts(version, 2, 3))
    } else if engine == "aurora-mysql" {
        version_result(validate_aurora_mysql(version))
    } else if engine == "custom-oracle"
        || engine == "custom-oracle-ee"
        || engine == "custom-oracle-ee-cdb"
        || engine == "custom-oracle-se2"
        || engine == "custom-oracle-se2-cdb"
    {
        version_result(validate_oracle(version) || validate_cev(version))
    } else if engine == "oracle"
        || engine == "oracle-ee"
        || engine == "oracle-ee-cdb"
        || engine == "oracle-se2"
        || engine == "oracle-se2-cdb"
    {
        version_result(validate_oracle(version))
    } else if let Some(policy) = sqlserver_suffix_policy(engine) {
        version_result(validate_sqlserver(version, policy))
    } else if engine == "db2" || engine == "db2-se" || engine == "db2-ae" || engine == "db2-ce" {
        version_result(validate_db2(version))
    } else if engine == "aurora" && same_bytes(version, b"5.6.10a") {
        Ok(())
    } else {
        validate_fallback(version)
    }
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    match result {
        Ok(key) => spec_key_engine(&key)@ == engine@ && spec_key_version(&key)@ == version@
            && spec_raw_engine_key_result(engine.spec_bytes(), version.spec_bytes()) == Ok(())
            && spec_vendor_version_result(engine@, version.spec_bytes()) == Ok(()),
        Err(_) => true,
    },
    match spec_raw_engine_key_result(engine.spec_bytes(), version.spec_bytes()) {
        Err(error) => result == Err(error),
        Ok(()) => match spec_vendor_version_result(engine@, version.spec_bytes()) {
            Err(error) => result == Err(error),
            Ok(()) => result.is_ok(),
        },
    },
    engine@ == "postgress"@ ==> result == Err(KeyError::InvalidEngineId),
))]
pub(crate) fn validate_engine_key<'a>(
    engine: &'a str,
    version: &'a str,
) -> Result<ValidatedEngineKey<'a>, KeyError> {
    let bytes = version.as_bytes();
    #[cfg(inventory_verus)]
    proof! {
        if engine@ == "postgress"@ {
            super::decision::reject_postgress(engine, bytes@);
        }
    }
    validate_raw_engine_key(engine.as_bytes(), bytes)?;
    retain_key(engine, version, validate_engine_version(engine, bytes))
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    result == spec::version_result(valid),
))]
fn version_result(valid: bool) -> Result<(), KeyError> {
    if valid {
        Ok(())
    } else {
        Err(KeyError::InvalidEngineVersion)
    }
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(cut => ensures
    spec::first_separator(bytes@, separator, cut as int),
))]
fn first_separator(bytes: &[u8], separator: u8) -> usize {
    let mut cut = 0usize;
    #[cfg_attr(inventory_verus, verus_spec(
        invariant
            cut <= bytes.len(),
            forall|i: int| 0 <= i < cut ==> (#[trigger] bytes@[i]) != separator,
        decreases bytes.len() - cut,
    ))]
    while cut < bytes.len() {
        match bytes.get(cut) {
            Some(&byte) if byte != separator => {
                #[cfg(inventory_verus)]
                proof! {
                    assert forall|i: int| 0 <= i <= cut as int implies (#[trigger] bytes@[i]) != separator by {
                        if i == cut as int {
                            assert(bytes@[i] == byte);
                        }
                    }
                }
                cut = cut.saturating_add(1);
            }
            Some(_) => return cut,
            None => return bytes.len(),
        }
    }
    cut
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(parts => ensures
    (parts.0@, spec::view_part(parts.1)) == spec::split(bytes@, separator),
))]
fn split(bytes: &[u8], separator: u8) -> (&[u8], Option<&[u8]>) {
    let cut = first_separator(bytes, separator);
    #[cfg(inventory_verus)]
    proof! { spec::split_at_first(bytes@, separator, cut as int); }
    if cut == bytes.len() {
        return (bytes, None);
    }
    match (bytes.get(..cut), bytes.get(cut.saturating_add(1)..)) {
        (Some(head), Some(tail)) => (head, Some(tail)),
        _ => (bytes, None),
    }
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(parts => ensures
    (spec::view_part(parts.0), spec::view_part(parts.1)) == spec::next_part(spec::view_part(input)),
))]
fn next_part(input: Option<&[u8]>) -> (Option<&[u8]>, Option<&[u8]>) {
    match input {
        Some(bytes) => {
            let (head, tail) = split(bytes, b'.');
            (Some(head), tail)
        }
        None => (None, None),
    }
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(valid => ensures valid == spec::dotted(bytes@, min, max),))]
fn canonical_parts(bytes: &[u8], min: usize, max: usize) -> bool {
    let (count, canonical) = canonical_shape(bytes);
    canonical && admits_part_count(count, min, max)
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(tail => ensures
    spec::view_part(tail) == if spec::prefix(bytes@, tag@) {
        Some(spec::untag(bytes@, tag@))
    } else { None },
))]
fn untag<'a>(bytes: &'a [u8], tag: &[u8]) -> Option<&'a [u8]> {
    if !same_bytes(bytes.get(..tag.len())?, tag) {
        return None;
    }
    bytes.get(tag.len()..)
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(equal => ensures equal == (left@ == right@),))]
pub(super) fn same_bytes(left: &[u8], right: &[u8]) -> bool {
    let equal = <[u8] as PartialEq>::eq(left, right);
    #[cfg(inventory_verus)]
    proof! {
        if equal {
            assert(left@ =~= right@);
        }
    }
    equal
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(valid => ensures valid == spec::tagged(bytes@, tag@, unpadded),))]
fn tagged(bytes: &[u8], tag: &[u8], unpadded: bool) -> bool {
    let Some(digits) = untag(bytes, tag) else {
        return false;
    };
    if unpadded {
        digits.first() != Some(&b'0') && canonical_number_bytes(digits)
    } else {
        numeric_part_bytes_valid(digits)
    }
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(valid => ensures valid == spec::postgres(bytes@),))]
fn validate_postgres_version(bytes: &[u8]) -> bool {
    let (release, suffix) = split(bytes, b'-');
    match suffix {
        None => canonical_parts(release, 1, 3),
        Some(tail) => {
            canonical_parts(release, 2, 3)
                && (tagged(tail, b"R", true) || validate_postgres_rds(tail))
        }
    }
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(valid => ensures valid == spec::postgres_rds(bytes@),))]
fn validate_postgres_rds(bytes: &[u8]) -> bool {
    let tail = match untag(bytes, b"RDS.") {
        Some(tail) => tail,
        None => match untag(bytes, b"rds.") {
            Some(tail) => tail,
            None => return false,
        },
    };
    validate_postgres_stamp(tail)
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(valid => ensures valid == spec::postgres_stamp(tail@),))]
fn validate_postgres_stamp(tail: &[u8]) -> bool {
    let (date, revision) = split(tail, b'.');
    valid_compact_calendar_date(date)
        && match revision {
            None => true,
            Some(value) => tagged(value, b"R", true),
        }
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(valid => ensures valid == spec::aurora_postgres(bytes@),))]
fn validate_aurora_postgres(bytes: &[u8]) -> bool {
    let (release, suffix) = split(bytes, b'-');
    match suffix {
        None => canonical_parts(release, 1, 3),
        Some(tail) => same_bytes(tail, b"limitless") && canonical_parts(release, 2, 2),
    }
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(valid => ensures valid == spec_aurora_mysql(bytes@),))]
fn validate_aurora_mysql(bytes: &[u8]) -> bool {
    if same_bytes(bytes, b"3.05.0.1") || same_bytes(bytes, b"2.12.0.1") {
        return true;
    }
    let (major, rest) = split(bytes, b'.');
    if !canonical_number_bytes(major) {
        return false;
    }
    let (minor, inner_rest) = next_part(rest);
    let (third, inner_rest_2) = next_part(inner_rest);
    match (minor, third) {
        (None, _) => true,
        (Some(present_minor), None) => aurora_mysql_minor(present_minor),
        (Some(present_minor), Some(matched_third))
            if same_bytes(matched_third, b"mysql_aurora") =>
        {
            canonical_number_bytes(present_minor)
                && validate_aurora_mysql_suffix(major, present_minor, inner_rest_2)
        }
        (Some(present_minor), Some(present_third)) => {
            canonical_number_bytes(present_third)
                && match inner_rest_2 {
                    None => aurora_mysql_minor(present_minor),
                    Some(revision) => {
                        same_bytes(major, b"8")
                            && same_bytes(present_minor, b"4")
                            && revision.first() != Some(&b'0')
                            && canonical_number_bytes(revision)
                    }
                }
        }
    }
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(valid => ensures
    valid == spec_aurora_mysql_suffix(major@, minor@, spec::view_part(input)),
))]
fn validate_aurora_mysql_suffix(major: &[u8], minor: &[u8], input: Option<&[u8]>) -> bool {
    let Some(suffix) = input else {
        return false;
    };
    if (same_bytes(suffix, b"3.05.0.1") && same_bytes(major, b"8") && same_bytes(minor, b"0"))
        || (same_bytes(suffix, b"2.12.0.1") && same_bytes(major, b"5") && same_bytes(minor, b"7"))
    {
        return true;
    }
    let (inner_major, rest) = next_part(input);
    let (inner_minor, inner_rest) = next_part(rest);
    let (patch, inner_rest_2) = next_part(inner_rest);
    let (Some(present_inner_major), Some(present_inner_minor), Some(present_patch)) =
        (inner_major, inner_minor, patch)
    else {
        return false;
    };
    if !canonical_number_bytes(present_inner_major)
        || !canonical_number_bytes(present_patch)
        || inner_rest_2.is_some()
        || !aurora_mysql_minor(present_inner_minor)
    {
        return false;
    }
    (same_bytes(major, b"5") && same_bytes(minor, b"7") && same_bytes(present_inner_major, b"2"))
        || (same_bytes(major, b"8")
            && same_bytes(minor, b"0")
            && same_bytes(present_inner_major, b"3"))
        || (same_bytes(major, b"8")
            && same_bytes(minor, b"4")
            && same_bytes(present_inner_major, b"8")
            && same_bytes(present_inner_minor, b"4"))
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(valid => ensures valid == custom_oracle(bytes@),))]
fn validate_cev(bytes: &[u8]) -> bool {
    if bytes.len() > MAX_LEGACY_CEV_VERSION_BYTES {
        return false;
    }
    let (major, Some(name)) = split(bytes, b'.') else {
        return false;
    };
    canonical_number_bytes(major) && !has_oracle_release_tail(name) && validate_cev_name(name)
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(reserved => ensures
    reserved == spec_has_oracle_release_tail(name@),
))]
fn has_oracle_release_tail(name: &[u8]) -> bool {
    let (minor, rest) = split(name, b'.');
    let (patch, inner_rest) = next_part(rest);
    let (build, inner_rest_2) = next_part(inner_rest);
    let (Some(present_patch), Some(present_build), Some(tail)) = (patch, build, inner_rest_2)
    else {
        return false;
    };
    numeric_part_bytes_valid(minor)
        && numeric_part_bytes_valid(present_patch)
        && numeric_part_bytes_valid(present_build)
        && contains_oracle_release_tag(tail)
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(reserved => ensures
    reserved == spec_oracle_release_tag_at(bytes@, index as int),
))]
fn oracle_release_tag_at(bytes: &[u8], index: usize) -> bool {
    if index >= bytes.len() || (index != 0 && bytes.get(index.saturating_sub(1)) != Some(&b'.')) {
        return false;
    }
    let Some(tail) = bytes.get(index..) else {
        return false;
    };
    untag(tail, b"ru-").is_some()
        || untag(tail, b"rur-").is_some()
        || untag(tail, b"mrp-").is_some()
        || untag(tail, b"spb-").is_some()
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(reserved => ensures
    reserved == spec_contains_oracle_release_tag(bytes@),
))]
fn contains_oracle_release_tag(bytes: &[u8]) -> bool {
    let mut index = 0usize;
    #[cfg_attr(inventory_verus, verus_spec(
        invariant
            index <= bytes.len(),
            forall|i: int| 0 <= i < index ==> !(#[trigger] spec_oracle_release_tag_at(bytes@, i)),
        decreases bytes.len() - index,
    ))]
    while index < bytes.len() {
        if oracle_release_tag_at(bytes, index) {
            #[cfg(inventory_verus)]
            proof! {
                assert(exists|i: int| #[trigger] spec_oracle_release_tag_at(bytes@, i)) by {
                    assert(spec_oracle_release_tag_at(bytes@, index as int));
                }
            }
            return true;
        }
        #[cfg(inventory_verus)]
        proof! {
            assert forall|i: int| 0 <= i <= index as int implies
                !(#[trigger] spec_oracle_release_tag_at(bytes@, i)) by {
                if i < index as int {
                    assert(!spec_oracle_release_tag_at(bytes@, i));
                }
            }
        }
        index = index.saturating_add(1);
    }
    #[cfg(inventory_verus)]
    proof! {
        assert(!spec_contains_oracle_release_tag(bytes@)) by {
            if spec_contains_oracle_release_tag(bytes@) {
                let i = choose|i: int| #[trigger] spec_oracle_release_tag_at(bytes@, i);
                assert(0 <= i < index);
                assert(!spec_oracle_release_tag_at(bytes@, i));
            }
        }
    }
    false
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(valid => ensures valid == cev_name(bytes@),))]
fn validate_cev_name(bytes: &[u8]) -> bool {
    let mut index = 0usize;
    let mut after_dot = true;
    #[cfg_attr(inventory_verus, verus_spec(
        invariant
            index <= bytes.len(),
            after_dot == (index == 0 || bytes@[index as int - 1] == b'.'),
            forall|i: int| 0 <= i < index ==> #[trigger] cev_byte(bytes@, i),
        decreases bytes.len() - index,
    ))]
    while index < bytes.len() {
        let Some(&byte) = bytes.get(index) else {
            return false;
        };
        let dot = byte == b'.';
        if !(lower_byte(byte)
            || digit_byte(byte)
            || byte == b'_'
            || byte == b'-'
            || (dot && !after_dot))
        {
            #[cfg(inventory_verus)]
            proof! {
                assert(!cev_byte(bytes@, index as int));
                assert(!(forall|i: int| 0 <= i < bytes@.len() ==> #[trigger] cev_byte(bytes@, i)));
            }
            return false;
        }
        #[cfg(inventory_verus)]
        proof! { assert(cev_byte(bytes@, index as int)); }
        after_dot = dot;
        index = index.saturating_add(1);
    }
    !after_dot
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(valid => ensures valid == spec::oracle(bytes@),))]
fn validate_oracle(bytes: &[u8]) -> bool {
    let (major, rest) = split(bytes, b'.');
    if !canonical_number_bytes(major) {
        return false;
    }
    let (minor, inner_rest) = next_part(rest);
    let (patch, inner_rest_2) = next_part(inner_rest);
    let (build, tail_parts) = next_part(inner_rest_2);
    match (minor, patch, build) {
        (None, _, _) => true,
        (Some(a), Some(b), Some(c)) => {
            canonical_number_bytes(a)
                && canonical_number_bytes(b)
                && canonical_number_bytes(c)
                && validate_oracle_tail(tail_parts)
        }
        _ => false,
    }
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(valid => ensures
    valid == spec::oracle_tail(spec::view_part(input)),
))]
fn validate_oracle_tail(input: Option<&[u8]>) -> bool {
    let (ru, rest) = next_part(input);
    let (release, inner_rest) = next_part(rest);
    let (revision, inner_rest_2) = next_part(inner_rest);
    match (ru, release, revision) {
        (None, _, _) => true,
        (Some(tag), None, _) => tagged(tag, b"v", false),
        (Some(present_ru), Some(present_release), Some(present_revision)) => {
            inner_rest_2.is_none()
                && validate_oracle_update(present_ru, present_release, present_revision)
        }
        _ => false,
    }
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(valid => ensures
    valid == spec::oracle_update(ru@, release@, revision@),
))]
fn validate_oracle_update(ru: &[u8], release: &[u8], revision: &[u8]) -> bool {
    let Some(present_ru) = release_month(ru, b"ru-") else {
        return false;
    };
    tagged(revision, b"r", true)
        && match release_month(release, b"mrp-") {
            Some(mrp) => mrp >= present_ru,
            None => release_month(release, b"rur-").is_some() || tagged(release, b"spb-", true),
        }
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(stamp => ensures
    (match stamp { Some(month) => Some(month as int), None => None }) == spec::release_month(bytes@, tag@),
))]
fn release_month(bytes: &[u8], tag: &[u8]) -> Option<u32> {
    let stamp = untag(bytes, tag)?;
    if stamp.len() != 7 || stamp.get(4) != Some(&b'-') {
        return None;
    }
    let year = decimal_year(stamp)?;
    let month = stamp.get(5..)?;
    if year == 0 || !calendar_month_bytes_valid(month) {
        return None;
    }
    let resolved_month = decimal_pair(*month.first()?, *month.get(1)?)?;
    year.checked_mul(12)?.checked_add(resolved_month)
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(policy => ensures
    policy == spec::sqlserver_suffix_policy(engine@),
))]
fn sqlserver_suffix_policy(engine: &str) -> Option<SqlServerSuffixPolicy> {
    if engine == "sqlserver-dev-ee" || engine == "sqlserver-dev-se" {
        Some(SqlServerSuffixPolicy::Developer)
    } else if engine == "custom-sqlserver-ee"
        || engine == "custom-sqlserver-se"
        || engine == "custom-sqlserver-web"
        || engine == "custom-sqlserver-dev"
    {
        Some(SqlServerSuffixPolicy::Custom)
    } else if engine == "sqlserver"
        || engine == "sqlserver-ee"
        || engine == "sqlserver-se"
        || engine == "sqlserver-ex"
        || engine == "sqlserver-web"
    {
        Some(SqlServerSuffixPolicy::Standard)
    } else {
        None
    }
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(valid => ensures valid == spec::sqlserver(bytes@, policy),))]
fn validate_sqlserver(bytes: &[u8], policy: SqlServerSuffixPolicy) -> bool {
    let (major, rest) = split(bytes, b'.');
    let (minor, inner_rest) = next_part(rest);
    let (build, inner_rest_2) = next_part(inner_rest);
    let (revision, remaining_parts) = next_part(inner_rest_2);
    match (minor, build, revision) {
        (Some(present_minor), None, None) => {
            canonical_number_bytes(major)
                && numeric_part_bytes_valid(present_minor)
                && present_minor.len() == 2
        }
        (Some(present_minor), Some(present_build), Some(present_revision)) => {
            numeric_part_bytes_valid(major)
                && numeric_part_bytes_valid(present_minor)
                && numeric_part_bytes_valid(present_build)
                && numeric_part_bytes_valid(present_revision)
                && validate_sqlserver_suffix(remaining_parts, policy, bytes.len())
        }
        _ => false,
    }
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(valid => ensures
    valid == spec::sqlserver_suffix(spec::view_part(input), policy, version_len as int),
))]
fn validate_sqlserver_suffix(
    input: Option<&[u8]>,
    policy: SqlServerSuffixPolicy,
    version_len: usize,
) -> bool {
    let Some(name) = input else {
        return true;
    };
    match policy {
        SqlServerSuffixPolicy::Standard => optional_v_tag(input),
        SqlServerSuffixPolicy::Custom => {
            version_len <= MAX_LEGACY_CEV_VERSION_BYTES && validate_cev_name(name)
        }
        SqlServerSuffixPolicy::Developer => {
            optional_v_tag(input)
                || (version_len <= MAX_CEV_API_VERSION_BYTES
                    && name.len() <= MAX_SQLSERVER_CEV_SUFFIX_BYTES
                    && validate_cev_name(name))
        }
    }
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(valid => ensures
    valid == match tag { None => true, Some(bytes) => spec::tagged(bytes@, b"v"@, false) },
))]
fn optional_v_tag(tag: Option<&[u8]>) -> bool {
    let present = tag.is_some();
    let valid = match tag {
        Some(bytes) => tagged(bytes, b"v", false),
        None => false,
    };
    admits_optional_version_suffix(present, valid)
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(valid => ensures valid == spec::db2(bytes@),))]
fn validate_db2(bytes: &[u8]) -> bool {
    let (major, rest) = split(bytes, b'.');
    let (minor, inner_rest) = next_part(rest);
    let (fix, inner_rest_2) = next_part(inner_rest);
    let (build, residual_parts) = next_part(inner_rest_2);
    let (bundle, build_rest) = next_part(residual_parts);
    let (release, bundle_tail) = next_part(build_rest);
    match (minor, fix, build) {
        (Some(present_minor), None, None) => {
            canonical_number_bytes(major) && canonical_number_bytes(present_minor)
        }
        (Some(present_minor), Some(present_fix), Some(present_build)) => {
            numeric_part_bytes_valid(major)
                && numeric_part_bytes_valid(present_minor)
                && numeric_part_bytes_valid(present_fix)
                && numeric_part_bytes_valid(present_build)
                && match (bundle, release) {
                    (None, None) => true,
                    (Some(present_bundle), Some(present_release)) => {
                        bundle_tail.is_none()
                            && tagged(present_bundle, b"sb", false)
                            && tagged(present_release, b"r", false)
                    }
                    _ => false,
                }
        }
        _ => false,
    }
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    result == if spec::dotted(bytes@, 2, 2) { Err(KeyError::AmbiguousEngineVersion) }
        else { spec::version_result(spec::dotted(bytes@, 3, 3)) },
))]
fn validate_fallback(bytes: &[u8]) -> Result<(), KeyError> {
    let (count, canonical) = canonical_shape(bytes);
    if canonical && admits_exact_count(count, 2) {
        return Err(KeyError::AmbiguousEngineVersion);
    }
    version_result(canonical && admits_exact_count(count, 3))
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(valid => ensures valid == spec_compact_calendar_date(bytes@),))]
pub(super) fn valid_compact_calendar_date(bytes: &[u8]) -> bool {
    compact_calendar_date(bytes).is_some()
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(date => ensures date.is_some() == spec_compact_calendar_date(bytes@),))]
fn compact_calendar_date(bytes: &[u8]) -> Option<()> {
    if bytes.len() != 8 {
        return None;
    }
    let year = decimal_year(bytes)?;
    let month = decimal_pair(*bytes.get(4)?, *bytes.get(5)?)?;
    let day = decimal_pair(*bytes.get(6)?, *bytes.get(7)?)?;
    if year == 0 || day == 0 || day > compact_days(year, month) {
        return None;
    }
    Some(())
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(days => ensures
    days as int == spec::compact_days(year as int, month as int),
))]
fn compact_days(year: u32, month: u32) -> u32 {
    match month {
        1 | 3 | 5 | 7 | 8 | 10 | 12 => 31,
        4 | 6 | 9 | 11 => 30,
        2 if year.checked_rem(4) == Some(0)
            && (year.checked_rem(100) != Some(0) || year.checked_rem(400) == Some(0)) =>
        {
            29
        }
        2 => 28,
        _ => 0,
    }
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(value => ensures
    value.is_some() == (bytes@.len() >= 4 && spec::decimal_digit(bytes@[0])
        && spec::decimal_digit(bytes@[1]) && spec::decimal_digit(bytes@[2]) && spec::decimal_digit(bytes@[3])),
    match value {
        Some(year) => year <= 9999 && year as int == 100 * spec::pair(bytes@[0], bytes@[1])
            + spec::pair(bytes@[2], bytes@[3]),
        None => true,
    },
))]
fn decimal_year(bytes: &[u8]) -> Option<u32> {
    let high = decimal_pair(*bytes.first()?, *bytes.get(1)?)?;
    let low = decimal_pair(*bytes.get(2)?, *bytes.get(3)?)?;
    high.checked_mul(100)?.checked_add(low)
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(value => ensures
    value.is_some() == (spec::decimal_digit(tens) && spec::decimal_digit(ones)),
    match value { Some(pair) => pair <= 99 && pair as int == spec::pair(tens, ones), None => true },
))]
fn decimal_pair(tens: u8, ones: u8) -> Option<u32> {
    if tens > b'9' || ones > b'9' {
        return None;
    }
    let converted_tens = u32::from(tens.checked_sub(b'0')?);
    let converted_ones = u32::from(ones.checked_sub(b'0')?);
    converted_tens.checked_mul(10)?.checked_add(converted_ones)
}

#[cfg(test)]
mod tests {
    use crate::ops::maintenance_calendar::{
        CalendarSignalKind, CalendarTarget, LifecycleSignal, build_calendar_entries,
    };

    use super::super::{LifecycleInputError, MilestoneKind, RdsCalendarRow, parse_rds_milestone};
    use super::{KeyError, validate_engine, validate_engine_key};

    #[test]
    fn custom_oracle_rejects_a_trailing_dot() {
        let engine = "custom-oracle-ee";
        let version = "19.my_cev1";
        assert_eq!(
            validate_engine_key(engine, version).map(|key| (key.engine(), key.version())),
            Ok((engine, version)),
        );
        assert_eq!(
            validate_engine_key(engine, "19.my_cev1."),
            Err(KeyError::InvalidEngineVersion),
        );
    }

    fn extended_support_row<'a>(engine: &'a str, version: &'a str) -> RdsCalendarRow<'a> {
        RdsCalendarRow {
            engine,
            version,
            kind: MilestoneKind::ExtendedSupportEnd,
            date: "2031-10-05",
            source_id: "aws",
        }
    }

    fn assert_calendar_entry(
        engine: &str,
        version: &str,
    ) -> Result<(), Box<dyn std::error::Error>> {
        let milestone = parse_rds_milestone(&extended_support_row(engine, version))?;
        assert_eq!(milestone.standard_support_end(), None);
        assert_eq!(milestone.extended_support_end(), Some(milestone.date()));
        let lifecycle = [LifecycleSignal::Rds(&milestone)];
        let calendar = build_calendar_entries(&[], &lifecycle, &[], &[])?;
        assert!(
            matches!(calendar.dated(), [entry]
            if entry.date.to_calendar_date() == (2031, time::Month::October, 5)
                && entry.kind == CalendarSignalKind::RdsLifecycle(MilestoneKind::ExtendedSupportEnd)
                && entry.source_id == "aws"
                && matches!(&entry.target, CalendarTarget::RdsEngine { engine: e, version: v }
                    if e.as_str() == engine && v.as_str() == version)),
            "{engine}/{version}"
        );
        assert!(calendar.undated().is_empty());
        assert!(calendar.rejected().is_empty());
        Ok(())
    }

    fn assert_version_error(engine: &str, version: &str, error: LifecycleInputError) {
        assert_eq!(
            parse_rds_milestone(&extended_support_row(engine, version)),
            Err(error),
            "{engine}/{version}",
        );
    }

    #[test]
    fn custom_oracle_ru_releases_cannot_fall_back_to_cev() -> Result<(), Box<dyn std::error::Error>>
    {
        for engine in [
            "custom-oracle",
            "custom-oracle-ee",
            "custom-oracle-ee-cdb",
            "custom-oracle-se2",
            "custom-oracle-se2-cdb",
        ] {
            assert_calendar_entry(engine, "19.0.0.0.ru-2024-04.rur-2024-04.r1")?;
            for version in [
                "19.0.0.0.ru-2024-13.rur-2024-04.r1",
                "19.0.0.0.rur-2024-04.ru-2024-04.r1",
                "19.0.0.0.mrp-2024-04.ru-2024-04.r1",
                "19.0.0.0.spb-1.ru-2024-04.r1",
                "19.0.0.0.ru-2024-04.rur-2024-00.r1",
                "19.0.0.0.ru-2024-04.mrp-2024-03.r1",
                "19.0.0.0.ru-2024-04.spb-0.r1",
                "19.0.0.0.ru-2024-04.rur-2024-04.r01",
                "19.0.0.0.ru-2024-04",
                "19.0.0.0.ru-2024-04.rur-2024-04.r1.extra",
                "19.00.0.0.ru-2024-04.rur-2024-04.r1",
                "19.0.0.0.bad.ru-2024-04.rur-2024-04.r1",
                "19.0.0.0.extra.rur-2024-04.r1",
                "19.0.0.0.extra.more.mrp-2024-04.r1",
                "19.00.0.0.extra.spb-1",
            ] {
                assert_version_error(engine, version, LifecycleInputError::InvalidEngineVersion);
            }
            for version in [
                "19.0.0",
                "19.0.0.0",
                "19.my_cev1",
                "19.0.0.ru-2024-04",
                "19.0.0.0.team_cev.rc1",
                "19.0.0.0.team-ru-2024-04.rc1",
                "19.ru-2024-04.rur-2024-04.r1",
            ] {
                assert_calendar_entry(engine, version)?;
            }
        }
        Ok(())
    }

    #[test]
    fn legacy_aurora_version_preserves_numeric_fallback() -> Result<(), Box<dyn std::error::Error>>
    {
        assert_calendar_entry("aurora", "5.6.10a")?;
        for (engine, version) in [
            ("aurora", "5.6.10A"),
            ("aurora", "5.6.10b"),
            ("aurora", "5.6.11a"),
            ("aurora", "05.6.10a"),
            ("aurora", "5.6.10a.1"),
            ("aurora-mysql", "5.6.10a"),
            ("testdb", "5.6.10a"),
        ] {
            assert_version_error(engine, version, LifecycleInputError::InvalidEngineVersion);
        }
        assert_version_error("aurora", "5.6", LifecycleInputError::AmbiguousEngineVersion);
        assert_calendar_entry("aurora", "5.6.10")
    }

    #[test]
    fn sqlserver_cev_versions_reach_the_calendar_exactly() -> Result<(), Box<dyn std::error::Error>>
    {
        for (engine, version) in [
            ("custom-sqlserver-ee", "15.00.4249.2.my_cevtest"),
            ("custom-sqlserver-ee", "16.00.4215.2.my_cev1"),
            ("custom-sqlserver-se", "16.00.4215.2.my_cev1"),
            ("custom-sqlserver-web", "16.00.4215.2.my_cev1.release-2"),
            ("custom-sqlserver-dev", "16.00.4215.2.my_cev1"),
            ("sqlserver-dev-ee", "16.00.4215.2.my_cev1"),
            ("sqlserver-dev-ee", "16.00.4215.2.my_cev1.release-2"),
            ("sqlserver-dev-ee", "17.00.4075.5.my-dev-cev"),
        ] {
            assert_calendar_entry(engine, version)?;
        }
        Ok(())
    }

    #[test]
    fn documented_developer_se_cev_replays_and_ordinary_editions_reject_it()
    -> Result<(), Box<dyn std::error::Error>> {
        let version = "17.00.4075.5.cev-dev-se-ss2025-cu8";
        assert_calendar_entry("sqlserver-dev-se", version)?;
        for engine in ["sqlserver-ee", "sqlserver-se"] {
            for current_version in [version, "16.00.4215.2.my_cev1"] {
                assert_version_error(
                    engine,
                    current_version,
                    LifecycleInputError::InvalidEngineVersion,
                );
            }
        }
        assert_version_error(
            "sqlserver-dev-se",
            "17.00.4075.5.cev-dev-se-ss2025-cu8.",
            LifecycleInputError::InvalidEngineVersion,
        );
        assert_calendar_entry("sqlserver-dev-se", "17.00.4075.5.v1")
    }

    #[test]
    fn sqlserver_cevs_preserve_malformed_and_ambiguous_errors() {
        for engine in [
            "custom-sqlserver-ee",
            "sqlserver-dev-ee",
            "sqlserver-dev-se",
        ] {
            for version in [
                "16.00.4215.my_cev1",
                "16.00.4215.v2.my_cev1",
                "16.00.4215.2.",
                "16.00.4215.2..my_cev1",
                "16.00.4215.2.my_cev1.",
                "16.00.4215.2.my_cev1..rc1",
                "16.00.4215.2.My_cev1",
                "16.00.4215.2.my+cev1",
            ] {
                assert_version_error(engine, version, LifecycleInputError::InvalidEngineVersion);
            }
            assert_version_error(
                engine,
                "16.00.4215.2.my_cev1.any",
                LifecycleInputError::AmbiguousEngineVersion,
            );
        }
    }

    #[test]
    fn sqlserver_developer_cevs_apply_api_and_suffix_limits_independently()
    -> Result<(), Box<dyn std::error::Error>> {
        let at_51 = format!("17.00.4075.5.{}", "a".repeat(38));
        let at_api_limit = format!("17.00.4075.5.{}", "a".repeat(47));
        let over_api_limit = format!("{at_api_limit}a");
        let at_suffix_limit = format!("1.00.1.2.{}", "a".repeat(50));
        let over_suffix_limit = format!("{at_suffix_limit}a");
        assert_eq!(
            (at_51.len(), at_api_limit.len(), over_api_limit.len()),
            (51, 60, 61)
        );
        assert_eq!((at_suffix_limit.len(), over_suffix_limit.len()), (59, 60));

        for engine in ["sqlserver-dev-ee", "sqlserver-dev-se"] {
            for version in [&at_51, &at_api_limit, &at_suffix_limit] {
                assert_calendar_entry(engine, version)?;
            }
            for version in [&over_api_limit, &over_suffix_limit] {
                assert_version_error(engine, version, LifecycleInputError::InvalidEngineVersion);
            }
        }
        let at_legacy_limit = format!("17.00.4075.5.{}", "a".repeat(37));
        assert_eq!(at_legacy_limit.len(), 50);
        assert_calendar_entry("custom-sqlserver-ee", &at_legacy_limit)?;
        assert_version_error(
            "custom-sqlserver-ee",
            &at_51,
            LifecycleInputError::InvalidEngineVersion,
        );
        Ok(())
    }

    #[test]
    fn sqlserver_standard_tags_bypass_cev_limits_except_on_custom_editions()
    -> Result<(), Box<dyn std::error::Error>> {
        let at_50 = format!("16.00.4215.2.v{}", "1".repeat(36));
        let at_51 = format!("{at_50}1");
        let at_61 = format!("16.00.4215.2.v{}", "1".repeat(47));
        let over_both_cev_limits = format!("16.00.4215.2.v{}", "1".repeat(242));
        let over_version_limit = format!("{over_both_cev_limits}1");
        assert_eq!((at_50.len(), at_51.len(), at_61.len()), (50, 51, 61));
        assert_eq!(
            (over_both_cev_limits.len(), over_version_limit.len()),
            (256, 257)
        );
        for engine in [
            "sqlserver-dev-ee",
            "sqlserver-dev-se",
            "sqlserver-ee",
            "sqlserver-se",
        ] {
            for version in [
                "16.00",
                "16.00.4215.2",
                "16.00.4215.2.v1",
                &at_51,
                &at_61,
                &over_both_cev_limits,
            ] {
                assert_calendar_entry(engine, version)?;
            }
            assert_version_error(
                engine,
                &over_version_limit,
                LifecycleInputError::InvalidEngineVersion,
            );
        }
        assert_calendar_entry("custom-sqlserver-ee", &at_50)?;
        assert_version_error(
            "custom-sqlserver-ee",
            &at_51,
            LifecycleInputError::InvalidEngineVersion,
        );
        Ok(())
    }

    #[test]
    fn retains_exact_aurora_mysql_milestones() -> Result<(), LifecycleInputError> {
        for version in [
            "8.4.mysql_aurora.8.4.7",
            "8.4.mysql_aurora.8.4.8",
            "8.4",
            "8.4.7.1",
            "8.4.8.2",
            "8.0.mysql_aurora.3.04.0",
            "8.0.mysql_aurora.3.05.0",
            "8.0.mysql_aurora.3.05.0.1",
            "5.7.mysql_aurora.2.12.4",
            "5.7.mysql_aurora.2.12.0.1",
            "5.7.mysql_aurora.2.11.3",
            "2.12.0.1",
            "2.11.3",
            "3.04.0",
            "3.05.0.1",
        ] {
            let milestone = parse_rds_milestone(&RdsCalendarRow {
                engine: "aurora-mysql",
                version,
                kind: MilestoneKind::ExtendedSupportEnd,
                date: "2031-10-05",
                source_id: "aws",
            })?;
            assert_eq!(milestone.engine().as_str(), "aurora-mysql");
            assert_eq!(milestone.version().as_str(), version);
            assert_eq!(milestone.kind(), MilestoneKind::ExtendedSupportEnd);
            assert_eq!(
                milestone.date().to_calendar_date(),
                (2031, time::Month::October, 5)
            );
            assert_eq!(milestone.standard_support_end(), None);
            assert_eq!(milestone.extended_support_end(), Some(milestone.date()));
        }
        Ok(())
    }

    #[test]
    fn rejects_malformed_aurora_mysql_84_neighbors() {
        for version in [
            "8.4.mysql_aurora.8.5.7",
            "8.5.mysql_aurora.8.4.7",
            "8.4.mysql_aurora.3.04.0",
            "8.04.mysql_aurora.8.4.7",
            "8.4.mysql_aurora.08.4.7",
            "8.4.mysql_aurora.8.04.7",
            "8.0.mysql_aurora.8.04.7",
            "8.4.mysql_aurora.8.4.07",
            "8.4.MYSQL_AURORA.8.4.7",
            "8.4.mysql_aurora.8.4",
            "8.4.mysql_aurora.8.4.",
            "8.4.mysql_aurora.8.4.7.1",
        ] {
            assert_eq!(
                parse_rds_milestone(&RdsCalendarRow {
                    engine: "aurora-mysql",
                    version,
                    kind: MilestoneKind::ExtendedSupportEnd,
                    date: "2031-10-05",
                    source_id: "aws",
                }),
                Err(LifecycleInputError::InvalidEngineVersion),
                "version {version:?}",
            );
        }
    }

    #[test]
    fn bare_aurora_mysql_84_hotfixes_reach_the_calendar_without_widening_other_forms()
    -> Result<(), Box<dyn std::error::Error>> {
        let engine = "aurora-mysql";
        let published = "8.4.7.1";
        assert_calendar_entry(engine, published)?;
        for version in [
            "8.4.7.0",
            "8.4.7.01",
            "8.4.07.1",
            "8.04.7.1",
            "08.4.7.1",
            "8.4.7.r1",
            "8.4.7.",
            "8.4.7.1.0",
            "8.5.7.1",
            "9.4.7.1",
        ] {
            assert_version_error(engine, version, LifecycleInputError::InvalidEngineVersion);
        }
        for other_engine in ["aurora", "aurora-postgresql", "mysql"] {
            assert_version_error(
                other_engine,
                published,
                LifecycleInputError::InvalidEngineVersion,
            );
        }
        assert_calendar_entry(engine, "8.4.7")
    }

    #[test]
    fn rejects_crossed_aurora_mysql_keys_and_hotfix_neighbors_after_projection()
    -> Result<(), Box<dyn std::error::Error>> {
        let row = RdsCalendarRow {
            engine: "aurora-mysql",
            version: "8.0.mysql_aurora.3.05.0.1",
            kind: MilestoneKind::ExtendedSupportEnd,
            date: "2031-10-05",
            source_id: "aws",
        };
        let milestone = parse_rds_milestone(&row)?;
        let lifecycle = [LifecycleSignal::Rds(&milestone)];
        let calendar = build_calendar_entries(&[], &lifecycle, &[], &[])?;
        assert!(matches!(calendar.dated(), [entry]
            if entry.date.to_calendar_date() == (2031, time::Month::October, 5)
                && entry.kind == CalendarSignalKind::RdsLifecycle(MilestoneKind::ExtendedSupportEnd)
                && entry.source_id == "aws"
                && matches!(&entry.target, CalendarTarget::RdsEngine { engine, version }
                    if engine.as_str() == "aurora-mysql"
                        && version.as_str() == "8.0.mysql_aurora.3.05.0.1")));
        assert!(calendar.undated().is_empty());
        assert!(calendar.rejected().is_empty());

        for version in [
            "5.7.mysql_aurora.3.04.0",
            "8.0.mysql_aurora.2.12.4",
            "8.0.mysql_aurora.2.12.0.1",
            "8.4.mysql_aurora.2.12.0.1",
            "5.7.mysql_aurora.2.12.0.01",
            "5.7.mysql_aurora.2.12.0.1.0",
            "2.05.0.1",
            "2.11.3.2",
            "5.7.mysql_aurora.2.11.3.2",
            "2.12.0.2",
            "5.7.mysql_aurora.2.12.0.2",
            "2.12.0.0",
            "5.8.mysql_aurora.2.12.4",
            "8.1.mysql_aurora.3.04.0",
            "8.0.mysql_aurora.8.4.7",
            "5.7.mysql_aurora.3.05.0.1",
            "8.0.mysql_aurora.3.05.0.2",
            "8.0.mysql_aurora.3.05.0.01",
            "8.0.mysql_aurora.3.05.0.1.0",
            "8.0.mysql_aurora.3.5.0.1",
            "3.05.0.2",
            "3.05.0.01",
            "3.05.0.1.0",
            "3.5.0.1",
        ] {
            assert_eq!(
                parse_rds_milestone(&RdsCalendarRow { version, ..row }),
                Err(LifecycleInputError::InvalidEngineVersion),
                "version {version:?}",
            );
        }
        Ok(())
    }

    #[test]
    fn postgres_revision_respects_the_version_byte_limit() -> Result<(), Box<dyn std::error::Error>>
    {
        let mut bytes = [b'1'; 257];
        bytes[250..].copy_from_slice(b".4-R100");
        let version = std::str::from_utf8(&bytes[..256])?;
        let row = RdsCalendarRow {
            engine: "postgres",
            version,
            kind: MilestoneKind::StandardSupportEnd,
            date: "2031-04-05",
            source_id: "aws",
        };
        let milestone = parse_rds_milestone(&row)?;
        assert_eq!(milestone.version().as_str(), version);
        assert_eq!(
            parse_rds_milestone(&RdsCalendarRow {
                version: std::str::from_utf8(&bytes)?,
                ..row
            }),
            Err(LifecycleInputError::InvalidEngineVersion),
        );
        Ok(())
    }

    #[test]
    fn retains_aws_postgres_rds_and_oracle_release_keys_exactly() {
        let kind = super::RdsMilestoneKind::ExtendedSupportEnd;
        let date = 2031u16;
        for version in [
            "11.22-RDS.20240208.R2",
            "13.23-RDS.20260819",
            "13.23-rds.20260819",
            "13.23-RDS.20240229",
            "13.23-rds.20240229.R2",
        ] {
            let decision =
                super::classify_milestone("postgres", version, Some(kind), Ok::<_, ()>(date));
            assert!(matches!(&decision, Ok(resolved_decision)
                if resolved_decision.key.engine() == "postgres"
                    && resolved_decision.key.version() == version
                    && resolved_decision.kind == kind
                    && resolved_decision.date == date));
        }
        for version in [
            "19.0.0.0.ru-2024-04.rur-2024-04.r2",
            "19.0.0.0.ru-2026-10.mrp-2026-11.r1",
            "19.0.0.0.ru-2026-10.mrp-2026-10.r1",
            "19.0.0.0.ru-2025-10.mrp-2025-11.r1",
            "19.0.0.0.ru-2025-10.mrp-2026-02.r1",
            "19.0.0.0.ru-2026-10.spb-1.r1",
        ] {
            let decision =
                super::classify_milestone("oracle-ee", version, Some(kind), Ok::<_, ()>(date));
            assert!(matches!(&decision, Ok(resolved_decision)
                if resolved_decision.key.engine() == "oracle-ee"
                    && resolved_decision.key.version() == version
                    && resolved_decision.kind == kind
                    && resolved_decision.date == date));
        }
    }

    #[test]
    fn rejects_malformed_aws_version_dates_and_patch_suffixes() {
        for version in [
            "13.23-rds.20261319",
            "13.23-RDS.20260230",
            "13.23-RDS.20230229",
            "13.23-RDS.20240230",
            "13.23-RDS.00000229",
            "13.23-RDS.20240229.R0",
            "13.23-RDS.20240229.R02",
            "13.23-RDS.20240229.r2",
        ] {
            assert_eq!(
                validate_engine_key("postgres", version),
                Err(KeyError::InvalidEngineVersion),
                "version {version:?}"
            );
        }
        assert!(validate_engine_key("mysql", "8.0.46-RDS.20240229").is_ok());
        for version in [
            "8.0.46-RDS.20260230",
            "8.0.46-RDS.20230229",
            "8.0.46-RDS.20240230",
        ] {
            assert_eq!(
                validate_engine_key("mysql", version),
                Err(KeyError::InvalidEngineVersion),
                "version {version:?}"
            );
        }
        for version in [
            "19.0.0.0.ru-2026-13.mrp-2026-11.r1",
            "19.0.0.0.ru-2026-10.mrp-2026-02.r1",
            "19.0.0.0.ru-2026-06.mrp-2026-05.r1",
            "19.0.0.0.ru-2026-10.mrp-2025-11.r1",
            "19.0.0.0.ru-2026-10.spb-0.r1",
            "19.0.0.0.ru-2026-10.spb-1.r0",
            "19.0.0.0.extra.rur-2024-04.r1",
        ] {
            assert_eq!(
                validate_engine_key("oracle-ee", version),
                Err(KeyError::InvalidEngineVersion),
                "version {version:?}"
            );
        }
    }

    #[test]
    fn mysql_requires_unpadded_positive_r_revisions() {
        for version in ["5.7.44-RDS.20240208.R2", "8.4.13.R2"] {
            assert_eq!(
                validate_engine_key("mysql", version).map(|key| (key.engine(), key.version())),
                Ok(("mysql", version)),
            );
        }
        for version in [
            "5.7.44-RDS.20240208.R02",
            "5.7.44-RDS.20240208.R0",
            "8.4.13.R02",
            "8.4.13.R0",
        ] {
            assert_eq!(
                validate_engine_key("mysql", version),
                Err(KeyError::InvalidEngineVersion),
                "version {version:?}",
            );
        }
    }

    #[test]
    fn preserves_aws_postgres_r_revisions_and_rejects_the_catalog_typo() {
        let kind = super::RdsMilestoneKind::StandardSupportEnd;
        let date = 2031u16;
        let first = super::classify_milestone("postgres", "18.4-R2", Some(kind), Ok::<_, ()>(date));
        let second =
            super::classify_milestone("postgres", "18.4-R3", Some(kind), Ok::<_, ()>(date));
        let documented =
            super::classify_milestone("postgres", "17.2.4-R2", Some(kind), Ok::<_, ()>(date));
        assert!(matches!(&first, Ok(decision)
            if decision.key.engine() == "postgres"
                && decision.key.version() == "18.4-R2"
                && decision.kind == kind
                && decision.date == date));
        assert!(matches!(&second, Ok(decision)
            if decision.key.engine() == "postgres"
                && decision.key.version() == "18.4-R3"
                && decision.kind == kind
                && decision.date == date));
        assert_ne!(first, second);
        assert!(matches!(&documented, Ok(decision)
            if decision.key.engine() == "postgres"
                && decision.key.version() == "17.2.4-R2"
                && decision.kind == kind
                && decision.date == date));
        assert_eq!(
            super::validate_engine_key("postgres", "17.2.4-R2")
                .map(|key| (key.engine(), key.version())),
            Ok(("postgres", "17.2.4-R2"))
        );
        assert_ne!(first, documented);

        for version in [
            "18.4-R",
            "18.4-R0",
            "18.4-R00",
            "18.4-R02",
            "18.4-r2",
            "18.4-R2-extra",
        ] {
            assert_eq!(
                validate_engine_key("postgres", version),
                Err(KeyError::InvalidEngineVersion)
            );
            assert_eq!(
                super::classify_milestone("postgres", version, Some(kind), Ok::<_, ()>(date)),
                Err(super::MilestoneDecisionError::Key(
                    KeyError::InvalidEngineVersion
                ))
            );
        }
        assert_eq!(validate_engine("postgress"), Err(KeyError::InvalidEngineId));
        assert_eq!(
            super::super::EngineId::parse("postgress"),
            Err(super::super::LifecycleInputError::InvalidEngineId)
        );
        assert_eq!(
            super::super::EngineVersion::parse("postgress", "8.x"),
            Err(super::super::LifecycleInputError::InvalidEngineId)
        );
        let rejected_typo =
            super::classify_milestone("postgress", "8.x", Some(kind), Ok::<_, ()>(date));
        assert_eq!(
            rejected_typo,
            Err(super::MilestoneDecisionError::Key(
                KeyError::InvalidEngineId
            ))
        );
        assert_eq!(
            validate_engine_key("postgress", "8.x"),
            Err(KeyError::InvalidEngineId)
        );
        assert!(validate_engine_key("testdb", "1.2.3").is_ok());
        assert_eq!(
            validate_engine_key("testdb", "1.2"),
            Err(KeyError::AmbiguousEngineVersion)
        );
        assert_eq!(
            validate_engine_key("testdb", "1.2.3.4"),
            Err(KeyError::InvalidEngineVersion)
        );
        let oracle_major =
            super::classify_milestone("oracle-ee", "19", Some(kind), Ok::<_, ()>(date));
        let oracle_dotted =
            super::classify_milestone("oracle-ee", "19.0.0.0", Some(kind), Ok::<_, ()>(date));
        assert!(matches!(&oracle_major, Ok(decision)
            if decision.key.engine() == "oracle-ee"
                && decision.key.version() == "19"
                && decision.kind == kind
                && decision.date == date));
        assert!(matches!(&oracle_dotted, Ok(decision)
            if decision.key.engine() == "oracle-ee"
                && decision.key.version() == "19.0.0.0"
                && decision.kind == kind
                && decision.date == date));
        assert_ne!(oracle_major, oracle_dotted);
        assert!(validate_engine_key("aurora-postgresql", "17").is_ok());
    }
}
