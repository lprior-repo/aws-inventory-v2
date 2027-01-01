use self::decision::{LambdaKind, admit_milestone, configured_runtime, source_admitted};
use super::calendar::{
    CalendarDate, LifecycleInputError, MAX_SOURCE_ID_BYTES, MilestoneKind, parse_date,
};

mod decision;
#[cfg(kani)]
mod proofs;
#[cfg(test)]
mod tests;

#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct RuntimeId(&'static str);

impl RuntimeId {
    pub fn parse(text: &str) -> Result<Self, LifecycleInputError> {
        configured_runtime(text)
            .map(Self)
            .ok_or(LifecycleInputError::UnsupportedRuntime)
    }

    #[must_use]
    pub fn as_str(&self) -> &str {
        self.0
    }
}

record! {
    #[derive(Clone, Debug, PartialEq, Eq)]
    pub struct LambdaMilestone {
        runtime: RuntimeId,
        kind: LambdaKind,
        date: CalendarDate => value,
        source_id: String => borrow &str,
    }
}

impl LambdaMilestone {
    #[must_use]
    pub fn runtime(&self) -> &RuntimeId {
        &self.runtime
    }

    #[must_use]
    pub fn kind(&self) -> MilestoneKind {
        match self.kind {
            LambdaKind::Deprecation => MilestoneKind::Deprecation,
            LambdaKind::Block => MilestoneKind::Block,
        }
    }

    #[must_use]
    pub fn deprecation(&self) -> Option<CalendarDate> {
        self.date_for(LambdaKind::Deprecation)
    }

    #[must_use]
    pub fn block(&self) -> Option<CalendarDate> {
        self.date_for(LambdaKind::Block)
    }

    fn date_for(&self, kind: LambdaKind) -> Option<CalendarDate> {
        if self.kind == kind {
            Some(self.date)
        } else {
            None
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct LambdaCalendarRow<'a> {
    pub runtime: &'a str,
    pub kind: MilestoneKind,
    pub date: &'a str,
    pub source_id: &'a str,
}

pub fn parse_lambda_milestone(
    row: &LambdaCalendarRow<'_>,
) -> Result<LambdaMilestone, LifecycleInputError> {
    let kind = match row.kind {
        MilestoneKind::Deprecation => Some(LambdaKind::Deprecation),
        MilestoneKind::Block => Some(LambdaKind::Block),
        MilestoneKind::StandardSupportEnd | MilestoneKind::ExtendedSupportEnd => None,
    };
    let (runtime, inner_kind, date) = admit_milestone(
        row.runtime,
        kind,
        parse_date(row.date),
        LifecycleInputError::UnsupportedRuntime,
        LifecycleInputError::UnsupportedMilestoneKind,
    )?;
    if !source_admitted(row.source_id.len(), MAX_SOURCE_ID_BYTES) {
        return Err(if row.source_id.is_empty() {
            LifecycleInputError::MissingSourceId
        } else {
            LifecycleInputError::SourceIdTooLong
        });
    }
    let mut source_id = String::new();
    source_id
        .try_reserve_exact(row.source_id.len())
        .map_err(|_| LifecycleInputError::Allocation)?;
    source_id.push_str(row.source_id);

    Ok(LambdaMilestone {
        runtime: RuntimeId(runtime),
        kind: inner_kind,
        date,
        source_id,
    })
}

#[must_use]
pub fn runtime_is_configured(text: &str) -> bool {
    configured_runtime(text).is_some()
}
