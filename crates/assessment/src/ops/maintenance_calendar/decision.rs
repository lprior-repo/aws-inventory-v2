#[cfg(flux)]
extern crate flux_alloc;
#[cfg(flux)]
extern crate flux_core;
#[cfg(inventory_verus)]
use vstd::prelude::*;

#[derive(Clone, Debug, PartialEq, Eq)]
#[cfg_attr(inventory_verus, verus_verify)]
pub struct CalendarEntry<Date, Instant, EndInstant, Kind, SourceId, Target> {
    pub date: Date,
    pub instant: Instant,
    pub end_instant: EndInstant,
    pub kind: Kind,
    pub source_id: SourceId,
    pub target: Target,
}

#[derive(Clone, Debug, PartialEq, Eq)]
#[cfg_attr(inventory_verus, verus_verify)]
pub struct UndatedSignal<Instant, EndInstant, Kind, SourceId, Cause, Target> {
    pub instant: Instant,
    pub end_instant: EndInstant,
    pub kind: Kind,
    pub source_id: SourceId,
    pub cause: Cause,
    pub target: Target,
}

#[cfg_attr(inventory_verus, verus_verify)]
pub struct CalendarOrigin<Instant, EndInstant, Kind, SourceId, Target> {
    pub instant: Instant,
    pub end_instant: EndInstant,
    pub kind: Kind,
    pub source_id: SourceId,
    pub target: Target,
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(flux, flux::refined_by(is_dated: bool))]
pub enum CalendarClassification<Date, Origin, Cause> {
    #[cfg_attr(
        flux,
        flux::variant((Date, Origin) -> CalendarClassification<Date, Origin, Cause>[true])
    )]
    Dated(Date, Origin),
    #[cfg_attr(
        flux,
        flux::variant((Origin, Cause) -> CalendarClassification<Date, Origin, Cause>[false])
    )]
    Undated(Origin, Cause),
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(
    flux,
    flux::sig(
        fn<Date, Origin, Cause>(
            date: Option<Date>[@has_date],
            origin: Origin,
            cause: Cause
        ) -> CalendarClassification<Date, Origin, Cause>[has_date]
    )
)]
#[cfg_attr(
    inventory_verus,
    verus_spec(result => ensures
        match date {
            Some(expected_date) => match result {
                CalendarClassification::Dated(actual_date, actual_origin) =>
                    actual_date == expected_date && actual_origin == origin,
                CalendarClassification::Undated(_, _) => false,
            },
            None => match result {
                CalendarClassification::Dated(_, _) => false,
                CalendarClassification::Undated(actual_origin, actual_cause) =>
                    actual_origin == origin && actual_cause == cause,
            },
        }
    )
)]
pub fn classify<Date, Origin, Cause>(
    date: Option<Date>,
    origin: Origin,
    cause: Cause,
) -> CalendarClassification<Date, Origin, Cause> {
    match date {
        Some(present_date) => CalendarClassification::Dated(present_date, origin),
        None => CalendarClassification::Undated(origin, cause),
    }
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(
    flux,
    flux::sig(
        fn(left_year: i32, left_ordinal: u16, right_year: i32, right_ordinal: u16) -> bool[
            left_year < right_year
                || (left_year == right_year && left_ordinal < right_ordinal)
        ]
    )
)]
#[cfg_attr(
    inventory_verus,
    verus_spec(admitted => ensures
        admitted == (
            left_year < right_year
            || (left_year == right_year && left_ordinal < right_ordinal)
        ),
    )
)]
pub const fn date_precedes(
    left_year: i32,
    left_ordinal: u16,
    right_year: i32,
    right_ordinal: u16,
) -> bool {
    left_year < right_year || (left_year == right_year && left_ordinal < right_ordinal)
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(flux, flux::sig(fn(used: usize, limit: usize) -> bool[used < limit]))]
#[cfg_attr(inventory_verus, verus_spec(admitted => ensures admitted == (used < limit),))]
pub const fn entry_budget_allows(used: usize, limit: usize) -> bool {
    used < limit
}

#[derive(Clone, Copy)]
#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(flux, flux::refined_by(bucket: int))]
pub enum CalendarDestination {
    #[cfg_attr(flux, flux::variant(CalendarDestination[0]))]
    Dated,
    #[cfg_attr(flux, flux::variant(CalendarDestination[1]))]
    Undated,
    #[cfg_attr(flux, flux::variant(CalendarDestination[2]))]
    Rejected,
}

#[cfg(inventory_verus)]
verus! {
    pub open spec fn destination_for_date<Date>(date: Option<Date>) -> CalendarDestination {
        if date.is_some() { CalendarDestination::Dated } else { CalendarDestination::Undated }
    }
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(flux, flux::sig(fn(date: &Option<Date>[@present]) -> bool[present]))]
#[cfg_attr(inventory_verus, verus_spec(present => ensures present == date.is_some()))]
fn has_date<Date>(date: &Option<Date>) -> bool {
    date.is_some()
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(flux, flux::sig(fn(date: &Option<Date>[@present])
        -> CalendarDestination[if present { 0 } else { 1 }]))]
#[cfg_attr(inventory_verus, verus_spec(destination => ensures
        destination == destination_for_date(*date),
    ))]
pub fn for_date<Date>(date: &Option<Date>) -> CalendarDestination {
    if has_date(date) {
        CalendarDestination::Dated
    } else {
        CalendarDestination::Undated
    }
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(flux, flux::refined_by(total: int, dated: int, undated: int, rejected: int))]
pub struct CalendarEntryCounts {
    #[cfg_attr(flux, flux::field(usize[total]))]
    pub total: usize,
    #[cfg_attr(flux, flux::field(usize[dated]))]
    pub dated: usize,
    #[cfg_attr(flux, flux::field(usize[undated]))]
    pub undated: usize,
    #[cfg_attr(flux, flux::field(usize[rejected]))]
    pub rejected: usize,
}

#[cfg(inventory_verus)]
verus! {
    pub open spec fn counts_conserve(counts: CalendarEntryCounts) -> bool {
        counts.total as int == counts.dated as int + counts.undated as int + counts.rejected as int
    }

    pub open spec fn count_after(used: usize, increment: bool) -> int {
        if increment && used < usize::MAX { used as int + 1 } else { used as int }
    }

    pub open spec fn bucket_size(
        destination: CalendarDestination, dated: usize, undated: usize, rejected: usize,
    ) -> int {
        match destination {
            CalendarDestination::Dated => dated as int,
            CalendarDestination::Undated => undated as int,
            CalendarDestination::Rejected => rejected as int,
        }
    }

    pub open spec fn planned_bucket(
        counts: CalendarEntryCounts, destination: CalendarDestination,
    ) -> int {
        bucket_size(destination, counts.dated, counts.undated, counts.rejected)
    }
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(flux, flux::sig(fn() -> CalendarEntryCounts[0, 0, 0, 0]))]
#[cfg_attr(inventory_verus, verus_spec(counts => ensures
        counts.total == 0, counts.dated == 0, counts.undated == 0, counts.rejected == 0,
        counts_conserve(counts),
    ))]
pub const fn empty_counts() -> CalendarEntryCounts {
    CalendarEntryCounts {
        total: 0,
        dated: 0,
        undated: 0,
        rejected: 0,
    }
}

impl CalendarEntryCounts {
    #[cfg_attr(inventory_verus, verus_verify)]
    #[cfg_attr(flux, flux::opts(check_overflow = "strict"))]
    #[cfg_attr(flux, flux::sig(fn(
        counts: &strg CalendarEntryCounts[@total, @dated, @undated, @rejected],
        destination: CalendarDestination[@bucket],
        limit: usize
    ) -> bool[total < limit] ensures counts: CalendarEntryCounts[
        if total < limit { total + 1 } else { total },
        if total < limit && bucket == 0 && dated < usize::MAX { dated + 1 } else { dated },
        if total < limit && bucket == 1 && undated < usize::MAX { undated + 1 } else { undated },
        if total < limit && bucket == 2 && rejected < usize::MAX { rejected + 1 } else { rejected }
    ]))]
    #[cfg_attr(inventory_verus, verus_spec(admitted => ensures
        admitted == (old(self).total < limit),
        if admitted {
            final(self).total as int == old(self).total as int + 1
                && final(self).total <= limit
                && final(self).dated as int == count_after(old(self).dated, destination is Dated)
                && final(self).undated as int == count_after(old(self).undated, destination is Undated)
                && final(self).rejected as int == count_after(old(self).rejected, destination is Rejected)
        } else {
            *final(self) == *old(self)
        },
        counts_conserve(*old(self)) ==> counts_conserve(*final(self)),
        admitted && counts_conserve(*old(self)) ==> (
            planned_bucket(*final(self), destination) == planned_bucket(*old(self), destination) + 1
                && final(self).dated as int == old(self).dated as int + (if destination is Dated { 1int } else { 0int })
                && final(self).undated as int == old(self).undated as int + (if destination is Undated { 1int } else { 0int })
                && final(self).rejected as int == old(self).rejected as int + (if destination is Rejected { 1int } else { 0int })
        ),
    ))]
    pub fn try_record(&mut self, destination: CalendarDestination, limit: usize) -> bool {
        if !entry_budget_allows(self.total, limit) {
            return false;
        }
        let (dated, undated, rejected) = match destination {
            CalendarDestination::Dated => {
                (self.dated.saturating_add(1), self.undated, self.rejected)
            }
            CalendarDestination::Undated => {
                (self.dated, self.undated.saturating_add(1), self.rejected)
            }
            CalendarDestination::Rejected => {
                (self.dated, self.undated, self.rejected.saturating_add(1))
            }
        };
        *self = Self {
            total: self.total.saturating_add(1),
            dated,
            undated,
            rejected,
        };
        true
    }
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(flux, flux::opts(check_overflow = "strict"))]
#[cfg_attr(
    flux,
    flux::sig(fn(used: usize, field_bytes: usize, limit: usize)
        -> Option<usize{v: v == used + field_bytes}>[used + field_bytes <= limit])
)]
#[cfg_attr(inventory_verus, verus_spec(next => ensures
    next.is_some() == (used as int + field_bytes as int <= limit as int),
    next.is_some() ==> next.unwrap() as int == used as int + field_bytes as int,
))]
pub fn charge_key_bytes(used: usize, field_bytes: usize, limit: usize) -> Option<usize> {
    if used <= limit && field_bytes <= limit.saturating_sub(used) {
        Some(used.saturating_add(field_bytes))
    } else {
        None
    }
}

pub fn fold_health_key_bytes<Counts, Change, Error>(
    counts: &mut Counts,
    initial: usize,
    changes: &[Change],
    mut preflight: impl FnMut(&mut Counts, usize, &Change) -> Result<usize, Error>,
) -> Result<usize, Error> {
    changes
        .iter()
        .try_fold(initial, |prefix, change| preflight(counts, prefix, change))
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(
    flux,
    flux::sig(fn(
        limits: &CalendarEntryCounts[@total, @dated_limit, @undated_limit, @rejected_limit],
        destination: CalendarDestination[@bucket],
        dated: usize,
        undated: usize,
        rejected: usize
    ) -> bool[if bucket == 0 { dated + 1 <= dated_limit } else if bucket == 1 {
        undated + 1 <= undated_limit
    } else { rejected + 1 <= rejected_limit }])
)]
#[cfg_attr(inventory_verus, verus_spec(room => ensures
    room == (bucket_size(destination, dated, undated, rejected) + 1 <= planned_bucket(*limits, destination)),
))]
fn bucket_has_room(
    limits: &CalendarEntryCounts,
    destination: CalendarDestination,
    dated: usize,
    undated: usize,
    rejected: usize,
) -> bool {
    match destination {
        CalendarDestination::Dated => entry_budget_allows(dated, limits.dated),
        CalendarDestination::Undated => entry_budget_allows(undated, limits.undated),
        CalendarDestination::Rejected => entry_budget_allows(rejected, limits.rejected),
    }
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(flux, flux::sig(fn(
    limits: &CalendarEntryCounts[@total, @expected_dated, @expected_undated, @expected_rejected],
    dated: usize,
    undated: usize,
    rejected: usize
) -> bool[dated == expected_dated && undated == expected_undated && rejected == expected_rejected]))]
#[cfg_attr(inventory_verus, verus_spec(matches => ensures
    matches == (dated == limits.dated && undated == limits.undated && rejected == limits.rejected),
    matches && counts_conserve(*limits) ==> dated as int + undated as int + rejected as int == limits.total,
))]
pub(super) fn fill_matches_preflight(
    limits: &CalendarEntryCounts,
    dated: usize,
    undated: usize,
    rejected: usize,
) -> bool {
    dated == limits.dated && undated == limits.undated && rejected == limits.rejected
}

#[cfg(inventory_verus)]
verus! {
    pub proof fn next_prefix_fits_replay(
        before: CalendarEntryCounts, after: CalendarEntryCounts, limits: CalendarEntryCounts,
        destination: CalendarDestination,
    )
        requires
            planned_bucket(after, destination) == planned_bucket(before, destination) + 1,
            after.dated <= limits.dated,
            after.undated <= limits.undated,
            after.rejected <= limits.rejected,
        ensures
            planned_bucket(before, destination) + 1 <= planned_bucket(limits, destination),
    {
        match destination {
            CalendarDestination::Dated => {
                assert(before.dated as int + 1 <= limits.dated);
            }
            CalendarDestination::Undated => {
                assert(before.undated as int + 1 <= limits.undated);
            }
            CalendarDestination::Rejected => {
                assert(before.rejected as int + 1 <= limits.rejected);
            }
        }
    }
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(
    flux,
    flux::sig(
        fn(
            limits: &CalendarEntryCounts[@total, @dated_limit, @undated_limit, @rejected_limit],
            date: Option<Date>[@has_date],
            origin: CalendarOrigin<Instant, EndInstant, Kind, SourceId, Target>,
            cause: Cause,
            dated: &strg Vec<CalendarEntry<Date, Instant, EndInstant, Kind, SourceId, Target>>[@d],
            undated: &strg Vec<UndatedSignal<Instant, EndInstant, Kind, SourceId, Cause, Target>>[@u]
        ) -> bool[if has_date { d.len + 1 <= dated_limit } else { u.len + 1 <= undated_limit }]
        ensures
            dated: Vec<CalendarEntry<Date, Instant, EndInstant, Kind, SourceId, Target>>[{
                len: if has_date && d.len < dated_limit { d.len + 1 } else { d.len }
            }],
            undated: Vec<UndatedSignal<Instant, EndInstant, Kind, SourceId, Cause, Target>>[{
                len: if !has_date && u.len < undated_limit { u.len + 1 } else { u.len }
            }]
    )
)]
#[cfg_attr(
    inventory_verus,
    verus_spec(admitted => ensures
        admitted == ((if date.is_some() { old(dated)@.len() } else { old(undated)@.len() }) + 1
            <= planned_bucket(*limits, destination_for_date(date))),
        final(dated)@.len() == old(dated)@.len() + (if admitted && date.is_some() { 1int } else { 0int }),
        final(undated)@.len() == old(undated)@.len() + (if admitted && date.is_none() { 1int } else { 0int }),
        old(dated)@.len() <= limits.dated ==> final(dated)@.len() <= limits.dated,
        old(undated)@.len() <= limits.undated ==> final(undated)@.len() <= limits.undated,
        if !admitted {
            final(dated)@ == old(dated)@ && final(undated)@ == old(undated)@
        } else {
            match date {
                Some(expected_date) =>
                    final(dated)@ == old(dated)@.push(CalendarEntry {
                        date: expected_date,
                        instant: origin.instant,
                        end_instant: origin.end_instant,
                        kind: origin.kind,
                        source_id: origin.source_id,
                        target: origin.target,
                    }) && final(undated)@ == old(undated)@,
                None =>
                    final(undated)@ == old(undated)@.push(UndatedSignal {
                        instant: origin.instant,
                        end_instant: origin.end_instant,
                        kind: origin.kind,
                        source_id: origin.source_id,
                        cause: cause,
                        target: origin.target,
                    }) && final(dated)@ == old(dated)@,
            }
        }
    )
)]
pub fn classify_and_append_with_budget<Date, Instant, EndInstant, Kind, SourceId, Target, Cause>(
    limits: &CalendarEntryCounts,
    date: Option<Date>,
    origin: CalendarOrigin<Instant, EndInstant, Kind, SourceId, Target>,
    cause: Cause,
    dated: &mut Vec<CalendarEntry<Date, Instant, EndInstant, Kind, SourceId, Target>>,
    undated: &mut Vec<UndatedSignal<Instant, EndInstant, Kind, SourceId, Cause, Target>>,
) -> bool {
    if !bucket_has_room(limits, for_date(&date), dated.len(), undated.len(), 0) {
        return false;
    }
    classify_and_append(date, origin, cause, dated, undated);
    true
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(flux, flux::sig(fn(
    limits: &CalendarEntryCounts[@total, @dated_limit, @undated_limit, @rejected_limit],
    rows: &strg Vec<Row>[@before],
    row: Row
) -> bool[before.len + 1 <= rejected_limit]
    ensures rows: Vec<Row>[{ len: if before.len < rejected_limit { before.len + 1 } else { before.len } }]))]
#[cfg_attr(inventory_verus, verus_spec(admitted => ensures
    admitted == (old(rows)@.len() + 1 <= planned_bucket(*limits, CalendarDestination::Rejected)),
    final(rows)@.len() == old(rows)@.len() + (if admitted { 1int } else { 0int }),
    old(rows)@.len() <= limits.rejected ==> final(rows)@.len() <= limits.rejected,
    final(rows)@ == if admitted { old(rows)@.push(row) } else { old(rows)@ },
))]
pub fn append_rejected_with_budget<Row>(
    limits: &CalendarEntryCounts,
    rows: &mut Vec<Row>,
    row: Row,
) -> bool {
    if bucket_has_room(limits, CalendarDestination::Rejected, 0, 0, rows.len()) {
        append_one(rows, row);
        true
    } else {
        false
    }
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(
    flux,
    flux::sig(
        fn(rows: &strg Vec<Row>[@before], row: Row)
        ensures rows: Vec<Row>[{ len: before.len + 1 }]
    )
)]
#[cfg_attr(
    inventory_verus,
    verus_spec(() => ensures final(rows)@ == old(rows)@.push(row))
)]
fn append_one<Row>(rows: &mut Vec<Row>, row: Row) {
    rows.push(row);
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(flux, flux::refined_by(is_dated: bool))]
pub enum CalendarProjection<DatedRow, UndatedRow> {
    #[cfg_attr(
        flux,
        flux::variant((DatedRow) -> CalendarProjection<DatedRow, UndatedRow>[true])
    )]
    Dated(DatedRow),
    #[cfg_attr(
        flux,
        flux::variant((UndatedRow) -> CalendarProjection<DatedRow, UndatedRow>[false])
    )]
    Undated(UndatedRow),
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(
    flux,
    flux::sig(
        fn(
            projection: CalendarProjection<DatedRow, UndatedRow>[@is_dated],
            dated: &strg Vec<DatedRow>[@d],
            undated: &strg Vec<UndatedRow>[@u]
        )
        ensures
            dated: Vec<DatedRow>[{ len: if is_dated { d.len + 1 } else { d.len } }],
            undated: Vec<UndatedRow>[{ len: if is_dated { u.len } else { u.len + 1 } }]
    )
)]
#[cfg_attr(
    inventory_verus,
    verus_spec(() => ensures
        match projection {
            CalendarProjection::Dated(row) =>
                final(dated)@ == old(dated)@.push(row) && final(undated)@ == old(undated)@,
            CalendarProjection::Undated(row) =>
                final(undated)@ == old(undated)@.push(row) && final(dated)@ == old(dated)@,
        }
    )
)]
fn project_and_append<DatedRow, UndatedRow>(
    projection: CalendarProjection<DatedRow, UndatedRow>,
    dated: &mut Vec<DatedRow>,
    undated: &mut Vec<UndatedRow>,
) {
    match projection {
        CalendarProjection::Dated(row) => append_one(dated, row),
        CalendarProjection::Undated(row) => append_one(undated, row),
    }
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(
    flux,
    flux::sig(
        fn<Date, Instant, EndInstant, Kind, SourceId, Target, Cause>(
            date: Option<Date>[@has_date],
            origin: CalendarOrigin<Instant, EndInstant, Kind, SourceId, Target>,
            cause: Cause,
            dated: &strg Vec<CalendarEntry<Date, Instant, EndInstant, Kind, SourceId, Target>>[@d],
            undated: &strg Vec<UndatedSignal<Instant, EndInstant, Kind, SourceId, Cause, Target>>[@u]
        )
        ensures
            dated: Vec<CalendarEntry<Date, Instant, EndInstant, Kind, SourceId, Target>>[{
                len: if has_date { d.len + 1 } else { d.len }
            }],
            undated: Vec<UndatedSignal<Instant, EndInstant, Kind, SourceId, Cause, Target>>[{
                len: if has_date { u.len } else { u.len + 1 }
            }]
    )
)]
#[cfg_attr(
    inventory_verus,
    verus_spec(() => ensures
        match date {
            Some(expected_date) =>
                final(dated)@ == old(dated)@.push(CalendarEntry {
                    date: expected_date,
                    instant: origin.instant,
                    end_instant: origin.end_instant,
                    kind: origin.kind,
                    source_id: origin.source_id,
                    target: origin.target,
                }) && final(undated)@ == old(undated)@,
            None =>
                final(undated)@ == old(undated)@.push(UndatedSignal {
                    instant: origin.instant,
                    end_instant: origin.end_instant,
                    kind: origin.kind,
                    source_id: origin.source_id,
                    cause: cause,
                    target: origin.target,
                }) && final(dated)@ == old(dated)@,
        }
    )
)]
fn classify_and_append<Date, Instant, EndInstant, Kind, SourceId, Target, Cause>(
    date: Option<Date>,
    origin: CalendarOrigin<Instant, EndInstant, Kind, SourceId, Target>,
    cause: Cause,
    dated: &mut Vec<CalendarEntry<Date, Instant, EndInstant, Kind, SourceId, Target>>,
    undated: &mut Vec<UndatedSignal<Instant, EndInstant, Kind, SourceId, Cause, Target>>,
) {
    match classify(date, origin, cause) {
        CalendarClassification::Dated(dated_date, dated_origin) => {
            project_and_append(
                CalendarProjection::Dated(CalendarEntry {
                    date: dated_date,
                    instant: dated_origin.instant,
                    end_instant: dated_origin.end_instant,
                    kind: dated_origin.kind,
                    source_id: dated_origin.source_id,
                    target: dated_origin.target,
                }),
                dated,
                undated,
            );
        }
        CalendarClassification::Undated(undated_origin, undated_cause) => {
            project_and_append(
                CalendarProjection::Undated(UndatedSignal {
                    instant: undated_origin.instant,
                    end_instant: undated_origin.end_instant,
                    kind: undated_origin.kind,
                    source_id: undated_origin.source_id,
                    cause: undated_cause,
                    target: undated_origin.target,
                }),
                dated,
                undated,
            );
        }
    }
}

#[cfg(kani)]
mod verification {
    use super::{
        CalendarClassification, charge_key_bytes, classify, date_precedes, fill_matches_preflight,
        fold_health_key_bytes,
    };

    #[kani::proof]
    fn key_byte_charge_checks_the_limit_and_machine_overflow() {
        let used: usize = kani::any();
        let field_bytes: usize = kani::any();
        let limit: usize = kani::any();
        let sum = used.checked_add(field_bytes);
        let expected = sum.filter(|next| *next <= limit);
        assert_eq!(charge_key_bytes(used, field_bytes, limit), expected);
        kani::cover!(sum == Some(limit));
        kani::cover!(sum.is_some_and(|next| next > limit));
        kani::cover!(used == usize::MAX && field_bytes == 1 && limit == usize::MAX);
    }

    #[kani::proof]
    #[kani::unwind(8)]
    fn calendar_rows_finish_rejects_short_replay_in_each_of_three_buckets() {
        use super::super::{
            CalendarBuildError, CalendarEntry, CalendarEntryCounts, CalendarRows,
            CalendarSignalKind, CalendarTarget, RejectedCause, RejectedSignal, UndatedCause,
            UndatedSignal,
        };
        use crate::ops::calendar::MilestoneKind;
        use time::{Date, Month};

        let short_dated: bool = kani::any();
        let short_undated: bool = kani::any();
        let short_rejected: bool = kani::any();
        let limits = CalendarEntryCounts {
            total: 3,
            dated: 1,
            undated: 1,
            rejected: 1,
        };
        let dated = if short_dated {
            Vec::new()
        } else {
            vec![CalendarEntry {
                date: Date::from_calendar_date(2031, Month::April, 5).expect("valid fixture date"),
                instant: None,
                end_instant: None,
                kind: CalendarSignalKind::CertificateExpiry,
                source_id: "dated",
                target: CalendarTarget::Certificate("cert"),
            }]
        };
        let undated = if short_undated {
            Vec::new()
        } else {
            vec![UndatedSignal {
                instant: None,
                end_instant: None,
                kind: CalendarSignalKind::UnknownLifecycle(MilestoneKind::Block),
                source_id: "undated",
                cause: UndatedCause::UnknownDate,
                target: CalendarTarget::UnknownLifecycle(None),
            }]
        };
        let rejected = if short_rejected {
            Vec::new()
        } else {
            vec![RejectedSignal {
                kind: CalendarSignalKind::UnknownLifecycle(MilestoneKind::Block),
                source_id: "",
                cause: RejectedCause::MissingSourceId,
                target: CalendarTarget::UnknownLifecycle(None),
            }]
        };
        let rows = CalendarRows {
            limits,
            dated,
            undated,
            rejected,
        };
        let result = rows.finish();

        if short_dated || short_undated || short_rejected {
            assert_eq!(result, Err(CalendarBuildError::ReplayMismatch));
        } else {
            let build = result.expect("complete replay of all three buckets");
            assert_eq!(
                (
                    build.dated().len(),
                    build.undated().len(),
                    build.rejected().len(),
                ),
                (1, 1, 1),
            );
        }

        kani::cover!(!short_dated && !short_undated && !short_rejected);
        kani::cover!(short_dated && !short_undated && !short_rejected);
        kani::cover!(!short_dated && short_undated && !short_rejected);
        kani::cover!(!short_dated && !short_undated && short_rejected);
        kani::cover!(short_dated && short_undated && short_rejected);
    }

    #[kani::proof]
    #[kani::unwind(12)]
    fn production_preflight_reserves_each_bucket_before_replay() {
        use super::super::{
            CalendarBuildError, CalendarRows, EksLifecycleSignal, LifecycleSignal, add_lifecycle,
            count_calendar_entries,
        };
        use crate::ops::calendar::MilestoneKind;
        use crate::ops::eks_lifecycle::{EksCalendarRow, parse_eks_milestone};
        use time::{Date, Month};

        let date = Date::from_calendar_date(2031, Month::April, 5).expect("valid fixture date");
        let signal = |source_id, date| LifecycleSignal::Unknown {
            source_id,
            kind: MilestoneKind::Block,
            date,
            target: None,
        };
        let dated = signal("d", Some(date));
        let undated = signal("u", None);
        let rejected = signal("", Some(date));
        let extended: bool = kani::any();
        let milestone = parse_eks_milestone(&EksCalendarRow {
            version: "1.99",
            standard_support_end: "2031-04-05",
            extended_support_end: extended.then_some("2031-10-05"),
        })
        .expect("valid EKS fixture");
        let eks = EksLifecycleSignal::new(&milestone, "eks").expect("valid EKS source");
        let reverse: bool = kani::any();
        let inputs = if reverse {
            [rejected, undated, dated, LifecycleSignal::Eks(&eks)]
        } else {
            [LifecycleSignal::Eks(&eks), dated, undated, rejected]
        };
        let expected = if extended { (3, 1, 1) } else { (2, 2, 1) };
        let counts = count_calendar_entries(&[], &inputs, &[], &[]).expect("bounded preflight");
        assert_eq!(counts.total, 5);
        assert_eq!((counts.dated, counts.undated, counts.rejected), expected);
        let mut rows = CalendarRows::reserve(counts).expect("bounded reservation");
        let capacities = (
            rows.dated.capacity(),
            rows.undated.capacity(),
            rows.rejected.capacity(),
        );
        assert!(
            capacities.0 >= expected.0 && capacities.1 >= expected.1 && capacities.2 >= expected.2
        );
        for (index, input) in inputs.iter().enumerate() {
            let prefix = inputs.get(..=index).expect("nonempty bounded prefix");
            let planned = count_calendar_entries(&[], prefix, &[], &[]).expect("bounded preflight");
            assert_eq!(add_lifecycle(input, &mut rows), Ok(()));
            assert_eq!(
                (rows.dated.len(), rows.undated.len(), rows.rejected.len()),
                (planned.dated, planned.undated, planned.rejected),
            );
            assert_eq!(
                fill_matches_preflight(
                    &rows.limits,
                    rows.dated.len(),
                    rows.undated.len(),
                    rows.rejected.len(),
                ),
                index.saturating_add(1) == inputs.len(),
            );
        }
        for input in &inputs {
            assert_eq!(
                add_lifecycle(input, &mut rows),
                Err(CalendarBuildError::Allocation),
            );
        }
        assert_eq!(
            (rows.dated.len(), rows.undated.len(), rows.rejected.len()),
            expected,
        );
        assert_eq!(
            (
                rows.dated.capacity(),
                rows.undated.capacity(),
                rows.rejected.capacity(),
            ),
            capacities,
        );
        kani::cover!(extended && reverse);
        kani::cover!(extended && !reverse);
        kani::cover!(!extended && reverse);
        kani::cover!(!extended && !reverse);
    }

    #[kani::proof]
    #[kani::unwind(64)]
    fn production_health_preflight_charges_all_fields_at_the_inclusive_limit() {
        use super::super::{
            CalendarBuildError, CalendarEntryCounts, CalendarRows, MAX_HEALTH_KEY_BYTES,
            add_change, preflight_health_change,
        };

        let undated: bool = kani::any();
        let target_count = usize::from(kani::any::<u8>() % 3);
        let (change, charge) = health_budget_fixture(undated, target_count);
        let exact = MAX_HEALTH_KEY_BYTES - charge;
        let used: usize = kani::any();
        let mut counts = super::empty_counts();
        let actual = preflight_health_change(&mut counts, used, &change);
        if used <= exact {
            assert_eq!(actual, Ok(used + charge));
            assert_eq!(counts.total, 1);
            assert_eq!(counts.dated, usize::from(!undated));
            assert_eq!(counts.undated, usize::from(undated));
            assert_eq!(counts.rejected, 0);

            let mut rows = CalendarRows::reserve(counts).expect("one preflighted Health row");
            let capacities = (rows.dated.capacity(), rows.undated.capacity());
            assert_eq!(add_change(&change, &mut rows), Ok(()));
            assert_eq!(
                add_change(&change, &mut rows),
                Err(CalendarBuildError::Allocation),
            );
            assert_eq!(rows.dated.len(), usize::from(!undated));
            assert_eq!(rows.undated.len(), usize::from(undated));
            assert!(fill_matches_preflight(
                &rows.limits,
                rows.dated.len(),
                rows.undated.len(),
                rows.rejected.len(),
            ));
            assert_eq!((rows.dated.capacity(), rows.undated.capacity()), capacities);
        } else {
            assert_eq!(
                actual,
                Err(CalendarBuildError::ComparisonLimitExceeded {
                    limit: MAX_HEALTH_KEY_BYTES,
                }),
            );
        }
        kani::cover!(target_count == 0 && used == exact);
        kani::cover!(target_count == 2 && used == exact - 1);
        kani::cover!(target_count == 2 && used == exact && !undated);
        kani::cover!(target_count == 2 && used == exact && undated);
        kani::cover!(target_count == 2 && used == exact + 1 && !undated);
        kani::cover!(target_count == 2 && used == exact + 1 && undated);
        kani::cover!(used == usize::MAX);
    }

    #[kani::proof]
    #[kani::unwind(64)]
    fn production_health_fold_carries_the_mixed_prefix_at_the_byte_cap() {
        use super::super::{
            CalendarBuildError, CalendarEntryCounts, MAX_HEALTH_KEY_BYTES, preflight_health_change,
        };

        let (dated, dated_bytes) = health_budget_fixture(false, 1);
        let (undated, undated_bytes) = health_budget_fixture(true, 2);
        let undated_first: bool = kani::any();
        let (changes, first_bytes) = if undated_first {
            ([undated, dated], undated_bytes)
        } else {
            ([dated, undated], dated_bytes)
        };
        let pair_bytes = dated_bytes + undated_bytes;
        let exact_prefix = MAX_HEALTH_KEY_BYTES - pair_bytes;
        let initial = match kani::any::<u8>() % 4 {
            0 => 0,
            1 => exact_prefix - 1,
            2 => exact_prefix,
            _ => exact_prefix + 1,
        };

        let [first, _] = &changes;
        assert_eq!(
            fold_health_key_bytes(
                &mut super::empty_counts(),
                initial,
                std::slice::from_ref(first),
                preflight_health_change,
            ),
            Ok(initial + first_bytes),
        );

        let mut counts = super::empty_counts();
        let actual = fold_health_key_bytes(&mut counts, initial, &changes, preflight_health_change);
        let total = initial + pair_bytes;
        if total <= MAX_HEALTH_KEY_BYTES {
            assert_eq!(actual, Ok(total));
            assert_eq!(
                (counts.total, counts.dated, counts.undated, counts.rejected),
                (2, 1, 1, 0),
            );
        } else {
            assert_eq!(
                actual,
                Err(CalendarBuildError::ComparisonLimitExceeded {
                    limit: MAX_HEALTH_KEY_BYTES,
                }),
            );
        }
        let admitted = actual == Ok(total);
        let refused = actual
            == Err(CalendarBuildError::ComparisonLimitExceeded {
                limit: MAX_HEALTH_KEY_BYTES,
            });
        kani::cover!(admitted && initial == 0);
        kani::cover!(admitted && total == MAX_HEALTH_KEY_BYTES - 1 && !undated_first);
        kani::cover!(admitted && total == MAX_HEALTH_KEY_BYTES - 1 && undated_first);
        kani::cover!(admitted && total == MAX_HEALTH_KEY_BYTES && !undated_first);
        kani::cover!(admitted && total == MAX_HEALTH_KEY_BYTES && undated_first);
        kani::cover!(refused && total == MAX_HEALTH_KEY_BYTES + 1 && !undated_first);
        kani::cover!(refused && total == MAX_HEALTH_KEY_BYTES + 1 && undated_first);
    }

    fn health_budget_fixture(
        undated: bool,
        target_count: usize,
    ) -> (crate::ops::health_change::ScheduledChange, usize) {
        use crate::ops::health_change::{HealthEventStatus, ScheduledChange, ScheduledChangeInput};
        use inventory_core::inventory::{
            AccountId, EpochMillis, Kind, Region, ResourceId, ResourceKey,
        };

        const ARN: &str = "arn:aws:health:global::event/EC2/T/X";
        const SOURCE: &str = "health:é";
        const ACCOUNT: &str = "123456789012";
        const REGION: &str = "us-east-1";
        const KIND: &str = "AWS::Test::Node";
        let (region, region_bytes) = if kani::any() {
            (Region::Global, "global".len())
        } else {
            (
                Region::parse(REGION).expect("valid Health region"),
                REGION.len(),
            )
        };
        let id = if kani::any() { "é" } else { "node" };
        let target = ResourceKey {
            account: AccountId::parse(ACCOUNT).expect("valid resource account"),
            region: Region::parse(REGION).expect("valid resource region"),
            kind: Kind::parse(KIND).expect("valid resource kind"),
            id: ResourceId::parse(id).expect("valid resource ID"),
        };
        let resources = if target_count == 0 {
            None
        } else {
            Some(vec![target; target_count])
        };
        let start = if undated { i64::MAX } else { 0 };
        let change = ScheduledChange::new(ScheduledChangeInput {
            event_arn: ARN.into(),
            source_id: SOURCE.into(),
            status: HealthEventStatus::Scheduled,
            affected_resources: resources,
            region,
            start: EpochMillis::new(start).expect("valid Health start"),
            end: None,
        })
        .expect("valid Health change");
        let charge = SOURCE.len()
            + ARN.len()
            + region_bytes
            + target_count * (ACCOUNT.len() + REGION.len() + KIND.len() + id.len());
        (change, charge)
    }

    #[kani::proof]
    fn classification_preserves_date_origin_and_undated_cause() {
        let date: Option<u32> = kani::any();
        let origin: u64 = kani::any();
        let cause: u8 = kani::any();
        match (date, classify(date, origin, cause)) {
            (Some(expected_date), CalendarClassification::Dated(actual_date, actual_origin)) => {
                assert!(actual_date == expected_date);
                assert!(actual_origin == origin);
                kani::cover!(expected_date == 7);
            }
            (None, CalendarClassification::Undated(actual_origin, actual_cause)) => {
                assert!(actual_origin == origin);
                assert!(actual_cause == cause);
                kani::cover!(actual_cause == 9);
            }
            _ => assert!(false),
        }
    }

    #[kani::proof]
    fn date_order_is_irreflexive_and_orients_adjacent_days() {
        let year: i32 = kani::any();
        let ordinal: u16 = kani::any();
        assert!(!date_precedes(year, ordinal, year, ordinal));
        kani::cover!(date_precedes(2031, 4, 2031, 5));
        kani::cover!(!date_precedes(2031, 5, 2031, 4));
    }

    #[kani::proof]
    fn date_order_is_transitive() {
        let first_year: i32 = kani::any();
        let first_ordinal: u16 = kani::any();
        let second_year: i32 = kani::any();
        let second_ordinal: u16 = kani::any();
        let third_year: i32 = kani::any();
        let third_ordinal: u16 = kani::any();
        if date_precedes(first_year, first_ordinal, second_year, second_ordinal)
            && date_precedes(second_year, second_ordinal, third_year, third_ordinal)
        {
            assert!(date_precedes(
                first_year,
                first_ordinal,
                third_year,
                third_ordinal
            ));
            kani::cover!(
                date_precedes(first_year, first_ordinal, second_year, second_ordinal)
                    && date_precedes(second_year, second_ordinal, third_year, third_ordinal)
            );
        }
    }
}
