use super::{
    CalendarBuild, CalendarBuildError, CalendarEntry, CalendarRows, CalendarSignalKind,
    CalendarTarget, EksLifecycleSignal, LifecycleSignal, MAX_UNKNOWN_KEY_BYTES, RejectedCause,
    RejectedSignal, UndatedCause, UndatedSignal, build_calendar_entries, count_calendar_entries,
    fill_calendar_entries,
};
use crate::ops::calendar::MilestoneKind;
use crate::ops::certificate_expiry::{
    CertificateEvidence, CertificateExpiry, CertificateExpirySource, parse_certificate_expiry,
};
use crate::ops::eks_lifecycle::{EksCalendarRow, EksMilestone, parse_eks_milestone};
use crate::ops::health_change::{
    HealthEventCategory, HealthEventDelivery, HealthEventPage, HealthEventStatus, HealthStatusCode,
    ScheduledChange, ScheduledChangeInput,
};
use crate::ops::service_retirement::{
    RetirementNotice, RetirementNoticeRecord, parse_retirement_notice,
};
use inventory_core::inventory::{AccountId, EpochMillis, Kind, Region, ResourceId, ResourceKey};
use time::{Date, Month};

#[kani::proof]
#[kani::unwind(4)]
fn normalized_projection_obeys_exact_batch_budget() {
    use super::decision::{
        CalendarEntry, CalendarEntryCounts, CalendarOrigin, UndatedSignal,
        classify_and_append_with_budget,
    };
    let dated_limit = usize::from(kani::any::<u16>());
    let undated_limit = usize::from(kani::any::<u16>());
    let limits = CalendarEntryCounts {
        dated: dated_limit,
        undated: undated_limit,
        rejected: 0,
        total: dated_limit + undated_limit,
    };
    let has_date: bool = kani::any();
    let limit = if has_date { dated_limit } else { undated_limit };
    let date = if has_date {
        Some(kani::any::<u32>())
    } else {
        None
    };
    let instant: u8 = kani::any();
    let end_instant: u8 = kani::any();
    let kind: u16 = kani::any();
    let source_id: u16 = kani::any();
    let target: u8 = kani::any();
    let cause: u8 = kani::any();
    let origin = CalendarOrigin {
        instant,
        end_instant,
        kind,
        source_id,
        target,
    };
    let mut dated = vec![CalendarEntry {
        date: 10,
        instant: 11,
        end_instant: 12,
        kind: 13,
        source_id: 14,
        target: 15,
    }];
    let mut undated = vec![UndatedSignal {
        instant: 21,
        end_instant: 22,
        kind: 23,
        source_id: 24,
        cause: 25,
        target: 26,
    }];

    let used = if has_date { dated.len() } else { undated.len() };
    let admitted =
        classify_and_append_with_budget(&limits, date, origin, cause, &mut dated, &mut undated);

    assert!(admitted == (used < limit));
    if used < limit {
        assert!(dated[0].date == 10);
        assert!(dated[0].instant == 11);
        assert!(dated[0].end_instant == 12);
        assert!(dated[0].kind == 13);
        assert!(dated[0].source_id == 14);
        assert!(dated[0].target == 15);
        assert!(undated[0].instant == 21);
        assert!(undated[0].end_instant == 22);
        assert!(undated[0].kind == 23);
        assert!(undated[0].source_id == 24);
        assert!(undated[0].cause == 25);
        assert!(undated[0].target == 26);
        if has_date {
            assert!(dated.len() == 2);
            assert!(undated.len() == 1);
            let entry = &dated[1];
            match date {
                Some(expected_date) => assert!(entry.date == expected_date),
                None => assert!(false),
            }
            assert!(entry.instant == instant);
            assert!(entry.end_instant == end_instant);
            assert!(entry.kind == kind);
            assert!(entry.source_id == source_id);
            assert!(entry.target == target);
        } else {
            assert!(dated.len() == 1);
            assert!(undated.len() == 2);
            let signal = &undated[1];
            assert!(signal.instant == instant);
            assert!(signal.end_instant == end_instant);
            assert!(signal.kind == kind);
            assert!(signal.source_id == source_id);
            assert!(signal.cause == cause);
            assert!(signal.target == target);
        }
    } else {
        assert!(dated.len() == 1);
        assert!(dated[0].date == 10);
        assert!(dated[0].instant == 11);
        assert!(dated[0].end_instant == 12);
        assert!(dated[0].kind == 13);
        assert!(dated[0].source_id == 14);
        assert!(dated[0].target == 15);
        assert!(undated.len() == 1);
        assert!(undated[0].instant == 21);
        assert!(undated[0].end_instant == 22);
        assert!(undated[0].kind == 23);
        assert!(undated[0].source_id == 24);
        assert!(undated[0].cause == 25);
        assert!(undated[0].target == 26);
    }

    kani::cover!(admitted && has_date && undated_limit == 0);
    kani::cover!(admitted && !has_date && dated_limit == 0);
    kani::cover!(!admitted && has_date && undated_limit > 1);
    kani::cover!(!admitted && !has_date && dated_limit > 1);
    kani::cover!(admitted && limit == 2);
    kani::cover!(!admitted && limit == 1);
}

#[kani::proof]
fn entry_preflight_charges_only_the_selected_destination() {
    use super::MAX_CALENDAR_ENTRIES;
    use super::decision::{CalendarEntryCounts, for_date};

    let used: u16 = kani::any();
    let limit: u16 = kani::any();
    let has_date: bool = kani::any();
    let destination = for_date(&has_date.then_some(()));
    let total = usize::from(used);
    let dated = usize::from(kani::any::<u16>()).min(total);
    let undated = usize::from(kani::any::<u16>()).min(total - dated);
    let rejected = total - dated - undated;
    let mut counts = CalendarEntryCounts {
        total,
        dated,
        undated,
        rejected,
    };
    let admitted = counts.try_record(destination, usize::from(limit));
    assert!(admitted == (used < limit));
    assert!(counts.total == usize::from(used) + usize::from(admitted));
    assert!(counts.dated == dated + usize::from(admitted && has_date));
    assert!(counts.undated == undated + usize::from(admitted && !has_date));
    assert!(counts.rejected == rejected);
    kani::cover!(admitted && has_date && dated > 0 && undated > 0 && rejected > 0);
    kani::cover!(admitted && !has_date && dated > 0 && undated > 0 && rejected > 0);
    kani::cover!(used == 0 && limit == 1 && has_date);
    kani::cover!(used == 0 && limit == 1 && !has_date);
    kani::cover!(used == 0 && limit == 0 && has_date);
    kani::cover!(used == 0 && limit == 0 && !has_date);
    kani::cover!(used == limit && has_date);
    kani::cover!(used == limit && !has_date);
    kani::cover!(used > limit && has_date);
    kani::cover!(used > limit && !has_date);
    kani::cover!(limit > 0 && used == limit - 1 && has_date);
    kani::cover!(limit > 0 && used == limit - 1 && !has_date);
    kani::cover!(
        usize::from(used) == MAX_CALENDAR_ENTRIES - 1
            && usize::from(limit) == MAX_CALENDAR_ENTRIES
            && has_date
    );
    kani::cover!(
        usize::from(used) == MAX_CALENDAR_ENTRIES - 1
            && usize::from(limit) == MAX_CALENDAR_ENTRIES
            && !has_date
    );
    kani::cover!(
        usize::from(used) == MAX_CALENDAR_ENTRIES
            && usize::from(limit) == MAX_CALENDAR_ENTRIES
            && has_date
    );
    kani::cover!(
        usize::from(used) == MAX_CALENDAR_ENTRIES
            && usize::from(limit) == MAX_CALENDAR_ENTRIES
            && !has_date
    );
    kani::cover!(
        usize::from(used) == MAX_CALENDAR_ENTRIES + 1 && usize::from(limit) == MAX_CALENDAR_ENTRIES
    );
}

#[kani::proof]
#[kani::unwind(4)]
fn production_entry_counter_admits_below_limit_and_refuses_at_limit() {
    use super::{
        CalendarBuildError, CalendarDestination, CalendarEntryCounts, MAX_CALENDAR_ENTRIES,
    };

    let choice: u8 = kani::any();
    let used = match choice % 4 {
        0 => 0,
        1 => MAX_CALENDAR_ENTRIES - 1,
        2 => MAX_CALENDAR_ENTRIES,
        _ => MAX_CALENDAR_ENTRIES + 1,
    };
    let destination_choice: u8 = kani::any();
    let first_is_dated = destination_choice % 3 == 0;
    let first_is_undated = destination_choice % 3 == 1;
    let first_is_rejected = destination_choice % 3 == 2;
    let first_destination = match destination_choice % 3 {
        0 => CalendarDestination::Dated,
        1 => CalendarDestination::Undated,
        _ => CalendarDestination::Rejected,
    };
    let second_destination = if first_is_dated {
        CalendarDestination::Undated
    } else {
        CalendarDestination::Dated
    };
    let mut counts = CalendarEntryCounts {
        total: used,
        dated: used,
        undated: 0,
        rejected: 0,
    };

    match counts.record(first_destination) {
        Ok(()) => {
            assert!(used < MAX_CALENDAR_ENTRIES);
            assert!(counts.total == used + 1);
            assert!(counts.dated == used + if first_is_dated { 1 } else { 0 });
            assert!(counts.undated == if first_is_undated { 1 } else { 0 });
            assert!(counts.rejected == if first_is_rejected { 1 } else { 0 });
            kani::cover!(used == 0 && first_is_dated);
            kani::cover!(used == 0 && first_is_undated);
            kani::cover!(used == 0 && first_is_rejected);
            kani::cover!(used == MAX_CALENDAR_ENTRIES - 1 && first_is_dated);
            kani::cover!(used == MAX_CALENDAR_ENTRIES - 1 && first_is_undated);
            kani::cover!(used == MAX_CALENDAR_ENTRIES - 1 && first_is_rejected);

            let before_second = (counts.total, counts.dated, counts.undated, counts.rejected);
            match counts.record(second_destination) {
                Ok(()) => {
                    assert!(used == 0);
                    assert!(counts.total == 2);
                    assert!(counts.dated == 1);
                    assert!(
                        counts.undated
                            == if first_is_dated || first_is_undated {
                                1
                            } else {
                                0
                            }
                    );
                    assert!(counts.rejected == if first_is_rejected { 1 } else { 0 });
                }
                Err(CalendarBuildError::EntryLimitExceeded { limit }) => {
                    assert!(used == MAX_CALENDAR_ENTRIES - 1);
                    assert!(limit == MAX_CALENDAR_ENTRIES);
                    assert!(counts.total == before_second.0);
                    assert!(counts.dated == before_second.1);
                    assert!(counts.undated == before_second.2);
                    assert!(counts.rejected == before_second.3);
                    kani::cover!(used == MAX_CALENDAR_ENTRIES - 1);
                }
                _ => assert!(false),
            }
        }
        Err(CalendarBuildError::EntryLimitExceeded { limit }) => {
            assert!(used >= MAX_CALENDAR_ENTRIES);
            assert!(limit == MAX_CALENDAR_ENTRIES);
            assert!(counts.total == used);
            assert!(counts.dated == used);
            assert!(counts.undated == 0);
            assert!(counts.rejected == 0);
            kani::cover!(used == MAX_CALENDAR_ENTRIES && first_is_dated);
            kani::cover!(used == MAX_CALENDAR_ENTRIES && first_is_undated);
            kani::cover!(used == MAX_CALENDAR_ENTRIES && first_is_rejected);
            kani::cover!(used == MAX_CALENDAR_ENTRIES + 1 && first_is_dated);
            kani::cover!(used == MAX_CALENDAR_ENTRIES + 1 && first_is_undated);
            kani::cover!(used == MAX_CALENDAR_ENTRIES + 1 && first_is_rejected);
        }
        _ => assert!(false),
    }
}

#[kani::proof]
#[kani::unwind(8)]
fn same_date_sources_remain_distinct_in_production_calendar() {
    let date = Date::from_calendar_date(2031, Month::April, 5).expect("concrete Kani fixture date");
    let reverse_order: bool = kani::any();
    let first = LifecycleSignal::Unknown {
        source_id: "source-a",
        kind: MilestoneKind::Block,
        date: Some(date),
        target: None,
    };
    let second = LifecycleSignal::Unknown {
        source_id: "source-b",
        kind: MilestoneKind::Block,
        date: Some(date),
        target: None,
    };
    let signals = if reverse_order {
        [second, first]
    } else {
        [first, second]
    };

    let calendar = build_calendar_entries(&[], &signals, &[], &[]).expect("bounded fixture");

    assert!(calendar.dated.len() == 2);
    assert!(calendar.undated.is_empty());
    assert!(calendar.rejected.is_empty());
    assert!(calendar.dated[0].date == date);
    assert!(calendar.dated[0].source_id == "source-a");
    assert!(calendar.dated[1].date == date);
    assert!(calendar.dated[1].source_id == "source-b");
    kani::cover!(calendar.dated.len() == 2);
    kani::cover!(calendar.dated.len() == 2 && !reverse_order);
    kani::cover!(calendar.dated.len() == 2 && reverse_order);
}

#[kani::proof]
#[kani::unwind(8)]
fn adjacent_dates_are_sorted_in_production_calendar() {
    let adjacent_choice: bool = kani::any();
    let (first_date, second_date) = if adjacent_choice {
        (
            Date::from_calendar_date(2031, Month::April, 5).expect("concrete Kani first date"),
            Date::from_calendar_date(2031, Month::April, 6).expect("concrete Kani adjacent date"),
        )
    } else {
        (
            Date::from_calendar_date(2031, Month::April, 30).expect("concrete Kani month-end date"),
            Date::from_calendar_date(2031, Month::May, 1).expect("concrete Kani next-month date"),
        )
    };
    let signals = [
        LifecycleSignal::Unknown {
            source_id: "a-later",
            kind: MilestoneKind::Block,
            date: Some(second_date),
            target: None,
        },
        LifecycleSignal::Unknown {
            source_id: "z-earlier",
            kind: MilestoneKind::Block,
            date: Some(first_date),
            target: None,
        },
    ];

    let calendar = build_calendar_entries(&[], &signals, &[], &[]).expect("bounded fixture");

    assert!(calendar.dated.len() == 2);
    assert!(calendar.undated.is_empty());
    assert!(calendar.rejected.is_empty());
    assert!(calendar.dated[0].date == first_date);
    assert!(calendar.dated[0].source_id == "z-earlier");
    assert!(calendar.dated[1].date == second_date);
    assert!(calendar.dated[1].source_id == "a-later");
    kani::cover!(calendar.dated.len() == 2);
    kani::cover!(adjacent_choice);
    kani::cover!(!adjacent_choice);
}

#[kani::proof]
#[kani::unwind(32)]
fn invalid_source_after_valid_build_is_rejected_without_stale_entries() {
    let signal = |source_id, kind, date, target| LifecycleSignal::Unknown {
        source_id,
        kind,
        date,
        target,
    };
    let valid = || {
        signal(
            "valid-source",
            MilestoneKind::Block,
            Some(Date::MIN),
            Some("runtime.valid"),
        )
    };
    let unknown = || signal("unknown-source", MilestoneKind::Block, None, None);
    let invalid = || {
        signal(
            "",
            MilestoneKind::Deprecation,
            Some(Date::MIN),
            Some("runtime.invalid"),
        )
    };
    let dated = [CalendarEntry {
        date: Date::MIN,
        instant: None,
        end_instant: None,
        kind: CalendarSignalKind::UnknownLifecycle(MilestoneKind::Block),
        source_id: "valid-source",
        target: CalendarTarget::UnknownLifecycle(Some("runtime.valid")),
    }];
    let undated = [UndatedSignal {
        instant: None,
        end_instant: None,
        kind: CalendarSignalKind::UnknownLifecycle(MilestoneKind::Block),
        source_id: "unknown-source",
        cause: UndatedCause::UnknownDate,
        target: CalendarTarget::UnknownLifecycle(None),
    }];
    let rejected = [RejectedSignal {
        kind: CalendarSignalKind::UnknownLifecycle(MilestoneKind::Deprecation),
        source_id: "",
        cause: RejectedCause::MissingSourceId,
        target: CalendarTarget::UnknownLifecycle(Some("runtime.invalid")),
    }];
    let refused = [
        signal("new-source", MilestoneKind::Block, Some(Date::MIN), None),
        over_budget_unknown_signal(),
    ];
    let over_budget = Err(CalendarBuildError::ComparisonLimitExceeded {
        limit: MAX_UNKNOWN_KEY_BYTES,
    });
    let valid_only = [valid()];
    let unknown_only = [unknown()];
    let invalid_only = [invalid()];
    let invalid_first: bool = kani::any();
    let mixed = if invalid_first {
        [invalid(), valid(), unknown()]
    } else {
        [valid(), invalid(), unknown()]
    };

    let mut current = CalendarBuild::default();
    for _ in 0..2 {
        assert_eq!(current.replace(&[], &valid_only, &[], &[]), Ok(()));
        assert!(calendar_has_rows(&current, &dated, &[], &[]));
    }
    kani::cover!(calendar_has_rows(&current, &dated, &[], &[]));

    assert_eq!(current.replace(&[], &unknown_only, &[], &[]), Ok(()));
    assert!(calendar_has_rows(&current, &[], &undated, &[]));
    let refusal = current.replace(&[], &refused, &[], &[]);
    assert_eq!(refusal, over_budget);
    assert!(calendar_has_rows(&current, &[], &undated, &[]));
    kani::cover!(refusal == over_budget && calendar_has_rows(&current, &[], &undated, &[]));

    assert_eq!(current.replace(&[], &mixed, &[], &[]), Ok(()));
    assert!(calendar_has_rows(&current, &dated, &undated, &rejected));
    let refusal = current.replace(&[], &refused, &[], &[]);
    assert_eq!(refusal, over_budget);
    let mixed_preserved = calendar_has_rows(&current, &dated, &undated, &rejected);
    assert!(mixed_preserved);
    kani::cover!(refusal == over_budget && mixed_preserved && invalid_first);
    kani::cover!(refusal == over_budget && mixed_preserved && !invalid_first);

    let replacement = current.replace(&[], &invalid_only, &[], &[]);
    assert_eq!(replacement, Ok(()));
    assert!(calendar_has_rows(&current, &[], &[], &rejected));
    kani::cover!(replacement.is_ok() && calendar_has_rows(&current, &[], &[], &rejected));
}

fn over_budget_unknown_signal() -> LifecycleSignal<'static> {
    const TARGET_AT_LIMIT: &str = match std::str::from_utf8(&[b'x'; MAX_UNKNOWN_KEY_BYTES]) {
        Ok(target) => target,
        Err(_) => panic!("the comparison-limit fixture must be ASCII"),
    };
    LifecycleSignal::Unknown {
        source_id: "x",
        kind: MilestoneKind::Block,
        date: None,
        target: Some(TARGET_AT_LIMIT),
    }
}

fn calendar_has_rows(
    current: &CalendarBuild<'_>,
    dated: &[CalendarEntry<'_>],
    undated: &[UndatedSignal<'_>],
    rejected: &[RejectedSignal<'_>],
) -> bool {
    current.dated() == dated && current.undated() == undated && current.rejected() == rejected
}

const HEALTH_DELIVERY_ARN: &str = "arn:aws:health:global::event/EC2/T/X";

#[kani::proof]
#[kani::unwind(32)]
fn nondefault_health_delivery_survives_rejection_and_recovery() {
    let target_on_dated: bool = kani::any();
    let resources = Some(vec![ResourceKey {
        account: AccountId::parse("123456789012").expect("valid account"),
        region: Region::Global,
        kind: Kind::parse("AWS::EC2::Instance").expect("valid resource kind"),
        id: ResourceId::parse("i-a").expect("valid resource ID"),
    }]);
    let (dated_targets, undated_targets) = if target_on_dated {
        (resources, None)
    } else {
        (None, resources)
    };
    let [dated_start, dated_end, undated_start, undated_end] =
        [86_400_125, 86_401_125, i64::MAX - 1, i64::MAX]
            .map(|millis| EpochMillis::new(millis).expect("valid epoch"));
    let (dated_change, dated_kind) =
        health_delivery_change(true, dated_targets, dated_start, dated_end);
    let (undated_change, undated_kind) =
        health_delivery_change(false, undated_targets, undated_start, undated_end);
    let dated = [CalendarEntry {
        date: Date::from_calendar_date(1970, Month::January, 2).expect("valid UTC date"),
        instant: Some(dated_start),
        end_instant: Some(dated_end),
        kind: dated_kind,
        source_id: "health:dated",
        target: health_delivery_target(&dated_change, target_on_dated),
    }];
    let undated = [UndatedSignal {
        instant: Some(undated_start),
        end_instant: Some(undated_end),
        kind: undated_kind,
        source_id: "health:undated",
        cause: UndatedCause::UnrepresentableInstant,
        target: health_delivery_target(&undated_change, !target_on_dated),
    }];
    let dated = (
        std::slice::from_ref(&dated_change),
        dated.as_slice(),
        &[][..],
    );
    let undated = (
        std::slice::from_ref(&undated_change),
        &[][..],
        undated.as_slice(),
    );
    let recover_dated: bool = kani::any();
    let ((initial, initial_dated, initial_undated), (recovery, recovery_dated, recovery_undated)) =
        if recover_dated {
            (undated, dated)
        } else {
            (dated, undated)
        };
    let invalid = [over_budget_unknown_signal()];
    let over_budget = Err(CalendarBuildError::ComparisonLimitExceeded {
        limit: MAX_UNKNOWN_KEY_BYTES,
    });

    let mut current = CalendarBuild::default();
    assert_eq!(current.replace(initial, &[], &[], &[]), Ok(()));
    assert!(calendar_has_rows(
        &current,
        initial_dated,
        initial_undated,
        &[]
    ));

    let refusal = current.replace(recovery, &invalid, &[], &[]);
    assert_eq!(refusal, over_budget);
    let preserved = calendar_has_rows(&current, initial_dated, initial_undated, &[]);
    assert!(preserved);
    kani::cover!(refusal == over_budget && preserved);

    let replacement = current.replace(recovery, &[], &[], &[]);
    assert_eq!(replacement, Ok(()));
    let recovered = calendar_has_rows(&current, recovery_dated, recovery_undated, &[]);
    assert!(recovered);
    kani::cover!(recovered && recover_dated && target_on_dated);
    kani::cover!(recovered && recover_dated && !target_on_dated);
    kani::cover!(recovered && !recover_dated && target_on_dated);
    kani::cover!(recovered && !recover_dated && !target_on_dated);
}

fn health_delivery_change(
    dated: bool,
    resources: Option<Vec<ResourceKey>>,
    start: EpochMillis,
    deadline: EpochMillis,
) -> (ScheduledChange, CalendarSignalKind) {
    let (source, status, code, page, total, region) = if dated {
        (
            "health:dated",
            HealthEventStatus::Ongoing,
            HealthStatusCode::Open,
            2,
            3,
            Region::parse("us-east-1").expect("valid Health region"),
        )
    } else {
        (
            "health:undated",
            HealthEventStatus::Upcoming,
            HealthStatusCode::Upcoming,
            1,
            2,
            Region::Global,
        )
    };
    let delivery = HealthEventDelivery {
        status_code: Some(code),
        page: Some(HealthEventPage::new(page, total).expect("valid page")),
    };
    let change = ScheduledChange::new(ScheduledChangeInput {
        event_arn: HEALTH_DELIVERY_ARN.into(),
        source_id: source.into(),
        status,
        affected_resources: resources,
        region,
        start,
        end: Some(deadline),
    })
    .expect("valid Health change")
    .with_delivery(delivery);
    let kind = CalendarSignalKind::HealthChange {
        category: HealthEventCategory::ScheduledChange,
        status,
        delivery,
    };
    (change, kind)
}

fn health_delivery_target(change: &ScheduledChange, target_present: bool) -> CalendarTarget<'_> {
    let resources = change.affected_resources();
    assert_eq!(
        resources.map(|keys| keys.len()),
        target_present.then_some(1)
    );
    CalendarTarget::HealthChange {
        event_arn: HEALTH_DELIVERY_ARN,
        region: change.region(),
        resources,
    }
}

#[kani::proof]
#[kani::unwind(64)]
fn mixed_production_collection_matches_preflight_and_reserved_capacities() {
    let extended: bool = kani::any();
    let known_expiry: bool = kani::any();
    let Some((change, milestone, expiry, retirement)) = mixed_sources(extended, known_expiry)
    else {
        kani::assert(false, "all four mixed-source fixtures must be admitted");
        return;
    };
    let Ok(eks) = EksLifecycleSignal::new(&milestone, "e") else {
        kani::assert(false, "the EKS source identity must be admitted");
        return;
    };
    let lifecycle = [
        LifecycleSignal::Eks(&eks),
        LifecycleSignal::Unknown {
            source_id: "",
            kind: MilestoneKind::Block,
            date: None,
            target: Some("r"),
        },
    ];
    let changes = std::slice::from_ref(&change);
    let expiries = std::slice::from_ref(&expiry);
    let retirements = std::slice::from_ref(&retirement);
    let Ok(counts) = count_calendar_entries(changes, &lifecycle, expiries, retirements) else {
        kani::assert(false, "the six-row batch must pass production preflight");
        return;
    };
    let planned = (counts.dated, counts.undated, counts.rejected);
    let expected = match (extended, known_expiry) {
        (true, true) => (5, 0, 1),
        (false, false) => (3, 2, 1),
        _ => (4, 1, 1),
    };
    assert_eq!(counts.total, 6);
    assert_eq!(planned, expected);
    let Ok(rows) = CalendarRows::reserve(counts) else {
        kani::assert(false, "the bounded bucket reservations must succeed");
        return;
    };
    let reserved = (
        rows.dated.capacity(),
        rows.undated.capacity(),
        rows.rejected.capacity(),
    );
    let Ok(calendar) = fill_calendar_entries(rows, changes, &lifecycle, expiries, retirements)
    else {
        kani::assert(
            false,
            "the production collector must replay the preflighted batch",
        );
        return;
    };
    let filled = (
        calendar.dated().len(),
        calendar.undated().len(),
        calendar.rejected().len(),
    );
    let final_capacities = (
        calendar.dated.capacity(),
        calendar.undated.capacity(),
        calendar.rejected.capacity(),
    );
    assert_eq!(filled, planned);
    assert_eq!(final_capacities, reserved);
    assert_mixed_origins(&calendar, extended, known_expiry);
    let unchanged = final_capacities == reserved;
    kani::cover!(filled == (5, 0, 1) && unchanged && extended && known_expiry);
    kani::cover!(filled == (4, 1, 1) && unchanged && extended && !known_expiry);
    kani::cover!(filled == (4, 1, 1) && unchanged && !extended && known_expiry);
    kani::cover!(filled == (3, 2, 1) && unchanged && !extended && !known_expiry);
}

fn mixed_sources(
    extended: bool,
    known_expiry: bool,
) -> Option<(
    ScheduledChange,
    EksMilestone,
    CertificateExpiry,
    RetirementNotice,
)> {
    let change = ScheduledChange::new(ScheduledChangeInput {
        event_arn: "arn:aws:health:global::event/EC2/T/X".into(),
        source_id: "h".into(),
        status: HealthEventStatus::Scheduled,
        affected_resources: None,
        region: Region::Global,
        start: EpochMillis::new(0).ok()?,
        end: None,
    })
    .ok()?;
    let lifecycle = parse_eks_milestone(&EksCalendarRow {
        version: "1.99",
        standard_support_end: "1970-01-02",
        extended_support_end: extended.then_some("1970-01-03"),
    })
    .ok()?;
    let expiry = parse_certificate_expiry(CertificateEvidence {
        certificate_id: "cert".into(),
        not_after: known_expiry.then(|| "1970-01-04T00:00:00Z".into()),
        source: CertificateExpirySource::new("c".into()).ok()?,
    })
    .ok()?;
    let retirement = parse_retirement_notice(&RetirementNoticeRecord {
        notice_id: "r",
        service: "ec2",
        feature_version: "v1",
        resource: Some("node"),
        effective: Some("1970-01-05"),
    })
    .ok()?;
    Some((change, lifecycle, expiry, retirement))
}

fn assert_mixed_origins(calendar: &CalendarBuild<'_>, extended: bool, known_expiry: bool) {
    let dated = |source, kind: &CalendarSignalKind, day| {
        calendar.dated().iter().any(|row| {
            row.source_id == source
                && &row.kind == kind
                && row.date.to_calendar_date() == (1970, Month::January, day)
        })
    };
    let undated = |source, kind: &CalendarSignalKind, cause| {
        calendar
            .undated()
            .iter()
            .any(|row| row.source_id == source && &row.kind == kind && row.cause == cause)
    };
    let health = CalendarSignalKind::HealthChange {
        category: HealthEventCategory::ScheduledChange,
        status: HealthEventStatus::Scheduled,
        delivery: Default::default(),
    };
    let standard = CalendarSignalKind::EksLifecycle(MilestoneKind::StandardSupportEnd);
    let extension = CalendarSignalKind::EksLifecycle(MilestoneKind::ExtendedSupportEnd);
    let cert = CalendarSignalKind::CertificateExpiry;
    assert!(dated("h", &health, 1));
    assert!(dated("e", &standard, 2));
    assert_eq!(dated("e", &extension, 3), extended);
    assert_eq!(
        undated("e", &extension, UndatedCause::UnknownDate),
        !extended
    );
    assert_eq!(dated("c", &cert, 4), known_expiry);
    assert_eq!(
        undated("c", &cert, UndatedCause::UnknownExpiry),
        !known_expiry
    );
    assert!(dated("r", &CalendarSignalKind::Retirement, 5));
    assert!(matches!(
        calendar.rejected(),
        [RejectedSignal {
            kind: CalendarSignalKind::UnknownLifecycle(MilestoneKind::Block),
            source_id: "",
            cause: RejectedCause::MissingSourceId,
            target: CalendarTarget::UnknownLifecycle(Some("r")),
        }]
    ));
}

#[kani::proof]
#[kani::unwind(8)]
fn same_source_retains_both_lifecycle_kinds_and_targets() {
    let date =
        Date::from_calendar_date(2031, Month::April, 5).expect("concrete Kani lifecycle date");
    let source_kind: bool = kani::any();
    let source = if source_kind {
        "identity-a"
    } else {
        "identity-b"
    };
    let target_kind: bool = kani::any();
    let first_target = if target_kind {
        "runtime-a"
    } else {
        "runtime-b"
    };
    let second_target = if target_kind {
        "runtime-b"
    } else {
        "runtime-a"
    };
    let signals = [
        LifecycleSignal::Unknown {
            source_id: source,
            kind: MilestoneKind::Block,
            date: Some(date),
            target: Some(first_target),
        },
        LifecycleSignal::Unknown {
            source_id: source,
            kind: MilestoneKind::Deprecation,
            date: Some(date),
            target: Some(second_target),
        },
    ];

    let calendar = build_calendar_entries(&[], &signals, &[], &[]).expect("bounded fixture");

    assert!(calendar.dated.len() == 2);
    assert!(calendar.dated[0].date == date);
    assert!(calendar.dated[1].date == date);
    assert!(calendar.dated[0].source_id == source);
    assert!(calendar.dated[1].source_id == source);
    assert_eq!(
        calendar.dated[0].kind,
        CalendarSignalKind::UnknownLifecycle(MilestoneKind::Deprecation)
    );
    assert_eq!(
        calendar.dated[1].kind,
        CalendarSignalKind::UnknownLifecycle(MilestoneKind::Block)
    );
    assert_eq!(
        calendar.dated[0].target,
        super::CalendarTarget::UnknownLifecycle(Some(second_target))
    );
    assert_eq!(
        calendar.dated[1].target,
        super::CalendarTarget::UnknownLifecycle(Some(first_target))
    );
    kani::cover!(calendar.dated.len() == 2);
    kani::cover!(source_kind);
    kani::cover!(!source_kind);
    kani::cover!(target_kind);
    kani::cover!(!target_kind);
}

#[kani::proof]
#[kani::unwind(16)]
fn invalid_instant_is_undated_after_dated_calendar_build() {
    let region = Region::parse("us-east-1").expect("concrete Kani region");
    let valid_start =
        EpochMillis::new(1_933_156_800_125).expect("concrete Kani representable instant");
    let valid_end =
        EpochMillis::new(1_933_160_400_125).expect("concrete Kani representable end instant");
    let invalid_start = EpochMillis::new(i64::MAX).expect("maximum nonnegative epoch millis");
    let invalid_end = EpochMillis::new(i64::MAX).expect("maximum nonnegative epoch millis");
    let changes = [
        ScheduledChange::new(ScheduledChangeInput {
            event_arn: String::from("arn:aws:health:us-east-1::event/EC2/CHANGE/dated"),
            source_id: String::from("health:dated"),
            status: HealthEventStatus::Scheduled,
            affected_resources: Some(Vec::new()),
            region,
            start: valid_start,
            end: Some(valid_end),
        })
        .expect("valid health change"),
        ScheduledChange::new(ScheduledChangeInput {
            event_arn: String::from("arn:aws:health:global::event/EC2/CHANGE/undated"),
            source_id: String::from("health:unrepresentable"),
            status: HealthEventStatus::Scheduled,
            affected_resources: Some(Vec::new()),
            region: Region::Global,
            start: invalid_start,
            end: Some(invalid_end),
        })
        .expect("valid health change"),
    ];

    let calendar = build_calendar_entries(&changes, &[], &[], &[]).expect("bounded fixture");

    assert!(calendar.dated.len() == 1);
    assert!(calendar.undated.len() == 1);
    assert!(calendar.rejected.is_empty());
    assert!(calendar.dated[0].source_id == "health:dated");
    assert!(calendar.dated[0].instant == Some(valid_start));
    assert!(calendar.dated[0].end_instant == Some(valid_end));
    assert!(calendar.undated[0].source_id == "health:unrepresentable");
    assert!(calendar.undated[0].instant == Some(invalid_start));
    assert!(calendar.undated[0].end_instant == Some(invalid_end));
    assert!(calendar.undated[0].cause == UndatedCause::UnrepresentableInstant);
    kani::cover!(calendar.dated.len() == 1 && calendar.undated.len() == 1);
}

#[kani::proof]
#[kani::unwind(32)]
fn missing_expiry_is_undated_after_representable_success() {
    let supported_date =
        Date::from_calendar_date(2031, Month::April, 5).expect("concrete Kani expiry date");
    let expiry = |id: &str, not_after| {
        parse_certificate_expiry(CertificateEvidence {
            certificate_id: id.to_owned(),
            source: CertificateExpirySource::new(id.to_owned()).expect("valid source"),
            not_after,
        })
        .expect("valid expiry")
    };
    let instant = EpochMillis::new(1_933_156_800_125).expect("exact known expiry");
    let expiries = [
        expiry(
            "expiry:known",
            Some(String::from("2031-04-05T12:00:00.125Z")),
        ),
        expiry("expiry:missing", None),
    ];
    let calendar = build_calendar_entries(&[], &[], &expiries, &[]).expect("bounded fixture");

    assert!(calendar.dated.len() == 1);
    assert!(calendar.undated.len() == 1);
    assert!(calendar.rejected.is_empty());
    assert!(calendar.dated[0].source_id == "expiry:known");
    assert!(calendar.dated[0].date == supported_date);
    assert!(calendar.dated[0].instant == Some(instant));
    assert!(calendar.dated[0].end_instant.is_none());
    assert!(calendar.undated[0].instant.is_none());
    assert!(calendar.undated[0].end_instant.is_none());
    assert!(calendar.undated[0].source_id == "expiry:missing");
    assert!(calendar.undated[0].cause == UndatedCause::UnknownExpiry);
    kani::cover!(calendar.dated.len() == 1 && calendar.undated.len() == 1);
}

#[kani::proof]
#[kani::unwind(8)]
fn unknown_date_is_separate_after_a_dated_signal() {
    let date = Date::from_calendar_date(2031, Month::April, 5).expect("concrete Kani fixture date");
    let signals = [
        LifecycleSignal::Unknown {
            source_id: "dated",
            kind: MilestoneKind::Block,
            date: Some(date),
            target: None,
        },
        LifecycleSignal::Unknown {
            source_id: "unknown",
            kind: MilestoneKind::Block,
            date: None,
            target: None,
        },
    ];

    let calendar = build_calendar_entries(&[], &signals, &[], &[]).expect("bounded fixture");

    assert!(calendar.dated.len() == 1);
    assert!(calendar.undated.len() == 1);
    let dated = match calendar.dated.iter().next() {
        Some(entry) => entry,
        None => return,
    };
    let undated = match calendar.undated.iter().next() {
        Some(entry) => entry,
        None => return,
    };
    assert!(dated.source_id == "dated");
    assert!(undated.source_id == "unknown");
    assert!(undated.cause == UndatedCause::UnknownDate);
    assert!(undated.kind == CalendarSignalKind::UnknownLifecycle(MilestoneKind::Block));
    assert!(calendar.rejected.is_empty());
    kani::cover!(calendar.dated.len() == 1 && calendar.undated.len() == 1);
}
