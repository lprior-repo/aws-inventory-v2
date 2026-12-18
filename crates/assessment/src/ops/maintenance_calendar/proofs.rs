use super::{
    CalendarBuild, CalendarBuildError, CalendarEntry, CalendarSignalKind, CalendarTarget,
    LifecycleSignal, RejectedCause, RejectedSignal, UndatedCause, UndatedSignal,
    MAX_CALENDAR_ENTRIES,
};
use crate::ops::calendar::MilestoneKind;
use time::Date;

fn matches_publication(
    calendar: &CalendarBuild<'_>,
    dated: &[CalendarEntry<'_>],
    undated: &[UndatedSignal<'_>],
    rejected: &[RejectedSignal<'_>],
) -> bool {
    calendar.dated() == dated
        && calendar.undated() == undated
        && calendar.rejected() == rejected
}

#[kani::proof]
#[kani::unwind(4098)]
fn public_replace_preserves_each_published_bucket_after_entry_limit_error() {
    let date = Date::MIN;
    let prior_signals = [
        LifecycleSignal::Unknown {
            source_id: "prior-dated",
            kind: MilestoneKind::Block,
            date: Some(date),
            target: Some("dated-target"),
        },
        LifecycleSignal::Unknown {
            source_id: "prior-undated",
            kind: MilestoneKind::Deprecation,
            date: None,
            target: Some("undated-target"),
        },
        LifecycleSignal::Unknown {
            source_id: "",
            kind: MilestoneKind::StandardSupportEnd,
            date: Some(date),
            target: Some("rejected-target"),
        },
    ];
    let dated = [CalendarEntry {
        date,
        instant: None,
        end_instant: None,
        kind: CalendarSignalKind::UnknownLifecycle(MilestoneKind::Block),
        source_id: "prior-dated",
        target: CalendarTarget::UnknownLifecycle(Some("dated-target")),
    }];
    let undated = [UndatedSignal {
        instant: None,
        end_instant: None,
        kind: CalendarSignalKind::UnknownLifecycle(MilestoneKind::Deprecation),
        source_id: "prior-undated",
        cause: UndatedCause::UnknownDate,
        target: CalendarTarget::UnknownLifecycle(Some("undated-target")),
    }];
    let rejected = [RejectedSignal {
        kind: CalendarSignalKind::UnknownLifecycle(MilestoneKind::StandardSupportEnd),
        source_id: "",
        cause: RejectedCause::MissingSourceId,
        target: CalendarTarget::UnknownLifecycle(Some("rejected-target")),
    }];

    let mut published = CalendarBuild::default();
    assert_eq!(published.replace(&[], &prior_signals, &[], &[]), Ok(()));
    assert!(matches_publication(
        &published, &dated, &undated, &rejected
    ));

    let over_limit = [const {
        LifecycleSignal::Unknown {
            source_id: "over-limit",
            kind: MilestoneKind::Block,
            date: Some(Date::MIN),
            target: None,
        }
    }; MAX_CALENDAR_ENTRIES + 1];
    let refusal = published.replace(&[], &over_limit, &[], &[]);
    let expected_error = Err(CalendarBuildError::EntryLimitExceeded {
        limit: MAX_CALENDAR_ENTRIES,
    });
    assert_eq!(refusal, expected_error);
    assert!(matches_publication(
        &published, &dated, &undated, &rejected
    ));

    kani::cover!(refusal == expected_error && published.dated() == dated.as_slice());
    kani::cover!(refusal == expected_error && published.undated() == undated.as_slice());
    kani::cover!(refusal == expected_error && published.rejected() == rejected.as_slice());
}
