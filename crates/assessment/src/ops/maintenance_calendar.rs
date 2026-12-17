use std::cmp::Ordering;

use inventory_core::inventory::{EpochMillis, Region, ResourceKey};
use time::OffsetDateTime;

use super::calendar::{CalendarDate, LifecycleInputError, MAX_SOURCE_ID_BYTES, MilestoneKind};
use super::certificate_expiry::{CertificateExpiry, CertificateExpiryValue};
use super::eks_lifecycle::{EksMilestone, EksVersion};
use super::health_change::{HealthEventCategory, HealthEventStatus, ScheduledChange};
use super::lambda_lifecycle::LambdaMilestone;
use super::rds_lifecycle::{EngineVersion, RdsMilestone};
use super::service_retirement::{
    RetirementInputError, RetirementNotice, RetirementNoticeRecord, parse_retirement_notice,
};

#[path = "maintenance_calendar/decision.rs"]
mod decision;

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum CalendarSignalKind {
    HealthChange {
        category: HealthEventCategory,
        status: HealthEventStatus,
    },
    LambdaLifecycle(MilestoneKind),
    RdsLifecycle(MilestoneKind),
    EksLifecycle(MilestoneKind),
    UnknownLifecycle(MilestoneKind),
    CertificateExpiry,
    Retirement,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum CalendarTarget<'a> {
    HealthChange {
        event_arn: &'a str,
        region: &'a Region,
        resources: Option<&'a [ResourceKey]>,
    },
    LambdaRuntime(&'a super::lambda_lifecycle::RuntimeId),
    EksVersion(EksVersion),
    RdsEngine {
        engine: &'a super::rds_lifecycle::EngineId,
        version: &'a EngineVersion,
    },
    Certificate(&'a str),
    Retirement {
        service: &'a super::service_retirement::ServiceName,
        feature_version: &'a super::service_retirement::FeatureVersion,
        resource: Option<&'a super::service_retirement::ResourceSelector>,
    },
    UndatedRetirement {
        service: &'a str,
        feature_version: &'a str,
        resource: Option<&'a str>,
    },
    UnknownLifecycle(Option<&'a str>),
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CalendarEntry<'a> {
    pub date: CalendarDate,
    pub instant: Option<EpochMillis>,
    pub end_instant: Option<EpochMillis>,
    pub kind: CalendarSignalKind,
    pub source_id: &'a str,
    pub target: CalendarTarget<'a>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum UndatedCause {
    UnknownDate,
    UnknownExpiry,
    UnrepresentableInstant,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct UndatedSignal<'a> {
    pub instant: Option<EpochMillis>,
    pub end_instant: Option<EpochMillis>,
    pub kind: CalendarSignalKind,
    pub source_id: &'a str,
    pub cause: UndatedCause,
    pub target: CalendarTarget<'a>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum RejectedCause {
    MissingSourceId,
    SourceIdTooLong,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RejectedSignal<'a> {
    pub kind: CalendarSignalKind,
    pub source_id: &'a str,
    pub cause: RejectedCause,
    pub target: CalendarTarget<'a>,
}

fn compare_rejected_signals(left: &RejectedSignal<'_>, right: &RejectedSignal<'_>) -> Ordering {
    left.source_id
        .cmp(right.source_id)
        .then_with(|| kind_order_key(&left.kind).cmp(&kind_order_key(&right.kind)))
        .then_with(|| compare_targets(&left.target, &right.target))
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct CalendarBuild<'a> {
    pub dated: Box<[CalendarEntry<'a>]>,
    pub undated: Box<[UndatedSignal<'a>]>,
    pub rejected: Box<[RejectedSignal<'a>]>,
}

#[derive(Debug)]
pub struct EksLifecycleSignal<'a> {
    milestone: &'a EksMilestone,
    source_id: &'a str,
}

impl<'a> EksLifecycleSignal<'a> {
    pub fn new(
        milestone: &'a EksMilestone,
        source_id: &'a str,
    ) -> Result<Self, LifecycleInputError> {
        if source_id.is_empty() {
            return Err(LifecycleInputError::MissingSourceId);
        }
        if source_id.len() > MAX_SOURCE_ID_BYTES {
            return Err(LifecycleInputError::SourceIdTooLong);
        }
        Ok(Self {
            milestone,
            source_id,
        })
    }
}

#[derive(Debug)]
pub struct UndatedRetirementSignal<'a> {
    record: &'a RetirementNoticeRecord<'a>,
}

impl<'a> UndatedRetirementSignal<'a> {
    pub fn parse(
        record: &'a RetirementNoticeRecord<'a>,
    ) -> Result<Option<Self>, RetirementInputError> {
        match parse_retirement_notice(record) {
            Ok(_) => Ok(None),
            Err(RetirementInputError::MissingEffectiveDate) => Ok(Some(Self { record })),
            Err(error) => Err(error),
        }
    }
}

pub enum LifecycleSignal<'a> {
    Lambda(&'a LambdaMilestone),
    Rds(&'a RdsMilestone),
    Eks(&'a EksLifecycleSignal<'a>),
    UndatedRetirement(&'a UndatedRetirementSignal<'a>),
    Unknown {
        source_id: &'a str,
        kind: MilestoneKind,
        date: Option<CalendarDate>,
        target: Option<&'a str>,
    },
}

pub fn build_calendar_entries<'a>(
    changes: &'a [ScheduledChange],
    lifecycle: &'a [LifecycleSignal<'a>],
    expiries: &'a [CertificateExpiry],
    retirements: &'a [RetirementNotice],
) -> Result<CalendarBuild<'a>, super::calendar_order::CalendarOrderError> {
    super::calendar_order::build_ordered_calendar_entries(
        changes,
        lifecycle,
        expiries,
        retirements,
    )
}

pub(super) fn lifecycle_calendar_entry_count(
    lifecycle: &[LifecycleSignal<'_>],
) -> Option<usize> {
    lifecycle.iter().try_fold(0usize, |count, signal| {
        let expansion = match signal {
            LifecycleSignal::Eks(signal) if signal.milestone.extended_end().is_some() => 1,
            _ => 0,
        };
        count.checked_add(1)?.checked_add(expansion)
    })
}

pub(super) fn collect_calendar_entries<'a>(
    changes: &'a [ScheduledChange],
    lifecycle: &'a [LifecycleSignal<'a>],
    expiries: &'a [CertificateExpiry],
    retirements: &'a [RetirementNotice],
    output_count: usize,
) -> CalendarBuild<'a> {
    let mut dated: Vec<CalendarEntry<'a>> = Vec::with_capacity(output_count);
    let mut undated: Vec<UndatedSignal<'a>> = Vec::new();
    let mut rejected: Vec<RejectedSignal<'a>> = Vec::new();
    changes.iter().for_each(|change| {
        add_change(change, &mut dated, &mut undated);
    });
    lifecycle.iter().for_each(|signal| {
        add_lifecycle(signal, &mut dated, &mut undated, &mut rejected);
    });
    expiries.iter().for_each(|expiry| {
        add_expiry(expiry, &mut dated, &mut undated);
    });
    retirements.iter().for_each(|notice| {
        add_retirement(notice, &mut dated, &mut undated);
    });
    undated.sort_unstable_by(compare_undated_signals);
    rejected.sort_unstable_by(compare_rejected_signals);
    CalendarBuild {
        dated: dated.into_boxed_slice(),
        undated: undated.into_boxed_slice(),
        rejected: rejected.into_boxed_slice(),
    }
}

fn compare_undated_signals(left: &UndatedSignal<'_>, right: &UndatedSignal<'_>) -> Ordering {
    left.source_id
        .cmp(right.source_id)
        .then_with(|| kind_order_key(&left.kind).cmp(&kind_order_key(&right.kind)))
        .then_with(|| cause_order(&left.cause).cmp(&cause_order(&right.cause)))
        .then_with(|| compare_targets(&left.target, &right.target))
        .then_with(|| left.instant.cmp(&right.instant))
        .then_with(|| left.end_instant.cmp(&right.end_instant))
}

fn kind_order_key(kind: &CalendarSignalKind) -> (u8, u8, u8) {
    match kind {
        CalendarSignalKind::HealthChange { category, status } => (
            0,
            match category {
                HealthEventCategory::ScheduledChange => 0,
                HealthEventCategory::Other => 1,
            },
            match status {
                HealthEventStatus::Scheduled => 0,
                HealthEventStatus::Upcoming => 1,
                HealthEventStatus::Ongoing => 2,
                HealthEventStatus::Completed => 3,
                HealthEventStatus::Unknown => 4,
            },
        ),
        CalendarSignalKind::LambdaLifecycle(kind) => (1, milestone_order(*kind), 0),
        CalendarSignalKind::RdsLifecycle(kind) => (2, milestone_order(*kind), 0),
        CalendarSignalKind::EksLifecycle(kind) => (3, milestone_order(*kind), 0),
        CalendarSignalKind::UnknownLifecycle(kind) => (4, milestone_order(*kind), 0),
        CalendarSignalKind::CertificateExpiry => (5, 0, 0),
        CalendarSignalKind::Retirement => (6, 0, 0),
    }
}

fn milestone_order(kind: MilestoneKind) -> u8 {
    match kind {
        MilestoneKind::Deprecation => 0,
        MilestoneKind::Block => 1,
        MilestoneKind::StandardSupportEnd => 2,
        MilestoneKind::ExtendedSupportEnd => 3,
    }
}

fn cause_order(cause: &UndatedCause) -> u8 {
    match cause {
        UndatedCause::UnknownDate => 0,
        UndatedCause::UnknownExpiry => 1,
        UndatedCause::UnrepresentableInstant => 2,
    }
}

fn target_order(target: &CalendarTarget<'_>) -> u8 {
    match target {
        CalendarTarget::HealthChange { .. } => 0,
        CalendarTarget::LambdaRuntime(_) => 1,
        CalendarTarget::EksVersion(_) => 2,
        CalendarTarget::RdsEngine { .. } => 3,
        CalendarTarget::Certificate(_) => 4,
        CalendarTarget::Retirement { .. } => 5,
        CalendarTarget::UndatedRetirement { .. } => 6,
        CalendarTarget::UnknownLifecycle(_) => 7,
    }
}

fn compare_targets(left: &CalendarTarget<'_>, right: &CalendarTarget<'_>) -> Ordering {
    match (left, right) {
        (
            CalendarTarget::HealthChange {
                event_arn: left_arn,
                region: left_region,
                resources: left_resources,
            },
            CalendarTarget::HealthChange {
                event_arn: right_arn,
                region: right_region,
                resources: right_resources,
            },
        ) => left_arn.cmp(right_arn).then_with(|| {
            compare_health_targets(left_region, left_resources, right_region, right_resources)
        }),
        (CalendarTarget::LambdaRuntime(left), CalendarTarget::LambdaRuntime(right)) => {
            left.as_str().cmp(right.as_str())
        }
        (CalendarTarget::EksVersion(left), CalendarTarget::EksVersion(right)) => {
            left.minor().cmp(&right.minor())
        }
        (
            CalendarTarget::RdsEngine {
                engine: left_engine,
                version: left_version,
            },
            CalendarTarget::RdsEngine {
                engine: right_engine,
                version: right_version,
            },
        ) => compare_rds_targets(left_engine, left_version, right_engine, right_version),
        (CalendarTarget::Certificate(left), CalendarTarget::Certificate(right)) => left.cmp(right),
        (
            CalendarTarget::Retirement {
                service: left_service,
                feature_version: left_version,
                resource: left_resource,
            },
            CalendarTarget::Retirement {
                service: right_service,
                feature_version: right_version,
                resource: right_resource,
            },
        ) => compare_retirement_targets(
            left_service.as_str(),
            left_version.as_str(),
            left_resource.map(|value| value.as_str()),
            right_service.as_str(),
            right_version.as_str(),
            right_resource.map(|value| value.as_str()),
        ),
        (
            CalendarTarget::UndatedRetirement {
                service: left_service,
                feature_version: left_version,
                resource: left_resource,
            },
            CalendarTarget::UndatedRetirement {
                service: right_service,
                feature_version: right_version,
                resource: right_resource,
            },
        ) => compare_retirement_targets(
            left_service,
            left_version,
            *left_resource,
            right_service,
            right_version,
            *right_resource,
        ),
        (CalendarTarget::UnknownLifecycle(left), CalendarTarget::UnknownLifecycle(right)) => {
            left.cmp(right)
        }
        _ => target_order(left).cmp(&target_order(right)),
    }
}

fn compare_health_targets(
    left_region: &Region,
    left_resources: &Option<&[ResourceKey]>,
    right_region: &Region,
    right_resources: &Option<&[ResourceKey]>,
) -> Ordering {
    left_region
        .cmp(right_region)
        .then_with(|| left_resources.cmp(right_resources))
}

fn compare_rds_targets(
    left_engine: &super::rds_lifecycle::EngineId,
    left_version: &super::rds_lifecycle::EngineVersion,
    right_engine: &super::rds_lifecycle::EngineId,
    right_version: &super::rds_lifecycle::EngineVersion,
) -> Ordering {
    left_engine
        .as_str()
        .cmp(right_engine.as_str())
        .then_with(|| left_version.cmp(right_version))
}

fn compare_retirement_targets(
    left_service: &str,
    left_version: &str,
    left_resource: Option<&str>,
    right_service: &str,
    right_version: &str,
    right_resource: Option<&str>,
) -> Ordering {
    left_service
        .cmp(right_service)
        .then_with(|| left_version.cmp(right_version))
        .then_with(|| left_resource.cmp(&right_resource))
}

struct CalendarOrigin<'a> {
    instant: Option<EpochMillis>,
    end_instant: Option<EpochMillis>,
    kind: CalendarSignalKind,
    source_id: &'a str,
    target: CalendarTarget<'a>,
}

fn classify_and_push<'a>(
    date: Option<CalendarDate>,
    origin: CalendarOrigin<'a>,
    cause: UndatedCause,
    dated: &mut Vec<CalendarEntry<'a>>,
    undated: &mut Vec<UndatedSignal<'a>>,
) {
    match decision::classify(date, origin, cause) {
        decision::CalendarClassification::Dated(date, origin) => dated.push(CalendarEntry {
            date,
            instant: origin.instant,
            end_instant: origin.end_instant,
            kind: origin.kind,
            source_id: origin.source_id,
            target: origin.target,
        }),
        decision::CalendarClassification::Undated(origin, cause) => {
            undated.push(UndatedSignal {
                instant: origin.instant,
                end_instant: origin.end_instant,
                kind: origin.kind,
                source_id: origin.source_id,
                cause,
                target: origin.target,
            });
        }
    }
}

fn add_change<'a>(
    change: &'a ScheduledChange,
    dated: &mut Vec<CalendarEntry<'a>>,
    undated: &mut Vec<UndatedSignal<'a>>,
) {
    let origin = CalendarOrigin {
        instant: Some(change.start()),
        end_instant: change.end(),
        kind: CalendarSignalKind::HealthChange {
            category: change.category(),
            status: change.status(),
        },
        source_id: change.source_id(),
        target: CalendarTarget::HealthChange {
            event_arn: change.event_arn(),
            region: change.region(),
            resources: change.affected_resources(),
        },
    };
    classify_and_push(
        date_from_instant(change.start()),
        origin,
        UndatedCause::UnrepresentableInstant,
        dated,
        undated,
    );
}

fn add_lifecycle<'a>(
    signal: &'a LifecycleSignal<'a>,
    dated: &mut Vec<CalendarEntry<'a>>,
    undated: &mut Vec<UndatedSignal<'a>>,
    rejected: &mut Vec<RejectedSignal<'a>>,
) {
    match signal {
        LifecycleSignal::Lambda(milestone) => add_milestone(
            milestone.source_id(),
            CalendarSignalKind::LambdaLifecycle(milestone.kind()),
            Some(milestone.date()),
            CalendarTarget::LambdaRuntime(milestone.runtime()),
            dated,
            undated,
        ),
        LifecycleSignal::Rds(milestone) => add_milestone(
            milestone.source_id(),
            CalendarSignalKind::RdsLifecycle(milestone.kind()),
            Some(milestone.date()),
            CalendarTarget::RdsEngine {
                engine: milestone.engine(),
                version: milestone.version(),
            },
            dated,
            undated,
        ),
        LifecycleSignal::Eks(signal) => add_eks_lifecycle(signal, dated, undated),
        LifecycleSignal::UndatedRetirement(signal) => {
            add_undated_retirement(signal, dated, undated)
        }
        LifecycleSignal::Unknown {
            source_id,
            kind,
            date,
            target,
        } => {
            let kind = CalendarSignalKind::UnknownLifecycle(*kind);
            let target = CalendarTarget::UnknownLifecycle(*target);
            let cause = if source_id.is_empty() {
                RejectedCause::MissingSourceId
            } else if source_id.len() > MAX_SOURCE_ID_BYTES {
                RejectedCause::SourceIdTooLong
            } else {
                return add_milestone(source_id, kind, *date, target, dated, undated);
            };
            rejected.push(RejectedSignal {
                kind,
                source_id,
                cause,
                target,
            });
        }
    }
}

fn add_milestone<'a>(
    source_id: &'a str,
    kind: CalendarSignalKind,
    date: Option<CalendarDate>,
    target: CalendarTarget<'a>,
    dated: &mut Vec<CalendarEntry<'a>>,
    undated: &mut Vec<UndatedSignal<'a>>,
) {
    classify_and_push(
        date,
        CalendarOrigin {
            instant: None,
            end_instant: None,
            kind,
            source_id,
            target,
        },
        UndatedCause::UnknownDate,
        dated,
        undated,
    );
}

fn add_eks_lifecycle<'a>(
    signal: &'a EksLifecycleSignal<'a>,
    dated: &mut Vec<CalendarEntry<'a>>,
    undated: &mut Vec<UndatedSignal<'a>>,
) {
    let milestone = signal.milestone;
    for (kind, date) in [
        (
            MilestoneKind::StandardSupportEnd,
            Some(*milestone.standard_end().date()),
        ),
        (
            MilestoneKind::ExtendedSupportEnd,
            milestone.extended_end().map(|end| *end.date()),
        ),
    ] {
        add_milestone(
            signal.source_id,
            CalendarSignalKind::EksLifecycle(kind),
            date,
            CalendarTarget::EksVersion(milestone.version()),
            dated,
            undated,
        );
    }
}

fn add_undated_retirement<'a>(
    signal: &'a UndatedRetirementSignal<'a>,
    dated: &mut Vec<CalendarEntry<'a>>,
    undated: &mut Vec<UndatedSignal<'a>>,
) {
    let record = signal.record;
    classify_and_push(
        None,
        CalendarOrigin {
            instant: None,
            end_instant: None,
            kind: CalendarSignalKind::Retirement,
            source_id: record.notice_id,
            target: CalendarTarget::UndatedRetirement {
                service: record.service,
                feature_version: record.feature_version,
                resource: record.resource,
            },
        },
        UndatedCause::UnknownDate,
        dated,
        undated,
    );
}

fn add_expiry<'a>(
    expiry: &'a CertificateExpiry,
    dated: &mut Vec<CalendarEntry<'a>>,
    undated: &mut Vec<UndatedSignal<'a>>,
) {
    let (date, instant, cause) = match expiry.expiry() {
        CertificateExpiryValue::Known(instant) => (
            date_from_instant(instant),
            Some(instant),
            UndatedCause::UnrepresentableInstant,
        ),
        CertificateExpiryValue::Unknown => (None, None, UndatedCause::UnknownExpiry),
    };
    classify_and_push(
        date,
        CalendarOrigin {
            instant,
            end_instant: None,
            kind: CalendarSignalKind::CertificateExpiry,
            source_id: expiry.source().as_str(),
            target: CalendarTarget::Certificate(expiry.certificate_id()),
        },
        cause,
        dated,
        undated,
    );
}

fn add_retirement<'a>(
    notice: &'a RetirementNotice,
    dated: &mut Vec<CalendarEntry<'a>>,
    undated: &mut Vec<UndatedSignal<'a>>,
) {
    let kind = CalendarSignalKind::Retirement;
    let target = CalendarTarget::Retirement {
        service: notice.service(),
        feature_version: notice.feature_version(),
        resource: notice.resource(),
    };
    add_milestone(
        notice.notice_id().as_str(),
        kind,
        Some(*notice.effective()),
        target,
        dated,
        undated,
    );
}

fn date_from_instant(instant: EpochMillis) -> Option<CalendarDate> {
    OffsetDateTime::from_unix_timestamp(instant.value().div_euclid(1_000))
        .ok()
        .map(|value| value.date())
}
#[cfg(kani)]
mod verification {
    use super::{
        CalendarSignalKind, LifecycleSignal, RejectedCause, UndatedCause, build_calendar_entries,
    };
    use crate::ops::calendar::{MilestoneKind, parse_date};
    use crate::ops::certificate_expiry::{
        CertificateExpiry, CertificateExpirySource, CertificateExpiryValue,
    };
    use crate::ops::health_change::{HealthEventStatus, ScheduledChange};
    use inventory_core::inventory::{EpochMillis, Region};
    use time::{Date, Month};

    #[kani::proof]
    #[kani::unwind(8)]
    fn same_date_sources_remain_distinct_in_production_calendar() {
        let date =
            Date::from_calendar_date(2031, Month::April, 5).expect("concrete Kani fixture date");
        let source_choice_a: u8 = kani::any();
        let source_choice_b: u8 = kani::any();
        let source_a = if source_choice_a & 1 == 0 {
            "source-a"
        } else {
            "source-c"
        };
        let source_b = if source_choice_b & 1 == 0 {
            "source-b"
        } else {
            "source-d"
        };
        let signals = [
            LifecycleSignal::Unknown {
                source_id: source_a,
                kind: MilestoneKind::Block,
                date: Some(date),
                target: None,
            },
            LifecycleSignal::Unknown {
                source_id: source_b,
                kind: MilestoneKind::Block,
                date: Some(date),
                target: None,
            },
        ];

        let Ok(calendar) = build_calendar_entries(&[], &signals, &[], &[]) else {
            assert!(false, "bounded valid calendar input must succeed");
            return;
        };

        assert!(calendar.dated.len() == 2);
        let mut dated = calendar.dated.iter();
        let first = match dated.next() {
            Some(entry) => entry,
            None => return,
        };
        let second = match dated.next() {
            Some(entry) => entry,
            None => return,
        };
        assert!(first.date == date);
        assert!(second.date == date);
        if source_a < source_b {
            assert!(first.source_id == source_a);
            assert!(second.source_id == source_b);
        } else {
            assert!(first.source_id == source_b);
            assert!(second.source_id == source_a);
        }
        kani::cover!(calendar.dated.len() == 2);
    }

    #[kani::proof]
    #[kani::unwind(8)]
    fn adjacent_dates_are_sorted_in_production_calendar() {
        let adjacent_choice: bool = kani::any();
        let (first_date, second_date) = if adjacent_choice {
            (
                Date::from_calendar_date(2031, Month::April, 5).expect("concrete Kani first date"),
                Date::from_calendar_date(2031, Month::April, 6)
                    .expect("concrete Kani adjacent date"),
            )
        } else {
            (
                Date::from_calendar_date(2031, Month::April, 30)
                    .expect("concrete Kani month-end date"),
                Date::from_calendar_date(2031, Month::May, 1)
                    .expect("concrete Kani next-month date"),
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

        let Ok(calendar) = build_calendar_entries(&[], &signals, &[], &[]) else {
            assert!(false, "bounded valid calendar input must succeed");
            return;
        };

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
    #[kani::unwind(8)]
    fn same_day_entries_sort_by_instant_then_source_identity() {
        let start = 1_933_156_800_000;
        let region = Region::parse("us-east-1").expect("fixed region must be valid");
        let make_change = |source_id: &str, millis| {
            ScheduledChange::new(
                String::from("arn:test:calendar-order"),
                String::from(source_id),
                HealthEventStatus::Scheduled,
                None,
                region.clone(),
                EpochMillis::new(millis).expect("fixed instant must be valid"),
                None,
            )
            .expect("fixed scheduled change must be valid")
        };
        let changes = [
            make_change("source-b", start + 1_000),
            make_change("source-z", start),
            make_change("source-a", start + 1_000),
        ];

        let Ok(calendar) = build_calendar_entries(&changes, &[], &[], &[]) else {
            assert!(false, "bounded valid calendar input must succeed");
            return;
        };

        assert!(calendar.dated.len() == 3);
        assert!(calendar.dated[0].source_id == "source-z");
        assert!(calendar.dated[0].instant == Some(EpochMillis::new(start).expect("valid start")));
        assert!(calendar.dated[1].source_id == "source-a");
        assert!(calendar.dated[1].instant == Some(EpochMillis::new(start + 1_000).expect("valid tie")));
        assert!(calendar.dated[2].source_id == "source-b");
        assert!(calendar.dated[2].instant == Some(EpochMillis::new(start + 1_000).expect("valid tie")));
    }

    #[kani::proof]
    #[kani::unwind(8)]
    fn invalid_source_after_valid_build_is_rejected_without_stale_entries() {
        let date =
            Date::from_calendar_date(2031, Month::April, 5).expect("concrete Kani fixture date");
        let valid = [LifecycleSignal::Unknown {
            source_id: "valid-source",
            kind: MilestoneKind::Block,
            date: Some(date),
            target: Some("runtime.valid"),
        }];
        let Ok(successful) = build_calendar_entries(&[], &valid, &[], &[]) else {
            assert!(false, "bounded valid calendar input must succeed");
            return;
        };
        assert!(successful.dated.len() == 1);
        assert!(successful.dated[0].source_id == "valid-source");
        assert!(successful.undated.is_empty());
        assert!(successful.rejected.is_empty());

        let invalid = [LifecycleSignal::Unknown {
            source_id: "",
            kind: MilestoneKind::Block,
            date: Some(date),
            target: Some("runtime.valid"),
        }];
        let Ok(adverse) = build_calendar_entries(&[], &invalid, &[], &[]) else {
            assert!(false, "bounded invalid-source input must be collected");
            return;
        };
        assert!(adverse.dated.is_empty());
        assert!(adverse.undated.is_empty());
        assert!(adverse.rejected.len() == 1);
        let rejected = match adverse.rejected.iter().next() {
            Some(signal) => signal,
            None => return,
        };
        assert!(rejected.source_id.is_empty());
        assert!(rejected.cause == RejectedCause::MissingSourceId);
        kani::cover!(adverse.rejected.len() == 1);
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
                kind: MilestoneKind::Block,
                date: Some(date),
                target: Some(second_target),
            },
        ];

        let Ok(calendar) = build_calendar_entries(&[], &signals, &[], &[]) else {
            assert!(false, "bounded valid calendar input must succeed");
            return;
        };

        assert!(calendar.dated.len() == 2);
        assert!(calendar.dated[0].date == date);
        assert!(calendar.dated[1].date == date);
        assert!(calendar.dated[0].source_id == source);
        assert!(calendar.dated[1].source_id == source);
        assert!(calendar.dated[0].target != calendar.dated[1].target);
        kani::cover!(calendar.dated.len() == 2);
        kani::cover!(source_kind);
        kani::cover!(!source_kind);
        kani::cover!(target_kind);
        kani::cover!(!target_kind);
    }

    #[kani::proof]
    #[kani::unwind(8)]
    fn invalid_instant_is_undated_after_dated_calendar_build() {
        let region = Region::parse("us-east-1").expect("concrete Kani region");
        let valid_start =
            EpochMillis::new(1_933_156_800_125).expect("concrete Kani representable instant");
        let valid_end =
            EpochMillis::new(1_933_160_400_125).expect("concrete Kani representable end instant");
        let invalid_start = EpochMillis::new(i64::MAX).expect("maximum nonnegative epoch millis");
        let invalid_end = EpochMillis::new(i64::MAX).expect("maximum nonnegative epoch millis");
        let changes = [
            ScheduledChange::new(
                String::from("arn:health:dated"),
                String::from("health:dated"),
                HealthEventStatus::Scheduled,
                Some(Vec::new()),
                region,
                valid_start,
                Some(valid_end),
            )
            .expect("valid health change"),
            ScheduledChange::new(
                String::from("arn:health:unrepresentable"),
                String::from("health:unrepresentable"),
                HealthEventStatus::Scheduled,
                Some(Vec::new()),
                Region::Global,
                invalid_start,
                Some(invalid_end),
            )
            .expect("valid health change"),
        ];

        let Ok(calendar) = build_calendar_entries(&changes, &[], &[], &[]) else {
            assert!(false, "bounded valid calendar input must succeed");
            return;
        };

        assert!(calendar.dated.len() == 1);
        assert!(calendar.undated.len() == 1);
        assert!(calendar.rejected.is_empty());
        assert!(calendar.dated[0].source_id == "health:dated");
        assert!(calendar.dated[0].instant == Some(valid_start));
        assert!(calendar.dated[0].end_instant == Some(valid_end));
        assert!(calendar.undated[0].source_id == "health:unrepresentable");
        assert!(calendar.undated[0].cause == UndatedCause::UnrepresentableInstant);
        kani::cover!(calendar.dated.len() == 1 && calendar.undated.len() == 1);
    }

    #[kani::proof]
    #[kani::unwind(8)]
    fn unrepresentable_expiry_is_undated_after_representable_success() {
        let supported_date =
            Date::from_calendar_date(2031, Month::April, 5).expect("concrete Kani expiry date");
        let supported_instant =
            EpochMillis::new(1_933_156_800_125).expect("concrete Kani representable instant");
        let outside_instant = EpochMillis::new(i64::MAX).expect("maximum nonnegative epoch millis");
        let expiries = [
            CertificateExpiry::new(
                String::from("known"),
                CertificateExpiryValue::Known(supported_instant),
                CertificateExpirySource::new(String::from("expiry:known")).expect("valid source"),
            )
            .expect("valid expiry"),
            CertificateExpiry::new(
                String::from("outside"),
                CertificateExpiryValue::Known(outside_instant),
                CertificateExpirySource::new(String::from("expiry:outside")).expect("valid source"),
            )
            .expect("valid expiry"),
        ];

        let calendar = build_calendar_entries(&[], &[], &expiries, &[]);

        assert!(calendar.dated.len() == 1);
        assert!(calendar.undated.len() == 1);
        assert!(calendar.rejected.is_empty());
        assert!(calendar.dated[0].source_id == "expiry:known");
        assert!(calendar.dated[0].date == supported_date);
        assert!(calendar.undated[0].source_id == "expiry:outside");
        assert!(calendar.undated[0].cause == UndatedCause::UnrepresentableInstant);
        kani::cover!(calendar.dated.len() == 1 && calendar.undated.len() == 1);
    }

    #[kani::proof]
    #[kani::unwind(8)]
    fn unknown_date_is_separate_after_a_dated_signal() {
        let date =
            Date::from_calendar_date(2031, Month::April, 5).expect("concrete Kani fixture date");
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

        let Ok(calendar) = build_calendar_entries(&[], &signals, &[], &[]) else {
            assert!(false, "bounded valid calendar input must succeed");
            return;
        };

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
        kani::cover!(calendar.dated.len() == 1 && calendar.undated.len() == 1);
        let invalid = parse_date("2031-02-30").ok();
        let adverse = [
            LifecycleSignal::Unknown {
                source_id: "absent",
                kind: MilestoneKind::Block,
                date: None,
                target: None,
            },
            LifecycleSignal::Unknown {
                source_id: "invalid",
                kind: MilestoneKind::Block,
                date: invalid,
                target: None,
            },
        ];
        let Ok(rejected) = build_calendar_entries(&[], &adverse, &[], &[]) else {
            assert!(false, "bounded adverse input must be collected");
            return;
        };
        assert!(rejected.dated.is_empty());
        assert!(rejected.undated.len() == 2);
        assert!(rejected.rejected.is_empty());
        assert!(rejected.undated[0].source_id == "absent");
        assert!(rejected.undated[0].cause == UndatedCause::UnknownDate);
        assert!(rejected.undated[1].source_id == "invalid");
        assert!(rejected.undated[1].cause == UndatedCause::UnknownDate);
        kani::cover!(calendar.dated.len() == 1 && rejected.dated.is_empty());
        kani::cover!(rejected.undated.len() == 2);
    }
}
