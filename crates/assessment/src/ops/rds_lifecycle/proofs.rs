use super::decision::{KeyError, MilestoneDecisionError, RdsMilestoneKind};
use super::grammar::classify_milestone;
use super::{RdsCalendarRow, parse_rds_milestone};
use crate::ops::calendar::{LifecycleInputError, MilestoneKind};
use time::{Date, Month};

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
        version: "8.4",
        kind: MilestoneKind::StandardSupportEnd,
        date: "2031-04-05",
        source_id: "source:mysql:8.4:standard",
    };
    let accepted = parse_rds_milestone(&valid);
    assert!(matches!(&accepted, Ok(milestone)
        if milestone.version().as_str() == "8.4"));
    kani::cover!(
        matches!(&accepted, Ok(_)),
        "valid row accepted before malformed row"
    );

    let malformed = RdsCalendarRow {
        version: "8.4.0.1",
        ..valid
    };
    let rejected = parse_rds_milestone(&malformed);
    assert_eq!(rejected, Err(LifecycleInputError::InvalidEngineVersion));
    kani::cover!(
        matches!(&rejected, Err(LifecycleInputError::InvalidEngineVersion)),
        "malformed row rejected after valid row"
    );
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
