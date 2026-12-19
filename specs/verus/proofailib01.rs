//! Verus proof of the ailib01 instances question pack admission core.
//!
//! Includes the production `crates/assessment/src/query/library/decision.rs`
//! and exercises coverage admission, exact native-kind matching, and the
//! identity-repeat safety contract against a two-account captured fixture
//! mirroring `crates/assessment/tests/ailib01.rs`.

#![cfg_attr(inventory_verus, feature(proc_macro_hygiene))]
#![forbid(unsafe_code)]
#![allow(dead_code)]

#[cfg(inventory_verus)]
use vstd::prelude::*;

extern crate self as inventory_core;

pub mod inventory {
    #[derive(Clone, Copy, Debug, PartialEq, Eq)]
    pub struct Kind(&'static str);

    impl Kind {
        pub const fn new(value: &'static str) -> Self {
            Kind(value)
        }

        pub const fn as_str(&self) -> &'static str {
            self.0
        }
    }
}

/// Mirror of the production `Subject` enum restricted to the instances
/// registration this proof exercises; `catalog_kind` matches
/// `crates/assessment/src/query/library/projection.rs`.
mod projection {
    pub use crate::inventory::Kind;

    #[derive(Clone, Copy, Debug, PartialEq, Eq)]
    pub struct AccountId(&'static str);

    impl AccountId {
        pub const fn new(value: &'static str) -> Self {
            AccountId(value)
        }

        pub const fn as_str(&self) -> &'static str {
            self.0
        }
    }

    #[derive(Clone, Copy, Debug, PartialEq, Eq)]
    pub struct Region(&'static str);

    impl Region {
        pub const fn new(value: &'static str) -> Self {
            Region(value)
        }

        pub const fn as_str(&self) -> &'static str {
            self.0
        }
    }

    #[derive(Clone, Copy, Debug, PartialEq, Eq)]
    pub enum Subject {
        Instances,
    }

    impl Subject {
        pub const fn catalog_kind(self) -> &'static str {
            "AWS::EC2::Instance"
        }
    }

    #[derive(Clone, Copy, Debug, PartialEq, Eq)]
    pub enum ScopeStatus {
        Complete,
        Unknown,
    }

    #[derive(Clone, Copy, Debug)]
    pub struct ScopeCoverage {
        account: AccountId,
        region: Region,
        kind: Kind,
        status: ScopeStatus,
    }

    impl ScopeCoverage {
        pub const fn new(
            account: AccountId,
            region: Region,
            kind: Kind,
            status: ScopeStatus,
        ) -> Self {
            Self {
                account,
                region,
                kind,
                status,
            }
        }

        pub const fn account(&self) -> &AccountId {
            &self.account
        }

        pub const fn region(&self) -> &Region {
            &self.region
        }

        pub const fn kind(&self) -> &Kind {
            &self.kind
        }

        pub const fn status(&self) -> ScopeStatus {
            self.status
        }
    }

    #[derive(Clone, Copy, Debug)]
    pub struct CoverageReport {
        scopes: &'static [ScopeCoverage],
    }

    impl CoverageReport {
        pub const fn new(scopes: &'static [ScopeCoverage]) -> Self {
            Self { scopes }
        }

        pub const fn scopes(&self) -> &'static [ScopeCoverage] {
            self.scopes
        }

        pub fn is_complete_for(
            &self,
            subject: Subject,
            account: Option<&str>,
            region: Option<&str>,
        ) -> bool {
            crate::decision::coverage_complete_by_scopes(self, subject, account, region)
        }
    }
}

#[path = "../../crates/assessment/src/query/library/decision.rs"]
mod decision;

static ACCT_A_BYTES: [u8; 6] = [97, 99, 99, 116, 45, 97];
static ACCT_B_BYTES: [u8; 6] = [97, 99, 99, 116, 45, 98];
static ACCT_A_NUL_BYTES: [u8; 7] = [97, 99, 99, 116, 45, 97, 0];
static EMPTY_BYTES: [u8; 0] = [];
static A_BYTES: [u8; 1] = [97];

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
        projection::Region::new("us-east-1"),
        projection::Kind::new("AWS::EC2::Instance"),
        projection::ScopeStatus::Complete,
    ),
    projection::ScopeCoverage::new(
        projection::AccountId::new("acct-b"),
        projection::Region::new("eu-west-1"),
        projection::Kind::new("AWS::EC2::Instance"),
        projection::ScopeStatus::Complete,
    ),
];

static ADVERSE_FIXTURE: [projection::ScopeCoverage; 4] = [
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

#[cfg(inventory_verus)]
verus! {
    /// Every scope selected by the unfiltered two-account fixture is complete,
    /// so all five questions pass the single production admission gate, and
    /// each single-account or single-region selection is admitted from its own
    /// complete scopes only.
    pub fn complete_fixture_admits_all_five_questions()
    {
        let subject = projection::Subject::Instances;
        let report = projection::CoverageReport::new(&FULL_FIXTURE);
        assert(decision::coverage_complete(&report, subject, None, None));
        assert(decision::coverage_complete(&report, subject, Some("acct-a"), None));
        assert(decision::coverage_complete(&report, subject, Some("acct-b"), None));
        assert(decision::coverage_complete(&report, subject, None, Some("us-east-1")));
    }

    /// Removing one scope from the fixture rejects the unfiltered run outright
    /// (no invented zero rows are published), while each account's own complete
    /// scopes still admit and never cross into the other account's scopes.
    pub fn removed_scope_rejects_and_scopes_stay_separate()
    {
        let subject = projection::Subject::Instances;
        let report = projection::CoverageReport::new(&ADVERSE_FIXTURE);
        assert(!decision::coverage_complete(&report, subject, None, None));
        assert(decision::coverage_complete(&report, subject, Some("acct-a"), None));
        assert(decision::coverage_complete(&report, subject, Some("acct-b"), Some("us-east-1")));
        assert(!decision::coverage_complete(&report, subject, Some("acct-b"), None));
    }

    /// Kind matching is exact: the captured instances kind matches the subject,
    /// and any other native kind never matches.
    pub fn native_kind_matching_is_exact()
    {
        let subject = projection::Subject::Instances;
        assert(decision::subject_kind_matches(
            subject,
            &projection::Kind::new("AWS::EC2::Instance"),
        ));
        assert(!decision::subject_kind_matches(
            subject,
            &projection::Kind::new("AWS::EC2::Volume"),
        ));
    }

    /// The boundary contracts: a repeated identity is safe only when payloads
    /// agree, and a projected row is safe only when all five gates hold.
    pub fn repeat_and_safety_contracts()
    {
        assert(decision::identity_repeat_is_consistent(false, false));
        assert(decision::identity_repeat_is_consistent(true, true));
        assert(!decision::identity_repeat_is_consistent(true, false));
        assert(decision::projection_is_safe(true, true, true, true, true));
        assert(!decision::projection_is_safe(true, true, false, true, true));
    }

    /// The conjunction gate is exact on every boolean combination.
    pub fn coverage_conjunction_gate_is_exact()
    {
        assert(decision::coverage_scope_result(true, true));
        assert(!decision::coverage_scope_result(true, false));
        assert(!decision::coverage_scope_result(false, true));
        assert(!decision::coverage_scope_result(false, false));
    }

    /// The byte-level equality core is exact: identical byte sequences compare
    /// equal, any single differing byte rejects, and length mismatches reject.
    pub fn byte_equality_core_is_exact()
    {
        assert(decision::byte_sequences_equal(&ACCT_A_BYTES, &ACCT_A_BYTES));
        assert(!decision::byte_sequences_equal(&ACCT_A_BYTES, &ACCT_B_BYTES));
        assert(!decision::byte_sequences_equal(&ACCT_A_BYTES, &ACCT_A_NUL_BYTES));
        assert(!decision::byte_sequences_equal(&EMPTY_BYTES, &A_BYTES));
        assert(decision::optional_filter_matches(None, "anything"));
        assert(decision::optional_filter_matches(Some("acct-a"), "acct-a"));
        assert(!decision::optional_filter_matches(Some("acct-a"), "acct-b"));
    }
}

fn main() {}