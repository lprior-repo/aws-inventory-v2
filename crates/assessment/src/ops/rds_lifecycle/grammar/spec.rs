use super::super::decision::{
    KeyError, MAX_ENGINE_VERSION_BYTES, release::spec_canonical_shape,
    suffix::spec_mysql_version_result,
};
use super::{
    MAX_CEV_API_VERSION_BYTES, MAX_LEGACY_CEV_VERSION_BYTES, MAX_SQLSERVER_CEV_SUFFIX_BYTES,
    SqlServerSuffixPolicy,
};
use vstd::prelude::*;

verus! {
    pub(super) open(super) spec fn view_part(part: Option<&[u8]>) -> Option<Seq<u8>> {
        match part { Some(bytes) => Some(bytes@), None => None }
    }

    pub(super) open(super) spec fn first_separator(bytes: Seq<u8>, separator: u8, cut: int) -> bool {
        &&& 0 <= cut <= bytes.len()
        &&& (cut == bytes.len() || bytes[cut] == separator)
        &&& forall|i: int| 0 <= i < cut ==> (#[trigger] bytes[i]) != separator
    }

    pub(super) open(super) spec fn split(bytes: Seq<u8>, separator: u8) -> (Seq<u8>, Option<Seq<u8>>) {
        let cut = choose|i: int| first_separator(bytes, separator, i);
        let end = bytes.len() as int;
        if cut == end {
            (bytes, None)
        } else {
            (bytes.subrange(0, cut), Some(bytes.subrange(cut + 1, end)))
        }
    }

    pub(super) proof fn split_at_first(bytes: Seq<u8>, separator: u8, cut: int)
        requires first_separator(bytes, separator, cut),
        ensures split(bytes, separator) == if cut == bytes.len() {
            (bytes, None)
        } else {
            (bytes.subrange(0, cut), Some(bytes.subrange(cut + 1, bytes.len() as int)))
        },
    {
        assert(exists|i: int| first_separator(bytes, separator, i));
        let selected = choose|i: int| first_separator(bytes, separator, i);
        assert(first_separator(bytes, separator, selected));
        if cut < selected {
            assert(bytes[cut] == separator);
            assert(bytes[cut] != separator);
        } else if selected < cut {
            assert(bytes[selected] == separator);
            assert(bytes[selected] != separator);
        }
    }

    pub(super) open(super) spec fn next_part(input: Option<Seq<u8>>) -> (Option<Seq<u8>>, Option<Seq<u8>>) {
        match input {
            None => (None, None),
            Some(bytes) => {
                let (head, tail) = split(bytes, b'.');
                (Some(head), tail)
            }
        }
    }

    pub(super) open(super) spec fn digits(bytes: Seq<u8>) -> bool {
        0 < bytes.len() <= MAX_ENGINE_VERSION_BYTES
            && forall|i: int| 0 <= i < bytes.len() ==> b'0' <= (#[trigger] bytes[i]) <= b'9'
    }

    pub(super) open(super) spec fn canonical(bytes: Seq<u8>) -> bool {
        0 < bytes.len() <= MAX_ENGINE_VERSION_BYTES
            && forall|i: int| 0 <= i < bytes.len() ==>
                (b'0' <= (#[trigger] bytes[i]) <= b'9'
                    && (i != 0 || bytes.len() == 1 || bytes[i] != b'0'))
    }

    pub(super) open(super) spec fn positive(bytes: Seq<u8>) -> bool {
        canonical(bytes) && bytes[0] != b'0'
    }

    pub(super) open(super) spec fn prefix(bytes: Seq<u8>, tag: Seq<u8>) -> bool {
        tag.len() <= bytes.len() && bytes.subrange(0, tag.len() as int) == tag
    }

    pub(super) open(super) spec fn untag(bytes: Seq<u8>, tag: Seq<u8>) -> Seq<u8> {
        bytes.subrange(tag.len() as int, bytes.len() as int)
    }

    pub(super) open(super) spec fn tagged(bytes: Seq<u8>, tag: Seq<u8>, unpadded: bool) -> bool {
        prefix(bytes, tag) && if unpadded {
            positive(untag(bytes, tag))
        } else {
            digits(untag(bytes, tag))
        }
    }

    pub(super) open(super) spec fn dotted(bytes: Seq<u8>, min: usize, max: usize) -> bool {
        let (n, valid) = spec_canonical_shape(bytes);
        valid && min <= n <= max
    }

    pub(super) open(super) spec fn decimal_digit(byte: u8) -> bool {
        b'0' <= byte <= b'9'
    }

    pub(super) open(super) spec fn pair(tens: u8, ones: u8) -> int {
        10 * (tens as int - 48) + (ones as int - 48)
    }

    pub(super) open(super) spec fn compact_days(year: int, month: int) -> int {
        if month == 2 {
            if year % 4 == 0 && (year % 100 != 0 || year % 400 == 0) { 29 } else { 28 }
        } else if month == 4 || month == 6 || month == 9 || month == 11 {
            30
        } else if 1 <= month <= 12 {
            31
        } else {
            0
        }
    }

    pub(crate) open(super) spec fn spec_compact_calendar_date(bytes: Seq<u8>) -> bool {
        &&& bytes.len() == 8
        &&& decimal_digit(bytes[0]) && decimal_digit(bytes[1])
        &&& decimal_digit(bytes[2]) && decimal_digit(bytes[3])
        &&& decimal_digit(bytes[4]) && decimal_digit(bytes[5])
        &&& decimal_digit(bytes[6]) && decimal_digit(bytes[7])
        &&& 100 * pair(bytes[0], bytes[1]) + pair(bytes[2], bytes[3]) > 0
        &&& 1 <= pair(bytes[6], bytes[7]) <= compact_days(
            100 * pair(bytes[0], bytes[1]) + pair(bytes[2], bytes[3]), pair(bytes[4], bytes[5]))
    }

    pub(crate) proof fn lemma_revision_stamp()
        ensures spec_compact_calendar_date(seq![b'2', b'0', b'2', b'4', b'0', b'2', b'0', b'8']),
    {
        assert(compact_days(2024, 2) == 29) by (compute);
    }

    pub(super) open(super) spec fn postgres(bytes: Seq<u8>) -> bool {
        let (release, suffix) = split(bytes, b'-');
        match suffix {
            None => dotted(release, 1, 3),
            Some(tail) => dotted(release, 2, 3) && (
                tagged(tail, b"R"@, true) || postgres_rds(tail)
            ),
        }
    }

    pub(super) open(super) spec fn postgres_rds(tail: Seq<u8>) -> bool {
        let upper = b"RDS."@;
        let lower = b"rds."@;
        if prefix(tail, upper) {
            postgres_stamp(untag(tail, upper))
        } else {
            prefix(tail, lower) && postgres_stamp(untag(tail, lower))
        }
    }

    pub(super) open(super) spec fn postgres_stamp(tail: Seq<u8>) -> bool {
        let (date, revision) = split(tail, b'.');
        spec_compact_calendar_date(date) && match revision {
            None => true,
            Some(value) => tagged(value, b"R"@, true),
        }
    }

    pub(super) open(super) spec fn aurora_postgres(bytes: Seq<u8>) -> bool {
        let (release, suffix) = split(bytes, b'-');
        match suffix {
            None => dotted(release, 1, 3),
            Some(tail) => tail == b"limitless"@ && dotted(release, 2, 2),
        }
    }

    pub(super) open(super) spec fn release_month(bytes: Seq<u8>, tag: Seq<u8>) -> Option<int> {
        let stamp = untag(bytes, tag);
        if prefix(bytes, tag) && stamp.len() == 7 && stamp[4] == b'-'
            && decimal_digit(stamp[0]) && decimal_digit(stamp[1])
            && decimal_digit(stamp[2]) && decimal_digit(stamp[3])
            && decimal_digit(stamp[5]) && decimal_digit(stamp[6])
        {
            let year = 100 * pair(stamp[0], stamp[1]) + pair(stamp[2], stamp[3]);
            let month = pair(stamp[5], stamp[6]);
            if year > 0 && 1 <= month <= 12 { Some(12 * year + month) } else { None }
        } else {
            None
        }
    }

    pub(super) open(super) spec fn oracle_update(ru: Seq<u8>, release: Seq<u8>, revision: Seq<u8>) -> bool {
        match release_month(ru, b"ru-"@) {
            None => false,
            Some(ru) => tagged(revision, b"r"@, true) && match release_month(release, b"mrp-"@) {
                Some(mrp) => mrp >= ru,
                None => release_month(release, b"rur-"@).is_some() || tagged(release, b"spb-"@, true),
            },
        }
    }

    pub(super) open(super) spec fn oracle_tail(input: Option<Seq<u8>>) -> bool {
        let (ru, rest) = next_part(input);
        let (release, rest) = next_part(rest);
        let (revision, rest) = next_part(rest);
        match (ru, release, revision) {
            (None, _, _) => true,
            (Some(tag), None, _) => tagged(tag, b"v"@, false),
            (Some(ru), Some(release), Some(revision)) => rest.is_none() && oracle_update(ru, release, revision),
            _ => false,
        }
    }

    pub(super) open(super) spec fn oracle(bytes: Seq<u8>) -> bool {
        let (major, rest) = split(bytes, b'.');
        let (minor, rest) = next_part(rest);
        let (patch, rest) = next_part(rest);
        let (build, rest) = next_part(rest);
        canonical(major) && match (minor, patch, build) {
            (None, _, _) => true,
            (Some(a), Some(b), Some(c)) => canonical(a) && canonical(b) && canonical(c) && oracle_tail(rest),
            _ => false,
        }
    }

    pub(super) open(super) spec fn sqlserver(bytes: Seq<u8>, policy: SqlServerSuffixPolicy) -> bool {
        let (major, rest) = split(bytes, b'.');
        let (minor, rest) = next_part(rest);
        let (build, rest) = next_part(rest);
        let (revision, rest) = next_part(rest);
        match (minor, build, revision) {
            (Some(minor), None, None) => canonical(major) && digits(minor) && minor.len() == 2,
            (Some(minor), Some(build), Some(revision)) => digits(major) && digits(minor)
                && digits(build) && digits(revision) && sqlserver_suffix(rest, policy, bytes.len() as int),
            _ => false,
        }
    }

    pub(super) open(super) spec fn sqlserver_suffix(
        input: Option<Seq<u8>>, policy: SqlServerSuffixPolicy, version_len: int,
    ) -> bool {
        match input {
            None => true,
            Some(name) => {
                let base_tag = tagged(name, b"v"@, false);
                match policy {
                    SqlServerSuffixPolicy::Standard => base_tag,
                    SqlServerSuffixPolicy::Custom =>
                        version_len <= MAX_LEGACY_CEV_VERSION_BYTES && super::cev_name(name),
                    SqlServerSuffixPolicy::Developer => base_tag
                        || (version_len <= MAX_CEV_API_VERSION_BYTES
                            && name.len() <= MAX_SQLSERVER_CEV_SUFFIX_BYTES
                            && super::cev_name(name)),
                }
            },
        }
    }

    pub(super) open(super) spec fn db2(bytes: Seq<u8>) -> bool {
        let (major, rest) = split(bytes, b'.');
        let (minor, rest) = next_part(rest);
        let (fix, rest) = next_part(rest);
        let (build, rest) = next_part(rest);
        let (bundle, rest) = next_part(rest);
        let (release, rest) = next_part(rest);
        match (minor, fix, build) {
            (Some(minor), None, None) => canonical(major) && canonical(minor),
            (Some(minor), Some(fix), Some(build)) => digits(major) && digits(minor)
                && digits(fix) && digits(build) && match (bundle, release) {
                    (None, None) => true,
                    (Some(bundle), Some(release)) => rest.is_none()
                        && tagged(bundle, b"sb"@, false) && tagged(release, b"r"@, false),
                    _ => false,
                },
            _ => false,
        }
    }

    pub(super) open(super) spec fn oracle_engine(engine: Seq<char>) -> bool {
        engine == "oracle"@ || engine == "oracle-ee"@ || engine == "oracle-ee-cdb"@
            || engine == "oracle-se2"@ || engine == "oracle-se2-cdb"@
    }

    pub(super) open(super) spec fn custom_oracle_engine(engine: Seq<char>) -> bool {
        engine == "custom-oracle"@
            || engine == "custom-oracle-ee"@ || engine == "custom-oracle-ee-cdb"@
            || engine == "custom-oracle-se2"@ || engine == "custom-oracle-se2-cdb"@
    }

    pub(super) open(super) spec fn sqlserver_suffix_policy(engine: Seq<char>) -> Option<SqlServerSuffixPolicy> {
        if engine == "sqlserver-dev-ee"@ || engine == "sqlserver-dev-se"@ {
            Some(SqlServerSuffixPolicy::Developer)
        } else if engine == "custom-sqlserver-ee"@ || engine == "custom-sqlserver-se"@
            || engine == "custom-sqlserver-web"@ || engine == "custom-sqlserver-dev"@
        {
            Some(SqlServerSuffixPolicy::Custom)
        } else if engine == "sqlserver"@ || engine == "sqlserver-ee"@ || engine == "sqlserver-se"@
            || engine == "sqlserver-ex"@ || engine == "sqlserver-web"@
        {
            Some(SqlServerSuffixPolicy::Standard)
        } else {
            None
        }
    }

    pub(super) open(super) spec fn db2_engine(engine: Seq<char>) -> bool {
        engine == "db2"@ || engine == "db2-se"@ || engine == "db2-ae"@ || engine == "db2-ce"@
    }

    pub(crate) open(super) spec fn spec_vendor_version_result(engine: Seq<char>, version: Seq<u8>) -> Result<(), KeyError> {
        if version.len() > MAX_ENGINE_VERSION_BYTES {
            Err(KeyError::InvalidEngineVersion)
        } else if engine == "postgres"@ {
            version_result(postgres(version))
        } else if engine == "aurora-postgresql"@ {
            version_result(aurora_postgres(version))
        } else if engine == "mysql"@ {
            spec_mysql_version_result(version)
        } else if engine == "mariadb"@ {
            version_result(dotted(version, 2, 3))
        } else if engine == "aurora-mysql"@ {
            version_result(super::spec_aurora_mysql(version))
        } else if custom_oracle_engine(engine) {
            version_result(oracle(version) || super::custom_oracle(version))
        } else if oracle_engine(engine) {
            version_result(oracle(version))
        } else if let Some(policy) = sqlserver_suffix_policy(engine) {
            version_result(sqlserver(version, policy))
        } else if db2_engine(engine) {
            version_result(db2(version))
        } else if engine == "aurora"@ && version == b"5.6.10a"@ {
            Ok(())
        } else if dotted(version, 2, 2) {
            Err(KeyError::AmbiguousEngineVersion)
        } else {
            version_result(dotted(version, 3, 3))
        }
    }

    pub(super) open(super) spec fn version_result(valid: bool) -> Result<(), KeyError> {
        if valid { Ok(()) } else { Err(KeyError::InvalidEngineVersion) }
    }
}
