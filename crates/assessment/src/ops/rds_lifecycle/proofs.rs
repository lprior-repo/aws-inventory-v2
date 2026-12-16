use super::{EngineVersion, RdsCalendarRow, parse_rds_milestone};
use crate::ops::calendar::{LifecycleInputError, MilestoneKind};

#[kani::proof]
#[kani::unwind(16)]
fn accepts_only_exact_versions_and_keeps_other_milestones_absent() {
    let engine = match kani::any::<u8>() {
        0 => "testdb",
        1 => "postgres",
        2 => "",
        3 => "TestDB",
        _ => "-bad",
    };
    let version = match kani::any::<u8>() {
        0 => "1.2.3",
        1 => "0.0.0",
        2 => "1.x",
        3 => "1.2",
        4 => "1.2.3.4",
        _ => "1.02.3",
    };
    let kind = match kani::any::<u8>() {
        0 => MilestoneKind::StandardSupportEnd,
        1 => MilestoneKind::ExtendedSupportEnd,
        2 => MilestoneKind::Deprecation,
        _ => MilestoneKind::Block,
    };
    let date_text = match kani::any::<u8>() {
        0 => "2031-04-05",
        1 => "2031-12-31",
        2 => "2031-02-30",
        _ => "2031-04-31",
    };
    let source_id = if kani::any::<bool>() {
        "rds:testdb:1.2.3:standard"
    } else {
        ""
    };
    let row = RdsCalendarRow {
        engine,
        version,
        kind,
        date: date_text,
        source_id,
    };
    match parse_rds_milestone(&row) {
        Ok(milestone) => {
            assert!(engine == "testdb" || engine == "postgres");
            assert!(
                version == "1.2.3"
                    || version == "0.0.0"
                    || (engine == "postgres" && version == "1.2")
            );
            assert!(matches!(
                kind,
                MilestoneKind::StandardSupportEnd | MilestoneKind::ExtendedSupportEnd
            ));
            assert_eq!(milestone.engine.as_str(), engine);
            assert_eq!(milestone.kind, kind);
            assert_eq!(milestone.version.as_str(), version);
            assert_eq!(
                milestone.version,
                EngineVersion::parse(engine, version).expect("accepted version")
            );
            assert_eq!(
                milestone.standard_support_end().is_some(),
                kind == MilestoneKind::StandardSupportEnd
            );
            assert_eq!(
                milestone.extended_support_end().is_some(),
                kind == MilestoneKind::ExtendedSupportEnd
            );
            kani::cover!(
                kind == MilestoneKind::StandardSupportEnd,
                "standard support retained"
            );
            kani::cover!(
                kind == MilestoneKind::ExtendedSupportEnd,
                "extended support retained"
            );
            kani::cover!(version == "0.0.0", "zero version components retained");
            kani::cover!(version == "1.2.3", "exact version retained");
            kani::cover!(
                engine == "postgres" && version == "1.2",
                "postgres major.minor retained"
            );
        }
        Err(LifecycleInputError::InvalidEngineId) => {
            assert!(engine.is_empty() || engine == "TestDB" || engine == "-bad");
            kani::cover!(engine.is_empty(), "empty engine rejected");
            kani::cover!(engine == "TestDB", "uppercase engine rejected");
        }
        Err(LifecycleInputError::AmbiguousEngineVersion) => {
            assert!(version == "1.x" || (version == "1.2" && engine == "testdb"));
            kani::cover!(version == "1.x", "wildcard version ambiguous");
            kani::cover!(
                version == "1.2" && engine == "testdb",
                "partial version ambiguous for fallback engine"
            );
        }
        Err(LifecycleInputError::InvalidEngineVersion) => {
            assert!(version == "1.2.3.4" || version == "1.02.3");
            kani::cover!(version == "1.2.3.4", "too many components rejected");
            kani::cover!(version == "1.02.3", "non-canonical component rejected");
        }
        Err(LifecycleInputError::UnsupportedMilestoneKind) => {
            assert!(matches!(
                kind,
                MilestoneKind::Deprecation | MilestoneKind::Block
            ));
            kani::cover!(kind == MilestoneKind::Deprecation, "non-RDS kind rejected");
        }
        Err(LifecycleInputError::InvalidDate) => {
            assert!(date_text == "2031-02-30" || date_text == "2031-04-31");
            kani::cover!(date_text == "2031-02-30", "impossible date rejected");
            kani::cover!(date_text == "2031-04-31", "adjacent invalid date rejected");
        }
        Err(LifecycleInputError::MissingSourceId) => {
            assert!(source_id.is_empty());
            kani::cover!(source_id.is_empty(), "missing provenance rejected");
        }
        _ => kani::assert(false, "unexpected lifecycle error"),
    }
}
