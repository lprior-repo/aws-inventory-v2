use std::cmp::Ordering;
use thiserror::Error;

use inventory_core::inventory::{EpochMillis, Region, ResourceKey};

use super::calendar::{CalendarDate, LifecycleInputError, MAX_SOURCE_ID_BYTES, MilestoneKind};
use super::certificate_expiry::{CertificateExpiry, CertificateExpiryValue};
use super::eks_lifecycle::{EksMilestone, EksVersion};
use super::health_change::{
    HealthEventCategory, HealthEventDelivery, HealthEventStatus, ScheduledChange,
};
use super::lambda_lifecycle::LambdaMilestone;
use super::rds_lifecycle::{EngineVersion, RdsMilestone};
use super::service_retirement::{
    RetirementInputError, RetirementNotice, RetirementNoticeRecord, admit_retirement_notice,
};

#[path = "maintenance_calendar/decision.rs"]
mod decision;
#[path = "maintenance_calendar/health_projection.rs"]
mod health_projection;
#[path = "maintenance_calendar/retirement_impact.rs"]
mod retirement_impact;
pub use retirement_impact::{
    MAX_MAINTENANCE_RETIREMENT_NOTICES, MaintenanceCalendarRetirementAssessment,
    MaintenanceCalendarRetirementError, MaintenanceRetirementAssessment,
    MaintenanceRetirementCounts, MaintenanceRetirementError, MaintenanceRetirementFinding,
    assess_maintenance_retirements, build_maintenance_calendar_with_retirement_impacts,
};

use health_projection::{date_from_instant, normalize_change, project_health_change};

pub type CalendarEntry<'a> = decision::CalendarEntry<
    CalendarDate,
    Option<EpochMillis>,
    Option<EpochMillis>,
    CalendarSignalKind,
    &'a str,
    CalendarTarget<'a>,
>;

pub type UndatedSignal<'a> = decision::UndatedSignal<
    Option<EpochMillis>,
    Option<EpochMillis>,
    CalendarSignalKind,
    &'a str,
    UndatedCause,
    CalendarTarget<'a>,
>;

type CalendarOrigin<'a> = decision::CalendarOrigin<
    Option<EpochMillis>,
    Option<EpochMillis>,
    CalendarSignalKind,
    &'a str,
    CalendarTarget<'a>,
>;

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum CalendarSignalKind {
    HealthChange {
        category: HealthEventCategory,
        status: HealthEventStatus,
        delivery: HealthEventDelivery,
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
pub enum UndatedCause {
    UnknownDate,
    UnknownExpiry,
    UnrepresentableInstant,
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

record! {
    #[derive(Clone, Debug, Default, PartialEq, Eq)]
    pub struct CalendarBuild<'a> {
        dated: Vec<CalendarEntry<'a>> => borrow &[CalendarEntry<'a>],
        undated: Vec<UndatedSignal<'a>> => borrow &[UndatedSignal<'a>],
        rejected: Vec<RejectedSignal<'a>> => borrow &[RejectedSignal<'a>],
    }
}

impl<'a> CalendarBuild<'a> {
    pub fn replace(
        &mut self,
        changes: &'a [ScheduledChange],
        lifecycle: &'a [LifecycleSignal<'a>],
        expiries: &'a [CertificateExpiry],
        retirements: &'a [RetirementNotice],
    ) -> Result<(), CalendarBuildError> {
        self.replace_with_reservations(
            changes,
            lifecycle,
            expiries,
            retirements,
            requested_reservation_count,
        )
    }

    fn replace_with_reservations(
        &mut self,
        changes: &'a [ScheduledChange],
        lifecycle: &'a [LifecycleSignal<'a>],
        expiries: &'a [CertificateExpiry],
        retirements: &'a [RetirementNotice],
        reservation_count: impl FnMut(CalendarDestination, usize) -> usize,
    ) -> Result<(), CalendarBuildError> {
        *self = build_calendar_entries_with_reservations(
            changes,
            lifecycle,
            expiries,
            retirements,
            reservation_count,
        )?;
        Ok(())
    }
}

pub const MAX_CALENDAR_ENTRIES: usize = 4096;
pub const MAX_UNKNOWN_KEY_BYTES: usize = 2 * MAX_SOURCE_ID_BYTES;
pub const MAX_RETIREMENT_KEY_BYTES: usize = MAX_CALENDAR_ENTRIES * MAX_SOURCE_ID_BYTES;
pub const MAX_HEALTH_KEY_BYTES: usize = 16 * 1024 * 1024;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Error)]
pub enum CalendarBuildError {
    #[error("calendar expansion exceeds the {limit}-entry limit")]
    EntryLimitExceeded { limit: usize },
    #[error("calendar comparison keys exceed the {limit}-byte limit")]
    ComparisonLimitExceeded { limit: usize },
    #[error("calendar allocation failed")]
    Allocation,
    #[error("calendar rows do not match the preflight counts")]
    ReplayMismatch,
}

use decision::{CalendarDestination, CalendarEntryCounts};

impl CalendarEntryCounts {
    fn record(&mut self, destination: CalendarDestination) -> Result<(), CalendarBuildError> {
        let limit = MAX_CALENDAR_ENTRIES;
        self.try_record(destination, limit)
            .then_some(())
            .ok_or(CalendarBuildError::EntryLimitExceeded { limit })
    }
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

#[derive(Debug, Clone, PartialEq, Eq, Error)]
pub enum UndatedRetirementError {
    #[error(transparent)]
    RetirementInput(#[from] RetirementInputError),
    #[error("calendar comparison keys exceed the {limit}-byte limit")]
    ComparisonLimitExceeded { limit: usize },
}

impl PartialEq<RetirementInputError> for UndatedRetirementError {
    fn eq(&self, other: &RetirementInputError) -> bool {
        matches!(self, Self::RetirementInput(error) if error == other)
    }
}

impl<'a> UndatedRetirementSignal<'a> {
    pub fn parse(
        record: &'a RetirementNoticeRecord<'a>,
    ) -> Result<Option<Self>, UndatedRetirementError> {
        checked_retirement_key_bytes(
            0,
            record.notice_id,
            record.service,
            record.feature_version,
            record.resource,
        )
        .ok_or(UndatedRetirementError::ComparisonLimitExceeded {
            limit: MAX_RETIREMENT_KEY_BYTES,
        })?;
        match admit_retirement_notice(record)? {
            Some(_) => Ok(None),
            None => Ok(Some(Self { record })),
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
) -> Result<CalendarBuild<'a>, CalendarBuildError> {
    build_calendar_entries_with_reservations(
        changes,
        lifecycle,
        expiries,
        retirements,
        requested_reservation_count,
    )
}

fn build_calendar_entries_with_reservations<'a>(
    changes: &'a [ScheduledChange],
    lifecycle: &'a [LifecycleSignal<'a>],
    expiries: &'a [CertificateExpiry],
    retirements: &'a [RetirementNotice],
    reservation_count: impl FnMut(CalendarDestination, usize) -> usize,
) -> Result<CalendarBuild<'a>, CalendarBuildError> {
    let counts = count_calendar_entries(changes, lifecycle, expiries, retirements)?;
    let rows = CalendarRows::reserve_with(counts, reservation_count)?;
    let mut calendar = fill_calendar_entries(rows, changes, lifecycle, expiries, retirements)?;
    calendar.dated.sort_unstable_by(compare_dated_entries);
    Ok(calendar)
}

fn fill_calendar_entries<'a>(
    mut rows: CalendarRows<'a>,
    changes: &'a [ScheduledChange],
    lifecycle: &'a [LifecycleSignal<'a>],
    expiries: &'a [CertificateExpiry],
    retirements: &'a [RetirementNotice],
) -> Result<CalendarBuild<'a>, CalendarBuildError> {
    changes
        .iter()
        .try_for_each(|change| add_change(change, &mut rows))?;
    lifecycle
        .iter()
        .try_for_each(|signal| add_lifecycle(signal, &mut rows))?;
    expiries
        .iter()
        .try_for_each(|expiry| add_expiry(expiry, &mut rows))?;
    retirements
        .iter()
        .try_for_each(|notice| add_retirement(notice, &mut rows))?;
    rows.finish()
}

struct CalendarRows<'a> {
    limits: CalendarEntryCounts,
    dated: Vec<CalendarEntry<'a>>,
    undated: Vec<UndatedSignal<'a>>,
    rejected: Vec<RejectedSignal<'a>>,
}

impl<'a> CalendarRows<'a> {
    #[cfg(kani)]
    fn reserve(limits: CalendarEntryCounts) -> Result<Self, CalendarBuildError> {
        Self::reserve_with(limits, requested_reservation_count)
    }

    fn reserve_with(
        limits: CalendarEntryCounts,
        mut reservation_count: impl FnMut(CalendarDestination, usize) -> usize,
    ) -> Result<Self, CalendarBuildError> {
        Ok(Self {
            dated: reserve_rows(reservation_count(CalendarDestination::Dated, limits.dated))?,
            undated: reserve_rows(reservation_count(
                CalendarDestination::Undated,
                limits.undated,
            ))?,
            rejected: reserve_rows(reservation_count(
                CalendarDestination::Rejected,
                limits.rejected,
            ))?,
            limits,
        })
    }

    fn classify_and_push(
        &mut self,
        date: Option<CalendarDate>,
        origin: CalendarOrigin<'a>,
        cause: UndatedCause,
    ) -> Result<(), CalendarBuildError> {
        decision::classify_and_append_with_budget(
            &self.limits,
            date,
            origin,
            cause,
            &mut self.dated,
            &mut self.undated,
        )
        .then_some(())
        .ok_or(CalendarBuildError::Allocation)
    }

    fn push_rejected(&mut self, signal: RejectedSignal<'a>) -> Result<(), CalendarBuildError> {
        decision::append_rejected_with_budget(&self.limits, &mut self.rejected, signal)
            .then_some(())
            .ok_or(CalendarBuildError::Allocation)
    }

    fn finish(mut self) -> Result<CalendarBuild<'a>, CalendarBuildError> {
        if !decision::fill_matches_preflight(
            &self.limits,
            self.dated.len(),
            self.undated.len(),
            self.rejected.len(),
        ) {
            return Err(CalendarBuildError::ReplayMismatch);
        }
        self.undated.sort_unstable_by(compare_undated_signals);
        self.rejected.sort_unstable_by(compare_rejected_signals);
        Ok(CalendarBuild {
            dated: self.dated,
            undated: self.undated,
            rejected: self.rejected,
        })
    }
}

fn requested_reservation_count(_: CalendarDestination, count: usize) -> usize {
    count
}

fn reserve_rows<Row>(count: usize) -> Result<Vec<Row>, CalendarBuildError> {
    let rows = crate::try_vec_exact(count, CalendarBuildError::Allocation)?;
    Ok(rows)
}

fn count_calendar_entries(
    changes: &[ScheduledChange],
    lifecycle: &[LifecycleSignal<'_>],
    expiries: &[CertificateExpiry],
    retirements: &[RetirementNotice],
) -> Result<CalendarEntryCounts, CalendarBuildError> {
    let mut counts = decision::empty_counts();
    let mut retirement_key_bytes = 0usize;
    decision::fold_health_key_bytes(&mut counts, 0, changes, preflight_health_change)?;
    for signal in lifecycle {
        count_lifecycle_entries(signal, &mut counts, &mut retirement_key_bytes)?;
    }
    for expiry in expiries {
        counts.record(date_destination(expiry_date(expiry.expiry())))?;
    }
    for notice in retirements {
        record_retirement_key_bytes(
            &mut retirement_key_bytes,
            notice.notice_id().as_str(),
            notice.service().as_str(),
            notice.feature_version().as_str(),
            notice.resource().map(|value| value.as_str()),
        )?;
        counts.record(CalendarDestination::Dated)?;
    }
    Ok(counts)
}

fn count_lifecycle_entries(
    signal: &LifecycleSignal<'_>,
    counts: &mut CalendarEntryCounts,
    retirement_key_bytes: &mut usize,
) -> Result<(), CalendarBuildError> {
    match signal {
        LifecycleSignal::Lambda(_) | LifecycleSignal::Rds(_) => {
            counts.record(CalendarDestination::Dated)
        }
        LifecycleSignal::Eks(eks_signal) => support_dates(eks_signal.milestone)
            .into_iter()
            .try_for_each(|(_, date)| counts.record(date_destination(date))),
        LifecycleSignal::UndatedRetirement(undated_retirement_signal) => {
            let record = undated_retirement_signal.record;
            record_retirement_key_bytes(
                retirement_key_bytes,
                record.notice_id,
                record.service,
                record.feature_version,
                record.resource,
            )?;
            counts.record(CalendarDestination::Undated)
        }
        LifecycleSignal::Unknown {
            source_id,
            date,
            target,
            ..
        } => {
            checked_key_bytes(0, MAX_UNKNOWN_KEY_BYTES, [Some(*source_id), *target]).ok_or(
                CalendarBuildError::ComparisonLimitExceeded {
                    limit: MAX_UNKNOWN_KEY_BYTES,
                },
            )?;
            let destination = if unknown_source_rejection(source_id).is_some() {
                CalendarDestination::Rejected
            } else {
                date_destination(*date)
            };
            counts.record(destination)
        }
    }
}

fn date_destination(date: Option<CalendarDate>) -> CalendarDestination {
    decision::for_date(&date)
}

fn checked_key_bytes<const N: usize>(
    total: usize,
    limit: usize,
    fields: [Option<&str>; N],
) -> Option<usize> {
    fields.into_iter().try_fold(total, |bytes, field| {
        decision::charge_key_bytes(bytes, field.map_or(0, str::len), limit)
    })
}

fn preflight_health_change(
    counts: &mut CalendarEntryCounts,
    used: usize,
    change: &ScheduledChange,
) -> Result<usize, CalendarBuildError> {
    counts.record(date_destination(project_health_change(change).date))?;
    checked_health_key_bytes(used, change).ok_or(CalendarBuildError::ComparisonLimitExceeded {
        limit: MAX_HEALTH_KEY_BYTES,
    })
}

fn checked_health_key_bytes(total: usize, change: &ScheduledChange) -> Option<usize> {
    let fields = [
        change.source_id(),
        change.event_arn(),
        change.region().as_str(),
    ];
    let metadata = checked_key_bytes(total, MAX_HEALTH_KEY_BYTES, fields.map(Some))?;
    change
        .affected_resources()
        .into_iter()
        .flatten()
        .try_fold(metadata, |bytes, resource| {
            let next_fields = [
                resource.account.as_str(),
                resource.region.as_str(),
                resource.kind.as_str(),
                resource.id.as_str(),
            ];
            checked_key_bytes(bytes, MAX_HEALTH_KEY_BYTES, next_fields.map(Some))
        })
}

fn checked_retirement_key_bytes(
    total: usize,
    notice_id: &str,
    service: &str,
    feature_version: &str,
    resource: Option<&str>,
) -> Option<usize> {
    checked_key_bytes(
        total,
        MAX_RETIREMENT_KEY_BYTES,
        [
            Some(notice_id),
            Some(service),
            Some(feature_version),
            resource,
        ],
    )
}

fn record_retirement_key_bytes(
    total: &mut usize,
    notice_id: &str,
    service: &str,
    feature_version: &str,
    resource: Option<&str>,
) -> Result<(), CalendarBuildError> {
    let key_bytes =
        checked_retirement_key_bytes(*total, notice_id, service, feature_version, resource).ok_or(
            CalendarBuildError::ComparisonLimitExceeded {
                limit: MAX_RETIREMENT_KEY_BYTES,
            },
        )?;
    *total = key_bytes;
    Ok(())
}

fn compare_dated_entries(left: &CalendarEntry<'_>, right: &CalendarEntry<'_>) -> Ordering {
    compare_calendar_dates(left.date, right.date)
        .then_with(|| left.instant.cmp(&right.instant))
        .then_with(|| left.source_id.cmp(right.source_id))
        .then_with(|| kind_order_key(&left.kind).cmp(&kind_order_key(&right.kind)))
        .then_with(|| compare_targets(&left.target, &right.target))
        .then_with(|| left.end_instant.cmp(&right.end_instant))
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

fn compare_calendar_dates(left: CalendarDate, right: CalendarDate) -> Ordering {
    let left_year = left.year();
    let left_ordinal = left.ordinal();
    let right_year = right.year();
    let right_ordinal = right.ordinal();
    if decision::date_precedes(left_year, left_ordinal, right_year, right_ordinal) {
        Ordering::Less
    } else if decision::date_precedes(right_year, right_ordinal, left_year, left_ordinal) {
        Ordering::Greater
    } else {
        Ordering::Equal
    }
}

fn kind_order_key(kind: &CalendarSignalKind) -> (u8, u8, u8, HealthEventDelivery) {
    let none = HealthEventDelivery::default();
    match kind {
        CalendarSignalKind::HealthChange {
            category,
            status,
            delivery,
        } => (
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
            *delivery,
        ),
        CalendarSignalKind::LambdaLifecycle(lambda_lifecycle_kind) => {
            (1, milestone_order(*lambda_lifecycle_kind), 0, none)
        }
        CalendarSignalKind::RdsLifecycle(rds_lifecycle_kind) => {
            (2, milestone_order(*rds_lifecycle_kind), 0, none)
        }
        CalendarSignalKind::EksLifecycle(eks_lifecycle_kind) => {
            (3, milestone_order(*eks_lifecycle_kind), 0, none)
        }
        CalendarSignalKind::UnknownLifecycle(unknown_lifecycle_kind) => {
            (4, milestone_order(*unknown_lifecycle_kind), 0, none)
        }
        CalendarSignalKind::CertificateExpiry => (5, 0, 0, none),
        CalendarSignalKind::Retirement => (6, 0, 0, none),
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
        (
            CalendarTarget::LambdaRuntime(lambda_runtime_left),
            CalendarTarget::LambdaRuntime(lambda_runtime_right),
        ) => lambda_runtime_left
            .as_str()
            .cmp(lambda_runtime_right.as_str()),
        (
            CalendarTarget::EksVersion(eks_version_left),
            CalendarTarget::EksVersion(eks_version_right),
        ) => eks_version_left.minor().cmp(&eks_version_right.minor()),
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
        (
            CalendarTarget::Certificate(certificate_left),
            CalendarTarget::Certificate(certificate_right),
        ) => certificate_left.cmp(certificate_right),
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
            (
                left_service.as_str(),
                left_version.as_str(),
                left_resource.map(|value| value.as_str()),
            ),
            (
                right_service.as_str(),
                right_version.as_str(),
                right_resource.map(|value| value.as_str()),
            ),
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
            (left_service, left_version, *left_resource),
            (right_service, right_version, *right_resource),
        ),
        (
            CalendarTarget::UnknownLifecycle(unknown_lifecycle_left),
            CalendarTarget::UnknownLifecycle(unknown_lifecycle_right),
        ) => unknown_lifecycle_left.cmp(unknown_lifecycle_right),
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
    (left_service, left_version, left_resource): (&str, &str, Option<&str>),
    (right_service, right_version, right_resource): (&str, &str, Option<&str>),
) -> Ordering {
    left_service
        .cmp(right_service)
        .then_with(|| left_version.cmp(right_version))
        .then_with(|| left_resource.cmp(&right_resource))
}

fn add_change<'a>(
    change: &'a ScheduledChange,
    rows: &mut CalendarRows<'a>,
) -> Result<(), CalendarBuildError> {
    let (date, origin) = normalize_change(change);
    rows.classify_and_push(date, origin, UndatedCause::UnrepresentableInstant)
}

fn add_lifecycle<'a>(
    signal: &'a LifecycleSignal<'a>,
    rows: &mut CalendarRows<'a>,
) -> Result<(), CalendarBuildError> {
    match signal {
        LifecycleSignal::Lambda(milestone) => add_milestone(
            milestone.source_id(),
            CalendarSignalKind::LambdaLifecycle(milestone.kind()),
            Some(milestone.date()),
            CalendarTarget::LambdaRuntime(milestone.runtime()),
            rows,
        ),
        LifecycleSignal::Rds(milestone) => add_milestone(
            milestone.source_id(),
            CalendarSignalKind::RdsLifecycle(milestone.kind()),
            Some(milestone.date()),
            CalendarTarget::RdsEngine {
                engine: milestone.engine(),
                version: milestone.version(),
            },
            rows,
        ),
        LifecycleSignal::Eks(eks_signal) => add_eks_lifecycle(eks_signal, rows),
        LifecycleSignal::UndatedRetirement(undated_retirement_signal) => {
            add_undated_retirement(undated_retirement_signal, rows)
        }
        LifecycleSignal::Unknown {
            source_id,
            kind,
            date,
            target,
        } => {
            let unknown_lifecycle_kind = CalendarSignalKind::UnknownLifecycle(*kind);
            let unknown_lifecycle_target = CalendarTarget::UnknownLifecycle(*target);
            let Some(cause) = unknown_source_rejection(source_id) else {
                return add_milestone(
                    source_id,
                    unknown_lifecycle_kind,
                    *date,
                    unknown_lifecycle_target,
                    rows,
                );
            };
            rows.push_rejected(RejectedSignal {
                kind: unknown_lifecycle_kind,
                source_id,
                cause,
                target: unknown_lifecycle_target,
            })
        }
    }
}

fn unknown_source_rejection(source_id: &str) -> Option<RejectedCause> {
    match source_id.len() {
        0 => Some(RejectedCause::MissingSourceId),
        1..=MAX_SOURCE_ID_BYTES => None,
        _ => Some(RejectedCause::SourceIdTooLong),
    }
}

fn add_milestone<'a>(
    source_id: &'a str,
    kind: CalendarSignalKind,
    date: Option<CalendarDate>,
    target: CalendarTarget<'a>,
    rows: &mut CalendarRows<'a>,
) -> Result<(), CalendarBuildError> {
    rows.classify_and_push(
        date,
        CalendarOrigin {
            instant: None,
            end_instant: None,
            kind,
            source_id,
            target,
        },
        UndatedCause::UnknownDate,
    )
}

fn support_dates(milestone: &EksMilestone) -> [(MilestoneKind, Option<CalendarDate>); 2] {
    [
        (
            MilestoneKind::StandardSupportEnd,
            Some(*milestone.standard_end().date()),
        ),
        (
            MilestoneKind::ExtendedSupportEnd,
            milestone.extended_end().map(|end| *end.date()),
        ),
    ]
}

fn add_eks_lifecycle<'a>(
    signal: &'a EksLifecycleSignal<'a>,
    rows: &mut CalendarRows<'a>,
) -> Result<(), CalendarBuildError> {
    let milestone = signal.milestone;
    support_dates(milestone)
        .into_iter()
        .try_for_each(|(kind, date)| {
            add_milestone(
                signal.source_id,
                CalendarSignalKind::EksLifecycle(kind),
                date,
                CalendarTarget::EksVersion(milestone.version()),
                rows,
            )
        })
}

fn add_undated_retirement<'a>(
    signal: &'a UndatedRetirementSignal<'a>,
    rows: &mut CalendarRows<'a>,
) -> Result<(), CalendarBuildError> {
    let record = signal.record;
    rows.classify_and_push(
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
    )
}

fn add_expiry<'a>(
    expiry: &'a CertificateExpiry,
    rows: &mut CalendarRows<'a>,
) -> Result<(), CalendarBuildError> {
    let value = expiry.expiry();
    let (instant, cause) = match value {
        CertificateExpiryValue::Known(instant) => {
            (Some(instant), UndatedCause::UnrepresentableInstant)
        }
        CertificateExpiryValue::Unknown => (None, UndatedCause::UnknownExpiry),
    };
    rows.classify_and_push(
        expiry_date(value),
        CalendarOrigin {
            instant,
            end_instant: None,
            kind: CalendarSignalKind::CertificateExpiry,
            source_id: expiry.source().as_str(),
            target: CalendarTarget::Certificate(expiry.certificate_id()),
        },
        cause,
    )
}

fn add_retirement<'a>(
    notice: &'a RetirementNotice,
    rows: &mut CalendarRows<'a>,
) -> Result<(), CalendarBuildError> {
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
        rows,
    )
}

fn expiry_date(value: CertificateExpiryValue) -> Option<CalendarDate> {
    match value {
        CertificateExpiryValue::Known(instant) => date_from_instant(instant),
        CertificateExpiryValue::Unknown => None,
    }
}

#[cfg(test)]
mod tests;

#[cfg(kani)]
mod verification;
