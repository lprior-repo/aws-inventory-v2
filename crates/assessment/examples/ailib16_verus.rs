//! Verus proof driver for the ailib16 log-group question pack pure core.
//!
//! Mirrors the assessment crate's `query` module tree so the production
//! decision and projection code is verified in place, without duplicating it.

#[path = "../src/query/library.rs"]
pub mod library;
#[path = "../src/query/q03.rs"]
pub mod q03;
#[path = "../src/query/q07.rs"]
pub mod q07;

pub mod query {
    pub use crate::library;
    pub use crate::q03;
    pub use crate::q07;
}

#[cfg(inventory_verus)]
use vstd::prelude::*;

#[cfg(inventory_verus)]
verus! {
    fn log_group_kind_binding()
    {
        let subject = query::library::projection::Subject::LogGroups;
        let parsed = inventory_core::inventory::Kind::parse("AWS::Logs::LogGroup");
        assert(parsed.is_ok());
        let kind = parsed.unwrap();
        assert(query::library::decision::subject_kind_matches(subject, &kind));
        let other = inventory_core::inventory::Kind::parse("AWS::EC2::Instance");
        assert(other.is_ok());
        assert(!query::library::decision::subject_kind_matches(subject, &other.unwrap()));
    }

    fn log_group_question_ids()
    {
        use query::library::projection::Subject;
        use query::library::{query_id_value, Question};
        assert(query_id_value(Subject::LogGroups, Question::Identifiers) == 161);
        assert(query_id_value(Subject::LogGroups, Question::CountByAccount) == 162);
        assert(query_id_value(Subject::LogGroups, Question::CountByRegion) == 163);
        assert(query_id_value(Subject::LogGroups, Question::ByState) == 164);
        assert(query_id_value(Subject::LogGroups, Question::MissingDetails) == 165);
    }

    fn adverse_scope_is_never_admitted()
    {
        use inventory_core::inventory::{AccountId, Kind, Region};
        use query::library::decision;
        use query::library::projection::{CoverageFailure, CoverageReport, ScopeCoverage, ScopeStatus, Subject};

        let kind = Kind::parse("AWS::Logs::LogGroup");
        assert(kind.is_ok());
        let kind = kind.unwrap();
        let account_a = AccountId::parse("111111111111");
        assert(account_a.is_ok());
        let account_a = account_a.unwrap();
        let account_b = AccountId::parse("222222222222");
        assert(account_b.is_ok());
        let account_b = account_b.unwrap();
        let east = Region::parse("us-east-1");
        assert(east.is_ok());
        let east = east.unwrap();
        let west = Region::parse("us-west-2");
        assert(west.is_ok());
        let west = west.unwrap();

        let complete_report = CoverageReport::from_scopes(vec![
            ScopeCoverage::new(account_a.clone(), east.clone(), kind.clone(), ScopeStatus::Complete),
            ScopeCoverage::new(account_b.clone(), west.clone(), kind.clone(), ScopeStatus::Complete),
        ]);
        assert(complete_report.is_ok());
        let complete_report = complete_report.unwrap();
        assert(decision::coverage_complete(&complete_report, Subject::LogGroups, None, None));
        assert(decision::coverage_complete(&complete_report, Subject::LogGroups, Some("222222222222"), Some("us-west-2")));

        let adverse_report = CoverageReport::from_scopes(vec![
            ScopeCoverage::new(account_a, east, kind.clone(), ScopeStatus::Complete),
            ScopeCoverage::new(account_b, west, kind, ScopeStatus::Unknown(CoverageFailure::MissingScope)),
        ]);
        assert(adverse_report.is_ok());
        let adverse_report = adverse_report.unwrap();
        assert(!decision::coverage_complete(&adverse_report, Subject::LogGroups, None, None));
        assert(!decision::coverage_complete(&adverse_report, Subject::LogGroups, Some("111111111111"), None));
        assert(!decision::coverage_complete(&adverse_report, Subject::LogGroups, Some("222222222222"), None));
        assert(!decision::coverage_complete(&adverse_report, Subject::LogGroups, Some("333333333333"), None));
    }

    fn identity_repeat_and_projection_safety()
    {
        use query::library::decision;
        assert(decision::identity_repeat_is_consistent(true, true));
        assert(!decision::identity_repeat_is_consistent(true, false));
        assert(decision::projection_is_safe(true, true, true, true, true));
        assert(!decision::projection_is_safe(true, true, false, true, true));
    }
}

fn main() {}
