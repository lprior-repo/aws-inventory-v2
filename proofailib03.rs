#![cfg_attr(inventory_verus, feature(proc_macro_hygiene))]

fn main() {}

#[path = "proofailib03_decision.rs"]
mod decision;

pub mod inventory_core {
    pub mod inventory {
        #[derive(Clone, Debug, PartialEq, Eq)]
        pub struct AccountId(pub String);

        impl AccountId {
            pub fn as_str(&self) -> &str {
                &self.0
            }
        }

        #[derive(Clone, Debug, PartialEq, Eq)]
        pub struct Region(pub String);

        impl Region {
            pub fn as_str(&self) -> &str {
                &self.0
            }
        }

        #[derive(Clone, Debug, PartialEq, Eq)]
        pub struct Kind(pub String);

        impl Kind {
            pub fn new(name: &str) -> Self {
                Self(name.to_string())
            }

            pub fn as_str(&self) -> &str {
                &self.0
            }
        }
    }
}

#[path = "proofailib03_projection_stub.rs"]
mod projection;

#[cfg(inventory_verus)]
use vstd::prelude::*;

#[cfg(inventory_verus)]
mod proofs {
    use super::decision;
    use super::projection::{
        CapturedKindFixture, CoverageFailure, CoverageReport, ScopeCoverage, ScopeStatus,
        Subject,
    };
    use vstd::prelude::*;

    const SNAPSHOT_KIND: &str = "aws::ec2::snapshot";
    const ACCOUNT_A: &str = "111111111111";
    const ACCOUNT_B: &str = "222222222222";

    fn snapshot_report(scope_b_status: ScopeStatus) -> CoverageReport {
        let scopes = vec![
            ScopeCoverage::new(ACCOUNT_A, "us-east-1", SNAPSHOT_KIND, ScopeStatus::Complete),
            ScopeCoverage::new(ACCOUNT_B, "us-west-2", SNAPSHOT_KIND, scope_b_status),
        ];
        CoverageReport::from_scopes(scopes)
    }

    verus! {

    fn two_account_fixture_admits_all_five_questions() {
        let report = snapshot_report(ScopeStatus::Complete);
        assert(decision::coverage_complete(&report, Subject::Snapshots, None, None));
        assert(decision::coverage_complete(&report, Subject::Snapshots, Some(ACCOUNT_A), None));
        assert(decision::coverage_complete(&report, Subject::Snapshots, Some(ACCOUNT_B), None));
        assert(decision::coverage_complete(&report, Subject::Snapshots, None, Some("us-east-1")));
        assert(decision::coverage_complete(&report, Subject::Snapshots, None, Some("us-west-2")));
    }

    fn removed_scope_is_rejected_not_zero() {
        let report = snapshot_report(ScopeStatus::Unknown(CoverageFailure::MissingScope));
        assert(!decision::coverage_complete(&report, Subject::Snapshots, None, None));
        assert(!decision::coverage_complete(&report, Subject::Snapshots, Some(ACCOUNT_B), None));
        assert(decision::coverage_complete(&report, Subject::Snapshots, Some(ACCOUNT_A), None));
        assert(!decision::coverage_complete(&report, Subject::Snapshots, Some(ACCOUNT_A), Some("us-west-2")));
    }

    fn unknown_scope_never_reports_success() {
        let report = snapshot_report(ScopeStatus::Unknown(CoverageFailure::Truncated));
        let admitted = decision::coverage_complete(&report, Subject::Snapshots, None, None);
        assert(!admitted);
        assert(decision::coverage_result_is_complete(false, true) == false);
        assert(decision::coverage_result_is_complete(true, false) == false);
        assert(decision::coverage_result_is_complete(true, true) == true);
    }

    fn cross_account_match_is_impossible() {
        let report = snapshot_report(ScopeStatus::Complete);
        assert(!decision::coverage_complete(&report, Subject::Snapshots, Some("333333333333"), None));
        assert(!decision::coverage_complete(&report, Subject::Snapshots, None, Some("eu-west-1")));
        assert(decision::subject_kind_matches(Subject::Snapshots, &CapturedKindFixture::new(SNAPSHOT_KIND)));
        assert(!decision::subject_kind_matches(Subject::Snapshots, &CapturedKindFixture::new("aws::ec2::volume")));
        assert(!decision::subject_kind_matches(Subject::Snapshots, &CapturedKindFixture::new("aws::ec2::instance")));
    }

    fn repeated_identity_is_consistent_or_rejected() {
        assert(decision::identity_repeat_is_consistent(true, true));
        assert(!decision::identity_repeat_is_consistent(true, false));
        assert(decision::identity_repeat_is_consistent(false, false));
        assert(decision::projection_is_safe(true, true, true, true, true));
        assert(!decision::projection_is_safe(true, true, false, true, true));
        assert(!decision::projection_is_safe(false, true, true, true, true));
        assert(!decision::projection_is_safe(true, true, true, false, true));
        assert(!decision::projection_is_safe(true, true, true, true, false));
    }

    fn native_kind_equality_is_exact() {
        assert(decision::native_kind_equality(SNAPSHOT_KIND, SNAPSHOT_KIND));
        assert(!decision::native_kind_equality(SNAPSHOT_KIND, "aws::ec2::snapshot "));
        assert(!decision::native_kind_equality("AWS::EC2::Snapshot", SNAPSHOT_KIND));
    }

    }
}