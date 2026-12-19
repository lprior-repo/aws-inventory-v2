use std::cmp::Ordering;

use thiserror::Error;

use inventory_core::inventory::ResourceKey;

use super::calendar::CalendarDate;
use super::maintenance_calendar::MAX_CALENDAR_ENTRIES;

#[path = "deadlines/decision.rs"]
mod decision;

pub use decision::{DeadlineBucket, DeadlineClass, SignalState, UnknownDeadlineReason};

#[cfg(kani)]
mod proofs;
#[cfg(test)]
mod tests;

pub const MAX_DEADLINE_SIGNALS: usize = MAX_CALENDAR_ENTRIES;
pub const SECONDS_PER_EPOCH_DAY: i64 = 86_400;

fn epoch_day(date: CalendarDate) -> i64 {
    date.midnight()
        .assume_utc()
        .unix_timestamp()
        .div_euclid(SECONDS_PER_EPOCH_DAY)
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct OperationalSignal<'a> {
    pub resource: ResourceKey,
    pub state: SignalState,
    pub date: Option<CalendarDate>,
    pub source: &'a str,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PendingDeadline<'a> {
    pub resource: &'a ResourceKey,
    pub signal: &'a OperationalSignal<'a>,
    pub date: CalendarDate,
    pub days_remaining: i64,
    pub bucket: DeadlineBucket,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ResolvedDeadline<'a> {
    pub resource: &'a ResourceKey,
    pub signal: &'a OperationalSignal<'a>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct UnknownDeadline<'a> {
    pub resource: &'a ResourceKey,
    pub signal: &'a OperationalSignal<'a>,
    pub reason: UnknownDeadlineReason,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct DeadlineBucketCounts {
    pub overdue: usize,
    pub due_today: usize,
    pub within_30_days: usize,
    pub days_31_to_60: usize,
    pub days_61_to_90: usize,
    pub days_91_to_180: usize,
    pub beyond_180_days: usize,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct DeadlineReport<'a> {
    pub pending: Vec<PendingDeadline<'a>>,
    pub resolved: Vec<ResolvedDeadline<'a>>,
    pub unknown: Vec<UnknownDeadline<'a>>,
    pub bucket_counts: DeadlineBucketCounts,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Error)]
pub enum DeadlineError {
    #[error("deadline signals {actual} exceed the bounded limit {limit}")]
    InputLimitExceeded { actual: usize, limit: usize },
    #[error("deadline report allocation failed")]
    Allocation,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum ClassifiedSignal {
    Pending {
        date: CalendarDate,
        days_remaining: i64,
        bucket: DeadlineBucket,
    },
    Resolved,
    Unknown(UnknownDeadlineReason),
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
struct DeadlineCounts {
    pending: usize,
    resolved: usize,
    unknown: usize,
    buckets: DeadlineBucketCounts,
}

impl DeadlineCounts {
    fn record(&mut self, classified: ClassifiedSignal) {
        match classified {
            ClassifiedSignal::Pending { bucket, .. } => {
                increment_count(&mut self.pending);
                self.buckets.record(bucket);
            }
            ClassifiedSignal::Resolved => increment_count(&mut self.resolved),
            ClassifiedSignal::Unknown(_) => increment_count(&mut self.unknown),
        }
    }
}

impl DeadlineBucketCounts {
    fn record(&mut self, bucket: DeadlineBucket) {
        let count = match bucket {
            DeadlineBucket::Overdue => &mut self.overdue,
            DeadlineBucket::DueToday => &mut self.due_today,
            DeadlineBucket::Within30Days => &mut self.within_30_days,
            DeadlineBucket::Days31To60 => &mut self.days_31_to_60,
            DeadlineBucket::Days61To90 => &mut self.days_61_to_90,
            DeadlineBucket::Days91To180 => &mut self.days_91_to_180,
            DeadlineBucket::Beyond180Days => &mut self.beyond_180_days,
        };
        increment_count(count);
    }
}

fn increment_count(count: &mut usize) {
    *count += 1;
}

fn compare_pending(left: &PendingDeadline<'_>, right: &PendingDeadline<'_>) -> Ordering {
    left.date
        .cmp(&right.date)
        .then_with(|| left.resource.cmp(right.resource))
        .then_with(|| left.signal.source.cmp(right.signal.source))
}

fn compare_resolved(left: &ResolvedDeadline<'_>, right: &ResolvedDeadline<'_>) -> Ordering {
    left.resource
        .cmp(right.resource)
        .then_with(|| left.signal.source.cmp(right.signal.source))
        .then_with(|| left.signal.date.cmp(&right.signal.date))
}

fn compare_unknown(left: &UnknownDeadline<'_>, right: &UnknownDeadline<'_>) -> Ordering {
    left.resource
        .cmp(right.resource)
        .then_with(|| left.signal.source.cmp(right.signal.source))
        .then_with(|| left.signal.state.cmp(&right.signal.state))
        .then_with(|| left.signal.date.cmp(&right.signal.date))
}

fn classify_signal(signal: &OperationalSignal<'_>, as_of_day: i64) -> ClassifiedSignal {
    let remaining = signal
        .date
        .map(|date| (date, epoch_day(date)))
        .and_then(|(date, day)| decision::days_remaining(as_of_day, day).map(|days| (date, days)));
    match decision::classify_deadline(signal.state, remaining) {
        DeadlineClass::Pending {
            date,
            days_remaining,
            bucket,
        } => ClassifiedSignal::Pending {
            date,
            days_remaining,
            bucket,
        },
        DeadlineClass::Resolved => ClassifiedSignal::Resolved,
        DeadlineClass::Unknown(reason) => ClassifiedSignal::Unknown(reason),
    }
}

fn reserve_report(
    report: &mut DeadlineReport<'_>,
    counts: DeadlineCounts,
) -> Result<(), DeadlineError> {
    report
        .pending
        .try_reserve_exact(counts.pending)
        .map_err(|_| DeadlineError::Allocation)?;
    report
        .resolved
        .try_reserve_exact(counts.resolved)
        .map_err(|_| DeadlineError::Allocation)?;
    report
        .unknown
        .try_reserve_exact(counts.unknown)
        .map_err(|_| DeadlineError::Allocation)?;
    report.bucket_counts = counts.buckets;
    Ok(())
}

pub fn assemble_deadlines<'a>(
    signals: &'a [OperationalSignal<'a>],
    as_of: CalendarDate,
) -> Result<DeadlineReport<'a>, DeadlineError> {
    if signals.len() > MAX_DEADLINE_SIGNALS {
        return Err(DeadlineError::InputLimitExceeded {
            actual: signals.len(),
            limit: MAX_DEADLINE_SIGNALS,
        });
    }

    let as_of_day = epoch_day(as_of);
    let mut counts = DeadlineCounts::default();
    for signal in signals {
        counts.record(classify_signal(signal, as_of_day));
    }

    let mut report = DeadlineReport::default();
    reserve_report(&mut report, counts)?;
    for signal in signals {
        match classify_signal(signal, as_of_day) {
            ClassifiedSignal::Pending {
                date,
                days_remaining,
                bucket,
            } => report.pending.push(PendingDeadline {
                resource: &signal.resource,
                signal,
                date,
                days_remaining,
                bucket,
            }),
            ClassifiedSignal::Resolved => report.resolved.push(ResolvedDeadline {
                resource: &signal.resource,
                signal,
            }),
            ClassifiedSignal::Unknown(reason) => report.unknown.push(UnknownDeadline {
                resource: &signal.resource,
                signal,
                reason,
            }),
        }
    }

    report.pending.sort_unstable_by(compare_pending);
    report.resolved.sort_unstable_by(compare_resolved);
    report.unknown.sort_unstable_by(compare_unknown);
    Ok(report)
}
