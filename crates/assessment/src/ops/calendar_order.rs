use std::cmp::Ordering;

use thiserror::Error;

use super::certificate_expiry::CertificateExpiry;
use super::health_change::ScheduledChange;
use super::maintenance_calendar::{
    CalendarBuild, CalendarEntry, LifecycleSignal, collect_calendar_entries,
};
use super::service_retirement::RetirementNotice;

mod decision;

pub use decision::MAX_ORDERED_ENTRIES;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Error)]
pub enum CalendarOrderError {
    #[error("calendar input exceeds the {maximum} entry limit")]
    EntryLimitExceeded { maximum: usize },
}

pub fn order_calendar_entries(calendar: &mut CalendarBuild<'_>) -> Result<(), CalendarOrderError> {
    let count = calendar.dated.len();
    if !decision::within_entry_limit(count) {
        return Err(CalendarOrderError::EntryLimitExceeded {
            maximum: MAX_ORDERED_ENTRIES,
        });
    }
    calendar.dated.sort_by(compare_entries);
    Ok(())
}

fn lifecycle_output_count(lifecycle: &[LifecycleSignal<'_>]) -> Option<usize> {
    lifecycle.iter().try_fold(0usize, |count, signal| {
        let expansion = if matches!(signal, LifecycleSignal::Eks(_)) {
            1
        } else {
            0
        };
        count.checked_add(1)?.checked_add(expansion)
    })
}

pub fn build_ordered_calendar_entries<'a>(
    changes: &'a [ScheduledChange],
    lifecycle: &'a [LifecycleSignal<'a>],
    expiries: &'a [CertificateExpiry],
    retirements: &'a [RetirementNotice],
) -> Result<CalendarBuild<'a>, CalendarOrderError> {
    let input_count = [changes.len(), expiries.len(), retirements.len()]
        .into_iter()
        .try_fold(0usize, |count, next| {
            count
                .checked_add(next)
                .filter(|total| decision::within_entry_limit(*total))
        });
    let Some(input_count) = input_count else {
        return Err(CalendarOrderError::EntryLimitExceeded {
            maximum: MAX_ORDERED_ENTRIES,
        });
    };
    let remaining = MAX_ORDERED_ENTRIES - input_count;
    if lifecycle.len() > remaining {
        return Err(CalendarOrderError::EntryLimitExceeded {
            maximum: MAX_ORDERED_ENTRIES,
        });
    }
    let output_count = lifecycle_output_count(lifecycle)
        .and_then(|lifecycle_count| input_count.checked_add(lifecycle_count))
        .filter(|total| decision::within_entry_limit(*total));
    let Some(output_count) = output_count else {
        return Err(CalendarOrderError::EntryLimitExceeded {
            maximum: MAX_ORDERED_ENTRIES,
        });
    };
    let mut calendar = collect_calendar_entries(
        changes,
        lifecycle,
        expiries,
        retirements,
        output_count,
    );
    order_calendar_entries(&mut calendar)?;
    Ok(calendar)
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(
    inventory_verus,
    verus_spec(ordering => ensures
        ordering == decision::calendar_entry_ordering(
            calendar_order_key(left),
            calendar_order_key(right),
            left.source_id.cmp(right.source_id),
        )
    )
)]
pub(super) fn compare_entries(left: &CalendarEntry<'_>, right: &CalendarEntry<'_>) -> Ordering {
    let left_key = calendar_order_key(left);
    let right_key = calendar_order_key(right);
    decision::calendar_entry_ordering(left_key, right_key, left.source_id.cmp(right.source_id))
}

fn calendar_order_key(entry: &CalendarEntry<'_>) -> decision::CalendarOrderKey {
    decision::project_calendar_order_key(
        entry_date_day(entry),
        entry.instant.map(|instant| instant.value()),
    )
}

#[cfg_attr(inventory_verus, verus_verify)]
fn entry_date_day(entry: &CalendarEntry<'_>) -> i64 {
    decision::calendar_day_from_julian(entry.date.to_julian_day())
}

#[cfg(test)]
mod tests {
    use super::{CalendarOrderError, MAX_ORDERED_ENTRIES, build_ordered_calendar_entries};
    use crate::ops::eks_lifecycle::{EksCalendarRow, parse_eks_milestone};
    use crate::ops::maintenance_calendar::{EksLifecycleSignal, LifecycleSignal};

    #[test]
    fn extended_eks_signal_emits_both_support_end_entries() {
        let milestone = parse_eks_milestone(&EksCalendarRow {
            version: "1.30",
            standard_support_end: "2031-04-05",
            extended_support_end: Some("2032-04-05"),
        })
        .expect("fixed EKS milestone must be valid");
        let signal = EksLifecycleSignal::new(&milestone, "eks-extended")
            .expect("fixed EKS source must be valid");
        let lifecycle = [LifecycleSignal::Eks(&signal)];

        let calendar = build_ordered_calendar_entries(&[], &lifecycle, &[], &[])
            .expect("one two-entry EKS signal must fit the limit");

        assert_eq!(calendar.dated.len(), 2);
        assert_eq!(calendar.dated[0].source_id, "eks-extended");
        assert_eq!(calendar.dated[1].source_id, "eks-extended");
        assert!(calendar.dated[0].date < calendar.dated[1].date);
        assert!(calendar.undated.is_empty());
        assert!(calendar.rejected.is_empty());
    }

    #[test]
    fn single_entry_eks_signals_accept_exact_limit_and_reject_excess() {
        let milestone = parse_eks_milestone(&EksCalendarRow {
            version: "1.30",
            standard_support_end: "2031-04-05",
            extended_support_end: None,
        })
        .expect("fixed EKS milestone must be valid");
        let signal = EksLifecycleSignal::new(&milestone, "eks-standard")
            .expect("fixed EKS source must be valid");
        let at_limit: [LifecycleSignal<'_>; MAX_ORDERED_ENTRIES / 2] =
            std::array::from_fn(|_| LifecycleSignal::Eks(&signal));
        let accepted = build_ordered_calendar_entries(&[], &at_limit, &[], &[])
            .expect("the two collected entries per EKS signal must fit the limit");
        assert_eq!(accepted.dated.len(), MAX_ORDERED_ENTRIES / 2);
        assert_eq!(accepted.undated.len(), MAX_ORDERED_ENTRIES / 2);
        assert!(accepted.undated.iter().all(|entry| {
            entry.source_id == "eks-standard"
                && matches!(
                    &entry.cause,
                    crate::ops::maintenance_calendar::UndatedCause::UnknownDate
                )
                && matches!(
                    &entry.kind,
                    crate::ops::maintenance_calendar::CalendarSignalKind::EksLifecycle(
                        crate::ops::calendar::MilestoneKind::ExtendedSupportEnd
                    )
                )
        }));
        assert!(accepted.rejected.is_empty());

        let over_limit: [LifecycleSignal<'_>; MAX_ORDERED_ENTRIES / 2 + 1] =
            std::array::from_fn(|_| LifecycleSignal::Eks(&signal));
        assert_eq!(
            build_ordered_calendar_entries(&[], &over_limit, &[], &[]),
            Err(CalendarOrderError::EntryLimitExceeded {
                maximum: MAX_ORDERED_ENTRIES,
            })
        );
    }

    #[test]
    fn extended_eks_expansion_rejects_first_over_limit_output_count() {
        let milestone = parse_eks_milestone(&EksCalendarRow {
            version: "1.30",
            standard_support_end: "2031-04-05",
            extended_support_end: Some("2032-04-05"),
        })
        .expect("fixed extended EKS milestone must be valid");
        let signal = EksLifecycleSignal::new(&milestone, "eks-extended")
            .expect("fixed EKS source must be valid");
        let at_limit: [LifecycleSignal<'_>; MAX_ORDERED_ENTRIES / 2] =
            std::array::from_fn(|_| LifecycleSignal::Eks(&signal));
        let accepted = build_ordered_calendar_entries(&[], &at_limit, &[], &[])
            .expect("2048 two-entry EKS signals must fit the limit");
        assert_eq!(accepted.dated.len(), MAX_ORDERED_ENTRIES);

        let over_limit: [LifecycleSignal<'_>; MAX_ORDERED_ENTRIES / 2 + 1] =
            std::array::from_fn(|_| LifecycleSignal::Eks(&signal));
        assert_eq!(
            build_ordered_calendar_entries(&[], &over_limit, &[], &[]),
            Err(CalendarOrderError::EntryLimitExceeded {
                maximum: MAX_ORDERED_ENTRIES,
            })
        );
    }
}

#[cfg(kani)]
mod proofs {
    use super::{
        CalendarBuild, CalendarEntry, build_ordered_calendar_entries, order_calendar_entries,
    };
    use crate::ops::calendar::{LifecycleInputError, MilestoneKind, parse_date};
    use crate::ops::eks_lifecycle::{EksCalendarRow, parse_eks_milestone};
    use crate::ops::maintenance_calendar::{
        EksLifecycleSignal, build_calendar_entries, CalendarSignalKind, CalendarTarget,
        LifecycleSignal, UndatedCause,
    };
    use inventory_core::inventory::EpochMillis;

    fn entry<'a>(
        source_id: &'a str,
        millis: i64,
        stored_date_late: bool,
        target: &'a str,
    ) -> Option<CalendarEntry<'a>> {
        let date = parse_date(if stored_date_late {
            "1970-01-02"
        } else {
            "1970-01-01"
        })
        .ok()?;
        let instant = EpochMillis::new(millis).ok()?;
        Some(CalendarEntry {
            date,
            instant: Some(instant),
            end_instant: None,
            kind: CalendarSignalKind::CertificateExpiry,
            source_id,
            target: CalendarTarget::Certificate(target),
        })
    }

    fn scheduled_change(
        source_id: &'static str,
        event_arn: &'static str,
        millis: i64,
    ) -> Option<crate::ops::health_change::ScheduledChange> {
        use crate::ops::health_change::{HealthEventStatus, ScheduledChange};
        use inventory_core::inventory::{EpochMillis, Region};

        ScheduledChange::new(
            String::from(event_arn),
            String::from(source_id),
            HealthEventStatus::Scheduled,
            None,
            Region::parse("us-east-1").ok()?,
            EpochMillis::new(millis).ok()?,
            None,
        )
        .ok()
    }

    #[kani::proof]
    #[kani::unwind(8)]
    fn extended_eks_expansion_preflights_the_two_production_outputs() {
        let Ok(milestone) = parse_eks_milestone(&EksCalendarRow {
            version: "1.30",
            standard_support_end: "2031-04-05",
            extended_support_end: Some("2032-04-05"),
        }) else {
            assert!(false, "fixed extended EKS milestone must be valid");
            return;
        };
        let Ok(signal) = EksLifecycleSignal::new(&milestone, "eks-extended") else {
            assert!(false, "fixed EKS source must be valid");
            return;
        };
        let lifecycle = [LifecycleSignal::Eks(&signal)];
        assert_eq!(
            crate::ops::maintenance_calendar::lifecycle_calendar_entry_count(&lifecycle),
            Some(2)
        );

        let Ok(calendar) = build_ordered_calendar_entries(&[], &lifecycle, &[], &[]) else {
            assert!(false, "single extended EKS signal must be accepted");
            return;
        };
        assert_eq!(calendar.dated.len(), 2);
        assert_eq!(
            calendar.dated[0].kind,
            CalendarSignalKind::EksLifecycle(MilestoneKind::StandardSupportEnd)
        );
        assert_eq!(
            calendar.dated[1].kind,
            CalendarSignalKind::EksLifecycle(MilestoneKind::ExtendedSupportEnd)
        );
        assert_eq!(calendar.dated[0].source_id, "eks-extended");
        assert_eq!(calendar.dated[1].source_id, "eks-extended");
        kani::cover!(calendar.dated.len() == 2);
    }

    #[kani::proof]
    #[kani::unwind(8)]
    fn bounded_pair_sorts_by_utc_instant_then_source_identity_stably() {
        let left_millis: u16 = kani::any();
        let right_millis: u16 = kani::any();
        let left_utc_day: bool = kani::any();
        let right_utc_day: bool = kani::any();
        let left_stored_date_late: bool = kani::any();
        let right_stored_date_late: bool = kani::any();
        let left_id = if kani::any::<bool>() {
            "source-a"
        } else {
            "source-b"
        };
        let right_id = if kani::any::<bool>() {
            "source-a"
        } else {
            "source-b"
        };
        let left_millis = i64::from(left_millis) + if left_utc_day { 86_400_000 } else { 0 };
        let right_millis = i64::from(right_millis) + if right_utc_day { 86_400_000 } else { 0 };
        let (Some(left), Some(right)) = (
            entry(left_id, left_millis, left_stored_date_late, "left-payload"),
            entry(
                right_id,
                right_millis,
                right_stored_date_late,
                "right-payload",
            ),
        ) else {
            assert!(false, "bounded epoch-millisecond fixtures must be valid");
            return;
        };
        let left_precedes = left_millis < right_millis
            || (left_millis == right_millis && left_id != right_id && left_id < right_id);
        let expected_first_id = if left_precedes { left_id } else { right_id };
        let expected_second_id = if left_precedes { right_id } else { left_id };
        let expected_first_millis = if left_precedes {
            left_millis
        } else {
            right_millis
        };
        let expected_second_millis = if left_precedes {
            right_millis
        } else {
            left_millis
        };
        let expected_first_target = if left_precedes {
            "left-payload"
        } else {
            "right-payload"
        };
        let expected_second_target = if left_precedes {
            "right-payload"
        } else {
            "left-payload"
        };
        let expected_first_date = if left_precedes { left.date } else { right.date };
        let expected_second_date = if left_precedes { right.date } else { left.date };
        let mut calendar = CalendarBuild {
            dated: vec![right, left].into_boxed_slice(),
            undated: Box::default(),
            rejected: Box::default(),
        };

        assert_eq!(order_calendar_entries(&mut calendar), Ok(()));
        assert_eq!(calendar.dated.len(), 2);
        assert_eq!(
            calendar.dated.first().map(|entry| entry.source_id),
            Some(expected_first_id)
        );
        assert_eq!(
            calendar.dated.get(1).map(|entry| entry.source_id),
            Some(expected_second_id)
        );
        assert_eq!(
            calendar.dated.first().map(|entry| entry.date),
            Some(expected_first_date)
        );
        assert_eq!(
            calendar.dated.get(1).map(|entry| entry.date),
            Some(expected_second_date)
        );
        assert_eq!(
            calendar
                .dated
                .first()
                .map(|entry| entry.instant.map(EpochMillis::value)),
            Some(Some(expected_first_millis))
        );
        assert_eq!(
            calendar
                .dated
                .get(1)
                .map(|entry| entry.instant.map(EpochMillis::value)),
            Some(Some(expected_second_millis))
        );
        assert_eq!(
            calendar.dated.first().map(|entry| match &entry.target {
                CalendarTarget::Certificate(target) => *target,
                _ => "",
            }),
            Some(expected_first_target)
        );
        assert_eq!(
            calendar.dated.get(1).map(|entry| match &entry.target {
                CalendarTarget::Certificate(target) => *target,
                _ => "",
            }),
            Some(expected_second_target)
        );
        kani::cover!(
            left_millis == right_millis,
            "equal UTC instants are reachable"
        );
        kani::cover!(
            left_utc_day != right_utc_day,
            "different UTC days are reachable"
        );
        kani::cover!(
            left_utc_day != left_stored_date_late || right_utc_day != right_stored_date_late,
            "stored dates can disagree with UTC days"
        );
        kani::cover!(
            left_millis == right_millis && left_id != right_id,
            "equal-instant identity tie is reachable"
        );
        kani::cover!(
            left_millis == right_millis && left_id == right_id,
            "equal key with distinct payloads is reachable"
        );
        kani::cover!(
            left_millis.checked_add(1) == Some(right_millis)
                || right_millis.checked_add(1) == Some(left_millis),
            "adjacent UTC millisecond instants are reachable"
        );
    }

    #[kani::proof]
    #[kani::unwind(8)]
    fn ordered_builder_preserves_equal_timestamp_and_identity_input_order() {
        use crate::ops::health_change::{HealthEventStatus, ScheduledChange};
        use inventory_core::inventory::{EpochMillis, Region};

        let start = 1_933_156_800_000;
        let Ok(start_instant) = EpochMillis::new(start) else {
            assert!(false, "fixed UTC start must be representable");
            return;
        };
        let Ok(short_end) = EpochMillis::new(start + 3_600_000) else {
            assert!(false, "fixed UTC short end must be representable");
            return;
        };
        let Ok(long_end) = EpochMillis::new(start + 7_200_000) else {
            assert!(false, "fixed UTC long end must be representable");
            return;
        };
        let Ok(region) = Region::parse("us-east-1") else {
            assert!(false, "fixed region must be valid");
            return;
        };
        let Ok(long) = ScheduledChange::new(
            String::from("arn:test:health:same"),
            String::from("same"),
            HealthEventStatus::Scheduled,
            None,
            region.clone(),
            start_instant,
            Some(long_end),
        ) else {
            assert!(false, "fixed long event must be valid");
            return;
        };
        let Ok(short) = ScheduledChange::new(
            String::from("arn:test:health:same"),
            String::from("same"),
            HealthEventStatus::Scheduled,
            None,
            region.clone(),
            start_instant,
            Some(short_end),
        ) else {
            assert!(false, "fixed short event must be valid");
            return;
        };
        let Ok(later_start) = EpochMillis::new(start + 14_400_000) else {
            assert!(false, "fixed later start must be representable");
            return;
        };
        let Ok(later) = ScheduledChange::new(
            String::from("arn:test:health:later"),
            String::from("later"),
            HealthEventStatus::Scheduled,
            None,
            region,
            later_start,
            None,
        ) else {
            assert!(false, "fixed later event must be valid");
            return;
        };
        let Ok(expiry_source) =
            super::super::CertificateExpirySource::new(String::from("expiry:between"))
        else {
            assert!(false, "fixed expiry source must be valid");
            return;
        };
        let Ok(expiry) = super::super::CertificateExpiry::new(
            String::from("certificate-between"),
            super::super::CertificateExpiryValue::Known(short_end),
            expiry_source,
        ) else {
            assert!(false, "fixed expiry must be valid");
            return;
        };
        let long_first: bool = kani::any();
        let changes = if long_first {
            [long, short, later]
        } else {
            [short, long, later]
        };
        let expiries = [expiry];
        let calendar = build_ordered_calendar_entries(&changes, &[], &expiries, &[]);
        kani::cover!(long_first, "long interval first input is reachable");
        kani::cover!(!long_first, "short interval first input is reachable");
        let Ok(calendar) = calendar else {
            assert!(false, "bounded valid ordered input must succeed");
            return;
        };
        assert_eq!(calendar.dated.len(), 4);
        assert_eq!(calendar.dated[0].source_id, "same");
        assert_eq!(calendar.dated[1].source_id, "same");
        assert_eq!(calendar.dated[0].instant.map(EpochMillis::value), Some(start));
        assert_eq!(calendar.dated[1].instant.map(EpochMillis::value), Some(start));
        assert_eq!(calendar.dated[0].end_instant, changes[0].end());
        assert_eq!(calendar.dated[1].end_instant, changes[1].end());
        assert_eq!(calendar.dated[2].kind, CalendarSignalKind::CertificateExpiry);
        assert_eq!(calendar.dated[2].source_id, "expiry:between");
        assert_eq!(calendar.dated[2].instant, Some(short_end));
        assert_eq!(calendar.dated[3].source_id, "later");
        assert_eq!(calendar.dated[3].date, calendar.dated[2].date);
        assert!(calendar.undated.is_empty());
        assert!(calendar.rejected.is_empty());
    }

    #[kani::proof]
    #[kani::unwind(8)]
    fn public_calendar_consumer_sorts_chronologically_and_excludes_undated_dates() {
        let start = 1_933_156_800_000;
        let Some(later) = scheduled_change("source-later", "arn:test:later", start + 86_400_000)
        else {
            assert!(false, "fixed later scheduled change must be valid");
            return;
        };
        let Some(z_source) = scheduled_change("source-z", "arn:test:z", start) else {
            assert!(false, "fixed z source scheduled change must be valid");
            return;
        };
        let Some(a_source) = scheduled_change("source-a", "arn:test:a", start) else {
            assert!(false, "fixed a source scheduled change must be valid");
            return;
        };
        let changes = [later, z_source, a_source];
        let Ok(accepted) = build_calendar_entries(&changes, &[], &[], &[]) else {
            assert!(false, "bounded valid calendar input must succeed");
            return;
        };

        assert_eq!(accepted.dated.len(), 3);
        assert_eq!(accepted.dated[0].source_id, "source-a");
        assert_eq!(accepted.dated[1].source_id, "source-z");
        assert_eq!(accepted.dated[2].source_id, "source-later");
        assert!(accepted.dated[0].date < accepted.dated[2].date);
        assert_eq!(accepted.dated[0].instant.map(EpochMillis::value), Some(start));
        assert_eq!(
            accepted.dated[2].instant.map(EpochMillis::value),
            Some(start + 86_400_000)
        );
        assert!(accepted.undated.is_empty());
        assert!(accepted.rejected.is_empty());

        let invalid_date = parse_date("2031-02-30").ok();
        let adverse = [
            LifecycleSignal::Unknown {
                source_id: "lifecycle:invalid",
                kind: MilestoneKind::Block,
                date: invalid_date,
                target: None,
            },
            LifecycleSignal::Unknown {
                source_id: "lifecycle:absent",
                kind: MilestoneKind::Block,
                date: None,
                target: None,
            },
        ];
        let Ok(rejected) = build_calendar_entries(&[], &adverse, &[], &[]) else {
            assert!(false, "bounded adverse input must be collected");
            return;
        };

        assert!(rejected.dated.is_empty());
        assert_eq!(rejected.undated.len(), 2);
        assert_eq!(rejected.undated[0].source_id, "lifecycle:absent");
        assert_eq!(rejected.undated[0].cause, UndatedCause::UnknownDate);
        assert_eq!(rejected.undated[1].source_id, "lifecycle:invalid");
        assert_eq!(rejected.undated[1].cause, UndatedCause::UnknownDate);
        assert!(rejected.rejected.is_empty());
        kani::cover!(accepted.dated.len() == 3 && rejected.dated.is_empty());
    }

    #[kani::proof]
    #[kani::unwind(8)]
    fn ordered_builder_projects_chronology_identity_ties_and_undated_exclusion() {
        let start = 1_933_156_800_000;
        let Some(later) = scheduled_change("source-later", "arn:test:later", start + 86_400_000)
        else {
            assert!(false, "fixed later scheduled change must be valid");
            return;
        };
        let Some(z_source) = scheduled_change("source-z", "arn:test:z", start) else {
            assert!(false, "fixed z source scheduled change must be valid");
            return;
        };
        let Some(a_source) = scheduled_change("source-a", "arn:test:a", start) else {
            assert!(false, "fixed a source scheduled change must be valid");
            return;
        };
        let changes = [later, z_source, a_source];
        let invalid_date = parse_date("2031-02-30").ok();
        let lifecycle = [
            LifecycleSignal::Unknown {
                source_id: "lifecycle:invalid",
                kind: MilestoneKind::Block,
                date: invalid_date,
                target: None,
            },
            LifecycleSignal::Unknown {
                source_id: "lifecycle:absent",
                kind: MilestoneKind::Block,
                date: None,
                target: None,
            },
        ];

        let result = build_ordered_calendar_entries(&changes, &lifecycle, &[], &[]);
        let Ok(calendar) = result else {
            assert!(false, "bounded valid calendar inputs must be accepted");
            return;
        };
        assert_eq!(calendar.dated.len(), 3);
        assert_eq!(calendar.dated[0].source_id, "source-a");
        assert_eq!(calendar.dated[0].instant.map(EpochMillis::value), Some(start));
        assert_eq!(calendar.dated[1].source_id, "source-z");
        assert_eq!(calendar.dated[1].instant.map(EpochMillis::value), Some(start));
        assert_eq!(calendar.dated[2].source_id, "source-later");
        assert_eq!(
            calendar.dated[2].instant.map(EpochMillis::value),
            Some(start + 86_400_000)
        );
        assert_eq!(calendar.undated.len(), 2);
        assert_eq!(calendar.undated[0].source_id, "lifecycle:absent");
        assert_eq!(calendar.undated[0].cause, UndatedCause::UnknownDate);
        assert_eq!(calendar.undated[1].source_id, "lifecycle:invalid");
        assert_eq!(calendar.undated[1].cause, UndatedCause::UnknownDate);
        assert!(calendar.rejected.is_empty());
        assert_eq!(
            parse_date("2031-02-30"),
            Err(LifecycleInputError::InvalidDate)
        );
    }

    #[kani::proof]
    #[kani::unwind(8)]
    fn unknown_and_unrepresentable_expiries_are_undated_after_success() {
        use crate::ops::certificate_expiry::{
            CertificateExpiry, CertificateExpirySource, CertificateExpiryValue,
        };
        use inventory_core::inventory::EpochMillis;

        let Ok(instant) = EpochMillis::new(1_933_156_800_000) else {
            assert!(false, "known expiry instant must be representable");
            return;
        };
        let Ok(source) = CertificateExpirySource::new(String::from("expiry:known")) else {
            assert!(false, "known expiry source must be valid");
            return;
        };
        let Ok(known) = CertificateExpiry::new(
            String::from("certificate-known"),
            CertificateExpiryValue::Known(instant),
            source,
        ) else {
            assert!(false, "known expiry must be valid");
            return;
        };
        let successful = build_ordered_calendar_entries(&[], &[], &[known], &[]);
        let Ok(successful) = successful else {
            assert!(false, "known expiry must be published");
            return;
        };
        assert!(successful.dated.len() == 1);
        assert!(successful.dated[0].source_id == "expiry:known");
        assert!(successful.dated[0].instant == Some(instant));
        assert!(successful.undated.is_empty());

        let Ok(unknown_source) = CertificateExpirySource::new(String::from("expiry:unknown")) else {
            assert!(false, "unknown expiry source must be valid");
            return;
        };
        let Ok(unrepresentable_source) =
            CertificateExpirySource::new(String::from("expiry:unrepresentable"))
        else {
            assert!(false, "unrepresentable expiry source must be valid");
            return;
        };
        let Ok(unrepresentable) = EpochMillis::new(i64::MAX) else {
            assert!(false, "maximum epoch millisecond value must be valid");
            return;
        };
        let Ok(unknown) = CertificateExpiry::new(
            String::from("certificate-unknown"),
            CertificateExpiryValue::Unknown,
            unknown_source,
        ) else {
            assert!(false, "unknown expiry must be valid");
            return;
        };
        let Ok(outside) = CertificateExpiry::new(
            String::from("certificate-outside"),
            CertificateExpiryValue::Known(unrepresentable),
            unrepresentable_source,
        ) else {
            assert!(false, "unrepresentable expiry must be valid");
            return;
        };
        let adverse = build_ordered_calendar_entries(&[], &[], &[unknown, outside], &[]);
        let Ok(adverse) = adverse else {
            assert!(false, "valid but undated expiry evidence must be retained");
            return;
        };
        assert!(adverse.dated.is_empty());
        assert!(adverse.undated.len() == 2);
        assert!(adverse.undated[0].source_id == "expiry:unknown");
        assert!(adverse.undated[0].cause == UndatedCause::UnknownExpiry);
        assert!(adverse.undated[1].source_id == "expiry:unrepresentable");
        assert!(adverse.undated[1].cause == UndatedCause::UnrepresentableInstant);
        assert!(adverse.rejected.is_empty());
        kani::cover!(adverse.dated.is_empty() && adverse.undated.len() == 2);
    }

    #[kani::proof]
    #[kani::unwind(8)]
    fn malformed_input_is_rejected_and_absent_dates_stay_undated_after_success() {
        let Ok(valid_date) = parse_date("2031-04-05") else {
            assert!(false, "known valid date fixture must parse");
            return;
        };
        let valid = [LifecycleSignal::Unknown {
            source_id: "lifecycle:valid",
            kind: MilestoneKind::Block,
            date: Some(valid_date),
            target: None,
        }];
        let accepted = super::build_ordered_calendar_entries(&[], &valid, &[], &[]);
        assert_eq!(accepted.as_ref().map(|result| result.dated.len()), Ok(1));
        assert_eq!(
            accepted.as_ref().map(|calendar| {
                calendar
                    .dated
                    .first()
                    .map(|entry| (entry.source_id, entry.date))
            }),
            Ok(Some(("lifecycle:valid", valid_date)))
        );
        assert_eq!(
            accepted.as_ref().map(|calendar| calendar.undated.len()),
            Ok(0)
        );
        assert_eq!(
            accepted.as_ref().map(|calendar| calendar.rejected.len()),
            Ok(0)
        );
        assert_eq!(
            parse_date("2031-02-30"),
            Err(LifecycleInputError::InvalidDate)
        );
        let malformed_date = parse_date("2031-02-30").ok();

        let later_date = parse_date("2031-04-06").ok();
        let mixed = [
            LifecycleSignal::Unknown {
                source_id: "z-earlier-date",
                kind: MilestoneKind::Block,
                date: Some(valid_date),
                target: None,
            },
            LifecycleSignal::Unknown {
                source_id: "a-later-date",
                kind: MilestoneKind::StandardSupportEnd,
                date: later_date,
                target: None,
            },
            LifecycleSignal::Unknown {
                source_id: "lifecycle:invalid-date",
                kind: MilestoneKind::StandardSupportEnd,
                date: malformed_date,
                target: None,
            },
            LifecycleSignal::Unknown {
                source_id: "lifecycle:absent-date",
                kind: MilestoneKind::ExtendedSupportEnd,
                date: None,
                target: None,
            },
        ];
        let published = super::build_ordered_calendar_entries(&[], &mixed, &[], &[]);
        assert_eq!(published.as_ref().map(|result| result.dated.len()), Ok(2));
        assert_eq!(published.as_ref().map(|result| result.undated.len()), Ok(2));
        if let Ok(calendar) = &published {
            assert_eq!(
                calendar.dated.first().map(|entry| entry.source_id),
                Some("z-earlier-date")
            );
            assert_eq!(
                calendar.dated.get(1).map(|entry| entry.source_id),
                Some("a-later-date")
            );
            assert_eq!(
                calendar.dated.first().map(|entry| entry.date),
                Some(valid_date)
            );
            assert_eq!(calendar.dated.get(1).map(|entry| entry.date), later_date);
            assert_eq!(
                calendar.undated.first().map(|entry| entry.source_id),
                Some("lifecycle:absent-date")
            );
        }

        let adverse = [
            LifecycleSignal::Unknown {
                source_id: "lifecycle:invalid-date",
                kind: MilestoneKind::StandardSupportEnd,
                date: malformed_date,
                target: None,
            },
            LifecycleSignal::Unknown {
                source_id: "lifecycle:absent-date",
                kind: MilestoneKind::ExtendedSupportEnd,
                date: None,
                target: None,
            },
        ];
        let rejected = super::build_ordered_calendar_entries(&[], &adverse, &[], &[]);
        assert_eq!(rejected.as_ref().map(|result| result.dated.len()), Ok(0));
        assert_eq!(rejected.as_ref().map(|result| result.undated.len()), Ok(2));
        if let Ok(calendar) = &rejected {
            assert_eq!(
                calendar.undated.first().map(|entry| entry.source_id),
                Some("lifecycle:absent-date")
            );
            assert_eq!(
                calendar.undated.get(1).map(|entry| entry.source_id),
                Some("lifecycle:invalid-date")
            );
        }
        kani::cover!(parse_date("2031-02-30") == Err(LifecycleInputError::InvalidDate));
        kani::cover!(
            published
                .as_ref()
                .is_ok_and(|calendar| calendar.dated.len() == 2 && calendar.undated.len() == 2)
        );
    }
}
