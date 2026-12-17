#[cfg(flux)]
extern crate flux_core;
#[cfg(inventory_verus)]
use vstd::prelude::*;

#[derive(Clone, Debug, PartialEq, Eq)]
#[cfg_attr(inventory_verus, verifier::verify)]
pub struct CalendarEntry<Date, Instant, EndInstant, Kind, SourceId, Target> {
    pub date: Date,
    pub instant: Instant,
    pub end_instant: EndInstant,
    pub kind: Kind,
    pub source_id: SourceId,
    pub target: Target,
}

#[derive(Clone, Debug, PartialEq, Eq)]
#[cfg_attr(inventory_verus, verifier::verify)]
pub struct UndatedSignal<Instant, EndInstant, Kind, SourceId, Cause, Target> {
    pub instant: Instant,
    pub end_instant: EndInstant,
    pub kind: Kind,
    pub source_id: SourceId,
    pub cause: Cause,
    pub target: Target,
}

#[cfg_attr(inventory_verus, verifier::verify)]
pub struct CalendarOrigin<Instant, EndInstant, Kind, SourceId, Target> {
    pub instant: Instant,
    pub end_instant: EndInstant,
    pub kind: Kind,
    pub source_id: SourceId,
    pub target: Target,
}

#[cfg_attr(inventory_verus, verifier::verify)]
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

#[cfg_attr(inventory_verus, verifier::verify)]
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
        Some(date) => CalendarClassification::Dated(date, origin),
        None => CalendarClassification::Undated(origin, cause),
    }
}

#[cfg_attr(inventory_verus, verifier::verify)]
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

#[cfg_attr(inventory_verus, verifier::verify)]
#[cfg_attr(
    inventory_verus,
    verus_spec(() => ensures final(rows)@ == old(rows)@.push(row))
)]
pub fn append_one<Row>(rows: &mut Vec<Row>, row: Row) {
    rows.push(row);
}

#[cfg_attr(inventory_verus, verifier::verify)]
pub enum CalendarProjection<DatedRow, UndatedRow> {
    Dated(DatedRow),
    Undated(UndatedRow),
}

#[cfg_attr(inventory_verus, verifier::verify)]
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
pub fn project_and_append<DatedRow, UndatedRow>(
    projection: CalendarProjection<DatedRow, UndatedRow>,
    dated: &mut Vec<DatedRow>,
    undated: &mut Vec<UndatedRow>,
) {
    match projection {
        CalendarProjection::Dated(row) => append_one(dated, row),
        CalendarProjection::Undated(row) => append_one(undated, row),
    }
}

#[cfg_attr(inventory_verus, verifier::verify)]
#[cfg_attr(
    inventory_verus,
    verus_spec(() => ensures
        match old(date) {
            Some(expected_date) =>
                final(dated)@ == old(dated)@.push(CalendarEntry {
                    date: expected_date,
                    instant: old(origin).instant,
                    end_instant: old(origin).end_instant,
                    kind: old(origin).kind,
                    source_id: old(origin).source_id,
                    target: old(origin).target,
                }) && final(undated)@ == old(undated)@,
            None =>
                final(undated)@ == old(undated)@.push(UndatedSignal {
                    instant: old(origin).instant,
                    end_instant: old(origin).end_instant,
                    kind: old(origin).kind,
                    source_id: old(origin).source_id,
                    cause: old(cause),
                    target: old(origin).target,
                }) && final(dated)@ == old(dated)@,
        }
    )
)]
pub fn classify_and_append<Date, Instant, EndInstant, Kind, SourceId, Target, Cause>(
    date: Option<Date>,
    origin: CalendarOrigin<Instant, EndInstant, Kind, SourceId, Target>,
    cause: Cause,
    dated: &mut Vec<CalendarEntry<Date, Instant, EndInstant, Kind, SourceId, Target>>,
    undated: &mut Vec<UndatedSignal<Instant, EndInstant, Kind, SourceId, Cause, Target>>,
) {
    match classify(date, origin, cause) {
        CalendarClassification::Dated(date, origin) => {
            project_and_append(
                CalendarProjection::Dated(CalendarEntry {
                    date,
                    instant: origin.instant,
                    end_instant: origin.end_instant,
                    kind: origin.kind,
                    source_id: origin.source_id,
                    target: origin.target,
                }),
                dated,
                undated,
            );
        }
        CalendarClassification::Undated(origin, cause) => {
            project_and_append(
                CalendarProjection::Undated(UndatedSignal {
                    instant: origin.instant,
                    end_instant: origin.end_instant,
                    kind: origin.kind,
                    source_id: origin.source_id,
                    cause,
                    target: origin.target,
                }),
                dated,
                undated,
            );
        }
    }
}

#[cfg(kani)]
mod verification {
    use super::{CalendarClassification, classify, date_precedes};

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
