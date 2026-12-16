use self::decision::{
    admits_ambiguous_token, admits_at_least, admits_canonical_number, admits_digit_run,
    admits_engine, admits_engine_kind, admits_exact_count, admits_optional_version_suffix,
    admits_part_count, admits_suffix_segment, digit_byte, engine_canonical_byte, hyphen_byte,
    lower_byte,
};
use super::calendar::{CalendarDate, LifecycleInputError, MilestoneKind, parse_date};

mod decision;
#[cfg(kani)]
mod proofs;
#[cfg(test)]
mod tests;

#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct EngineId(String);

impl EngineId {
    pub fn parse(engine: &str) -> Result<Self, LifecycleInputError> {
        validate_engine(engine)?;
        Ok(Self(engine.to_owned()))
    }

    pub fn as_str(&self) -> &str {
        &self.0
    }
}

#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct EngineVersion(String);

impl EngineVersion {
    pub fn parse(engine: &str, version: &str) -> Result<Self, LifecycleInputError> {
        validate_engine(engine)?;
        Self::from_validated_engine(engine, version)
    }

    fn from_validated_engine(engine: &str, version: &str) -> Result<Self, LifecycleInputError> {
        validate_version_checked(engine, version)?;
        Ok(Self(version.to_owned()))
    }

    pub fn as_str(&self) -> &str {
        &self.0
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RdsMilestone {
    pub engine: EngineId,
    pub version: EngineVersion,
    pub kind: MilestoneKind,
    pub date: CalendarDate,
    pub source_id: String,
}

impl RdsMilestone {
    pub fn standard_support_end(&self) -> Option<CalendarDate> {
        self.date_for(MilestoneKind::StandardSupportEnd)
    }

    pub fn extended_support_end(&self) -> Option<CalendarDate> {
        self.date_for(MilestoneKind::ExtendedSupportEnd)
    }

    fn date_for(&self, kind: MilestoneKind) -> Option<CalendarDate> {
        if self.kind == kind {
            Some(self.date)
        } else {
            None
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct RdsCalendarRow<'a> {
    pub engine: &'a str,
    pub version: &'a str,
    pub kind: MilestoneKind,
    pub date: &'a str,
    pub source_id: &'a str,
}

pub fn parse_rds_milestone(row: &RdsCalendarRow<'_>) -> Result<RdsMilestone, LifecycleInputError> {
    let engine = EngineId::parse(row.engine)?;
    let version = EngineVersion::from_validated_engine(engine.as_str(), row.version)?;
    let rds_kind = matches!(
        row.kind,
        MilestoneKind::StandardSupportEnd | MilestoneKind::ExtendedSupportEnd
    );
    if !admits_engine_kind(rds_kind) {
        return Err(LifecycleInputError::UnsupportedMilestoneKind);
    }
    let date = parse_date(row.date)?;
    if row.source_id.is_empty() {
        return Err(LifecycleInputError::MissingSourceId);
    }
    Ok(RdsMilestone {
        engine,
        version,
        kind: row.kind,
        date,
        source_id: row.source_id.to_owned(),
    })
}

fn validate_engine(engine: &str) -> Result<(), LifecycleInputError> {
    let bytes = engine.as_bytes();
    let nonempty = !bytes.is_empty();
    let canonical = bytes.iter().copied().all(engine_canonical_byte);
    let edge_ok = bytes.first() != Some(&b'-') && bytes.last() != Some(&b'-');
    if admits_engine(nonempty, canonical, edge_ok) {
        Ok(())
    } else {
        Err(LifecycleInputError::InvalidEngineId)
    }
}

fn validate_version_checked(engine: &str, version: &str) -> Result<(), LifecycleInputError> {
    if version.split('.').any(is_ambiguous_token) {
        return Err(LifecycleInputError::AmbiguousEngineVersion);
    }
    match engine {
        "postgres" | "aurora-postgresql" => validate_canonical_parts(version, 2, 3),
        "mysql" | "mariadb" => validate_canonical_parts(version, 3, 3),
        "aurora-mysql" => validate_aurora_mysql(version),
        "oracle" | "custom-oracle" => validate_oracle(version),
        "sqlserver" => validate_sqlserver(version),
        "db2" => validate_db2(version),
        _ => validate_fallback(version),
    }
}

fn validate_canonical_parts(
    version: &str,
    min: usize,
    max: usize,
) -> Result<(), LifecycleInputError> {
    if !admits_part_count(version.split('.').count(), min, max) {
        return Err(LifecycleInputError::InvalidEngineVersion);
    }
    if version.split('.').all(is_canonical_number) {
        Ok(())
    } else {
        Err(LifecycleInputError::InvalidEngineVersion)
    }
}

fn validate_aurora_mysql(version: &str) -> Result<(), LifecycleInputError> {
    let mut parts = version.split('.');
    let (Some(major), Some(minor), Some(marker), Some(first), Some(second), Some(third)) = (
        parts.next(),
        parts.next(),
        parts.next(),
        parts.next(),
        parts.next(),
        parts.next(),
    ) else {
        return Err(LifecycleInputError::InvalidEngineVersion);
    };
    if parts.next().is_some() || marker != "mysql_aurora" {
        return Err(LifecycleInputError::InvalidEngineVersion);
    }
    let prefix_ok = is_canonical_number(major) && is_canonical_number(minor);
    let suffix_ok = [first, second, third]
        .iter()
        .all(|part| admits_digit_run(!part.is_empty(), part.bytes().all(digit_byte)));
    if prefix_ok && suffix_ok {
        Ok(())
    } else {
        Err(LifecycleInputError::InvalidEngineVersion)
    }
}

fn validate_oracle(version: &str) -> Result<(), LifecycleInputError> {
    let mut parts = version.split('.');
    let (Some(major), Some(minor), Some(patch), Some(build)) =
        (parts.next(), parts.next(), parts.next(), parts.next())
    else {
        return Err(LifecycleInputError::InvalidEngineVersion);
    };
    if ![major, minor, patch, build]
        .iter()
        .all(|part| is_canonical_number(part))
    {
        return Err(LifecycleInputError::InvalidEngineVersion);
    }
    let mut suffix_count = 0usize;
    let mut suffix_ok = true;
    for part in parts {
        suffix_count += 1;
        suffix_ok &= admits_suffix_segment(
            !part.is_empty(),
            part.bytes()
                .all(|byte| lower_byte(byte) || digit_byte(byte) || hyphen_byte(byte)),
        );
    }
    if suffix_ok && admits_at_least(suffix_count, 1) {
        Ok(())
    } else {
        Err(LifecycleInputError::InvalidEngineVersion)
    }
}

fn validate_sqlserver(version: &str) -> Result<(), LifecycleInputError> {
    let mut parts = version.split('.');
    let (Some(first), Some(second), Some(third), Some(fourth)) =
        (parts.next(), parts.next(), parts.next(), parts.next())
    else {
        return Err(LifecycleInputError::InvalidEngineVersion);
    };
    if ![first, second, third, fourth]
        .iter()
        .all(|part| is_numeric_part(part))
    {
        return Err(LifecycleInputError::InvalidEngineVersion);
    }
    let tag = parts.next();
    if parts.next().is_some() {
        return Err(LifecycleInputError::InvalidEngineVersion);
    }
    let present = tag.is_some();
    let valid = tag.is_some_and(|tag| {
        tag.strip_prefix('v').is_some_and(|digits| {
            admits_digit_run(!digits.is_empty(), digits.bytes().all(digit_byte))
        })
    });
    if admits_optional_version_suffix(present, valid) {
        Ok(())
    } else {
        Err(LifecycleInputError::InvalidEngineVersion)
    }
}

fn validate_db2(version: &str) -> Result<(), LifecycleInputError> {
    if !admits_exact_count(version.split('.').count(), 4)
        || !version.split('.').all(is_numeric_part)
    {
        return Err(LifecycleInputError::InvalidEngineVersion);
    }
    Ok(())
}

fn validate_fallback(version: &str) -> Result<(), LifecycleInputError> {
    let count = version.split('.').count();
    let canonical = version.split('.').all(is_canonical_number);
    if admits_exact_count(count, 3) {
        if canonical {
            return Ok(());
        }
        return Err(LifecycleInputError::InvalidEngineVersion);
    }
    if admits_exact_count(count, 2) && canonical {
        return Err(LifecycleInputError::AmbiguousEngineVersion);
    }
    Err(LifecycleInputError::InvalidEngineVersion)
}

fn is_ambiguous_token(part: &str) -> bool {
    let short = matches!(part, "x" | "X" | "*");
    let any_case = part.eq_ignore_ascii_case("any");
    admits_ambiguous_token(short, any_case)
}

fn is_canonical_number(part: &str) -> bool {
    let nonempty = !part.is_empty();
    let digits = part.bytes().all(digit_byte);
    let multi_leading_zero = part.len() > 1 && part.starts_with('0') && digits;
    admits_canonical_number(nonempty, digits, multi_leading_zero)
}

fn is_numeric_part(part: &str) -> bool {
    admits_digit_run(!part.is_empty(), part.bytes().all(digit_byte))
}
