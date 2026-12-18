use inventory_assessment::ops::calendar::LifecycleInputError;
use inventory_assessment::ops::maintenance_calendar::{
    CalendarBuildError, CalendarSignalKind, CalendarTarget, LifecycleSignal, build_calendar_entries,
};
use inventory_assessment::ops::rds_lifecycle::{RdsCalendarRow, parse_rds_milestone};

#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) struct RdsCalendarTarget {
    pub engine: String,
    pub version: String,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) struct RdsCalendarEntry {
    pub date: time::Date,
    pub kind: CalendarSignalKind,
    pub source_id: String,
    pub target: RdsCalendarTarget,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum RdsAdapterError {
    Input(LifecycleInputError),
    Calendar(CalendarBuildError),
    OutputAllocation,
    UnexpectedCalendar,
}

pub(super) fn consume_rds_row(
    row: &RdsCalendarRow<'_>,
    history: &mut Vec<RdsCalendarEntry>,
) -> Result<(), RdsAdapterError> {
    let milestone = parse_rds_milestone(row).map_err(RdsAdapterError::Input)?;
    let lifecycle = [LifecycleSignal::Rds(&milestone)];
    let calendar =
        build_calendar_entries(&[], &lifecycle, &[], &[]).map_err(RdsAdapterError::Calendar)?;
    if !calendar.undated().is_empty() || !calendar.rejected().is_empty() {
        return Err(RdsAdapterError::UnexpectedCalendar);
    }
    let [entry] = calendar.dated() else {
        return Err(RdsAdapterError::UnexpectedCalendar);
    };
    let CalendarTarget::RdsEngine { engine, version } = &entry.target else {
        return Err(RdsAdapterError::UnexpectedCalendar);
    };
    let staged = RdsCalendarEntry {
        date: entry.date,
        kind: entry.kind.clone(),
        source_id: copy_output_text(entry.source_id)?,
        target: RdsCalendarTarget {
            engine: copy_output_text(engine.as_str())?,
            version: copy_output_text(version.as_str())?,
        },
    };
    history
        .try_reserve(1)
        .map_err(|_| RdsAdapterError::OutputAllocation)?;
    history.push(staged);
    Ok(())
}

fn copy_output_text(text: &str) -> Result<String, RdsAdapterError> {
    let mut copy = String::new();
    copy.try_reserve_exact(text.len())
        .map_err(|_| RdsAdapterError::OutputAllocation)?;
    copy.push_str(text);
    Ok(copy)
}

#[cfg(test)]
mod tests {
    use super::{CalendarBuildError, CalendarSignalKind, CalendarTarget, LifecycleSignal};
    use super::{RdsCalendarRow, parse_rds_milestone};
    use inventory_assessment::ops::calendar::MilestoneKind;
    use inventory_assessment::ops::maintenance_calendar::{
        CalendarBuild, MAX_UNKNOWN_KEY_BYTES, RejectedCause, RejectedSignal, UndatedCause,
        UndatedSignal,
    };
    use std::error::Error;
    use time::{Date, Month};

    #[test]
    fn rds_calendar_replace_replays_and_rolls_back_repeated_refusals() -> Result<(), Box<dyn Error>>
    {
        let row = RdsCalendarRow {
            engine: "postgres",
            version: "17.2.0",
            kind: MilestoneKind::StandardSupportEnd,
            date: "2031-04-05",
            source_id: "rds:initial",
        };
        let prior = parse_rds_milestone(&row)?;
        let next = parse_rds_milestone(&RdsCalendarRow {
            version: "17.2.1",
            date: "2031-04-06",
            source_id: "rds:recovery",
            ..row
        })?;
        let initial = [
            LifecycleSignal::Rds(&prior),
            LifecycleSignal::Unknown {
                source_id: "lifecycle:unknown",
                kind: MilestoneKind::Deprecation,
                date: None,
                target: None,
            },
            LifecycleSignal::Unknown {
                source_id: "",
                kind: MilestoneKind::Block,
                date: None,
                target: Some("runtime:rejected"),
            },
        ];
        let over_budget = "x".repeat(MAX_UNKNOWN_KEY_BYTES);
        let refused = [
            LifecycleSignal::Rds(&next),
            LifecycleSignal::Unknown {
                source_id: "lifecycle:over-budget",
                kind: MilestoneKind::Block,
                date: None,
                target: Some(&over_budget),
            },
        ];
        let recovery = [LifecycleSignal::Rds(&next)];
        let mut calendar = CalendarBuild::default();
        for _ in 0..2 {
            calendar.replace(&[], &initial, &[], &[])?;
            assert_initial_snapshot(&calendar)?;
        }
        for _ in 0..2 {
            assert_eq!(
                calendar.replace(&[], &refused, &[], &[]),
                Err(CalendarBuildError::ComparisonLimitExceeded {
                    limit: MAX_UNKNOWN_KEY_BYTES,
                })
            );
            assert_initial_snapshot(&calendar)?;
        }
        calendar.replace(&[], &recovery, &[], &[])?;
        assert_rds_entry(&calendar, "rds:recovery", "17.2.1", 6)?;
        assert!(calendar.undated().is_empty());
        assert!(calendar.rejected().is_empty());
        Ok(())
    }

    fn assert_initial_snapshot(calendar: &CalendarBuild<'_>) -> Result<(), Box<dyn Error>> {
        assert_rds_entry(calendar, "rds:initial", "17.2.0", 5)?;
        assert_eq!(
            calendar.undated(),
            &[UndatedSignal {
                instant: None,
                end_instant: None,
                kind: CalendarSignalKind::UnknownLifecycle(MilestoneKind::Deprecation),
                source_id: "lifecycle:unknown",
                cause: UndatedCause::UnknownDate,
                target: CalendarTarget::UnknownLifecycle(None),
            }]
        );
        assert_eq!(
            calendar.rejected(),
            &[RejectedSignal {
                kind: CalendarSignalKind::UnknownLifecycle(MilestoneKind::Block),
                source_id: "",
                cause: RejectedCause::MissingSourceId,
                target: CalendarTarget::UnknownLifecycle(Some("runtime:rejected")),
            }]
        );
        Ok(())
    }

    fn assert_rds_entry(
        calendar: &CalendarBuild<'_>,
        source_id: &str,
        version: &str,
        day: u8,
    ) -> Result<(), Box<dyn Error>> {
        let [entry] = calendar.dated() else {
            return Err("expected exactly one dated RDS entry".into());
        };
        let CalendarTarget::RdsEngine {
            engine,
            version: actual_version,
        } = &entry.target
        else {
            return Err("expected an RDS engine target".into());
        };
        assert_eq!(
            entry.date,
            Date::from_calendar_date(2031, Month::April, day)?
        );
        assert_eq!(entry.instant, None);
        assert_eq!(entry.end_instant, None);
        assert_eq!(
            entry.kind,
            CalendarSignalKind::RdsLifecycle(MilestoneKind::StandardSupportEnd)
        );
        assert_eq!(entry.source_id, source_id);
        assert_eq!(engine.as_str(), "postgres");
        assert_eq!(actual_version.as_str(), version);
        Ok(())
    }
}
