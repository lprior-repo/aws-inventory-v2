use super::decision::{KeyError, MilestoneDecisionError, RdsMilestoneKind};
use super::grammar::classify_milestone;
use super::{RdsCalendarRow, parse_rds_milestone};
use crate::ops::calendar::{LifecycleInputError, MilestoneKind};
use time::{Date, Month};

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
    let valid = parse_rds_milestone(&row);
    let expected = Date::from_calendar_date(2000, Month::February, 29);
    assert!(matches!(&valid, Ok(value) if value.kind() == kind && Ok(value.date()) == expected));
    let invalid = parse_rds_milestone(&RdsCalendarRow {
        date: "2100-02-29",
        ..row
    });
    assert_eq!(invalid, Err(LifecycleInputError::InvalidDate));
    assert!(matches!(&valid, Ok(value)
        if value.kind() == kind && Ok(value.date()) == expected
            && value.standard_support_end().is_some() == standard
            && value.extended_support_end().is_some() != standard
            && value.source_id() == row.source_id));
    kani::cover!(
        standard && valid.is_ok() && invalid.is_err(),
        "standard February boundary"
    );
    kani::cover!(
        !standard && valid.is_ok() && invalid.is_err(),
        "extended February boundary"
    );
}

#[kani::proof]
#[kani::unwind(32)]
fn public_parser_preserves_mysql_major_and_patch_keys_for_each_milestone_kind() {
    let version_is_major: bool = kani::any();
    let version = if version_is_major { "8.4" } else { "8.4.0" };
    kani::cover!(version_is_major, "major version key covered");
    kani::cover!(!version_is_major, "patch version key covered");

    let is_standard: bool = kani::any();
    let (kind, date_text, expected_date) = if is_standard {
        (
            MilestoneKind::StandardSupportEnd,
            "2031-04-05",
            Date::from_calendar_date(2031, Month::April, 5),
        )
    } else {
        (
            MilestoneKind::ExtendedSupportEnd,
            "2031-10-05",
            Date::from_calendar_date(2031, Month::October, 5),
        )
    };
    kani::cover!(is_standard, "standard milestone case covered");
    kani::cover!(!is_standard, "extended milestone case covered");
    let expected_date = match expected_date {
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
    kani::cover!(
        matches!(&parsed, Ok(milestone) if is_standard && milestone.extended_support_end().is_none()),
        "standard-only leaves extended support absent"
    );
    kani::cover!(
        matches!(&parsed, Ok(milestone) if !is_standard && milestone.standard_support_end().is_none()),
        "extended-only leaves standard support absent"
    );

    if is_standard {
        assert!(matches!(&parsed, Ok(milestone)
            if milestone.standard_support_end() == Some(expected_date) && milestone.extended_support_end().is_none()));
    } else {
        assert!(matches!(&parsed, Ok(milestone)
            if milestone.extended_support_end() == Some(expected_date) && milestone.standard_support_end().is_none()));
    }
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
    assert!(matches!(&accepted, Ok(milestone)
        if milestone.version().as_str() == "8.4.0"
            && milestone.kind() == MilestoneKind::StandardSupportEnd
            && milestone.date() == accepted_date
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
    let major = RdsCalendarRow {
        engine: "mysql",
        version: "8.4",
        kind: MilestoneKind::StandardSupportEnd,
        date: "2031-04-05",
        source_id: "source:mysql:8.4:standard",
    };
    let patch = RdsCalendarRow {
        version: "8.4.0",
        source_id: "source:mysql:8.4.0:standard",
        ..major
    };
    let major_result = parse_rds_milestone(&major);
    let patch_result = parse_rds_milestone(&patch);
    assert!(matches!(&major_result, Ok(milestone) if milestone.version().as_str() == "8.4"));
    assert!(matches!(&patch_result, Ok(milestone) if milestone.version().as_str() == "8.4.0"));
    assert!(
        matches!((&major_result, &patch_result), (Ok(major), Ok(patch))
        if major.version() != patch.version() && major != patch)
    );
    kani::cover!(
        matches!((&major_result, &patch_result), (Ok(major), Ok(patch))
            if major.version().as_str() == "8.4" && patch.version().as_str() == "8.4.0"),
        "both adjacent granularities retained separately"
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
fn decision_rejects_unsupported_kind_before_invalid_date() {
    let result = classify_milestone(
        "mysql",
        "8.4",
        None,
        Date::from_calendar_date(2031, Month::February, 30),
    );
    assert!(matches!(
        result,
        Err(MilestoneDecisionError::UnsupportedMilestoneKind)
    ));
    kani::cover!(
        matches!(
            result,
            Err(MilestoneDecisionError::UnsupportedMilestoneKind)
        ),
        "unsupported kind dominates invalid date"
    );
}
