use self::decision::{
    KeyError, MilestoneDecision, MilestoneDecisionError, PublishedDate, RdsMilestoneKind,
    ValidatedEngineKey, publish_date,
};
use self::grammar::{classify_milestone, validate_engine, validate_engine_key};
use super::calendar::{
    CalendarDate, DateComponents, LifecycleInputError, MAX_SOURCE_ID_BYTES, MilestoneKind,
    decision::parse_iso_date_components, observe_time_date,
};

#[cfg(inventory_verus)]
use self::decision::{spec_key_engine, spec_key_version, spec_raw_engine_key_result};
#[cfg(inventory_verus)]
use self::grammar::spec_vendor_version_result;
#[cfg(inventory_verus)]
use super::calendar::decision::spec_iso_date;
#[cfg(inventory_verus)]
use vstd::{prelude::*, string::StringSliceAdditionalSpecFns};

mod decision;
mod grammar;
#[cfg(kani)]
mod proofs;
#[cfg(test)]
mod tests;

#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct EngineId(String);

impl EngineId {
    #[cfg_attr(inventory_verus, verus_verify)]
    #[cfg_attr(inventory_verus, verus_spec(result => ensures
        match result {
            Ok(id) => id.0@ == engine@,
            Err(_) => true,
        },
        engine@ == "postgress"@ ==>
            result == Err(LifecycleInputError::InvalidEngineId),
    ))]
    pub fn parse(engine: &str) -> Result<Self, LifecycleInputError> {
        validate_engine(engine).map_err(map_key_error)?;
        Ok(Self(copy_validated(engine)?))
    }

    #[must_use]
    pub fn as_str(&self) -> &str {
        &self.0
    }
}

#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct EngineVersion(String);

impl EngineVersion {
    #[cfg_attr(inventory_verus, verus_verify)]
    #[cfg_attr(inventory_verus, verus_spec(result => ensures
        match result {
            Ok(parsed) => parsed.0@ == version@,
            Err(_) => true,
        }
    ))]
    pub fn parse(engine: &str, version: &str) -> Result<Self, LifecycleInputError> {
        validate_engine_key(engine, version).map_err(map_key_error)?;
        Ok(Self(copy_validated(version)?))
    }

    #[must_use]
    pub fn as_str(&self) -> &str {
        &self.0
    }
}

#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Debug, PartialEq, Eq)]
struct EngineKey {
    engine: EngineId,
    version: EngineVersion,
}

#[cfg_attr(inventory_verus, verus_verify)]
struct RdsMilestoneData {
    key: EngineKey,
    kind: RdsMilestoneKind,
    date_components: DateComponents,
    source_id: String,
}

#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RdsMilestone {
    key: EngineKey,
    kind: RdsMilestoneKind,
    date: PublishedDate<CalendarDate>,
    source_id: String,
}

impl RdsMilestone {
    #[must_use]
    pub fn engine(&self) -> &EngineId {
        &self.key.engine
    }

    #[must_use]
    pub fn version(&self) -> &EngineVersion {
        &self.key.version
    }

    #[must_use]
    pub fn kind(&self) -> MilestoneKind {
        milestone_kind(self.kind)
    }

    #[cfg_attr(inventory_verus, verus_verify)]
    #[cfg_attr(inventory_verus, verus_spec(result => ensures result == self.date.value()))]
    #[must_use]
    pub fn date(&self) -> CalendarDate {
        self.date.date()
    }

    #[must_use]
    pub fn source_id(&self) -> &str {
        &self.source_id
    }

    #[must_use]
    pub fn standard_support_end(&self) -> Option<CalendarDate> {
        self.date_for(MilestoneKind::StandardSupportEnd)
    }

    #[must_use]
    pub fn extended_support_end(&self) -> Option<CalendarDate> {
        self.date_for(MilestoneKind::ExtendedSupportEnd)
    }

    fn date_for(&self, kind: MilestoneKind) -> Option<CalendarDate> {
        if milestone_kind(self.kind) == kind {
            Some(self.date())
        } else {
            None
        }
    }
}

#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct RdsCalendarRow<'a> {
    pub engine: &'a str,
    pub version: &'a str,
    pub kind: MilestoneKind,
    pub date: &'a str,
    pub source_id: &'a str,
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    match result {
        Ok(milestone) => match spec_iso_date(row.date.spec_bytes()) {
            Some(expected) => observe_time_date.ensures((expected,), Some((milestone.date.value(), expected)))
                && milestone.key.engine.0@ == row.engine@
                && milestone.key.version.0@ == row.version@
                && match spec_rds_milestone_kind(row.kind) {
                    Some(kind) => milestone.kind == kind,
                    None => false,
                }
                && milestone.source_id@ == row.source_id@,
            None => false,
        },
        Err(_) => true,
    },
))]
pub fn parse_rds_milestone(row: &RdsCalendarRow<'_>) -> Result<RdsMilestone, LifecycleInputError> {
    let RdsMilestoneData {
        key,
        kind,
        date_components,
        source_id,
    } = parse_rds_milestone_core(row)?;
    let Some(date) = publish_date(date_components, observe_time_date(date_components)) else {
        return Err(LifecycleInputError::InvalidDate);
    };
    Ok(RdsMilestone {
        key,
        kind,
        date,
        source_id,
    })
}

#[cfg(kani)]
#[kani::proof]
#[kani::unwind(32)]
fn rds_parser_publishes_admitted_iso_dates_modulo_allocation() {
    let bytes: [u8; 10] = kani::any();
    let Some(expected) = parse_iso_date_components(&bytes) else {
        return;
    };
    let date = core::str::from_utf8(&bytes);
    assert!(date.is_ok());
    let Ok(date) = date else {
        return;
    };
    let result = parse_rds_milestone(&RdsCalendarRow {
        engine: "mysql",
        version: "8.4",
        kind: MilestoneKind::StandardSupportEnd,
        date,
        source_id: "rds:mysql:8.4",
    });
    assert!(matches!(
        &result,
        Ok(_) | Err(LifecycleInputError::Allocation)
    ));
    let Ok(milestone) = result else {
        return;
    };
    let (year, month, day) = milestone.date().to_calendar_date();
    let actual = (year, u8::from(month), day);
    assert_eq!(actual, expected);
    assert_eq!(milestone.engine().as_str(), "mysql");
    assert_eq!(milestone.version().as_str(), "8.4");
    assert_eq!(milestone.kind(), MilestoneKind::StandardSupportEnd);
    assert_eq!(milestone.source_id(), "rds:mysql:8.4");
    assert_eq!(milestone.standard_support_end(), Some(milestone.date()));
    assert_eq!(milestone.extended_support_end(), None);
    kani::cover!(actual == (0, 2, 29), "year zero leap day is published");
    kani::cover!(actual == (2032, 2, 29), "non-century leap day is published");
    kani::cover!(actual == (9999, 12, 31), "last ISO date is published");
}

#[cfg(inventory_verus)]
verus! {
    spec fn spec_rds_milestone_kind(kind: MilestoneKind) -> Option<RdsMilestoneKind> {
        match kind {
            MilestoneKind::StandardSupportEnd => Some(RdsMilestoneKind::StandardSupportEnd),
            MilestoneKind::ExtendedSupportEnd => Some(RdsMilestoneKind::ExtendedSupportEnd),
            MilestoneKind::Deprecation => Some(RdsMilestoneKind::Deprecation),
            MilestoneKind::Block => Some(RdsMilestoneKind::Block),
        }
    }

    spec fn spec_key_error(error: KeyError) -> LifecycleInputError {
        match error {
            KeyError::InvalidEngineId => LifecycleInputError::InvalidEngineId,
            KeyError::AmbiguousEngineVersion => LifecycleInputError::AmbiguousEngineVersion,
            KeyError::InvalidEngineVersion => LifecycleInputError::InvalidEngineVersion,
        }
    }
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    match result {
        Ok(admitted) => spec_key_engine(&admitted.key)@ == row.engine@
            && spec_key_version(&admitted.key)@ == row.version@
            && Some(admitted.kind) == spec_rds_milestone_kind(row.kind)
            && Some(admitted.date) == spec_iso_date(row.date.spec_bytes()),
        Err(_) => true,
    },
    match spec_raw_engine_key_result(row.engine.spec_bytes(), row.version.spec_bytes()) {
        Err(error) => result == Err(spec_key_error(error)),
        Ok(()) => match spec_vendor_version_result(row.engine@, row.version.spec_bytes()) {
            Err(error) => result == Err(spec_key_error(error)),
            Ok(()) => result.is_ok() == (
                spec_rds_milestone_kind(row.kind).is_some()
                && spec_iso_date(row.date.spec_bytes()).is_some()
            ),
        },
    },
    row.engine@ == "postgress"@ ==> result == Err(LifecycleInputError::InvalidEngineId),
))]
fn admit_rds_milestone<'a>(
    row: &RdsCalendarRow<'a>,
) -> Result<MilestoneDecision<ValidatedEngineKey<'a>, DateComponents>, LifecycleInputError> {
    let date = match parse_iso_date_components(row.date.as_bytes()) {
        Some(date) => Ok(date),
        None => Err(LifecycleInputError::InvalidDate),
    };
    let kind = rds_milestone_kind(row.kind);
    match classify_milestone(row.engine, row.version, kind, date) {
        Ok(admitted) => Ok(admitted),
        Err(error) => Err(map_decision_error(error)),
    }
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    match result {
        Ok(milestone) => match spec_iso_date(row.date.spec_bytes()) {
            Some(expected) => milestone.date_components == expected
                && spec_raw_engine_key_result(row.engine.spec_bytes(), row.version.spec_bytes()) == Ok(())
                && spec_vendor_version_result(row.engine@, row.version.spec_bytes()) == Ok(())
                && match spec_rds_milestone_kind(row.kind) {
                    Some(kind) => milestone.key.engine.0@ == row.engine@
                        && milestone.key.version.0@ == row.version@
                        && milestone.kind == kind
                        && milestone.source_id@ == row.source_id@,
                    None => false,
                },
            None => false,
        },
        Err(_) => true,
    },
    match spec_raw_engine_key_result(row.engine.spec_bytes(), row.version.spec_bytes()) {
        Err(error) => result == Err(spec_key_error(error)),
        Ok(()) => match spec_vendor_version_result(row.engine@, row.version.spec_bytes()) {
            Err(error) => result == Err(spec_key_error(error)),
            Ok(()) => true,
        },
    },
))]
fn parse_rds_milestone_core(
    row: &RdsCalendarRow<'_>,
) -> Result<RdsMilestoneData, LifecycleInputError> {
    let admitted = admit_rds_milestone(row)?;
    let source_id = validate_source_id(row.source_id)?;
    let key = EngineKey {
        engine: EngineId(copy_validated(admitted.key.engine())?),
        version: EngineVersion(copy_validated(admitted.key.version())?),
    };
    Ok(RdsMilestoneData {
        key,
        kind: admitted.kind,
        date_components: admitted.date,
        source_id,
    })
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    result == spec_rds_milestone_kind(kind),
))]
fn rds_milestone_kind(kind: MilestoneKind) -> Option<RdsMilestoneKind> {
    match kind {
        MilestoneKind::StandardSupportEnd => Some(RdsMilestoneKind::StandardSupportEnd),
        MilestoneKind::ExtendedSupportEnd => Some(RdsMilestoneKind::ExtendedSupportEnd),
        MilestoneKind::Deprecation => Some(RdsMilestoneKind::Deprecation),
        MilestoneKind::Block => Some(RdsMilestoneKind::Block),
    }
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    result == match error {
        MilestoneDecisionError::Key(key) => spec_key_error(key),
        MilestoneDecisionError::UnsupportedMilestoneKind =>
            LifecycleInputError::UnsupportedMilestoneKind,
        MilestoneDecisionError::InvalidDate(date) => date,
    },
))]
fn map_decision_error(error: MilestoneDecisionError<LifecycleInputError>) -> LifecycleInputError {
    match error {
        MilestoneDecisionError::Key(key_error) => map_key_error(key_error),
        MilestoneDecisionError::UnsupportedMilestoneKind => {
            LifecycleInputError::UnsupportedMilestoneKind
        }
        MilestoneDecisionError::InvalidDate(invalid_date_error) => invalid_date_error,
    }
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    match result {
        Ok(copy) => copy@ == value@,
        Err(error) => error == LifecycleInputError::Allocation,
    },
))]
fn copy_validated(value: &str) -> Result<String, LifecycleInputError> {
    let mut copy = String::new();
    copy.try_reserve_exact(value.len())
        .map_err(|_| LifecycleInputError::Allocation)?;
    copy.push_str(value);
    Ok(copy)
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    result == spec_key_error(error),
))]
fn map_key_error(error: KeyError) -> LifecycleInputError {
    match error {
        KeyError::InvalidEngineId => LifecycleInputError::InvalidEngineId,
        KeyError::AmbiguousEngineVersion => LifecycleInputError::AmbiguousEngineVersion,
        KeyError::InvalidEngineVersion => LifecycleInputError::InvalidEngineVersion,
    }
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    result == match kind {
        RdsMilestoneKind::StandardSupportEnd => MilestoneKind::StandardSupportEnd,
        RdsMilestoneKind::ExtendedSupportEnd => MilestoneKind::ExtendedSupportEnd,
        RdsMilestoneKind::Deprecation => MilestoneKind::Deprecation,
        RdsMilestoneKind::Block => MilestoneKind::Block,
    },
))]
fn milestone_kind(kind: RdsMilestoneKind) -> MilestoneKind {
    match kind {
        RdsMilestoneKind::StandardSupportEnd => MilestoneKind::StandardSupportEnd,
        RdsMilestoneKind::ExtendedSupportEnd => MilestoneKind::ExtendedSupportEnd,
        RdsMilestoneKind::Deprecation => MilestoneKind::Deprecation,
        RdsMilestoneKind::Block => MilestoneKind::Block,
    }
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    if source_id.spec_bytes().len() == 0 {
        result == Err(LifecycleInputError::MissingSourceId)
    } else if source_id.spec_bytes().len() > MAX_SOURCE_ID_BYTES {
        result == Err(LifecycleInputError::SourceIdTooLong)
    } else {
        match result {
            Ok(source) => source@ == source_id@,
            Err(error) => error == LifecycleInputError::Allocation,
        }
    },
))]
fn validate_source_id(source_id: &str) -> Result<String, LifecycleInputError> {
    let byte_count = source_id.len();
    if byte_count == 0 {
        return Err(LifecycleInputError::MissingSourceId);
    }
    if byte_count > MAX_SOURCE_ID_BYTES {
        return Err(LifecycleInputError::SourceIdTooLong);
    }
    copy_validated(source_id)
}
