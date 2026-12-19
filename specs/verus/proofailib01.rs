#![cfg_attr(inventory_verus, feature(proc_macro_hygiene))]
#![forbid(unsafe_code)]
#![allow(dead_code)]

#[cfg(inventory_verus)]
use vstd::prelude::*;

extern crate self as inventory_core;

#[cfg(inventory_verus)]
#[path = "../../crates/assessment/src/query/library/decision_core.rs"]
mod decision_core;

#[cfg(inventory_verus)]
#[path = "../../crates/assessment/src/query/library/decision.rs"]
mod decision;

#[cfg(inventory_verus)]
verus! {
    pub mod inventory {
        #[derive(Clone, Copy, Debug, PartialEq, Eq)]
        pub struct Kind(pub &'static str);

        impl Kind {
            pub fn new(value: &'static str) -> Self {
                Kind(value)
            }

            pub fn as_str(&self) -> &'static str {
                self.0
            }
        }
    }

    pub mod projection {
        use crate::decision;

        pub use super::inventory::Kind;

        #[derive(Clone, Copy, Debug, PartialEq, Eq)]
        pub enum Subject {
            Instances,
            Volumes,
        }

        impl Subject {
            pub fn catalog_kind(&self) -> &'static str {
                match self {
                    Subject::Instances => "AWS::EC2::Instance",
                    Subject::Volumes => "AWS::EC2::Volume",
                }
            }
        }

        #[derive(Clone, Copy, Debug, PartialEq, Eq)]
        pub struct AccountId(pub &'static str);

        impl AccountId {
            pub fn new(value: &'static str) -> Self {
                AccountId(value)
            }

            pub fn as_str(&self) -> &'static str {
                self.0
            }
        }

        #[derive(Clone, Copy, Debug, PartialEq, Eq)]
        pub struct Region(pub &'static str);

        impl Region {
            pub fn new(value: &'static str) -> Self {
                Region(value)
            }

            pub fn as_str(&self) -> &'static str {
                self.0
            }
        }

        #[derive(Clone, Copy, Debug, PartialEq, Eq)]
        pub enum ScopeStatus {
            Complete,
            Unknown,
        }

        #[derive(Clone, Copy, Debug, PartialEq, Eq)]
        pub struct ScopeCoverage {
            pub account: AccountId,
            pub region: Region,
            pub kind: Kind,
            pub status: ScopeStatus,
        }

        impl ScopeCoverage {
            pub fn new(
                account: AccountId,
                region: Region,
                kind: Kind,
                status: ScopeStatus,
            ) -> Self {
                ScopeCoverage {
                    account,
                    region,
                    kind,
                    status,
                }
            }

            pub fn account(&self) -> &AccountId {
                &self.account
            }

            pub fn region(&self) -> &Region {
                &self.region
            }

            pub fn kind(&self) -> &Kind {
                &self.kind
            }

            pub fn status(&self) -> ScopeStatus {
                self.status
            }

            pub open spec fn status_spec(&self) -> ScopeStatus {
                self.status
            }
        }

        pub struct CoverageReport {
            pub scopes: &'static [ScopeCoverage],
        }

        impl CoverageReport {
            pub fn new(scopes: &'static [ScopeCoverage]) -> Self {
                CoverageReport { scopes }
            }

            pub fn scopes(&self) -> &'static [ScopeCoverage] {
                self.scopes
            }

            pub fn is_complete_for(
                &self,
                subject: Subject,
                account: Option<&str>,
                region: Option<&str>,
            ) -> bool
            ensures
                result == decision::coverage_complete_by_scopes(self, subject, account, region),
            {
                decision::coverage_complete_by_scopes(self, subject, account, region)
            }
        }
    }
}

static ACCT_A_BYTES: [u8; 6] = [97, 99, 99, 116, 45, 97];
static ACCT_B_BYTES: [u8; 6] = [97, 99, 99, 116, 45, 98];
static ACCT_A_NUL_BYTES: [u8; 7] = [97, 99, 99, 116, 45, 97, 0];
static EMPTY_BYTES: [u8; 0] = [];
static A_BYTES: [u8; 1] = [97];
static INSTANCE_KIND_BYTES: [u8; 18] = [
    65, 87, 83, 58, 58, 69, 67, 50, 58, 58, 73, 110, 115, 116, 97, 110, 99, 101,
];
static VOLUME_KIND_BYTES: [u8; 17] = [
    65, 87, 83, 58, 58, 69, 67, 50, 58, 58, 86, 111, 108, 117, 109, 101,
];


#[cfg(inventory_verus)]
verus! {
static FULL_FIXTURE: [projection::ScopeCoverage; 4] = [
    projection::ScopeCoverage::new(
        projection::AccountId::new("acct-a"),
        projection::Region::new("us-east-1"),
        projection::Kind::new("AWS::EC2::Instance"),
        projection::ScopeStatus::Complete,
    ),
    projection::ScopeCoverage::new(
        projection::AccountId::new("acct-a"),
        projection::Region::new("us-west-2"),
        projection::Kind::new("AWS::EC2::Instance"),
        projection::ScopeStatus::Complete,
    ),
    projection::ScopeCoverage::new(
        projection::AccountId::new("acct-b"),
        projection::Region::new("eu-west-1"),
        projection::Kind::new("AWS::EC2::Instance"),
        projection::ScopeStatus::Complete,
    ),
    projection::ScopeCoverage::new(
        projection::AccountId::new("acct-b"),
        projection::Region::new("us-east-1"),
        projection::Kind::new("AWS::EC2::Instance"),
        projection::ScopeStatus::Complete,
    ),
];

        static ADVERSE_FIXTURE: [projection::ScopeCoverage; 5] = [
    projection::ScopeCoverage::new(
        projection::AccountId::new("acct-a"),
        projection::Region::new("us-east-1"),
        projection::Kind::new("AWS::EC2::Instance"),
        projection::ScopeStatus::Complete,
    ),
    projection::ScopeCoverage::new(
        projection::AccountId::new("acct-a"),
        projection::Region::new("us-west-2"),
        projection::Kind::new("AWS::EC2::Instance"),
        projection::ScopeStatus::Complete,
    ),
    projection::ScopeCoverage::new(
        projection::AccountId::new("acct-b"),
        projection::Region::new("eu-west-1"),
        projection::Kind::new("AWS::EC2::Instance"),
        projection::ScopeStatus::Complete,
    ),
    projection::ScopeCoverage::new(
        projection::AccountId::new("acct-b"),
        projection::Region::new("us-east-1"),
        projection::Kind::new("AWS::EC2::Instance"),
        projection::ScopeStatus::Complete,
    ),
    projection::ScopeCoverage::new(
        projection::AccountId::new("acct-b"),
        projection::Region::new("eu-west-1"),
        projection::Kind::new("AWS::EC2::Instance"),
        projection::ScopeStatus::Unknown,
    ),
];

    pub fn admission_gates_are_exact()
    {
        assert(decision::coverage_scope_result(true, true));
        assert(!decision::coverage_scope_result(false, true));
        assert(!decision::coverage_scope_result(true, false));
        assert(!decision::coverage_scope_result(false, false));
        assert(decision::identity_repeat_is_consistent(false, false));
        assert(decision::identity_repeat_is_consistent(true, true));
        assert(!decision::identity_repeat_is_consistent(true, false));
        assert(decision::projection_is_safe(true, true, true, true, true));
        assert(!decision::projection_is_safe(false, true, true, true, true));
        assert(!decision::projection_is_safe(true, false, true, true, true));
        assert(!decision::projection_is_safe(true, true, false, true, true));
        assert(!decision::projection_is_safe(true, true, true, false, true));
        assert(!decision::projection_is_safe(true, true, true, true, false));
        assert(decision::native_kind_equality(
            "AWS::EC2::Instance".as_bytes(),
            "AWS::EC2::Instance".as_bytes(),
        ));
        assert(!decision::native_kind_equality(
            "AWS::EC2::Instance".as_bytes(),
            "AWS::EC2::Volume".as_bytes(),
        ));
        assert(!decision::native_kind_equality("us-east-1".as_bytes(), "us-east-2".as_bytes()));
        assert(decision::byte_sequences_equal(&ACCT_A_BYTES, &ACCT_A_BYTES));
        assert(!decision::byte_sequences_equal(&ACCT_A_BYTES, &ACCT_B_BYTES));
        assert(!decision::byte_sequences_equal(&ACCT_A_BYTES, &ACCT_A_NUL_BYTES));
        assert(!decision::byte_sequences_equal(&EMPTY_BYTES, &A_BYTES));
        assert(!decision::byte_sequences_equal(&INSTANCE_KIND_BYTES, &VOLUME_KIND_BYTES));
        assert(decision::optional_filter_matches(None, "anything"));
        assert(decision::optional_filter_matches(Some("acct-a"), "acct-a"));
        assert(!decision::optional_filter_matches(Some("acct-a"), "acct-b"));
        assert(decision::subject_kind_matches(
            projection::Subject::Instances,
            &projection::Kind::new("AWS::EC2::Instance"),
        ));
        assert(!decision::subject_kind_matches(
            projection::Subject::Volumes,
            &projection::Kind::new("AWS::EC2::Instance"),
        ));
    }

    pub fn coverage_admission_is_exact()
    {
        let subject = projection::Subject::Instances;
        let full = projection::CoverageReport::new(&FULL_FIXTURE);
        let adverse = projection::CoverageReport::new(&ADVERSE_FIXTURE);

        full_fixture_fold_is_admitted();
        assert(decision::coverage_complete(&full, subject, None, None));
        full_fixture_acct_a_fold_is_admitted();
        assert(decision::coverage_complete(&full, subject, Some("acct-a"), None));
        full_fixture_us_east_fold_is_admitted();
        assert(decision::coverage_complete(&full, subject, None, Some("us-east-1")));
        full_fixture_both_fold_is_admitted();
        assert(decision::coverage_complete(&full, subject, Some("acct-a"), Some("us-east-1")));

        adverse_unfiltered_fold_is_rejected();
        assert(!decision::coverage_complete(&adverse, subject, None, None));
        adverse_acct_a_fold_is_admitted();
        assert(decision::coverage_complete(&adverse, subject, Some("acct-a"), None));
        adverse_acct_b_region_fold_is_admitted();
        assert(decision::coverage_complete(&adverse, subject, Some("acct-b"), Some("us-east-1")));
        adverse_acct_b_unfiltered_fold_is_rejected();
        assert(!decision::coverage_complete(&adverse, subject, Some("acct-b"), None));
        adverse_acct_b_eu_west_fold_is_rejected();
        assert(!decision::coverage_complete(&adverse, subject, Some("acct-b"), Some("eu-west-1")));
    }

    proof fn full_fixture_fold_is_admitted()
        ensures decision::fold_admission(
            FULL_FIXTURE@,
            projection::Subject::Instances,
            None,
            None,
        )
    {
        assert forall|i: int| 0 <= i < 4 ==> (
            !decision::scope_admits_spec(FULL_FIXTURE@, projection::Subject::Instances, None, None, i)
                || FULL_FIXTURE@[i].status_spec() == projection::ScopeStatus::Complete
        ) by {
            assert(i == 0 || i == 1 || i == 2 || i == 3);
            assert(FULL_FIXTURE@[i].status_spec() == projection::ScopeStatus::Complete);
        }
        assert(decision::scope_admits_spec(FULL_FIXTURE@, projection::Subject::Instances, None, None, 0));
    }

    proof fn full_fixture_acct_a_fold_is_admitted()
        ensures decision::fold_admission(
            FULL_FIXTURE@,
            projection::Subject::Instances,
            Some("acct-a"),
            None,
        )
    {
        assert forall|i: int| 0 <= i < 4 ==> (
            !decision::scope_admits_spec(FULL_FIXTURE@, projection::Subject::Instances, Some("acct-a"), None, i)
                || FULL_FIXTURE@[i].status_spec() == projection::ScopeStatus::Complete
        ) by {
            assert(i == 0 || i == 1 || i == 2 || i == 3);
            assert(FULL_FIXTURE@[i].status_spec() == projection::ScopeStatus::Complete);
        }
        assert(decision::scope_admits_spec(FULL_FIXTURE@, projection::Subject::Instances, Some("acct-a"), None, 0));
    }

    proof fn full_fixture_us_east_fold_is_admitted()
        ensures decision::fold_admission(
            FULL_FIXTURE@,
            projection::Subject::Instances,
            None,
            Some("us-east-1"),
        )
    {
        assert forall|i: int| 0 <= i < 4 ==> (
            !decision::scope_admits_spec(FULL_FIXTURE@, projection::Subject::Instances, None, Some("us-east-1"), i)
                || FULL_FIXTURE@[i].status_spec() == projection::ScopeStatus::Complete
        ) by {
            assert(i == 0 || i == 1 || i == 2 || i == 3);
            assert(FULL_FIXTURE@[i].status_spec() == projection::ScopeStatus::Complete);
        }
        assert(decision::scope_admits_spec(FULL_FIXTURE@, projection::Subject::Instances, None, Some("us-east-1"), 0));
    }

    proof fn full_fixture_both_fold_is_admitted()
        ensures decision::fold_admission(
            FULL_FIXTURE@,
            projection::Subject::Instances,
            Some("acct-a"),
            Some("us-east-1"),
        )
    {
        assert forall|i: int| 0 <= i < 4 ==> (
            !decision::scope_admits_spec(FULL_FIXTURE@, projection::Subject::Instances, Some("acct-a"), Some("us-east-1"), i)
                || FULL_FIXTURE@[i].status_spec() == projection::ScopeStatus::Complete
        ) by {
            assert(i == 0 || i == 1 || i == 2 || i == 3);
            assert(FULL_FIXTURE@[i].status_spec() == projection::ScopeStatus::Complete);
        }
        assert(decision::scope_admits_spec(FULL_FIXTURE@, projection::Subject::Instances, Some("acct-a"), Some("us-east-1"), 0));
    }

    proof fn adverse_unfiltered_fold_is_rejected()
        ensures !decision::fold_admission(ADVERSE@, projection::Subject::Instances, None, None)
    {
        assert(decision::scope_admits_spec(ADVERSE@, projection::Subject::Instances, None, None, 4));
        assert(ADVERSE@[4].status_spec() != projection::ScopeStatus::Complete);
    }

    proof fn adverse_acct_a_fold_is_admitted()
        ensures decision::fold_admission(
            ADVERSE@,
            projection::Subject::Instances,
            Some("acct-a"),
            None,
        )
    {
        assert forall|i: int| 0 <= i < 5 ==> (
            !decision::scope_admits_spec(ADVERSE@, projection::Subject::Instances, Some("acct-a"), None, i)
                || ADVERSE@[i].status_spec() == projection::ScopeStatus::Complete
        ) by {
            assert(i == 0 || i == 1 || i == 2 || i == 3 || i == 4);
            if i == 0 || i == 1 {
                assert(ADVERSE@[i].status_spec() == projection::ScopeStatus::Complete);
            } else {
                assert(i == 2 || i == 3 || i == 4);
                assert(!decision::scope_admits_spec(ADVERSE@, projection::Subject::Instances, Some("acct-a"), None, i));
            }
        }
        assert(decision::scope_admits_spec(ADVERSE@, projection::Subject::Instances, Some("acct-a"), None, 0));
    }

    proof fn adverse_acct_b_region_fold_is_admitted()
        ensures decision::fold_admission(
            ADVERSE@,
            projection::Subject::Instances,
            Some("acct-b"),
            Some("us-east-1"),
        )
    {
        assert forall|i: int| 0 <= i < 5 ==> (
            !decision::scope_admits_spec(ADVERSE@, projection::Subject::Instances, Some("acct-b"), Some("us-east-1"), i)
                || ADVERSE@[i].status_spec() == projection::ScopeStatus::Complete
        ) by {
            assert(i == 0 || i == 1 || i == 2 || i == 3 || i == 4);
            if i == 3 {
                assert(ADVERSE@[i].status_spec() == projection::ScopeStatus::Complete);
            } else {
                assert(i == 0 || i == 1 || i == 2 || i == 4);
                assert(!decision::scope_admits_spec(ADVERSE@, projection::Subject::Instances, Some("acct-b"), Some("us-east-1"), i));
            }
        }
        assert(decision::scope_admits_spec(ADVERSE@, projection::Subject::Instances, Some("acct-b"), Some("us-east-1"), 3));
    }

    proof fn adverse_acct_b_unfiltered_fold_is_rejected()
        ensures !decision::fold_admission(
            ADVERSE@,
            projection::Subject::Instances,
            Some("acct-b"),
            None,
        )
    {
        assert(decision::scope_admits_spec(ADVERSE@, projection::Subject::Instances, Some("acct-b"), None, 4));
        assert(ADVERSE@[4].status_spec() != projection::ScopeStatus::Complete);
    }

    proof fn adverse_acct_b_eu_west_fold_is_rejected()
        ensures !decision::fold_admission(
            ADVERSE@,
            projection::Subject::Instances,
            Some("acct-b"),
            Some("eu-west-1"),
        )
    {
        assert(decision::scope_admits_spec(ADVERSE@, projection::Subject::Instances, Some("acct-b"), Some("eu-west-1"), 4));
        assert(ADVERSE@[4].status_spec() != projection::ScopeStatus::Complete);
    }
}

fn main() {}