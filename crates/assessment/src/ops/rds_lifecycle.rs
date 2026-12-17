use self::decision::{KeyError, MilestoneDecisionError, RdsMilestoneKind};
use self::grammar::{classify_milestone, validate_engine, validate_engine_key};
use super::calendar::{
    CalendarDate, LifecycleInputError, MAX_SOURCE_ID_BYTES, MilestoneKind, parse_date,
};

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
        }
    ))]
    pub fn parse(engine: &str) -> Result<Self, LifecycleInputError> {
        validate_engine(engine).map_err(map_key_error)?;
        Ok(Self(copy_validated(engine)?))
    }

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
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RdsMilestone {
    key: EngineKey,
    kind: RdsMilestoneKind,
    date: CalendarDate,
    source_id: String,
}

impl RdsMilestone {
    pub fn engine(&self) -> &EngineId {
        &self.key.engine
    }

    pub fn version(&self) -> &EngineVersion {
        &self.key.version
    }

    pub fn kind(&self) -> MilestoneKind {
        milestone_kind(self.kind)
    }

    pub fn date(&self) -> CalendarDate {
        self.date
    }

    pub fn source_id(&self) -> &str {
        &self.source_id
    }

    pub fn standard_support_end(&self) -> Option<CalendarDate> {
        self.date_for(MilestoneKind::StandardSupportEnd)
    }

    pub fn extended_support_end(&self) -> Option<CalendarDate> {
        self.date_for(MilestoneKind::ExtendedSupportEnd)
    }

    fn date_for(&self, kind: MilestoneKind) -> Option<CalendarDate> {
        if milestone_kind(self.kind) == kind {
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

#[cfg_attr(inventory_verus, verus_verify)]
pub fn parse_rds_milestone(row: &RdsCalendarRow<'_>) -> Result<RdsMilestone, LifecycleInputError> {
    let rds_kind = match row.kind {
        MilestoneKind::StandardSupportEnd => Some(RdsMilestoneKind::StandardSupportEnd),
        MilestoneKind::ExtendedSupportEnd => Some(RdsMilestoneKind::ExtendedSupportEnd),
        MilestoneKind::Deprecation | MilestoneKind::Block => None,
    };
    let decision = classify_milestone(row.engine, row.version, rds_kind, parse_date(row.date))
        .map_err(map_decision_error)?;
    let source_id = validate_source_id(row.source_id)?;

    let key = EngineKey {
        engine: EngineId(copy_validated(decision.key.engine())?),
        version: EngineVersion(copy_validated(decision.key.version())?),
    };
    Ok(construct_rds_milestone(
        key,
        decision.kind,
        decision.date,
        source_id,
    ))
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    result.key.engine.0@ == key.engine.0@
        && result.key.version.0@ == key.version.0@
        && result.kind == kind
        && result.date == date
        && result.source_id@ == source_id@
))]
fn construct_rds_milestone(
    key: EngineKey,
    kind: RdsMilestoneKind,
    date: CalendarDate,
    source_id: String,
) -> RdsMilestone {
    RdsMilestone {
        key,
        kind,
        date,
        source_id,
    }
}

fn validate_source_id(value: &str) -> Result<String, LifecycleInputError> {
    if value.is_empty() {
        return Err(LifecycleInputError::MissingSourceId);
    }
    if value.len() > MAX_SOURCE_ID_BYTES {
        return Err(LifecycleInputError::SourceIdTooLong);
    }
    copy_validated(value)
}

fn milestone_kind(kind: RdsMilestoneKind) -> MilestoneKind {
    match kind {
        RdsMilestoneKind::StandardSupportEnd => MilestoneKind::StandardSupportEnd,
        RdsMilestoneKind::ExtendedSupportEnd => MilestoneKind::ExtendedSupportEnd,
    }
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    match result {
        Ok(owned) => owned@ == value@,
        Err(_) => true,
    }
))]
fn copy_validated(value: &str) -> Result<String, LifecycleInputError> {
    let mut owned = String::new();
    owned
        .try_reserve_exact(value.len())
        .map_err(|_| LifecycleInputError::Allocation)?;
    owned.push_str(value);
    Ok(owned)
}

fn map_key_error(error: KeyError) -> LifecycleInputError {
    match error {
        KeyError::InvalidEngineId => LifecycleInputError::InvalidEngineId,
        KeyError::AmbiguousEngineVersion => LifecycleInputError::AmbiguousEngineVersion,
        KeyError::InvalidEngineVersion => LifecycleInputError::InvalidEngineVersion,
    }
}

fn map_decision_error(error: MilestoneDecisionError<LifecycleInputError>) -> LifecycleInputError {
    match error {
        MilestoneDecisionError::Key(error) => map_key_error(error),
        MilestoneDecisionError::UnsupportedMilestoneKind => {
            LifecycleInputError::UnsupportedMilestoneKind
        }
        MilestoneDecisionError::InvalidDate(error) => error,
    }
}
