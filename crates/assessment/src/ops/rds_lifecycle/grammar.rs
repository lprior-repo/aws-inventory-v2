use super::decision::{
    KeyError, MilestoneDecision, MilestoneDecisionError, RdsMilestoneKind, admit_milestone,
    admits_exact_count, admits_optional_version_suffix, admits_part_count,
    ascii_digit_bytes, calendar_month_bytes_valid, canonical_number_bytes,
    numeric_part_bytes_valid, validate_raw_engine_id,
    validate_raw_engine_key,
};

#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct ValidatedEngineKey<'a> {
    engine: &'a str,
    version: &'a str,
}

impl<'a> ValidatedEngineKey<'a> {
    #[cfg_attr(inventory_verus, verus_verify)]
    pub(crate) fn engine(&self) -> &'a str {
        self.engine
    }

    #[cfg_attr(inventory_verus, verus_verify)]
    pub(crate) fn version(&self) -> &'a str {
        self.version
    }
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    match result {
        Ok(decision) => decision.key.engine@ == engine@ && decision.key.version@ == version@
            && raw_version_bytes_valid(version.as_bytes())
            && !ambiguous_engine_version_bytes(version.as_bytes())
            && match kind {
                Some(expected_kind) => decision.kind == expected_kind,
                None => false,
            }
            && date == Ok(decision.date),
        Err(_) => true,
    },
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
    validate_raw_engine_id(engine.as_bytes())
}

#[cfg_attr(inventory_verus, verus_verify)]
fn validate_engine_version(engine: &str, version: &str) -> Result<(), KeyError> {
    validate_raw_engine_key(engine.as_bytes(), version.as_bytes())?;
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
        Ok(key) => key.engine@ == engine@ && key.version@ == version@
            && engine_key_id_bytes_valid(engine.as_bytes())
            && raw_version_bytes_valid(version.as_bytes())
            && !ambiguous_engine_version_bytes(version.as_bytes()),
        Err(error) => {
            !engine_key_id_bytes_valid(engine.as_bytes())
                ==> error == KeyError::InvalidEngineId
        } && {
            engine_key_id_bytes_valid(engine.as_bytes())
                && !raw_version_bytes_valid(version.as_bytes())
                ==> error == KeyError::InvalidEngineVersion
        } && {
            engine_key_id_bytes_valid(engine.as_bytes())
                && raw_version_bytes_valid(version.as_bytes())
                && ambiguous_engine_version_bytes(version.as_bytes())
                ==> error == KeyError::AmbiguousEngineVersion
        },
    },
))]
pub(crate) fn validate_engine_key<'a>(
    engine: &'a str,
    version: &'a str,
) -> Result<ValidatedEngineKey<'a>, KeyError> {
    validate_engine(engine)?;
    validate_engine_version(engine, version)?;
    Ok(ValidatedEngineKey { engine, version })
}

fn validate_postgres_version(version: &str) -> Result<(), KeyError> {
    let (release, revision) = match version.split_once("-rds.") {
        Some((release, revision)) => (release, Some(revision)),
        None => (version, None),
    };
    if let Some(revision) = revision {
        if revision.len() != 8 || !ascii_digit_bytes(revision.as_bytes()) {
            return Err(KeyError::InvalidEngineVersion);
        }
        validate_canonical_parts(release, 2, 3)
    } else {
        validate_canonical_parts(release, 1, 3)
    }
}

fn validate_aurora_postgresql_version(version: &str) -> Result<(), KeyError> {
    match version.strip_suffix("-limitless") {
        Some(release) => validate_canonical_parts(release, 2, 2),
        None => validate_canonical_parts(version, 1, 3),
    }
}

fn validate_mysql_version(version: &str) -> Result<(), KeyError> {
    let (release, rds_revision) = match version.split_once("-RDS.") {
        Some((release, revision)) => (release, Some(revision)),
        None => (version, None),
    };
    if let Some(revision) = rds_revision {
        if !is_mysql_rds_revision(revision) {
            return Err(KeyError::InvalidEngineVersion);
        }
        return validate_canonical_parts(release, 3, 3);
    }
    if let Some((release, revision)) = version.split_once(".R") {
        if !is_numeric_part(revision) {
            return Err(KeyError::InvalidEngineVersion);
        }
        return validate_canonical_parts(release, 3, 3);
    }
    validate_canonical_parts(version, 2, 3)
}

fn is_mysql_rds_revision(revision: &str) -> bool {
    let (stamp, release) = match revision.split_once(".R") {
        Some((stamp, release)) => (stamp, Some(release)),
        None => (revision, None),
    };
    stamp.len() == 8 && ascii_digit_bytes(stamp.as_bytes()) && release.is_none_or(is_numeric_part)
}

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
            (Some(minor), None) if is_canonical_number(major) && is_aurora_mysql_minor(minor) => {
                return Ok(());
            }
            (Some(minor), Some(patch))
                if is_canonical_number(major)
                    && is_aurora_mysql_minor(minor)
                    && is_canonical_number(patch) =>
            {
                return Ok(());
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
    let suffix_ok =
        is_canonical_number(first) && is_aurora_mysql_minor(second) && is_canonical_number(third);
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
#[cfg_attr(inventory_verus, verus_spec(valid => ensures
    valid == canonical_number_bytes(part.as_bytes()),
))]
fn is_canonical_number(part: &str) -> bool {
    canonical_number_bytes(part.as_bytes())
}

fn is_numeric_part(part: &str) -> bool {
    numeric_part_bytes_valid(part.as_bytes())
}

fn is_aurora_mysql_minor(minor: &str) -> bool {
    is_canonical_number(minor)
        || (minor.len() == 2
            && minor.as_bytes().first() == Some(&b'0')
            && minor != "00"
            && ascii_digit_bytes(minor.as_bytes()))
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
        && ascii_digit_bytes(year.as_bytes())
        && calendar_month_bytes_valid(month.as_bytes())
}
