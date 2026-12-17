use super::decision::{
    KeyError, MilestoneDecision, MilestoneDecisionError, RdsMilestoneKind, admit_milestone,
    admits_ambiguous_token, admits_canonical_number, admits_digit_run, admits_engine,
    admits_engine_length, admits_exact_count, admits_optional_version_suffix,
    admits_part_count, admits_version_length, digit_byte, engine_canonical_byte,
};

#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct ValidatedEngineKey<'a> {
    engine: &'a str,
    version: &'a str,
}

impl<'a> ValidatedEngineKey<'a> {
    pub(crate) fn engine(&self) -> &'a str {
        self.engine
    }

    pub(crate) fn version(&self) -> &'a str {
        self.version
    }
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    match result {
        Ok(decision) => decision.key.engine@ == engine@
            && decision.key.version@ == version@
            && kind == Some(decision.kind),
        Err(_) => true,
    },
    (engine@ == "mysql"@ && (version@ == "8.x"@ || version@ == "8.AnY"@))
        ==> match result {
            Err(MilestoneDecisionError::Key(KeyError::AmbiguousEngineVersion)) => true,
            _ => false,
        }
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
pub(crate) fn validate_engine(engine: &str) -> Result<(), KeyError> {
    let bytes = engine.as_bytes();
    if bytes.is_empty() || !admits_engine_length(bytes.len()) {
        return Err(KeyError::InvalidEngineId);
    }
    let canonical = bytes.iter().copied().all(engine_canonical_byte);
    let edge_ok = bytes.first() != Some(&b'-') && bytes.last() != Some(&b'-');
    if admits_engine(true, canonical, edge_ok) {
        Ok(())
    } else {
        Err(KeyError::InvalidEngineId)
    }
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    (engine@ == "mysql"@ && (version@ == "8.x"@ || version@ == "8.AnY"@))
        ==> result == Err(KeyError::AmbiguousEngineVersion),
    (engine@ == "mysql"@ && version@ == "8.0.46-RDS.20260624"@)
        ==> result == Ok(()),
    (engine@ == "mysql"@ && version@ == "8.0.46-RDS.20261202"@)
        ==> result == Ok(()),
    (engine@ == "aurora-mysql"@ && (version@ == "3"@ || version@ == "3.04"@))
        ==> result == Ok(()),
    (engine@ == "aurora-postgresql"@ && (version@ == "13"@ || version@ == "17"@))
        ==> result == Ok(())
))]
fn validate_engine_version(engine: &str, version: &str) -> Result<(), KeyError> {
    if !admits_version_length(version.len()) {
        return Err(KeyError::InvalidEngineVersion);
    }
    if version.split('.').any(is_ambiguous_token) {
        return Err(KeyError::AmbiguousEngineVersion);
    }
    match engine {
        "postgres" => validate_postgres_version(version),
        "aurora-postgresql" => validate_aurora_postgresql_version(version),
        "mysql" => validate_mysql_version(version),
        "mariadb" => validate_canonical_parts(version, 2, 3),
        "aurora-mysql" => validate_aurora_mysql(version),
        "oracle"
        | "custom-oracle"
        | "oracle-ee"
        | "oracle-ee-cdb"
        | "oracle-se2"
        | "oracle-se2-cdb"
        | "custom-oracle-ee"
        | "custom-oracle-ee-cdb"
        | "custom-oracle-se2"
        | "custom-oracle-se2-cdb" => validate_oracle(version),
        "sqlserver"
        | "sqlserver-ee"
        | "sqlserver-se"
        | "sqlserver-ex"
        | "sqlserver-web"
        | "sqlserver-dev-ee"
        | "sqlserver-dev-se"
        | "custom-sqlserver-ee"
        | "custom-sqlserver-se"
        | "custom-sqlserver-web"
        | "custom-sqlserver-dev" => validate_sqlserver(version),
        "db2" | "db2-se" | "db2-ae" | "db2-ce" => validate_db2(version),
        _ => validate_fallback(version),
    }
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    match result {
        Ok(key) => key.engine@ == engine@ && key.version@ == version@,
        Err(_) => true,
    },
    (engine@ == "mysql"@ && (version@ == "8.x"@ || version@ == "8.AnY"@))
        ==> match result {
            Err(KeyError::AmbiguousEngineVersion) => true,
            _ => false,
        },
    (engine@ == "mysql"@ && (version@ == "8.0.46-RDS.20260624"@
        || version@ == "8.0.46-RDS.20261202"@))
        ==> result is Ok,
    (engine@ == "aurora-mysql"@ && (version@ == "3"@ || version@ == "3.04"@))
        ==> result is Ok,
    (engine@ == "aurora-postgresql"@ && (version@ == "13"@ || version@ == "17"@))
        ==> result is Ok
))]
pub(crate) fn validate_engine_key<'a>(
    engine: &'a str,
    version: &'a str,
) -> Result<ValidatedEngineKey<'a>, KeyError> {
    validate_engine(engine)?;
    validate_engine_version(engine, version)?;
    Ok(ValidatedEngineKey { engine, version })
}

#[cfg_attr(inventory_verus, verus_verify)]
fn validate_postgres_version(version: &str) -> Result<(), KeyError> {
    let (release, revision) = match version.split_once("-rds.") {
        Some((release, revision)) => (release, Some(revision)),
        None => (version, None),
    };
    if let Some(revision) = revision {
        if revision.len() != 8 || !revision.bytes().all(digit_byte) {
            return Err(KeyError::InvalidEngineVersion);
        }
        validate_canonical_parts(release, 2, 3)
    } else {
        validate_canonical_parts(release, 1, 3)
    }
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_verify)]
fn validate_aurora_postgresql_version(version: &str) -> Result<(), KeyError> {
    validate_canonical_parts(version, 1, 3)
}

#[cfg_attr(inventory_verus, verus_spec(result => ensures
    (version@ == "8.0.46-RDS.20260624"@ || version@ == "8.0.46-RDS.20261202"@)
        ==> result is Ok,
    (version@ == "8.0.46-RDS.2026062"@
        || version@ == "8.0.46-RDS.20260624.extra"@)
        ==> result == Err(KeyError::InvalidEngineVersion)
))]
fn validate_mysql_version(version: &str) -> Result<(), KeyError> {
    let (release, revision) = match version.split_once("-RDS.") {
        Some((release, revision)) => (release, Some(revision)),
        None => (version, None),
    };
    if let Some(revision) = revision {
        if revision.len() != 8 || !revision.bytes().all(digit_byte) {
            return Err(KeyError::InvalidEngineVersion);
        }
        return validate_canonical_parts(release, 3, 3);
    }
    validate_canonical_parts(release, 2, 3)
}

#[cfg_attr(inventory_verus, verus_verify)]
fn validate_canonical_parts(version: &str, min: usize, max: usize) -> Result<(), KeyError> {
    let part_count = version.split('.').count();
    if !admits_part_count(part_count, min, max) {
        return Err(KeyError::InvalidEngineVersion);
    }
    if version.split('.').all(is_canonical_number) {
        Ok(())
    } else {
        Err(KeyError::InvalidEngineVersion)
    }
}

#[cfg_attr(inventory_verus, verus_verify)]
fn validate_aurora_mysql(version: &str) -> Result<(), KeyError> {
    let mut canonical = version.split('.');
    let Some(major) = canonical.next() else {
        return Err(KeyError::InvalidEngineVersion);
    };
    let minor = canonical.next();
    let patch = canonical.next();
    if canonical.next().is_none() {
        match (minor, patch) {
            (None, None) if is_canonical_number(major) => return Ok(()),
            (Some(minor), None)
                if is_canonical_number(major) && is_aurora_mysql_minor(minor) =>
            {
                return Ok(())
            }
            (Some(minor), Some(patch))
                if is_canonical_number(major)
                    && is_canonical_number(minor)
                    && is_canonical_number(patch) =>
            {
                return Ok(())
            }
            _ => {}
        }
    }

    let mut parts = version.split('.');
    let (Some(major), Some(minor), Some(marker), Some(first), Some(second), Some(third)) = (
        parts.next(),
        parts.next(),
        parts.next(),
        parts.next(),
        parts.next(),
        parts.next(),
    ) else {
        return Err(KeyError::InvalidEngineVersion);
    };
    if parts.next().is_some() || marker != "mysql_aurora" {
        return Err(KeyError::InvalidEngineVersion);
    }
    let prefix_ok = is_canonical_number(major) && is_canonical_number(minor);
    let suffix_ok = is_canonical_number(first)
        && is_aurora_mysql_minor(second)
        && is_canonical_number(third);
    if prefix_ok && suffix_ok {
        Ok(())
    } else {
        Err(KeyError::InvalidEngineVersion)
    }
}

fn validate_oracle(version: &str) -> Result<(), KeyError> {
    let mut parts = version.split('.');
    let (Some(major), Some(minor), Some(patch), Some(build)) =
        (parts.next(), parts.next(), parts.next(), parts.next())
    else {
        return Err(KeyError::InvalidEngineVersion);
    };
    if ![major, minor, patch, build]
        .into_iter()
        .all(is_canonical_number)
    {
        return Err(KeyError::InvalidEngineVersion);
    }
    let admitted = match (parts.next(), parts.next(), parts.next(), parts.next()) {
        (Some(tag), None, None, None) => is_tagged_digits(tag, "v"),
        (Some(ru), Some(rur), Some(r), None) => {
            is_release_stamp(ru, "ru-") && is_release_stamp(rur, "rur-") && is_tagged_digits(r, "r")
        }
        _ => false,
    };
    if admitted {
        Ok(())
    } else {
        Err(KeyError::InvalidEngineVersion)
    }
}

fn validate_sqlserver(version: &str) -> Result<(), KeyError> {
    let mut parts = version.split('.');
    let (Some(first), Some(second), Some(third), Some(fourth)) =
        (parts.next(), parts.next(), parts.next(), parts.next())
    else {
        return Err(KeyError::InvalidEngineVersion);
    };
    if ![first, second, third, fourth]
        .iter()
        .all(|part| is_numeric_part(part))
    {
        return Err(KeyError::InvalidEngineVersion);
    }
    let tag = parts.next();
    if parts.next().is_some() {
        return Err(KeyError::InvalidEngineVersion);
    }
    let present = tag.is_some();
    let valid = tag.is_some_and(|tag| is_tagged_digits(tag, "v"));
    if admits_optional_version_suffix(present, valid) {
        Ok(())
    } else {
        Err(KeyError::InvalidEngineVersion)
    }
}

fn validate_db2(version: &str) -> Result<(), KeyError> {
    let mut parts = version.split('.');
    let (Some(first), Some(second), Some(third), Some(fourth)) =
        (parts.next(), parts.next(), parts.next(), parts.next())
    else {
        return Err(KeyError::InvalidEngineVersion);
    };
    if ![first, second, third, fourth]
        .into_iter()
        .all(is_numeric_part)
    {
        return Err(KeyError::InvalidEngineVersion);
    }
    let admitted = match (parts.next(), parts.next(), parts.next()) {
        (None, _, _) => true,
        (Some(bundle), Some(release), None) => {
            is_tagged_digits(bundle, "sb") && is_tagged_digits(release, "r")
        }
        _ => false,
    };
    if admitted {
        Ok(())
    } else {
        Err(KeyError::InvalidEngineVersion)
    }
}

fn validate_fallback(version: &str) -> Result<(), KeyError> {
    let count = version.split('.').count();
    let canonical = version.split('.').all(is_canonical_number);
    if admits_exact_count(count, 3) {
        if canonical {
            return Ok(());
        }
        return Err(KeyError::InvalidEngineVersion);
    }
    if admits_exact_count(count, 2) && canonical {
        return Err(KeyError::AmbiguousEngineVersion);
    }
    Err(KeyError::InvalidEngineVersion)
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    result == (part@ == "x"@ || part@ == "X"@ || part@ == "*"@
        || part@ == "any"@ || part@ == "Any"@ || part@ == "aNy"@
        || part@ == "anY"@ || part@ == "ANy"@ || part@ == "AnY"@
        || part@ == "aNY"@ || part@ == "ANY"@)
))]
fn is_ambiguous_token(part: &str) -> bool {
    let short = matches!(part, "x" | "X" | "*");
    let any_case = matches!(part, "any" | "Any" | "aNy" | "anY" | "ANy" | "AnY" | "aNY" | "ANY");
    admits_ambiguous_token(short, any_case)
}

#[cfg_attr(inventory_verus, verus_verify)]
fn is_canonical_number(part: &str) -> bool {
    let nonempty = !part.is_empty();
    let digits = part.bytes().all(digit_byte);
    let multi_leading_zero = part.len() > 1 && part.starts_with('0') && digits;
    admits_canonical_number(nonempty, digits, multi_leading_zero)
}

fn is_numeric_part(part: &str) -> bool {
    admits_digit_run(!part.is_empty(), part.bytes().all(digit_byte))
}

#[cfg_attr(inventory_verus, verus_verify)]
fn is_aurora_mysql_minor(minor: &str) -> bool {
    is_canonical_number(minor)
        || (minor.len() == 2
            && minor.as_bytes().first() == Some(&b'0')
            && minor != "00"
            && minor.bytes().all(digit_byte))
}

fn is_tagged_digits(part: &str, tag: &str) -> bool {
    part.strip_prefix(tag).is_some_and(is_numeric_part)
}

fn is_release_stamp(part: &str, prefix: &str) -> bool {
    let Some(stamp) = part.strip_prefix(prefix) else {
        return false;
    };
    let Some((year, month)) = stamp.split_once('-') else {
        return false;
    };
    year.len() == 4
        && year.bytes().all(digit_byte)
        && month.len() == 2
        && month.bytes().all(digit_byte)
        && month
            .parse::<u8>()
            .is_ok_and(|month| (1..=12).contains(&month))
}
