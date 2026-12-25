use super::decision::{KeyError, MilestoneDecisionError, RdsMilestoneKind};
use super::grammar::classify_milestone;
use super::{RdsCalendarRow, RdsMilestone, parse_rds_milestone};
use crate::ops::calendar::{LifecycleInputError, MilestoneKind};
use crate::ops::maintenance_calendar::{
    CalendarEntry, CalendarSignalKind, CalendarTarget, LifecycleSignal, build_calendar_entries,
};
use time::{Date, Month};

fn is_exact_rds_milestone(
    milestone: &RdsMilestone,
    row: &RdsCalendarRow<'_>,
    expected_date: (i32, Month, u8),
) -> bool {
    let date = milestone.date();
    milestone.engine().as_str() == row.engine
        && milestone.version().as_str() == row.version
        && milestone.kind() == row.kind
        && date.to_calendar_date() == expected_date
        && milestone.source_id() == row.source_id
        && milestone.standard_support_end()
            == (row.kind == MilestoneKind::StandardSupportEnd).then_some(date)
        && milestone.extended_support_end()
            == (row.kind == MilestoneKind::ExtendedSupportEnd).then_some(date)
}

fn is_exact_rds_calendar_entry(
    entry: &CalendarEntry<'_>,
    row: &RdsCalendarRow<'_>,
    expected_date: (i32, Month, u8),
) -> bool {
    entry.date.to_calendar_date() == expected_date
        && entry.kind == CalendarSignalKind::RdsLifecycle(row.kind)
        && entry.source_id == row.source_id
        && entry.instant.is_none()
        && entry.end_instant.is_none()
        && matches!(&entry.target, CalendarTarget::RdsEngine { engine, version }
            if engine.as_str() == row.engine && version.as_str() == row.version)
}

fn rds_calendar_projects_exactly<const N: usize>(
    signals: &[LifecycleSignal<'_>; N],
    expected: [(&RdsCalendarRow<'_>, (i32, Month, u8)); N],
) -> bool {
    let Ok(calendar) = build_calendar_entries(&[], signals, &[], &[]) else {
        return false;
    };
    calendar.dated().len() == N
        && calendar.undated().is_empty()
        && calendar.rejected().is_empty()
        && calendar
            .dated()
            .iter()
            .zip(expected)
            .all(|(entry, (row, date))| is_exact_rds_calendar_entry(entry, row, date))
}

#[kani::proof]
#[kani::unwind(32)]
fn supported_kinds_reject_invalid_february_dates_after_success() {
    let standard: bool = kani::any();
    let kind = if standard {
        MilestoneKind::StandardSupportEnd
    } else {
        MilestoneKind::ExtendedSupportEnd
    };
    let row = RdsCalendarRow {
        engine: "mysql",
        version: "8.4",
        kind,
        date: "2000-02-29",
        source_id: "rds:mysql:8.4",
    };
    let Ok(valid) = parse_rds_milestone(&row) else {
        assert!(false, "leap-century row must be admitted");
        return;
    };
    let leap_date = (2000, Month::February, 29);
    let published = is_exact_rds_milestone(&valid, &row, leap_date)
        && rds_calendar_projects_exactly(&[LifecycleSignal::Rds(&valid)], [(&row, leap_date)]);
    assert!(published);

    let case = kani::any::<u8>() & 3;
    let (date, expected) = match case {
        0 => ("2000-02-28", Some((2000, Month::February, 28))),
        1 => ("2100-02-28", Some((2100, Month::February, 28))),
        2 => ("2100-02-29", None),
        _ => ("2000-02-30", None),
    };
    let neighbor = RdsCalendarRow { date, ..row };
    let result = parse_rds_milestone(&neighbor);
    match expected {
        Some(date) => assert!(matches!(&result, Ok(value)
            if is_exact_rds_milestone(value, &neighbor, date))),
        None => assert_eq!(result, Err(LifecycleInputError::InvalidDate)),
    }
    assert!(is_exact_rds_milestone(&valid, &row, leap_date));

    let rejected_date = result == Err(LifecycleInputError::InvalidDate);
    kani::cover!(
        published && standard && case == 2 && rejected_date,
        "standard-only leap-day publication before common-century rejection"
    );
    kani::cover!(
        published && !standard && case == 2 && rejected_date,
        "extended-only leap-day publication before common-century rejection"
    );
    kani::cover!(
        case == 3 && rejected_date,
        "February 30 rejected even in a leap year"
    );
    kani::cover!(
        case == 0 && result.is_ok(),
        "day before leap day is admitted"
    );
    kani::cover!(
        case == 1 && result.is_ok(),
        "common-century February 28 is admitted"
    );
}

#[kani::proof]
#[kani::unwind(32)]
fn symbolic_date_component_mutations_round_trip_through_time_adapter() {
    let year: u16 = kani::any();
    kani::assume(year <= 10_000);
    let month: u8 = kani::any();
    let day: u8 = kani::any();
    let input = (i32::from(year), month, day);
    let observed = super::observe_time_date(input);
    assert_eq!(
        observed.is_some(),
        gregorian_iso_date_is_valid(year, month, day),
    );
    if let Some((date, round_trip)) = observed {
        let (actual_year, actual_month, actual_day) = date.to_calendar_date();
        assert_eq!(input, (actual_year, u8::from(actual_month), actual_day));
        assert_eq!(round_trip, input);
    }

    let admitted = observed.is_some();
    kani::cover!(
        input == (2032, 4, 5) && admitted,
        "changed year round-trips"
    );
    kani::cover!(
        input == (2031, 5, 5) && admitted,
        "changed month round-trips"
    );
    kani::cover!(input == (2031, 4, 6) && admitted, "changed day round-trips");
    kani::cover!(
        input == (10_000, 4, 5) && !admitted,
        "out-of-range year is rejected"
    );
    kani::cover!(
        input == (2031, 0, 5) && !admitted,
        "invalid month is rejected"
    );
    kani::cover!(
        input == (2031, 4, 0) && !admitted,
        "invalid day is rejected"
    );
    kani::cover!(input == (2031, 4, 31) && !admitted, "April has no day 31");
    kani::cover!(
        input == (2000, 2, 29) && admitted,
        "leap century is admitted"
    );
    kani::cover!(
        input == (2100, 2, 29) && !admitted,
        "common century is rejected"
    );

    let leap_day = super::observe_time_date((2000, 2, 29));
    assert!(matches!(leap_day, Some((date, components))
        if date.to_calendar_date() == (2000, Month::February, 29)
            && components == (2000, 2, 29)));
    let invalid_century_leap_day = super::observe_time_date((2100, 2, 29));
    assert_eq!(invalid_century_leap_day, None);
    let adjacent_valid_day = super::observe_time_date((2100, 2, 28));
    assert!(matches!(adjacent_valid_day, Some((date, components))
        if date.to_calendar_date() == (2100, Month::February, 28)
            && components == (2100, 2, 28)));
    let maximum_date = super::observe_time_date((9_999, 12, 31));
    assert!(matches!(maximum_date, Some((date, components))
        if date.to_calendar_date() == (9_999, Month::December, 31)
            && components == (9_999, 12, 31)));
}

fn gregorian_iso_date_is_valid(year: u16, month: u8, day: u8) -> bool {
    const COMMON_YEAR_MONTH_LENGTHS: [u8; 13] = [0, 31, 28, 31, 30, 31, 30, 31, 31, 30, 31, 30, 31];
    if year > 9_999 || day == 0 {
        return false;
    }
    if (month, day) == (2, 29) {
        let year_of_century = year % 100;
        let leap_cycle = if year_of_century == 0 {
            year / 100
        } else {
            year_of_century
        };
        return leap_cycle.is_multiple_of(4);
    }
    COMMON_YEAR_MONTH_LENGTHS
        .get(usize::from(month))
        .is_some_and(|&limit| day <= limit)
}

#[kani::proof]
#[kani::unwind(32)]
fn public_parser_preserves_mysql_major_key_for_standard_support_end() {
    let version = "8.4";
    let kind = MilestoneKind::StandardSupportEnd;
    assert_mysql_public_parser_case(
        version,
        kind,
        "2031-04-05",
        Month::April,
        assert_mysql_standard_only,
    );
}

#[kani::proof]
#[kani::unwind(32)]
fn public_parser_preserves_mysql_major_key_for_extended_support_end() {
    let version = "8.4";
    let kind = MilestoneKind::ExtendedSupportEnd;
    assert_mysql_public_parser_case(
        version,
        kind,
        "2031-10-05",
        Month::October,
        assert_mysql_extended_only,
    );
}

#[kani::proof]
#[kani::unwind(32)]
fn public_parser_preserves_mysql_patch_key_for_standard_support_end() {
    let version = "8.4.0";
    let kind = MilestoneKind::StandardSupportEnd;
    assert_mysql_public_parser_case(
        version,
        kind,
        "2031-04-05",
        Month::April,
        assert_mysql_standard_only,
    );
}

#[kani::proof]
#[kani::unwind(32)]
fn public_parser_preserves_mysql_patch_key_for_extended_support_end() {
    let version = "8.4.0";
    let kind = MilestoneKind::ExtendedSupportEnd;
    assert_mysql_public_parser_case(
        version,
        kind,
        "2031-10-05",
        Month::October,
        assert_mysql_extended_only,
    );
}

fn assert_mysql_public_parser_case(
    version: &str,
    kind: MilestoneKind,
    date_text: &str,
    expected_month: Month,
    assert_support_dates: impl FnOnce(&RdsMilestone, Date),
) {
    let expected_date = match Date::from_calendar_date(2031, expected_month, 5) {
        Ok(date) => date,
        Err(_) => {
            assert!(false);
            return;
        }
    };

    let row = RdsCalendarRow {
        engine: "mysql",
        version,
        kind,
        date: date_text,
        source_id: "source:mysql:8.4:lifecycle",
    };
    let parsed = parse_rds_milestone(&row);
    assert!(matches!(&parsed, Ok(milestone)
        if milestone.engine().as_str() == "mysql"
            && milestone.version().as_str() == version
            && milestone.kind() == kind
            && milestone.date() == expected_date
            && milestone.source_id() == "source:mysql:8.4:lifecycle"));
    kani::cover!(matches!(&parsed, Ok(_)), "valid milestone is published");
    if let Ok(milestone) = &parsed {
        assert_support_dates(milestone, expected_date);
    }
}

fn assert_mysql_standard_only(milestone: &RdsMilestone, expected_date: Date) {
    kani::cover!(
        milestone.extended_support_end().is_none(),
        "standard-only leaves extended support absent"
    );
    assert!(
        milestone.standard_support_end() == Some(expected_date)
            && milestone.extended_support_end().is_none()
    );
}

fn assert_mysql_extended_only(milestone: &RdsMilestone, expected_date: Date) {
    kani::cover!(
        milestone.standard_support_end().is_none(),
        "extended-only leaves standard support absent"
    );
    assert!(
        milestone.extended_support_end() == Some(expected_date)
            && milestone.standard_support_end().is_none()
    );
}

#[kani::proof]
#[kani::unwind(32)]
fn parser_rejects_ambiguous_key_immediately_after_valid_key() {
    let valid = RdsCalendarRow {
        engine: "mysql",
        version: "8.4",
        kind: MilestoneKind::StandardSupportEnd,
        date: "2031-04-05",
        source_id: "source:mysql:8.4:standard",
    };
    let accepted = parse_rds_milestone(&valid);
    assert!(matches!(&accepted, Ok(milestone)
        if milestone.engine().as_str() == "mysql"
            && milestone.version().as_str() == "8.4"));
    kani::cover!(
        matches!(&accepted, Ok(_)),
        "valid row accepted before adverse row"
    );

    let ambiguous = RdsCalendarRow {
        version: "8.x",
        ..valid
    };
    let rejected = parse_rds_milestone(&ambiguous);
    assert_eq!(rejected, Err(LifecycleInputError::AmbiguousEngineVersion));
    kani::cover!(
        matches!(&rejected, Err(LifecycleInputError::AmbiguousEngineVersion)),
        "ambiguous row rejected after valid row"
    );
}

#[kani::proof]
#[kani::unwind(32)]
fn parser_rejects_malformed_key_immediately_after_valid_key() {
    let valid = RdsCalendarRow {
        engine: "mysql",
        version: "8.4.0",
        kind: MilestoneKind::StandardSupportEnd,
        date: "2031-04-05",
        source_id: "source:mysql:8.4.0:standard",
    };
    let accepted = parse_rds_milestone(&valid);
    let accepted_date = match Date::from_calendar_date(2031, Month::April, 5) {
        Ok(date) => date,
        Err(_) => {
            assert!(false);
            return;
        }
    };
    assert!(matches!(&accepted, Ok(milestone)
        if milestone.engine().as_str() == "mysql"
            && milestone.version().as_str() == "8.4.0"
            && milestone.kind() == MilestoneKind::StandardSupportEnd
            && milestone.date() == accepted_date
            && milestone.standard_support_end() == Some(accepted_date)
            && milestone.extended_support_end().is_none()));
    kani::cover!(
        matches!(&accepted, Ok(_)),
        "valid patch row accepted before malformed row"
    );

    let malformed = RdsCalendarRow {
        version: "8.4.0.1",
        kind: MilestoneKind::ExtendedSupportEnd,
        date: "2031-10-05",
        source_id: "source:mysql:8.4.0.1:extended",
        ..valid
    };
    let rejected = parse_rds_milestone(&malformed);
    assert_eq!(rejected, Err(LifecycleInputError::InvalidEngineVersion));
    kani::cover!(
        matches!(&rejected, Err(LifecycleInputError::InvalidEngineVersion)),
        "malformed key rejected after valid production parse"
    );
    let accepted_unchanged = matches!(&accepted, Ok(milestone)
        if milestone.version().as_str() == "8.4.0"
            && milestone.kind() == MilestoneKind::StandardSupportEnd
            && milestone.date() == accepted_date
            && milestone.standard_support_end() == Some(accepted_date)
            && milestone.extended_support_end().is_none());
    assert!(accepted_unchanged);
    kani::cover!(
        matches!(&rejected, Err(LifecycleInputError::InvalidEngineVersion)) && accepted_unchanged,
        "malformed rejection preserves both prior milestone slots"
    );
}

#[kani::proof]
#[kani::unwind(32)]
fn public_parser_accepts_mysql_r2_and_rejects_r02_after_success() {
    let valid = RdsCalendarRow {
        engine: "mysql",
        version: "8.4.13.R2",
        kind: MilestoneKind::StandardSupportEnd,
        date: "2031-04-05",
        source_id: "source:mysql:8.4.13.R2:standard",
    };
    let accepted = parse_rds_milestone(&valid);
    let valid_ten = RdsCalendarRow {
        version: "8.4.13.R10",
        source_id: "source:mysql:8.4.13.R10:standard",
        ..valid
    };
    let accepted_ten = parse_rds_milestone(&valid_ten);
    let expected_date = match Date::from_calendar_date(2031, Month::April, 5) {
        Ok(date) => date,
        Err(_) => {
            assert!(false);
            return;
        }
    };
    assert!(matches!(&accepted, Ok(milestone)
        if milestone.engine().as_str() == "mysql"
            && milestone.version().as_str() == "8.4.13.R2"
            && milestone.kind() == MilestoneKind::StandardSupportEnd
            && milestone.date() == expected_date
            && milestone.standard_support_end() == Some(expected_date)
            && milestone.extended_support_end().is_none()));
    assert!(matches!(&accepted_ten, Ok(milestone)
        if milestone.engine().as_str() == "mysql"
            && milestone.version().as_str() == "8.4.13.R10"
            && milestone.kind() == MilestoneKind::StandardSupportEnd
            && milestone.date() == expected_date
            && milestone.standard_support_end() == Some(expected_date)
            && milestone.extended_support_end().is_none()));
    kani::cover!(matches!(&accepted, Ok(_)), "canonical R2 revision accepted");
    kani::cover!(
        matches!(&accepted_ten, Ok(_)),
        "canonical R10 revision accepted"
    );

    let malformed = RdsCalendarRow {
        version: "8.4.13.R02",
        ..valid
    };
    let rejected = parse_rds_milestone(&malformed);
    assert_eq!(rejected, Err(LifecycleInputError::InvalidEngineVersion));
    kani::cover!(
        matches!(&rejected, Err(LifecycleInputError::InvalidEngineVersion)),
        "zero-prefixed R02 revision rejected"
    );
    let zero_revision = RdsCalendarRow {
        version: "8.4.13.R0",
        ..valid
    };
    let rejected_zero = parse_rds_milestone(&zero_revision);
    assert_eq!(
        rejected_zero,
        Err(LifecycleInputError::InvalidEngineVersion)
    );
    kani::cover!(
        matches!(
            &rejected_zero,
            Err(LifecycleInputError::InvalidEngineVersion)
        ),
        "zero revision rejected after the valid R2 row"
    );
    assert!(matches!(&accepted, Ok(milestone)
        if milestone.version().as_str() == "8.4.13.R2"
            && milestone.standard_support_end() == Some(expected_date)
            && milestone.extended_support_end().is_none()));
    assert!(matches!(&accepted_ten, Ok(milestone)
        if milestone.version().as_str() == "8.4.13.R10"
            && milestone.standard_support_end() == Some(expected_date)
            && milestone.extended_support_end().is_none()));
}

#[kani::proof]
#[kani::unwind(32)]
fn public_parser_rejects_malformed_production_mysql_revision_after_success() {
    let valid = RdsCalendarRow {
        engine: "mysql",
        version: "5.7.44-RDS.20240208.R2",
        kind: MilestoneKind::ExtendedSupportEnd,
        date: "2031-10-05",
        source_id: "source:mysql:5.7.44-RDS.20240208.R2:extended",
    };
    let accepted = parse_rds_milestone(&valid);
    let expected_date = match Date::from_calendar_date(2031, Month::October, 5) {
        Ok(date) => date,
        Err(_) => {
            assert!(false);
            return;
        }
    };
    assert!(matches!(&accepted, Ok(milestone)
        if milestone.engine().as_str() == "mysql"
            && milestone.version().as_str() == "5.7.44-RDS.20240208.R2"
            && milestone.kind() == MilestoneKind::ExtendedSupportEnd
            && milestone.date() == expected_date));
    kani::cover!(
        matches!(&accepted, Ok(_)),
        "production RDS revision accepted"
    );

    let malformed = RdsCalendarRow {
        version: "5.7.44-RDS.20240208.R2.extra",
        ..valid
    };
    let rejected = parse_rds_milestone(&malformed);
    assert_eq!(rejected, Err(LifecycleInputError::InvalidEngineVersion));
    kani::cover!(
        matches!(&rejected, Err(LifecycleInputError::InvalidEngineVersion)),
        "malformed production RDS revision rejected"
    );
    let zero_prefixed = RdsCalendarRow {
        version: "5.7.44-RDS.20240208.R02",
        ..valid
    };
    let rejected_zero_prefixed = parse_rds_milestone(&zero_prefixed);
    assert_eq!(
        rejected_zero_prefixed,
        Err(LifecycleInputError::InvalidEngineVersion)
    );
    kani::cover!(
        matches!(
            &rejected_zero_prefixed,
            Err(LifecycleInputError::InvalidEngineVersion)
        ),
        "zero-prefixed production RDS revision rejected"
    );
    assert!(matches!(&accepted, Ok(milestone)
        if milestone.extended_support_end() == Some(expected_date)
            && milestone.standard_support_end().is_none()));
}

#[kani::proof]
#[kani::unwind(32)]
fn public_parser_rejects_malformed_mysql_suffix_after_success() {
    let valid = RdsCalendarRow {
        engine: "mysql",
        version: "8.4.13.R5",
        kind: MilestoneKind::StandardSupportEnd,
        date: "2031-04-05",
        source_id: "source:mysql:8.4.13.R5:standard",
    };
    let accepted = parse_rds_milestone(&valid);
    let expected_date = match Date::from_calendar_date(2031, Month::April, 5) {
        Ok(date) => date,
        Err(_) => {
            assert!(false);
            return;
        }
    };
    assert!(matches!(&accepted, Ok(milestone)
        if milestone.engine().as_str() == "mysql"
            && milestone.version().as_str() == "8.4.13.R5"
            && milestone.kind() == MilestoneKind::StandardSupportEnd
            && milestone.date() == expected_date));
    kani::cover!(
        matches!(&accepted, Ok(_)),
        "suffixed version accepted first"
    );

    let malformed = RdsCalendarRow {
        version: "8.4.13.R5.extra",
        ..valid
    };
    let rejected = parse_rds_milestone(&malformed);
    assert_eq!(rejected, Err(LifecycleInputError::InvalidEngineVersion));
    kani::cover!(
        matches!(&rejected, Err(LifecycleInputError::InvalidEngineVersion)),
        "malformed suffix rejected after successful production parse"
    );
    assert!(matches!(&accepted, Ok(milestone)
        if milestone.version().as_str() == "8.4.13.R5"
            && milestone.standard_support_end().is_some()
            && milestone.extended_support_end().is_none()));
}

#[kani::proof]
#[kani::unwind(32)]
fn public_parser_rejects_postgress_engine_before_ambiguous_version_after_success() {
    let valid = RdsCalendarRow {
        engine: "mysql",
        version: "8.4",
        kind: MilestoneKind::StandardSupportEnd,
        date: "2031-04-05",
        source_id: "source:mysql:8.4:standard",
    };
    let accepted = parse_rds_milestone(&valid);
    let expected_date = match Date::from_calendar_date(2031, Month::April, 5) {
        Ok(date) => date,
        Err(_) => {
            assert!(false);
            return;
        }
    };
    assert!(matches!(&accepted, Ok(milestone)
        if milestone.engine().as_str() == "mysql"
            && milestone.version().as_str() == "8.4"
            && milestone.kind() == MilestoneKind::StandardSupportEnd
            && milestone.date() == expected_date
            && milestone.standard_support_end() == Some(expected_date)
            && milestone.extended_support_end().is_none()));
    kani::cover!(
        matches!(&accepted, Ok(milestone)
            if milestone.version().as_str() == "8.4"
                && milestone.standard_support_end() == Some(expected_date)
                && milestone.extended_support_end().is_none()),
        "valid milestone succeeds before misspelled engine key"
    );

    let misspelled = RdsCalendarRow {
        engine: "postgress",
        version: "8.x",
        kind: MilestoneKind::ExtendedSupportEnd,
        date: "2031-10-05",
        source_id: "source:postgress:8.x:extended",
    };
    let rejected = parse_rds_milestone(&misspelled);
    assert_eq!(rejected, Err(LifecycleInputError::InvalidEngineId));
    kani::cover!(
        matches!(&rejected, Err(LifecycleInputError::InvalidEngineId)),
        "postgress engine rejection precedes ambiguous version handling"
    );
    kani::cover!(
        matches!(&accepted, Ok(milestone)
            if milestone.version().as_str() == "8.4"
                && milestone.standard_support_end() == Some(expected_date)
                && milestone.extended_support_end().is_none())
            && matches!(&rejected, Err(LifecycleInputError::InvalidEngineId)),
        "valid milestone succeeds before postgress engine rejection"
    );
    assert!(matches!(&accepted, Ok(milestone)
        if milestone.version().as_str() == "8.4"
            && milestone.standard_support_end() == Some(expected_date)
            && milestone.extended_support_end().is_none()));
}

#[kani::proof]
#[kani::unwind(48)]
fn public_parser_preserves_postgres_r2_r3_and_rejects_r02() {
    let r2_row = RdsCalendarRow {
        engine: "postgres",
        version: "17.2.4-R2",
        kind: MilestoneKind::StandardSupportEnd,
        date: "2031-04-05",
        source_id: "source:postgres:17.2.4-R2:standard",
    };
    let r2_date = match Date::from_calendar_date(2031, Month::April, 5) {
        Ok(date) => date,
        Err(_) => {
            assert!(false);
            return;
        }
    };
    let r3_date = match Date::from_calendar_date(2031, Month::October, 5) {
        Ok(date) => date,
        Err(_) => {
            assert!(false);
            return;
        }
    };

    let r2 = parse_rds_milestone(&r2_row);
    let exact_r2 = matches!(&r2, Ok(milestone)
        if milestone.engine().as_str() == "postgres"
            && milestone.version().as_str() == "17.2.4-R2"
            && milestone.kind() == MilestoneKind::StandardSupportEnd
            && milestone.date() == r2_date
            && milestone.standard_support_end() == Some(r2_date)
            && milestone.extended_support_end().is_none()
            && milestone.source_id() == r2_row.source_id);
    assert!(exact_r2);
    kani::cover!(
        exact_r2,
        "public parser accepts exact PostgreSQL 17.2.4-R2 key"
    );

    let malformed_row = RdsCalendarRow {
        version: "17.2.4-R02",
        source_id: "source:postgres:17.2.4-R02:standard",
        ..r2_row
    };
    let malformed = parse_rds_milestone(&malformed_row);
    assert_eq!(malformed, Err(LifecycleInputError::InvalidEngineVersion));
    let r2_survives_rejection = matches!(&r2, Ok(milestone)
        if milestone.engine().as_str() == "postgres"
            && milestone.version().as_str() == "17.2.4-R2"
            && milestone.kind() == MilestoneKind::StandardSupportEnd
            && milestone.date() == r2_date
            && milestone.standard_support_end() == Some(r2_date)
            && milestone.extended_support_end().is_none()
            && milestone.source_id() == r2_row.source_id);
    assert!(r2_survives_rejection);
    kani::cover!(
        matches!(&malformed, Err(LifecycleInputError::InvalidEngineVersion)),
        "public parser rejects noncanonical PostgreSQL 17.2.4-R02 key"
    );
    kani::cover!(
        r2_survives_rejection,
        "rejected R02 leaves previously accepted R2 result exact"
    );

    let r3_row = RdsCalendarRow {
        version: "17.2.4-R3",
        kind: MilestoneKind::ExtendedSupportEnd,
        date: "2031-10-05",
        source_id: "source:postgres:17.2.4-R3:extended",
        ..r2_row
    };
    let r3 = parse_rds_milestone(&r3_row);
    let exact_r3 = matches!(&r3, Ok(milestone)
        if milestone.engine().as_str() == "postgres"
            && milestone.version().as_str() == "17.2.4-R3"
            && milestone.kind() == MilestoneKind::ExtendedSupportEnd
            && milestone.date() == r3_date
            && milestone.standard_support_end().is_none()
            && milestone.extended_support_end() == Some(r3_date)
            && milestone.source_id() == r3_row.source_id);
    let distinct_versions = matches!((&r2, &r3), (Ok(r2), Ok(r3))
        if r2.version() != r3.version() && r2 != r3);
    assert!(exact_r3);
    assert!(distinct_versions);
    let recovered_after_rejection = r2_survives_rejection
        && matches!(&malformed, Err(LifecycleInputError::InvalidEngineVersion))
        && exact_r3
        && distinct_versions;
    assert!(recovered_after_rejection);
    kani::cover!(
        exact_r3,
        "public parser accepts exact PostgreSQL 17.2.4-R3 key"
    );
    kani::cover!(
        distinct_versions,
        "three-component PostgreSQL R2 and R3 keys remain distinct"
    );
    kani::cover!(
        recovered_after_rejection,
        "exact R3 milestone recovers after R02 rejection without changing R2"
    );
}

#[kani::proof]
#[kani::unwind(48)]
fn public_parser_preserves_oracle_major_and_full_version_keys_separately() {
    let oracle_major_row = RdsCalendarRow {
        engine: "oracle-ee",
        version: "19",
        kind: MilestoneKind::StandardSupportEnd,
        date: "2031-04-05",
        source_id: "source:oracle-ee:19:standard",
    };
    let oracle_full_row = RdsCalendarRow {
        engine: "oracle-ee",
        version: "19.0.0.0",
        kind: MilestoneKind::ExtendedSupportEnd,
        date: "2031-10-05",
        source_id: "source:oracle-ee:19.0.0.0:extended",
    };
    let standard_date = match Date::from_calendar_date(2031, Month::April, 5) {
        Ok(date) => date,
        Err(_) => {
            assert!(false);
            return;
        }
    };
    let extended_date = match Date::from_calendar_date(2031, Month::October, 5) {
        Ok(date) => date,
        Err(_) => {
            assert!(false);
            return;
        }
    };
    let oracle_major = parse_rds_milestone(&oracle_major_row);
    let oracle_full = parse_rds_milestone(&oracle_full_row);
    let major_is_exact = matches!(&oracle_major, Ok(value)
        if value.engine().as_str() == "oracle-ee"
            && value.version().as_str() == "19"
            && value.kind() == MilestoneKind::StandardSupportEnd
            && value.date() == standard_date
            && value.standard_support_end() == Some(standard_date)
            && value.extended_support_end().is_none()
            && value.source_id() == oracle_major_row.source_id);
    let full_is_exact = matches!(&oracle_full, Ok(value)
        if value.engine().as_str() == "oracle-ee"
            && value.version().as_str() == "19.0.0.0"
            && value.kind() == MilestoneKind::ExtendedSupportEnd
            && value.date() == extended_date
            && value.standard_support_end().is_none()
            && value.extended_support_end() == Some(extended_date)
            && value.source_id() == oracle_full_row.source_id);
    assert!(major_is_exact);
    assert!(full_is_exact);
    kani::cover!(major_is_exact, "Oracle 19 milestone is accepted exactly");
    kani::cover!(
        full_is_exact,
        "Oracle 19.0.0.0 milestone is accepted exactly"
    );
    let distinct_targets = matches!((&oracle_major, &oracle_full), (Ok(major), Ok(full))
        if major.version() != full.version() && major != full);
    assert!(distinct_targets);
    kani::cover!(
        major_is_exact && full_is_exact && distinct_targets,
        "Oracle 19 and 19.0.0.0 publish as distinct exact targets"
    );
}

fn is_oracle_cev_standard_milestone(
    milestone: &RdsMilestone,
    row: &RdsCalendarRow<'_>,
    expected_date: Date,
) -> bool {
    milestone.engine().as_str() == row.engine
        && milestone.version().as_str() == row.version
        && milestone.kind() == MilestoneKind::StandardSupportEnd
        && milestone.date() == expected_date
        && milestone.standard_support_end() == Some(expected_date)
        && milestone.extended_support_end().is_none()
        && milestone.source_id() == row.source_id
}

fn oracle_cev_is_rejected(row: &RdsCalendarRow<'_>) -> bool {
    matches!(
        parse_rds_milestone(row),
        Err(LifecycleInputError::InvalidEngineVersion)
    )
}

fn is_sqlserver_standard_milestone(
    milestone: &RdsMilestone,
    row: &RdsCalendarRow<'_>,
    expected_date: Date,
) -> bool {
    milestone.engine().as_str() == row.engine
        && milestone.version().as_str() == row.version
        && milestone.kind() == MilestoneKind::StandardSupportEnd
        && milestone.date() == expected_date
        && milestone.standard_support_end() == Some(expected_date)
        && milestone.extended_support_end().is_none()
        && milestone.source_id() == row.source_id
}

#[kani::proof]
#[kani::unwind(64)]
fn public_parser_preserves_custom_sqlserver_cevs_and_rejects_malformed_suffix_after_success() {
    let expected_date = match Date::from_calendar_date(2031, Month::April, 5) {
        Ok(date) => date,
        Err(_) => {
            assert!(false);
            return;
        }
    };
    let first_row = RdsCalendarRow {
        engine: "custom-sqlserver-ee",
        version: "15.00.4249.2.my_cevtest",
        kind: MilestoneKind::StandardSupportEnd,
        date: "2031-04-05",
        source_id: "source:custom-sqlserver-ee:15.00.4249.2.my_cevtest:standard",
    };
    let second_row = RdsCalendarRow {
        version: "16.00.4215.2.my_cev1",
        source_id: "source:custom-sqlserver-ee:16.00.4215.2.my_cev1:standard",
        ..first_row
    };
    let first = parse_rds_milestone(&first_row);
    let second = parse_rds_milestone(&second_row);
    let first_is_exact = matches!(&first, Ok(value)
        if is_sqlserver_standard_milestone(value, &first_row, expected_date));
    let second_is_exact = matches!(&second, Ok(value)
        if is_sqlserver_standard_milestone(value, &second_row, expected_date));
    assert!(first_is_exact);
    assert!(second_is_exact);
    kani::cover!(
        first_is_exact,
        "custom SQL Server accepts the 15.x CEV exactly"
    );
    kani::cover!(
        second_is_exact,
        "custom SQL Server accepts the 16.x CEV exactly"
    );
    let distinct_versions = matches!((&first, &second), (Ok(first), Ok(second))
        if first.version() != second.version() && first != second);
    assert!(distinct_versions);
    kani::cover!(
        distinct_versions,
        "custom SQL Server CEV keys remain distinct"
    );

    let malformed = parse_rds_milestone(&RdsCalendarRow {
        version: "16.00.4215.2.my_cev1.",
        source_id: "source:custom-sqlserver-ee:malformed-cev:standard",
        ..second_row
    });
    assert_eq!(malformed, Err(LifecycleInputError::InvalidEngineVersion));
    kani::cover!(
        matches!(&malformed, Err(LifecycleInputError::InvalidEngineVersion)),
        "custom SQL Server CEV with a terminal dot is rejected"
    );
    let standard_engine_rejects_cev = matches!(
        parse_rds_milestone(&RdsCalendarRow {
            engine: "sqlserver-ee",
            ..second_row
        }),
        Err(LifecycleInputError::InvalidEngineVersion)
    );
    assert!(standard_engine_rejects_cev);
    kani::cover!(
        standard_engine_rejects_cev,
        "CEV suffix is custom-engine scoped"
    );
    assert!(matches!(&second, Ok(value)
        if is_sqlserver_standard_milestone(value, &second_row, expected_date)));
}

const SQLSERVER_DEV_EE_CEV: &str = "17.00.4075.5.my-dev-cev";

const SQLSERVER_DEV_EE_TAGGED_VERSION_OVER_CEV_LIMIT: &str = concat!(
    "16.00.4215.2.v",
    "1234567890",
    "1234567890",
    "1234567890",
    "1234567",
);

#[kani::proof]
#[kani::unwind(64)]
fn public_parser_preserves_documented_sqlserver_dev_ee_cev_across_adjacent_engine_prefixes() {
    let expected_date = match Date::from_calendar_date(2031, Month::April, 5) {
        Ok(date) => date,
        Err(_) => {
            assert!(false);
            return;
        }
    };
    let documented_row = RdsCalendarRow {
        engine: "sqlserver-dev-ee",
        version: SQLSERVER_DEV_EE_CEV,
        kind: MilestoneKind::StandardSupportEnd,
        date: "2031-04-05",
        source_id: "source:sqlserver-dev-ee:17.00.4075.5.my-dev-cev:standard",
    };
    let documented = parse_rds_milestone(&documented_row);
    let documented_is_exact = matches!(&documented, Ok(value)
        if is_sqlserver_standard_milestone(value, &documented_row, expected_date));
    assert!(documented_is_exact);
    kani::cover!(
        documented_is_exact,
        "documented SQL Server Developer EE CEV is preserved"
    );

    let custom_prefix_row = RdsCalendarRow {
        engine: "custom-sqlserver-dev",
        source_id: "source:custom-sqlserver-dev:17.00.4075.5.my-dev-cev:standard",
        ..documented_row
    };
    let custom_prefix = parse_rds_milestone(&custom_prefix_row);
    let custom_prefix_is_exact = matches!(&custom_prefix, Ok(value)
        if is_sqlserver_standard_milestone(value, &custom_prefix_row, expected_date));
    assert!(custom_prefix_is_exact);
    kani::cover!(
        custom_prefix_is_exact,
        "adjacent custom Developer prefix preserves the CEV"
    );

    let tagged_dev_row = RdsCalendarRow {
        version: SQLSERVER_DEV_EE_TAGGED_VERSION_OVER_CEV_LIMIT,
        source_id: "source:sqlserver-dev-ee:16.00.4215.2.v[37 digits]:standard",
        ..documented_row
    };
    let tagged_dev = parse_rds_milestone(&tagged_dev_row);
    let tagged_dev_is_exact = matches!(&tagged_dev, Ok(value)
        if is_sqlserver_standard_milestone(value, &tagged_dev_row, expected_date));
    assert!(tagged_dev_is_exact);
    kani::cover!(
        tagged_dev_is_exact,
        "Developer EE preserves a 51-byte tagged version"
    );

    let tagged_standard_row = RdsCalendarRow {
        engine: "sqlserver-ee",
        source_id: "source:sqlserver-ee:16.00.4215.2.v[37 digits]:standard",
        ..tagged_dev_row
    };
    let tagged_standard = parse_rds_milestone(&tagged_standard_row);
    let tagged_standard_is_exact = matches!(&tagged_standard, Ok(value)
        if is_sqlserver_standard_milestone(value, &tagged_standard_row, expected_date));
    assert!(tagged_standard_is_exact);
    kani::cover!(
        tagged_standard_is_exact,
        "standard EE preserves the adjacent 51-byte tag"
    );

    let tagged_custom = parse_rds_milestone(&RdsCalendarRow {
        engine: "custom-sqlserver-dev",
        source_id: "source:custom-sqlserver-dev:16.00.4215.2.v[37 digits]:standard",
        ..tagged_dev_row
    });
    assert_eq!(
        tagged_custom,
        Err(LifecycleInputError::InvalidEngineVersion)
    );
    kani::cover!(
        matches!(
            tagged_custom,
            Err(LifecycleInputError::InvalidEngineVersion)
        ) && tagged_dev_is_exact
            && custom_prefix_is_exact,
        "custom rejects the over-limit tag after distinct Developer and custom CEV successes"
    );

    let standard_prefix = parse_rds_milestone(&RdsCalendarRow {
        engine: "sqlserver-ee",
        ..documented_row
    });
    assert_eq!(
        standard_prefix,
        Err(LifecycleInputError::InvalidEngineVersion)
    );
    kani::cover!(
        matches!(
            standard_prefix,
            Err(LifecycleInputError::InvalidEngineVersion)
        ),
        "standard SQL Server EE prefix rejects a Developer CEV"
    );

    let malformed = parse_rds_milestone(&RdsCalendarRow {
        version: "17.00.4075.5.my-dev-cev.",
        ..documented_row
    });
    assert_eq!(malformed, Err(LifecycleInputError::InvalidEngineVersion));
    kani::cover!(
        matches!(malformed, Err(LifecycleInputError::InvalidEngineVersion)) && documented_is_exact,
        "malformed adjacent CEV suffix is rejected after documented success"
    );
    assert!(matches!(&documented, Ok(value)
        if is_sqlserver_standard_milestone(value, &documented_row, expected_date)));
    assert!(matches!(&custom_prefix, Ok(value)
        if is_sqlserver_standard_milestone(value, &custom_prefix_row, expected_date)));
    assert!(matches!(&tagged_dev, Ok(value)
        if is_sqlserver_standard_milestone(value, &tagged_dev_row, expected_date)));
    assert!(matches!(&tagged_standard, Ok(value)
        if is_sqlserver_standard_milestone(value, &tagged_standard_row, expected_date)));
}

fn sqlserver_edition_pair(developer_se: bool) -> (&'static str, &'static str) {
    if developer_se {
        ("sqlserver-dev-se", "sqlserver-se")
    } else {
        ("sqlserver-dev-ee", "sqlserver-ee")
    }
}

fn sqlserver_standard_support_row<'a>(engine: &'a str, version: &'a str) -> RdsCalendarRow<'a> {
    RdsCalendarRow {
        engine,
        version,
        kind: MilestoneKind::StandardSupportEnd,
        date: "2031-04-05",
        source_id: "source:sqlserver:developer-version:standard",
    }
}

fn is_exact_sqlserver_milestone(
    result: &Result<RdsMilestone, LifecycleInputError>,
    row: &RdsCalendarRow<'_>,
) -> bool {
    matches!(
        (result, Date::from_calendar_date(2031, Month::April, 5)),
        (Ok(value), Ok(expected_date)) if is_sqlserver_standard_milestone(value, row, expected_date)
    )
}

#[kani::proof]
#[kani::unwind(64)]
fn public_parser_preserves_sqlserver_developer_edition_cevs() {
    let developer_se: bool = kani::any();
    let (developer, ordinary) = sqlserver_edition_pair(developer_se);
    let version = if developer_se {
        "17.00.4075.5.cev-dev-se-ss2025-cu8"
    } else {
        SQLSERVER_DEV_EE_CEV
    };
    let row = sqlserver_standard_support_row(developer, version);
    let parsed = parse_rds_milestone(&row);
    let rejected = parse_rds_milestone(&RdsCalendarRow {
        engine: ordinary,
        ..row
    });
    assert_eq!(rejected, Err(LifecycleInputError::InvalidEngineVersion));
    let preserved = is_exact_sqlserver_milestone(&parsed, &row);
    assert!(preserved);
    kani::cover!(
        developer_se && preserved && rejected.is_err(),
        "Developer SE CEV is rejected by ordinary SE"
    );
    kani::cover!(
        !developer_se && preserved && rejected.is_err(),
        "Developer EE CEV is rejected by ordinary EE"
    );
}

const SQLSERVER_DEVELOPER_CEV_61_BYTES: &str = concat!(
    "17.00.4075.5.",
    "abcdefghijklmnopqrstuvwxyz",
    "abcdefghijklmnopqrstuv",
);

#[kani::proof]
#[kani::unwind(64)]
fn public_parser_enforces_sqlserver_developer_cev_version_limit() {
    let developer_se: bool = kani::any();
    let (developer, _) = sqlserver_edition_pair(developer_se);
    let len: u8 = kani::any();
    kani::assume(matches!(len, 51 | 60 | 61));
    let Some(version) = SQLSERVER_DEVELOPER_CEV_61_BYTES.get(..usize::from(len)) else {
        assert!(false);
        return;
    };
    let row = sqlserver_standard_support_row(developer, version);
    let parsed = parse_rds_milestone(&row);
    if len == 61 {
        assert_eq!(parsed, Err(LifecycleInputError::InvalidEngineVersion));
    } else {
        assert!(is_exact_sqlserver_milestone(&parsed, &row));
    }
    kani::cover!(
        developer_se && len == 51 && parsed.is_ok(),
        "Developer SE accepts a 51-byte CEV"
    );
    kani::cover!(
        developer_se && len == 60 && parsed.is_ok(),
        "Developer SE accepts a 60-byte CEV"
    );
    kani::cover!(
        developer_se && len == 61 && parsed.is_err(),
        "Developer SE rejects a 61-byte CEV"
    );
    kani::cover!(
        !developer_se && len == 51 && parsed.is_ok(),
        "Developer EE accepts a 51-byte CEV"
    );
    kani::cover!(
        !developer_se && len == 60 && parsed.is_ok(),
        "Developer EE accepts a 60-byte CEV"
    );
    kani::cover!(
        !developer_se && len == 61 && parsed.is_err(),
        "Developer EE rejects a 61-byte CEV"
    );
}

const SQLSERVER_DEVELOPER_CEV_WITH_51_BYTE_SUFFIX: &str = concat!(
    "1.00.1.2.",
    "abcdefghijklmnopqrstuvwxyz",
    "abcdefghijklmnopqrstuvwxy",
);

#[kani::proof]
#[kani::unwind(64)]
fn public_parser_enforces_sqlserver_developer_cev_suffix_limit_below_total_limit() {
    let developer_se: bool = kani::any();
    let (developer, _) = sqlserver_edition_pair(developer_se);
    let over_limit: bool = kani::any();
    let len = if over_limit { 60 } else { 59 };
    let Some(version) = SQLSERVER_DEVELOPER_CEV_WITH_51_BYTE_SUFFIX.get(..len) else {
        assert!(false, "Developer suffix fixture must have 60 bytes");
        return;
    };
    let row = sqlserver_standard_support_row(developer, version);
    let parsed = parse_rds_milestone(&row);
    let exact = is_exact_sqlserver_milestone(&parsed, &row);
    let rejected = parsed == Err(LifecycleInputError::InvalidEngineVersion);
    if over_limit {
        assert!(rejected);
    } else {
        assert!(exact);
    }
    kani::cover!(
        developer_se && !over_limit && exact,
        "Developer SE admits a 50-byte suffix"
    );
    kani::cover!(
        !developer_se && !over_limit && exact,
        "Developer EE admits a 50-byte suffix"
    );
    kani::cover!(
        developer_se && over_limit && rejected,
        "Developer SE rejects a 51-byte suffix"
    );
    kani::cover!(
        !developer_se && over_limit && rejected,
        "Developer EE rejects a 51-byte suffix"
    );
}

#[kani::proof]
#[kani::unwind(64)]
fn public_parser_enforces_custom_sqlserver_cev_version_limit() {
    let Some(at_limit) = SQLSERVER_DEVELOPER_CEV_61_BYTES.get(..50) else {
        assert!(false, "CEV fixture must have at least 50 bytes");
        return;
    };
    let Some(over_limit) = SQLSERVER_DEVELOPER_CEV_61_BYTES.get(..51) else {
        assert!(false, "CEV fixture must have at least 51 bytes");
        return;
    };
    let row = sqlserver_standard_support_row("custom-sqlserver-ee", at_limit);
    let admitted = parse_rds_milestone(&row);
    let rejected = parse_rds_milestone(&RdsCalendarRow {
        version: over_limit,
        ..row
    });
    let exact = is_exact_sqlserver_milestone(&admitted, &row);
    assert!(exact);
    assert_eq!(rejected, Err(LifecycleInputError::InvalidEngineVersion));
    kani::cover!(
        exact && rejected.is_err(),
        "Custom keeps the 50-byte CEV but rejects 51 bytes"
    );
}

const SQLSERVER_TAGGED_VERSION_61_BYTES: &str = concat!(
    "17.00.4075.5.v",
    "12345678901234567890123456789012345678901234567",
);

#[kani::proof]
#[kani::unwind(64)]
fn public_parser_keeps_sqlserver_numeric_tags_separate_from_cev_limits() {
    assert_eq!(SQLSERVER_TAGGED_VERSION_61_BYTES.len(), 61);
    let developer_se: bool = kani::any();
    let (developer, ordinary) = sqlserver_edition_pair(developer_se);
    let developer_row =
        sqlserver_standard_support_row(developer, SQLSERVER_TAGGED_VERSION_61_BYTES);
    let ordinary_row = RdsCalendarRow {
        engine: ordinary,
        ..developer_row
    };
    let developer_parsed = parse_rds_milestone(&developer_row);
    let ordinary_parsed = parse_rds_milestone(&ordinary_row);
    let custom = parse_rds_milestone(&RdsCalendarRow {
        engine: "custom-sqlserver-dev",
        ..developer_row
    });
    assert_eq!(custom, Err(LifecycleInputError::InvalidEngineVersion));
    let preserved = is_exact_sqlserver_milestone(&developer_parsed, &developer_row)
        && is_exact_sqlserver_milestone(&ordinary_parsed, &ordinary_row);
    assert!(preserved);
    kani::cover!(
        developer_se && preserved && custom.is_err(),
        "Developer and ordinary SE accept the numeric tag rejected by Custom"
    );
    kani::cover!(
        !developer_se && preserved && custom.is_err(),
        "Developer and ordinary EE accept the numeric tag rejected by Custom"
    );
}

const SQLSERVER_TAGGED_VERSION_257_BYTES: &str = concat!(
    "17.00.4075.5.v",
    "1234567890123456789012345678901234567890",
    "1234567890123456789012345678901234567890",
    "1234567890123456789012345678901234567890",
    "1234567890123456789012345678901234567890",
    "1234567890123456789012345678901234567890",
    "1234567890123456789012345678901234567890",
    "123",
);

#[kani::proof]
#[kani::unwind(258)]
fn public_parser_enforces_calendar_length_cap_on_sqlserver_numeric_tag() {
    assert_eq!(SQLSERVER_TAGGED_VERSION_257_BYTES.len(), 257);
    let Some(at_limit) = SQLSERVER_TAGGED_VERSION_257_BYTES.get(..256) else {
        assert!(false, "tag fixture must contain the 256-byte prefix");
        return;
    };
    let row = sqlserver_standard_support_row("sqlserver-dev-se", at_limit);
    let admitted = parse_rds_milestone(&row);
    let rejected = parse_rds_milestone(&RdsCalendarRow {
        version: SQLSERVER_TAGGED_VERSION_257_BYTES,
        ..row
    });
    let exact = is_exact_sqlserver_milestone(&admitted, &row);
    assert!(exact);
    assert_eq!(rejected, Err(LifecycleInputError::InvalidEngineVersion));
    kani::cover!(
        exact && rejected.is_err(),
        "numeric tag reaches 256 bytes but not 257"
    );
}

const ORACLE_CEV_VERSION_AT_LIMIT: &str = concat!(
    "19.",
    "aaaaaaaaaa",
    "aaaaaaaaaa",
    "aaaaaaaaaa",
    "aaaaaaaaaa",
    "aaaaaaa",
);
const ORACLE_CEV_VERSION_OVER_LIMIT: &str = concat!(
    "19.",
    "aaaaaaaaaa",
    "aaaaaaaaaa",
    "aaaaaaaaaa",
    "aaaaaaaaaa",
    "aaaaaaaa",
);
const ORACLE_CEV_CUSTOMIZED_STRING_OVER_LIMIT: &str = concat!(
    "19.",
    "aaaaaaaaaa",
    "aaaaaaaaaa",
    "aaaaaaaaaa",
    "aaaaaaaaaa",
    "aaaaaaaaaaa",
);

#[kani::proof]
#[kani::unwind(64)]
fn public_parser_accepts_custom_oracle_cevs_and_preserves_numeric_ru() {
    let expected_standard_date = match Date::from_calendar_date(2031, Month::April, 5) {
        Ok(date) => date,
        Err(_) => {
            assert!(false);
            return;
        }
    };
    let expected_extended_date = match Date::from_calendar_date(2031, Month::October, 5) {
        Ok(date) => date,
        Err(_) => {
            assert!(false);
            return;
        }
    };
    let my_cev_row = RdsCalendarRow {
        engine: "custom-oracle-ee",
        version: "19.my_cev1",
        kind: MilestoneKind::StandardSupportEnd,
        date: "2031-04-05",
        source_id: "source:custom-oracle-ee:19.my_cev1:standard",
    };
    let cdb_cev_row = RdsCalendarRow {
        engine: "custom-oracle-ee-cdb",
        version: "19.cdb_cev1",
        source_id: "source:custom-oracle-ee-cdb:19.cdb_cev1:standard",
        ..my_cev_row
    };
    let custom_numeric_row = RdsCalendarRow {
        engine: "custom-oracle-ee",
        version: "19.0.0",
        source_id: "source:custom-oracle-ee:19.0.0:standard",
        ..my_cev_row
    };
    let maximum_row = RdsCalendarRow {
        version: ORACLE_CEV_VERSION_AT_LIMIT,
        source_id: "source:custom-oracle-ee:maximum-cev:standard",
        ..my_cev_row
    };
    let my_cev = parse_rds_milestone(&my_cev_row);
    let cdb_cev = parse_rds_milestone(&cdb_cev_row);
    let custom_numeric = parse_rds_milestone(&custom_numeric_row);
    let maximum = parse_rds_milestone(&maximum_row);
    let my_cev_is_exact = matches!(&my_cev, Ok(value)
        if is_oracle_cev_standard_milestone(value, &my_cev_row, expected_standard_date));
    let cdb_cev_is_exact = matches!(&cdb_cev, Ok(value)
        if is_oracle_cev_standard_milestone(value, &cdb_cev_row, expected_standard_date));
    let custom_numeric_is_exact = matches!(&custom_numeric, Ok(value)
        if is_oracle_cev_standard_milestone(value, &custom_numeric_row, expected_standard_date));
    let maximum_is_exact = matches!(&maximum, Ok(value)
        if is_oracle_cev_standard_milestone(value, &maximum_row, expected_standard_date));
    assert!(my_cev_is_exact);
    assert!(cdb_cev_is_exact);
    assert!(custom_numeric_is_exact);
    assert!(maximum_is_exact);
    kani::cover!(my_cev_is_exact, "custom Oracle accepts 19.my_cev1 exactly");
    kani::cover!(
        cdb_cev_is_exact,
        "custom Oracle CDB accepts 19.cdb_cev1 exactly"
    );
    kani::cover!(
        custom_numeric_is_exact,
        "custom Oracle accepts 19.0.0 exactly"
    );
    kani::cover!(maximum_is_exact, "custom Oracle accepts a 50-byte CEV");

    let standard_oracle_rejects_my_cev = oracle_cev_is_rejected(&RdsCalendarRow {
        engine: "oracle-ee",
        ..my_cev_row
    });
    let standard_oracle_rejects_cdb_cev = oracle_cev_is_rejected(&RdsCalendarRow {
        engine: "oracle-ee-cdb",
        ..cdb_cev_row
    });
    let standard_oracle_rejects_numeric_cev = oracle_cev_is_rejected(&RdsCalendarRow {
        engine: "oracle-ee",
        ..custom_numeric_row
    });
    assert!(standard_oracle_rejects_my_cev);
    assert!(standard_oracle_rejects_cdb_cev);
    assert!(standard_oracle_rejects_numeric_cev);
    kani::cover!(
        standard_oracle_rejects_my_cev,
        "19.my_cev1 is rejected for a standard Oracle engine"
    );
    kani::cover!(
        standard_oracle_rejects_cdb_cev,
        "19.cdb_cev1 is rejected for a standard Oracle CDB engine"
    );
    kani::cover!(
        standard_oracle_rejects_numeric_cev,
        "19.0.0 is rejected for a standard Oracle engine"
    );

    let numeric_ru_row = RdsCalendarRow {
        engine: "oracle-ee",
        version: "19.0.0.0.ru-2026-10.mrp-2026-11.r1",
        kind: MilestoneKind::ExtendedSupportEnd,
        date: "2031-10-05",
        source_id: "source:oracle-ee:19.0.0.0.ru-2026-10.mrp-2026-11.r1:extended",
    };
    let numeric_ru = parse_rds_milestone(&numeric_ru_row);
    let numeric_ru_is_exact = matches!(&numeric_ru, Ok(value)
        if value.engine().as_str() == numeric_ru_row.engine
            && value.version().as_str() == numeric_ru_row.version
            && value.kind() == numeric_ru_row.kind
            && value.date() == expected_extended_date
            && value.standard_support_end().is_none()
            && value.extended_support_end() == Some(expected_extended_date)
            && value.source_id() == numeric_ru_row.source_id);
    assert!(numeric_ru_is_exact);
    kani::cover!(
        numeric_ru_is_exact,
        "numeric Oracle RU release remains accepted exactly"
    );
}

#[kani::proof]
#[kani::unwind(64)]
fn public_parser_rejects_malformed_custom_oracle_cevs_after_success() {
    let expected_date = match Date::from_calendar_date(2031, Month::April, 5) {
        Ok(date) => date,
        Err(_) => {
            assert!(false);
            return;
        }
    };
    let valid_row = RdsCalendarRow {
        engine: "custom-oracle-ee",
        version: "19.my_cev1",
        kind: MilestoneKind::StandardSupportEnd,
        date: "2031-04-05",
        source_id: "source:custom-oracle-ee:19.my_cev1:standard",
    };
    let valid = parse_rds_milestone(&valid_row);
    let valid_is_exact = matches!(&valid, Ok(value)
        if is_oracle_cev_standard_milestone(value, &valid_row, expected_date));
    assert!(valid_is_exact);
    kani::cover!(
        valid_is_exact,
        "valid custom Oracle CEV precedes malformed keys"
    );

    let consecutive_periods = oracle_cev_is_rejected(&RdsCalendarRow {
        version: "19..cdb_cev1",
        ..valid_row
    });
    let empty_custom_string = oracle_cev_is_rejected(&RdsCalendarRow {
        version: "19.",
        ..valid_row
    });
    let terminal_dot_after_nonempty_custom_string = oracle_cev_is_rejected(&RdsCalendarRow {
        version: "19.my_cev1.",
        ..valid_row
    });
    let uppercase_custom_string = oracle_cev_is_rejected(&RdsCalendarRow {
        version: "19.My_cev1",
        ..valid_row
    });
    let oversized_custom_string = oracle_cev_is_rejected(&RdsCalendarRow {
        version: ORACLE_CEV_VERSION_OVER_LIMIT,
        ..valid_row
    });
    let customized_string_over_limit = oracle_cev_is_rejected(&RdsCalendarRow {
        version: ORACLE_CEV_CUSTOMIZED_STRING_OVER_LIMIT,
        ..valid_row
    });
    assert!(consecutive_periods);
    assert!(empty_custom_string);
    assert!(terminal_dot_after_nonempty_custom_string);
    assert!(uppercase_custom_string);
    assert!(oversized_custom_string);
    assert!(customized_string_over_limit);
    kani::cover!(
        consecutive_periods,
        "consecutive Oracle CEV periods are rejected"
    );
    kani::cover!(
        empty_custom_string,
        "empty Oracle CEV customized string is rejected"
    );
    kani::cover!(
        terminal_dot_after_nonempty_custom_string,
        "Oracle CEV with a terminal dot after a nonempty string is rejected"
    );
    kani::cover!(
        uppercase_custom_string,
        "uppercase Oracle CEV characters are rejected"
    );
    kani::cover!(oversized_custom_string, "a 51-byte Oracle CEV is rejected");
    kani::cover!(
        customized_string_over_limit,
        "Oracle CEV customized strings longer than 50 bytes are rejected"
    );
    assert!(matches!(&valid, Ok(value)
        if is_oracle_cev_standard_milestone(value, &valid_row, expected_date)));
    kani::cover!(
        terminal_dot_after_nonempty_custom_string
            && matches!(&valid, Ok(value)
                if is_oracle_cev_standard_milestone(value, &valid_row, expected_date)),
        "terminal-dot rejection leaves the prior exact Oracle CEV intact"
    );
}

#[kani::proof]
#[kani::unwind(48)]
fn public_parser_preserves_oracle_mrp_and_spb_keys_and_rejects_bad_month_after_success() {
    let mrp_row = RdsCalendarRow {
        engine: "oracle-ee",
        version: "19.0.0.0.ru-2026-10.mrp-2026-11.r1",
        kind: MilestoneKind::StandardSupportEnd,
        date: "2031-04-05",
        source_id: "source:oracle-ee:19.0.0.0.ru-2026-10.mrp-2026-11.r1:standard",
    };
    let spb_row = RdsCalendarRow {
        engine: "oracle-ee",
        version: "19.0.0.0.ru-2026-10.spb-1.r1",
        kind: MilestoneKind::ExtendedSupportEnd,
        date: "2031-10-05",
        source_id: "source:oracle-ee:19.0.0.0.ru-2026-10.spb-1.r1:extended",
    };
    let standard_date = match Date::from_calendar_date(2031, Month::April, 5) {
        Ok(date) => date,
        Err(_) => {
            assert!(false);
            return;
        }
    };
    let extended_date = match Date::from_calendar_date(2031, Month::October, 5) {
        Ok(date) => date,
        Err(_) => {
            assert!(false);
            return;
        }
    };
    let mrp = parse_rds_milestone(&mrp_row);
    let spb = parse_rds_milestone(&spb_row);
    let mrp_is_exact = matches!(&mrp, Ok(value)
        if value.engine().as_str() == "oracle-ee"
            && value.version().as_str() == mrp_row.version
            && value.kind() == MilestoneKind::StandardSupportEnd
            && value.date() == standard_date
            && value.standard_support_end() == Some(standard_date)
            && value.extended_support_end().is_none()
            && value.source_id() == mrp_row.source_id);
    let spb_is_exact = matches!(&spb, Ok(value)
        if value.engine().as_str() == "oracle-ee"
            && value.version().as_str() == spb_row.version
            && value.kind() == MilestoneKind::ExtendedSupportEnd
            && value.date() == extended_date
            && value.standard_support_end().is_none()
            && value.extended_support_end() == Some(extended_date)
            && value.source_id() == spb_row.source_id);
    let distinct_keys = matches!((&mrp, &spb), (Ok(mrp), Ok(spb))
        if mrp.version() != spb.version() && mrp != spb);
    assert!(mrp_is_exact && spb_is_exact && distinct_keys);
    kani::cover!(
        mrp_is_exact && spb_is_exact && distinct_keys,
        "Oracle MRP and SPB keys publish exact, distinct milestone results"
    );

    let malformed_row = RdsCalendarRow {
        version: "19.0.0.0.ru-2026-13.mrp-2026-11.r1",
        ..mrp_row
    };
    let rejected = parse_rds_milestone(&malformed_row);
    assert_eq!(rejected, Err(LifecycleInputError::InvalidEngineVersion));
    let prior_results_preserved = matches!(&mrp, Ok(value)
        if value.version().as_str() == mrp_row.version
            && value.kind() == MilestoneKind::StandardSupportEnd
            && value.date() == standard_date
            && value.standard_support_end() == Some(standard_date)
            && value.extended_support_end().is_none())
        && matches!(&spb, Ok(value)
            if value.version().as_str() == spb_row.version
                && value.kind() == MilestoneKind::ExtendedSupportEnd
                && value.date() == extended_date
                && value.standard_support_end().is_none()
                && value.extended_support_end() == Some(extended_date));
    assert!(prior_results_preserved);
    kani::cover!(
        matches!(&rejected, Err(LifecycleInputError::InvalidEngineVersion))
            && prior_results_preserved,
        "typed Oracle version rejection preserves prior exact milestone results"
    );
}

#[kani::proof]
#[kani::unwind(32)]
fn public_parser_accepts_documented_aws_aurora_keys_and_milestones() {
    let mysql_revision = RdsCalendarRow {
        engine: "mysql",
        version: "8.0.46-RDS.20260624",
        kind: MilestoneKind::ExtendedSupportEnd,
        date: "2027-07-31",
        source_id: "source:mysql:8.0.46-RDS.20260624:extended",
    };
    let mysql = parse_rds_milestone(&mysql_revision);
    let mysql_date = match Date::from_calendar_date(2027, Month::July, 31) {
        Ok(date) => date,
        Err(_) => {
            assert!(false);
            return;
        }
    };
    assert!(matches!(&mysql, Ok(value)
        if value.version().as_str() == "8.0.46-RDS.20260624"
            && value.kind() == MilestoneKind::ExtendedSupportEnd
            && value.date() == mysql_date));

    let aurora_release = RdsCalendarRow {
        engine: "aurora-mysql",
        version: "3.04.0",
        kind: MilestoneKind::StandardSupportEnd,
        date: "2026-10-31",
        source_id: "source:aurora-mysql:3.04.0:standard",
    };
    let aurora = parse_rds_milestone(&aurora_release);
    let aurora_date = match Date::from_calendar_date(2026, Month::October, 31) {
        Ok(date) => date,
        Err(_) => {
            assert!(false);
            return;
        }
    };
    assert!(matches!(&aurora, Ok(value)
        if value.version().as_str() == "3.04.0"
            && value.standard_support_end() == Some(aurora_date)));

    let limitless = RdsCalendarRow {
        engine: "aurora-postgresql",
        version: "16.11-limitless",
        kind: MilestoneKind::StandardSupportEnd,
        date: "2031-04-05",
        source_id: "source:aurora-postgresql:16.11-limitless:standard",
    };
    let limitless_result = parse_rds_milestone(&limitless);
    let limitless_date = match Date::from_calendar_date(2031, Month::April, 5) {
        Ok(date) => date,
        Err(_) => {
            assert!(false);
            return;
        }
    };
    assert!(matches!(&limitless_result, Ok(value)
        if value.version().as_str() == "16.11-limitless"
            && value.date() == limitless_date));
}

#[kani::proof]
#[kani::unwind(32)]
fn public_parser_preserves_aurora_mysql_vendor_key() {
    let aurora_row = RdsCalendarRow {
        engine: "aurora-mysql",
        version: "8.0.mysql_aurora.3.04.0",
        kind: MilestoneKind::StandardSupportEnd,
        date: "2031-04-05",
        source_id: "source:aurora-mysql:8.0.mysql_aurora.3.04.0:standard",
    };
    let aurora_date = match Date::from_calendar_date(2031, Month::April, 5) {
        Ok(date) => date,
        Err(_) => {
            assert!(false);
            return;
        }
    };
    let aurora = parse_rds_milestone(&aurora_row);
    assert!(matches!(&aurora, Ok(value)
        if value.engine().as_str() == "aurora-mysql"
            && value.version().as_str() == "8.0.mysql_aurora.3.04.0"
            && value.kind() == MilestoneKind::StandardSupportEnd
            && value.date() == aurora_date));
    kani::cover!(matches!(&aurora, Ok(_)), "Aurora MySQL vendor key accepted");
}

#[kani::proof]
#[kani::unwind(32)]
fn public_parser_preserves_adjacent_aurora_mysql_84_keys_and_rejects_neighbors() {
    let expected_date = (2031, Month::April, 5);
    let seven_row = RdsCalendarRow {
        engine: "aurora-mysql",
        version: "8.4.mysql_aurora.8.4.7",
        kind: MilestoneKind::StandardSupportEnd,
        date: "2031-04-05",
        source_id: "source:aurora-mysql:8.4:standard",
    };
    let eight_row = RdsCalendarRow {
        version: "8.4.mysql_aurora.8.4.8",
        ..seven_row
    };
    let forward: bool = kani::any();
    let (first_row, second_row) = if forward {
        (&seven_row, &eight_row)
    } else {
        (&eight_row, &seven_row)
    };
    let (Ok(first), Ok(second)) = (
        parse_rds_milestone(first_row),
        parse_rds_milestone(second_row),
    ) else {
        assert!(false, "both adjacent Aurora releases must be admitted");
        return;
    };
    let projected = rds_calendar_projects_exactly(
        &[LifecycleSignal::Rds(&first), LifecycleSignal::Rds(&second)],
        [(&seven_row, expected_date), (&eight_row, expected_date)],
    );
    assert!(projected);
    kani::cover!(
        forward && projected,
        "forward input publishes both exact Aurora releases"
    );
    kani::cover!(
        !forward && projected,
        "reversed input publishes both exact Aurora releases"
    );

    let bare_revision_one_row = RdsCalendarRow {
        version: "8.4.7.1",
        source_id: "source:aurora-mysql:8.4.7.1:standard",
        ..seven_row
    };
    let bare_revision_two_row = RdsCalendarRow {
        version: "8.4.7.2",
        source_id: "source:aurora-mysql:8.4.7.2:standard",
        ..seven_row
    };
    let (Ok(bare_revision_one), Ok(bare_revision_two)) = (
        parse_rds_milestone(&bare_revision_one_row),
        parse_rds_milestone(&bare_revision_two_row),
    ) else {
        assert!(
            false,
            "adjacent bare Aurora MySQL revisions must be admitted"
        );
        return;
    };
    let bare_revision_projection = rds_calendar_projects_exactly(
        &[
            LifecycleSignal::Rds(&bare_revision_one),
            LifecycleSignal::Rds(&bare_revision_two),
        ],
        [
            (&bare_revision_one_row, expected_date),
            (&bare_revision_two_row, expected_date),
        ],
    );
    assert!(bare_revision_projection);
    assert!(is_exact_rds_milestone(
        &bare_revision_one,
        &bare_revision_one_row,
        expected_date,
    ));
    assert!(is_exact_rds_milestone(
        &bare_revision_two,
        &bare_revision_two_row,
        expected_date,
    ));
    assert_ne!(bare_revision_one.version(), bare_revision_two.version());
    kani::cover!(
        bare_revision_projection,
        "adjacent bare Aurora MySQL 8.4 revisions preserve exact entries"
    );

    let padded_revision_row = RdsCalendarRow {
        version: "8.4.7.01",
        ..bare_revision_one_row
    };
    let rejected_padded_revision = parse_rds_milestone(&padded_revision_row);
    assert_eq!(
        rejected_padded_revision,
        Err(LifecycleInputError::InvalidEngineVersion)
    );
    assert!(is_exact_rds_milestone(
        &bare_revision_one,
        &bare_revision_one_row,
        expected_date,
    ));
    kani::cover!(
        bare_revision_projection
            && rejected_padded_revision == Err(LifecycleInputError::InvalidEngineVersion),
        "padded bare Aurora MySQL revision rejected after exact adjacent entries"
    );

    let zero_revision_row = RdsCalendarRow {
        version: "8.4.7.0",
        ..bare_revision_one_row
    };
    let rejected_zero_revision = parse_rds_milestone(&zero_revision_row);
    assert_eq!(
        rejected_zero_revision,
        Err(LifecycleInputError::InvalidEngineVersion)
    );
    assert!(is_exact_rds_milestone(
        &bare_revision_one,
        &bare_revision_one_row,
        expected_date,
    ));
    kani::cover!(
        bare_revision_projection
            && rejected_zero_revision == Err(LifecycleInputError::InvalidEngineVersion),
        "zero bare Aurora MySQL revision rejected after exact adjacent entries"
    );
    let (version, error) = match case {
        0 => (
            "8.4.mysql_aurora.8.5.7",
            LifecycleInputError::InvalidEngineVersion,
        ),
        1 => (
            "8.4.mysql_aurora.8.4.07",
            LifecycleInputError::InvalidEngineVersion,
        ),
        2 => (
            "8.4.mysql_aurora.8.4.x",
            LifecycleInputError::AmbiguousEngineVersion,
        ),
        _ => (
            "8.4.mysql_aurora.8.4.*",
            LifecycleInputError::AmbiguousEngineVersion,
        ),
    };
    let rejected = parse_rds_milestone(&RdsCalendarRow {
        version,
        ..seven_row
    });
    assert_eq!(rejected, Err(error));
    assert!(is_exact_rds_milestone(&first, first_row, expected_date));
    assert!(is_exact_rds_milestone(&second, second_row, expected_date));
    kani::cover!(
        projected && rejected == Err(LifecycleInputError::InvalidEngineVersion),
        "malformed neighbor rejected after exact projection"
    );
    kani::cover!(
        projected && rejected == Err(LifecycleInputError::AmbiguousEngineVersion),
        "ambiguous neighbor rejected after exact projection"
    );
}

#[kani::proof]
#[kani::unwind(32)]
fn public_parser_accepts_only_exact_aurora_mysql_30501_bare_and_prefixed_keys() {
    let expected_date = match Date::from_calendar_date(2031, Month::April, 5) {
        Ok(date) => date,
        Err(_) => {
            assert!(false);
            return;
        }
    };
    let bare_row = RdsCalendarRow {
        engine: "aurora-mysql",
        version: "3.05.0.1",
        kind: MilestoneKind::StandardSupportEnd,
        date: "2031-04-05",
        source_id: "source:aurora-mysql:hotfix:standard",
    };
    let prefixed_row = RdsCalendarRow {
        version: "8.0.mysql_aurora.3.05.0.1",
        ..bare_row
    };
    let bare = parse_rds_milestone(&bare_row);
    let prefixed = parse_rds_milestone(&prefixed_row);
    let exact_hotfix_pair = matches!((&bare, &prefixed), (Ok(bare), Ok(prefixed))
        if is_aurora_mysql_standard_milestone(
            bare, bare_row.version, expected_date, bare_row.source_id
        ) && is_aurora_mysql_standard_milestone(
            prefixed, prefixed_row.version, expected_date, prefixed_row.source_id
        ) && bare.version() != prefixed.version()
            && bare != prefixed);
    assert!(exact_hotfix_pair);
    kani::cover!(
        exact_hotfix_pair,
        "exact bare and prefixed Aurora MySQL 3.05.0.1 keys accepted"
    );

    let bare_neighbor = parse_rds_milestone(&RdsCalendarRow {
        version: "3.05.0.2",
        ..bare_row
    });
    assert_eq!(
        bare_neighbor,
        Err(LifecycleInputError::InvalidEngineVersion)
    );
    kani::cover!(
        matches!(
            &bare_neighbor,
            Err(LifecycleInputError::InvalidEngineVersion)
        ),
        "bare non-hotfix neighbor rejected"
    );
    let prefixed_neighbor = parse_rds_milestone(&RdsCalendarRow {
        version: "8.0.mysql_aurora.3.05.0.2",
        ..bare_row
    });
    assert_eq!(
        prefixed_neighbor,
        Err(LifecycleInputError::InvalidEngineVersion)
    );
    kani::cover!(
        matches!(
            &prefixed_neighbor,
            Err(LifecycleInputError::InvalidEngineVersion)
        ),
        "prefixed non-hotfix neighbor rejected"
    );
    let bare_zero_padded = parse_rds_milestone(&RdsCalendarRow {
        version: "3.05.0.01",
        ..bare_row
    });
    assert_eq!(
        bare_zero_padded,
        Err(LifecycleInputError::InvalidEngineVersion)
    );
    kani::cover!(
        matches!(
            &bare_zero_padded,
            Err(LifecycleInputError::InvalidEngineVersion)
        ),
        "bare zero-padded hotfix rejected"
    );
    assert!(matches!((&bare, &prefixed), (Ok(bare), Ok(prefixed))
        if is_aurora_mysql_standard_milestone(
            bare, bare_row.version, expected_date, bare_row.source_id
        ) && is_aurora_mysql_standard_milestone(
            prefixed, prefixed_row.version, expected_date, prefixed_row.source_id
        ) && bare != prefixed));
}

#[kani::proof]
#[kani::unwind(32)]
fn public_parser_classifies_symbolic_ascii_byte_mutations_of_bare_aurora_mysql_hotfix() {
    let mut mutated = *b"3.05.0.1";
    let Some((index, replacement, unchanged)) = symbolic_ascii_substitution(&mut mutated) else {
        return;
    };
    let expected = match (index, replacement) {
        _ if unchanged => Ok(()),
        (1, b'0'..=b'9') => Ok(()),
        (0 | 5 | 7, b'x' | b'X' | b'*') => Err(LifecycleInputError::AmbiguousEngineVersion),
        _ => Err(LifecycleInputError::InvalidEngineVersion),
    };
    let Some(outcome) =
        assert_symbolic_aurora_mysql_hotfix_mutation("3.05.0.1", &mutated, expected)
    else {
        return;
    };
    let accepted = outcome.is_ok();
    let invalid = outcome == Err(LifecycleInputError::InvalidEngineVersion);
    let ambiguous = outcome == Err(LifecycleInputError::AmbiguousEngineVersion);
    kani::cover!(
        index == 0 && unchanged && accepted,
        "unchanged leading bare hotfix byte accepted"
    );
    kani::cover!(
        index == 7 && unchanged && accepted,
        "unchanged trailing bare hotfix byte accepted"
    );
    kani::cover!(
        index == 1 && unchanged && accepted,
        "unchanged bare hotfix separator accepted"
    );
    kani::cover!(
        index == 1 && replacement == b'4' && accepted,
        "canonical three-part 3405.0.1 mutation accepted"
    );
    kani::cover!(
        index == 1 && !unchanged && invalid,
        "invalid first bare separator substitution rejected"
    );
    kani::cover!(
        index == 4 && !unchanged && invalid,
        "second bare separator substitution rejected"
    );
    kani::cover!(
        index == 6 && !unchanged && invalid,
        "third bare separator substitution rejected"
    );
    kani::cover!(
        index == 5 && replacement == b'1' && invalid,
        "3.05.1.1 rejected"
    );
    kani::cover!(
        index == 7 && replacement == b'9' && invalid,
        "3.05.0.9 rejected"
    );
    kani::cover!(
        index == 0 && replacement == b'x' && ambiguous,
        "bare hotfix mutation to a leading wildcard rejected as ambiguous"
    );
}

#[kani::proof]
#[kani::unwind(32)]
fn public_parser_classifies_symbolic_ascii_byte_mutations_of_prefixed_aurora_mysql_hotfix() {
    let mut mutated = *b"8.0.mysql_aurora.3.05.0.1";
    let Some((index, replacement, unchanged)) = symbolic_ascii_substitution(&mut mutated) else {
        return;
    };
    let expected = match (index, replacement) {
        _ if unchanged => Ok(()),
        (0 | 2 | 17 | 22 | 24, b'x' | b'X' | b'*') => {
            Err(LifecycleInputError::AmbiguousEngineVersion)
        }
        _ => Err(LifecycleInputError::InvalidEngineVersion),
    };
    let Some(outcome) = assert_symbolic_aurora_mysql_hotfix_mutation(
        "8.0.mysql_aurora.3.05.0.1",
        &mutated,
        expected,
    ) else {
        return;
    };
    let accepted = outcome.is_ok();
    let invalid = outcome == Err(LifecycleInputError::InvalidEngineVersion);
    let ambiguous = outcome == Err(LifecycleInputError::AmbiguousEngineVersion);
    kani::cover!(
        index == 0 && unchanged && accepted,
        "unchanged leading prefixed hotfix byte accepted"
    );
    kani::cover!(
        index == 24 && unchanged && accepted,
        "unchanged trailing prefixed hotfix byte accepted"
    );
    kani::cover!(
        index == 1 && !unchanged && invalid,
        "first prefixed separator substitution rejected"
    );
    kani::cover!(
        index == 3 && !unchanged && invalid,
        "second prefixed separator substitution rejected"
    );
    kani::cover!(
        index == 16 && !unchanged && invalid,
        "third prefixed separator substitution rejected"
    );
    kani::cover!(
        index == 18 && !unchanged && invalid,
        "fourth prefixed separator substitution rejected"
    );
    kani::cover!(
        index == 21 && !unchanged && invalid,
        "fifth prefixed separator substitution rejected"
    );
    kani::cover!(
        index == 23 && !unchanged && invalid,
        "sixth prefixed separator substitution rejected"
    );
    kani::cover!(
        index == 0 && !unchanged && invalid,
        "changed leading prefixed hotfix byte rejected as invalid"
    );
    kani::cover!(
        index == 24 && replacement == b'9' && invalid,
        "8.0.mysql_aurora.3.05.0.9 rejected"
    );
    kani::cover!(
        index == 24 && replacement == b'*' && ambiguous,
        "prefixed hotfix mutation to a trailing wildcard rejected as ambiguous"
    );
}

const AURORA_MYSQL_21201_BARE: RdsCalendarRow<'static> = RdsCalendarRow {
    engine: "aurora-mysql",
    version: "2.12.0.1",
    kind: MilestoneKind::StandardSupportEnd,
    date: "2024-10-31",
    source_id: "aws:aurora-mysql:2:version-policy",
};
const AURORA_MYSQL_21201_PREFIXED: RdsCalendarRow<'static> = RdsCalendarRow {
    version: "5.7.mysql_aurora.2.12.0.1",
    ..AURORA_MYSQL_21201_BARE
};
const AURORA_MYSQL_2_STANDARD_END: (i32, Month, u8) = (2024, Month::October, 31);

#[kani::proof]
#[kani::unwind(32)]
fn public_parser_classifies_symbolic_ascii_byte_mutations_of_bare_aurora_mysql_21201() {
    let mut mutated = *b"2.12.0.1";
    let Some((index, replacement, unchanged)) = symbolic_ascii_substitution(&mut mutated) else {
        return;
    };
    let expected = match (index, replacement) {
        _ if unchanged => Ok(()),
        (1 | 4, b'0'..=b'9') => Ok(()),
        (0 | 5 | 7, b'x' | b'X' | b'*') => Err(LifecycleInputError::AmbiguousEngineVersion),
        _ => Err(LifecycleInputError::InvalidEngineVersion),
    };
    let outcome = assert_aurora_mysql_version_change(
        AURORA_MYSQL_21201_BARE,
        AURORA_MYSQL_2_STANDARD_END,
        &mutated,
        expected,
    );
    let accepted = outcome == Some(Ok(()));
    let invalid = outcome == Some(Err(LifecycleInputError::InvalidEngineVersion));
    let ambiguous = outcome == Some(Err(LifecycleInputError::AmbiguousEngineVersion));
    kani::cover!(unchanged && accepted, "exact bare 2.12.0.1 accepted");
    kani::cover!(
        index == 1 && replacement == b'4' && accepted,
        "2412.0.1 accepted"
    );
    kani::cover!(
        index == 4 && replacement == b'4' && accepted,
        "2.1240.1 accepted"
    );
    kani::cover!(
        index == 7 && replacement == b'2' && invalid,
        "2.12.0.2 rejected"
    );
    kani::cover!(
        index == 5 && replacement == b'x' && ambiguous,
        "2.12.x.1 ambiguous"
    );
}

#[kani::proof]
#[kani::unwind(32)]
fn public_parser_classifies_symbolic_ascii_byte_mutations_of_prefixed_aurora_mysql_21201() {
    let mut mutated = *b"5.7.mysql_aurora.2.12.0.1";
    let Some((index, replacement, unchanged)) = symbolic_ascii_substitution(&mut mutated) else {
        return;
    };
    let expected = match (index, replacement) {
        _ if unchanged => Ok(()),
        (21, b'0'..=b'9') => Ok(()),
        (0 | 2 | 17 | 22 | 24, b'x' | b'X' | b'*') => {
            Err(LifecycleInputError::AmbiguousEngineVersion)
        }
        _ => Err(LifecycleInputError::InvalidEngineVersion),
    };
    let outcome = assert_aurora_mysql_version_change(
        AURORA_MYSQL_21201_PREFIXED,
        AURORA_MYSQL_2_STANDARD_END,
        &mutated,
        expected,
    );
    let accepted = outcome == Some(Ok(()));
    let invalid = outcome == Some(Err(LifecycleInputError::InvalidEngineVersion));
    let ambiguous = outcome == Some(Err(LifecycleInputError::AmbiguousEngineVersion));
    kani::cover!(unchanged && accepted, "exact prefixed 2.12.0.1 accepted");
    kani::cover!(
        index == 21 && replacement == b'4' && accepted,
        "5.7.mysql_aurora.2.1240.1 accepted"
    );
    kani::cover!(
        index == 17 && replacement == b'3' && invalid,
        "5.7.mysql_aurora.3.12.0.1 rejected"
    );
    kani::cover!(
        index == 24 && replacement == b'*' && ambiguous,
        "5.7.mysql_aurora.2.12.0.* ambiguous"
    );
}

#[kani::proof]
#[kani::unwind(32)]
fn public_parser_classifies_adjacent_aurora_mysql_21201_versions_after_success() {
    let case = kani::any::<u8>() & 7;
    let invalid = Err(LifecycleInputError::InvalidEngineVersion);
    let ambiguous = Err(LifecycleInputError::AmbiguousEngineVersion);
    let (version, expected) = match case {
        0 => ("2.12.0", Ok(())),
        1 => ("5.7.mysql_aurora.2.12.0", Ok(())),
        2 => ("8.0.mysql_aurora.2.12.0.1", invalid),
        3 => ("8.4.mysql_aurora.2.12.0.1", invalid),
        4 => ("5.7.mysql_aurora.3.05.0.1", invalid),
        5 => ("5.7.mysql_aurora.8.4.7", invalid),
        6 => ("5.7.mysql_aurora.2.12.0.01", invalid),
        _ => ("8.0.mysql_aurora.2.12.x.1", ambiguous),
    };
    let outcome = assert_aurora_mysql_version_change(
        AURORA_MYSQL_21201_PREFIXED,
        AURORA_MYSQL_2_STANDARD_END,
        version.as_bytes(),
        expected,
    );
    kani::cover!(
        case == 1 && outcome == Some(Ok(())),
        "adjacent prefixed 2.12.0 accepted"
    );
    kani::cover!(
        case == 2 && outcome == Some(invalid),
        "8.0 prefix crossed with 2.12.0.1"
    );
    kani::cover!(
        case == 3 && outcome == Some(invalid),
        "8.4 prefix crossed with 2.12.0.1"
    );
    kani::cover!(
        case == 6 && outcome == Some(invalid),
        "padded hotfix revision rejected"
    );
    kani::cover!(
        case == 7 && outcome == Some(ambiguous),
        "wildcard rejected as ambiguous even on a crossed prefix"
    );
}

const AURORA_MYSQL_2113_BARE: RdsCalendarRow<'static> = RdsCalendarRow {
    engine: "aurora-mysql",
    version: "2.11.3",
    kind: MilestoneKind::StandardSupportEnd,
    date: "2024-10-31",
    source_id: "aws:aurora-mysql:2:version-policy",
};
const AURORA_MYSQL_2113_PREFIXED: RdsCalendarRow<'static> = RdsCalendarRow {
    version: "5.7.mysql_aurora.2.11.3",
    ..AURORA_MYSQL_2113_BARE
};

#[kani::proof]
#[kani::unwind(32)]
fn public_parser_preserves_aurora_mysql_2113_and_rejects_21132_bare_and_prefixed() {
    let invalid = Err(LifecycleInputError::InvalidEngineVersion);
    let bare_accepted = assert_aurora_mysql_version_change(
        AURORA_MYSQL_2113_BARE,
        AURORA_MYSQL_2_STANDARD_END,
        b"2.11.3",
        Ok(()),
    );
    let prefixed_accepted = assert_aurora_mysql_version_change(
        AURORA_MYSQL_2113_PREFIXED,
        AURORA_MYSQL_2_STANDARD_END,
        b"5.7.mysql_aurora.2.11.3",
        Ok(()),
    );
    let bare_rejected = assert_aurora_mysql_version_change(
        AURORA_MYSQL_2113_BARE,
        AURORA_MYSQL_2_STANDARD_END,
        b"2.11.3.2",
        invalid,
    );
    let prefixed_rejected = assert_aurora_mysql_version_change(
        AURORA_MYSQL_2113_PREFIXED,
        AURORA_MYSQL_2_STANDARD_END,
        b"5.7.mysql_aurora.2.11.3.2",
        invalid,
    );
    assert_eq!(bare_accepted, Some(Ok(())));
    assert_eq!(prefixed_accepted, Some(Ok(())));
    assert_eq!(bare_rejected, Some(invalid));
    assert_eq!(prefixed_rejected, Some(invalid));
    kani::cover!(
        bare_accepted == Some(Ok(())),
        "bare Aurora MySQL 2.11.3 is accepted exactly"
    );
    kani::cover!(
        bare_rejected == Some(invalid),
        "bare Aurora MySQL 2.11.3.2 is rejected after 2.11.3"
    );
    kani::cover!(
        prefixed_accepted == Some(Ok(())),
        "prefixed Aurora MySQL 2.11.3 is accepted exactly"
    );
    kani::cover!(
        prefixed_rejected == Some(invalid),
        "prefixed Aurora MySQL 2.11.3.2 is rejected after 2.11.3"
    );
}

fn symbolic_ascii_substitution(bytes: &mut [u8]) -> Option<(usize, u8, bool)> {
    let index: usize = kani::any();
    kani::assume(index < bytes.len());
    let replacement: u8 = kani::any();
    kani::assume(replacement.is_ascii());
    let byte = bytes.get_mut(index);
    assert!(byte.is_some());
    let byte = byte?;
    let unchanged = *byte == replacement;
    *byte = replacement;
    Some((index, replacement, unchanged))
}

fn assert_symbolic_aurora_mysql_hotfix_mutation(
    original_version: &str,
    mutated: &[u8],
    expected: Result<(), LifecycleInputError>,
) -> Option<Result<(), LifecycleInputError>> {
    let row = RdsCalendarRow {
        engine: "aurora-mysql",
        version: original_version,
        kind: MilestoneKind::StandardSupportEnd,
        date: "2031-04-05",
        source_id: "source:aurora-mysql:hotfix:standard",
    };
    assert_aurora_mysql_version_change(row, (2031, Month::April, 5), mutated, expected)
}

fn assert_aurora_mysql_version_change(
    row: RdsCalendarRow<'_>,
    (year, month, day): (i32, Month, u8),
    mutated: &[u8],
    expected: Result<(), LifecycleInputError>,
) -> Option<Result<(), LifecycleInputError>> {
    let expected_date = Date::from_calendar_date(year, month, day);
    assert!(expected_date.is_ok());
    let expected_date = expected_date.ok()?;
    assert!(matches!(parse_rds_milestone(&row), Ok(milestone)
    if is_aurora_mysql_standard_milestone(
        &milestone, row.version, expected_date, row.source_id
    )));

    let version = core::str::from_utf8(mutated);
    assert!(version.is_ok());
    let version = version.ok()?;
    let outcome = parse_rds_milestone(&RdsCalendarRow { version, ..row }).map(|milestone| {
        assert!(is_aurora_mysql_standard_milestone(
            &milestone,
            version,
            expected_date,
            row.source_id,
        ));
    });
    assert_eq!(outcome, expected);
    Some(outcome)
}

fn is_aurora_mysql_standard_milestone(
    milestone: &RdsMilestone,
    version: &str,
    expected_date: Date,
    source_id: &str,
) -> bool {
    milestone.engine().as_str() == "aurora-mysql"
        && milestone.version().as_str() == version
        && milestone.kind() == MilestoneKind::StandardSupportEnd
        && milestone.date() == expected_date
        && milestone.standard_support_end() == Some(expected_date)
        && milestone.extended_support_end().is_none()
        && milestone.source_id() == source_id
}

#[kani::proof]
#[kani::unwind(48)]
fn public_parser_preserves_vendor_keys_and_rejects_bad_oracle_month_after_success() {
    let oracle_row = RdsCalendarRow {
        engine: "oracle-se2",
        version: "12.1.0.2.v20",
        kind: MilestoneKind::ExtendedSupportEnd,
        date: "2031-10-05",
        source_id: "source:oracle-se2:12.1.0.2.v20:extended",
    };
    let oracle_date = match Date::from_calendar_date(2031, Month::October, 5) {
        Ok(date) => date,
        Err(_) => {
            assert!(false);
            return;
        }
    };
    let oracle = parse_rds_milestone(&oracle_row);
    assert!(matches!(&oracle, Ok(value)
        if value.engine().as_str() == "oracle-se2"
            && value.version().as_str() == "12.1.0.2.v20"
            && value.kind() == MilestoneKind::ExtendedSupportEnd
            && value.date() == oracle_date));
    kani::cover!(
        matches!(&oracle, Ok(_)),
        "Oracle tagged numeric key accepted"
    );

    let malformed_oracle = RdsCalendarRow {
        engine: "oracle-ee",
        version: "19.0.0.0.ru-2024-13.rur-2024-13.r1",
        ..oracle_row
    };
    let rejected = parse_rds_milestone(&malformed_oracle);
    assert_eq!(rejected, Err(LifecycleInputError::InvalidEngineVersion));
    kani::cover!(
        matches!(&rejected, Err(LifecycleInputError::InvalidEngineVersion)),
        "invalid Oracle month rejected after valid vendor keys"
    );
    assert!(matches!(&oracle, Ok(value)
        if value.version().as_str() == "12.1.0.2.v20"
            && value.kind() == MilestoneKind::ExtendedSupportEnd
            && value.date() == oracle_date));
}

#[kani::proof]
#[kani::unwind(32)]
fn public_parser_preserves_db2_bundle() {
    let db2_row = RdsCalendarRow {
        engine: "db2-se",
        version: "11.5.9.0.sb00000000.r1",
        kind: MilestoneKind::StandardSupportEnd,
        date: "2031-04-05",
        source_id: "source:db2-se:11.5.9.0.sb00000000.r1:standard",
    };
    let db2_date = match Date::from_calendar_date(2031, Month::April, 5) {
        Ok(date) => date,
        Err(_) => {
            assert!(false);
            return;
        }
    };
    let db2 = parse_rds_milestone(&db2_row);
    assert!(matches!(&db2, Ok(value)
        if value.engine().as_str() == "db2-se"
            && value.version().as_str() == "11.5.9.0.sb00000000.r1"
            && value.kind() == MilestoneKind::StandardSupportEnd
            && value.date() == db2_date));
    kani::cover!(matches!(&db2, Ok(_)), "Db2 tagged key accepted");
}

#[kani::proof]
#[kani::unwind(32)]
fn parser_distinguishes_adjacent_mysql_key_granularities() {
    let major_date = match Date::from_calendar_date(2031, Month::April, 5) {
        Ok(date) => date,
        Err(_) => {
            assert!(false);
            return;
        }
    };
    let patch_date = match Date::from_calendar_date(2031, Month::October, 5) {
        Ok(date) => date,
        Err(_) => {
            assert!(false);
            return;
        }
    };
    let major = RdsCalendarRow {
        engine: "mysql",
        version: "8.4",
        kind: MilestoneKind::StandardSupportEnd,
        date: "2031-04-05",
        source_id: "source:mysql:8.4:standard",
    };
    let patch = RdsCalendarRow {
        version: "8.4.0",
        kind: MilestoneKind::ExtendedSupportEnd,
        date: "2031-10-05",
        source_id: "source:mysql:8.4.0:extended",
        ..major
    };
    let major_result = parse_rds_milestone(&major);
    let patch_result = parse_rds_milestone(&patch);
    let adjacent_outcomes_are_exact = matches!((&major_result, &patch_result),
        (Ok(major), Ok(patch))
            if major.engine().as_str() == "mysql"
                && major.version().as_str() == "8.4"
                && major.kind() == MilestoneKind::StandardSupportEnd
                && major.date() == major_date
                && major.standard_support_end() == Some(major_date)
                && major.extended_support_end().is_none()
                && major.source_id() == "source:mysql:8.4:standard"
                && patch.engine().as_str() == "mysql"
                && patch.version().as_str() == "8.4.0"
                && patch.kind() == MilestoneKind::ExtendedSupportEnd
                && patch.date() == patch_date
                && patch.standard_support_end().is_none()
                && patch.extended_support_end() == Some(patch_date)
                && patch.source_id() == "source:mysql:8.4.0:extended"
                && major.version() != patch.version()
                && major != patch);
    assert!(adjacent_outcomes_are_exact);
    kani::cover!(
        adjacent_outcomes_are_exact,
        "adjacent version keys retain exact, disjoint milestone slots"
    );
}

#[kani::proof]
#[kani::unwind(32)]
fn decision_rejects_malformed_key_after_accepted_key_without_publication() {
    let accepted = classify_milestone(
        "mysql",
        "8.4",
        Some(RdsMilestoneKind::StandardSupportEnd),
        Date::from_calendar_date(2031, Month::April, 5),
    );
    assert!(matches!(&accepted, Ok(decision)
        if decision.key.engine() == "mysql"
            && decision.key.version() == "8.4"
            && decision.kind == RdsMilestoneKind::StandardSupportEnd));
    kani::cover!(
        matches!(&accepted, Ok(_)),
        "valid production decision reached"
    );

    let malformed = classify_milestone(
        "mysql",
        "8.4.0.1",
        Some(RdsMilestoneKind::ExtendedSupportEnd),
        Date::from_calendar_date(2031, Month::October, 5),
    );
    assert!(matches!(
        &malformed,
        Err(MilestoneDecisionError::Key(KeyError::InvalidEngineVersion))
    ));
    kani::cover!(
        matches!(
            &malformed,
            Err(MilestoneDecisionError::Key(KeyError::InvalidEngineVersion))
        ),
        "malformed key rejected without decision"
    );
}

#[kani::proof]
#[kani::unwind(32)]
fn public_parser_accepts_all_lifecycle_kinds_and_rejects_invalid_followup_dates() {
    let row = RdsCalendarRow {
        engine: "mysql",
        version: "8.4",
        kind: MilestoneKind::StandardSupportEnd,
        date: "2031-04-05",
        source_id: "rds:mysql:8.4",
    };
    let expected_date = (2031, Month::April, 5);
    let Ok(admitted) = parse_rds_milestone(&row) else {
        assert!(false, "standard support row must be admitted");
        return;
    };
    let published =
        rds_calendar_projects_exactly(&[LifecycleSignal::Rds(&admitted)], [(&row, expected_date)]);
    assert!(published);

    let kind_choice: u8 = kani::any();
    let kind = match kind_choice & 3 {
        0 => MilestoneKind::Deprecation,
        1 => MilestoneKind::Block,
        2 => MilestoneKind::StandardSupportEnd,
        _ => MilestoneKind::ExtendedSupportEnd,
    };
    let bad_date: bool = kani::any();
    let date = if bad_date { "2031-04-31" } else { row.date };
    let candidate_row = RdsCalendarRow { kind, date, ..row };
    let candidate = parse_rds_milestone(&candidate_row);
    if bad_date {
        assert_eq!(candidate, Err(LifecycleInputError::InvalidDate));
    } else {
        assert!(matches!(&candidate, Ok(milestone)
            if is_exact_rds_milestone(milestone, &candidate_row, expected_date)));
        let candidate_calendar_matches = match &candidate {
            Ok(milestone) => rds_calendar_projects_exactly(
                &[LifecycleSignal::Rds(milestone)],
                [(&candidate_row, expected_date)],
            ),
            Err(_) => false,
        };
        assert!(candidate_calendar_matches);
    }
    assert!(is_exact_rds_milestone(&admitted, &row, expected_date));
    kani::cover!(
        published && !bad_date && kind == MilestoneKind::Deprecation,
        "deprecation accepted with published date after success"
    );
    kani::cover!(
        published && !bad_date && kind == MilestoneKind::Block,
        "block accepted with published date after success"
    );
    kani::cover!(
        published
            && bad_date
            && kind == MilestoneKind::Deprecation
            && candidate == Err(LifecycleInputError::InvalidDate),
        "deprecation invalid date rejected after success"
    );
    kani::cover!(
        published
            && bad_date
            && kind == MilestoneKind::Block
            && candidate == Err(LifecycleInputError::InvalidDate),
        "block invalid date rejected after success"
    );
}
