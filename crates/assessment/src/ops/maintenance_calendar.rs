use inventory_core::inventory::{EpochMillis, Region, ResourceKey};
use time::OffsetDateTime;

use super::calendar::{CalendarDate, MilestoneKind};
use super::certificate_expiry::{CertificateExpiry, CertificateExpiryStatus};
use super::health_change::{HealthEventCategory, HealthEventStatus, ScheduledChange};
use super::lambda_lifecycle::LambdaMilestone;
use super::rds_lifecycle::{EngineVersion, RdsMilestone};
use super::service_retirement::RetirementNotice;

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
    UnknownLifecycle(MilestoneKind),
    CertificateExpiry,
    Retirement,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum CalendarTarget<'a> {
    HealthChange {
        region: &'a Region,
        resources: &'a [ResourceKey],
    },
    LambdaRuntime(&'a super::lambda_lifecycle::RuntimeId),
    RdsEngine {
        engine: &'a super::rds_lifecycle::EngineId,
        version: EngineVersion,
    },
    Certificate(&'a str),
    Retirement {
        service: &'a super::service_retirement::ServiceId<'a>,
        feature_version: &'a super::service_retirement::FeatureVersion<'a>,
        resource: Option<&'a super::service_retirement::ResourceSelector<'a>>,
    },
    UnknownLifecycle(Option<&'a str>),
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CalendarEntry<'a> {
    pub date: CalendarDate,
    pub instant: Option<EpochMillis>,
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
    pub kind: CalendarSignalKind,
    pub source_id: &'a str,
    pub cause: UndatedCause,
    pub target: CalendarTarget<'a>,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct CalendarBuild<'a> {
    pub dated: Box<[CalendarEntry<'a>]>,
    pub undated: Box<[UndatedSignal<'a>]>,
}

pub enum LifecycleSignal<'a> {
    Lambda(&'a LambdaMilestone),
    Rds(&'a RdsMilestone),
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
    retirements: &'a [RetirementNotice<'a>],
) -> CalendarBuild<'a> {
    let mut dated: Vec<CalendarEntry<'a>> = Vec::new();
    let mut undated: Vec<UndatedSignal<'a>> = Vec::new();
    changes
        .iter()
        .for_each(|change| add_change(change, &mut dated, &mut undated));
    lifecycle
        .iter()
        .for_each(|signal| add_lifecycle(signal, &mut dated, &mut undated));
    expiries
        .iter()
        .for_each(|expiry| add_expiry(expiry, &mut dated, &mut undated));
    retirements
        .iter()
        .for_each(|notice| add_retirement(notice, &mut dated, &mut undated));
    dated.sort_by(|left, right| {
        left.date
            .cmp(&right.date)
            .then_with(|| left.source_id.cmp(&right.source_id))
    });
    undated.sort_by(|left, right| left.source_id.cmp(&right.source_id));
    CalendarBuild {
        dated: dated.into_boxed_slice(),
        undated: undated.into_boxed_slice(),
    }
}

fn add_change<'a>(
    change: &'a ScheduledChange,
    dated: &mut Vec<CalendarEntry<'a>>,
    undated: &mut Vec<UndatedSignal<'a>>,
) {
    let kind = CalendarSignalKind::HealthChange {
        category: change.category,
        status: change.status,
    };
    let target = CalendarTarget::HealthChange {
        region: &change.region,
        resources: &change.affected_resources,
    };
    let date = date_from_instant(change.start);
    if decision::publish_dated_entry(date.is_some(), true) {
        if let Some(date) = date {
            dated.push(CalendarEntry {
                date,
                instant: Some(change.start),
                kind,
                source_id: change.event_arn.as_str(),
                target,
            });
        }
    } else {
        undated.push(UndatedSignal {
            kind,
            source_id: change.event_arn.as_str(),
            cause: UndatedCause::UnrepresentableInstant,
            target,
        });
    }
}

fn add_lifecycle<'a>(
    signal: &'a LifecycleSignal<'a>,
    dated: &mut Vec<CalendarEntry<'a>>,
    undated: &mut Vec<UndatedSignal<'a>>,
) {
    match signal {
        LifecycleSignal::Lambda(milestone) => add_milestone(
            milestone.source_id.as_str(),
            CalendarSignalKind::LambdaLifecycle(milestone.kind),
            Some(milestone.date),
            CalendarTarget::LambdaRuntime(&milestone.runtime),
            dated,
            undated,
        ),
        LifecycleSignal::Rds(milestone) => add_milestone(
            milestone.source_id.as_str(),
            CalendarSignalKind::RdsLifecycle(milestone.kind),
            Some(milestone.date),
            CalendarTarget::RdsEngine {
                engine: &milestone.engine,
                version: milestone.version,
            },
            dated,
            undated,
        ),
        LifecycleSignal::Unknown {
            source_id,
            kind,
            date,
            target,
        } => add_milestone(
            source_id,
            CalendarSignalKind::UnknownLifecycle(*kind),
            *date,
            CalendarTarget::UnknownLifecycle(*target),
            dated,
            undated,
        ),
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
    if decision::publish_dated_entry(date.is_some(), true) {
        if let Some(date) = date {
            dated.push(CalendarEntry {
                date,
                instant: None,
                kind,
                source_id,
                target,
            });
        }
    } else {
        undated.push(UndatedSignal {
            kind,
            source_id,
            cause: UndatedCause::UnknownDate,
            target,
        });
    }
}

fn add_expiry<'a>(
    expiry: &'a CertificateExpiry,
    dated: &mut Vec<CalendarEntry<'a>>,
    undated: &mut Vec<UndatedSignal<'a>>,
) {
    let kind = CalendarSignalKind::CertificateExpiry;
    let target = CalendarTarget::Certificate(&expiry.certificate_id);
    let known = expiry.status == CertificateExpiryStatus::Known;
    let date = expiry.not_after.and_then(date_from_instant);
    if decision::publish_dated_entry(known && expiry.not_after.is_some(), date.is_some()) {
        if let (Some(date), Some(instant)) = (date, expiry.not_after) {
            dated.push(CalendarEntry {
                date,
                instant: Some(instant),
                kind,
                source_id: expiry.source.source_id.as_str(),
                target,
            });
        }
    } else {
        let cause = if known {
            UndatedCause::UnrepresentableInstant
        } else {
            UndatedCause::UnknownExpiry
        };
        undated.push(UndatedSignal {
            kind,
            source_id: expiry.source.source_id.as_str(),
            cause,
            target,
        });
    }
}

fn add_retirement<'a>(
    notice: &'a RetirementNotice<'a>,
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
    use super::{CalendarSignalKind, LifecycleSignal, UndatedCause, build_calendar_entries};
    use crate::ops::calendar::MilestoneKind;
    use time::{Date, Month};

    #[kani::proof]
    #[kani::unwind(8)]
    fn same_date_sources_remain_distinct_in_production_calendar() {
        let date = match Date::from_calendar_date(2031, Month::April, 5) {
            Ok(date) => date,
            Err(_) => return,
        };
        let signals = [
            LifecycleSignal::Unknown {
                source_id: "source-a",
                kind: MilestoneKind::Block,
                date: Some(date),
                target: None,
            },
            LifecycleSignal::Unknown {
                source_id: "source-b",
                kind: MilestoneKind::Block,
                date: Some(date),
                target: None,
            },
        ];

        let calendar = build_calendar_entries(&[], &signals, &[], &[]);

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
        assert!(first.source_id == "source-a");
        assert!(second.source_id == "source-b");
        kani::cover!(calendar.dated.len() == 2);
    }

    #[kani::proof]
    #[kani::unwind(8)]
    fn unknown_date_is_separate_after_a_dated_signal() {
        let date = match Date::from_calendar_date(2031, Month::April, 5) {
            Ok(date) => date,
            Err(_) => return,
        };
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

        let calendar = build_calendar_entries(&[], &signals, &[], &[]);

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
    }
}
