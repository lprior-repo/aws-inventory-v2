#![cfg_attr(inventory_verus, feature(proc_macro_hygiene))]
#[path = "proof_library_decision.rs"]
mod decision;

mod inventory_core {
    pub mod inventory {
        #[derive(Clone, Copy, PartialEq, Eq, Debug)]
        pub struct Kind {
            text: &'static str,
        }
        impl Kind {
            pub const fn new(text: &'static str) -> Self {
                Self { text }
            }
            pub const fn as_str(&self) -> &str {
                self.text
            }
        }
    }
}

mod projection {
    use super::decision;
    use super::inventory_core::inventory::Kind;

    #[derive(Clone, Copy, PartialEq, Eq, Debug)]
    pub enum Subject {
        Instances,
        Buckets,
    }

    impl Subject {
        pub const fn catalog_kind(self) -> &'static str {
            match self {
                Subject::Instances => "AWS::EC2::Instance",
                Subject::Buckets => "AWS::S3::Bucket",
            }
        }
    }

    #[derive(Clone, Copy, PartialEq, Eq, Debug)]
    pub enum CoverageFailure {
        MissingScope,
        Partial,
        Failed,
        Truncated,
    }

    #[derive(Clone, Copy, PartialEq, Eq, Debug)]
    pub enum ScopeStatus {
        Complete,
        Unknown(CoverageFailure),
    }

    #[derive(Clone, Copy, PartialEq, Eq, Debug)]
    pub struct ScopeCoverage {
        account: &'static str,
        region: &'static str,
        kind: Kind,
        status: ScopeStatus,
    }

    impl ScopeCoverage {
        pub const fn new(
            account: &'static str,
            region: &'static str,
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
        pub const fn account(&self) -> &str {
            self.account
        }
        pub const fn region(&self) -> &str {
            self.region
        }
        pub const fn kind(&self) -> &Kind {
            &self.kind
        }
        pub const fn status(&self) -> ScopeStatus {
            self.status
        }
    }

    #[derive(Clone, PartialEq, Eq, Debug)]
    pub struct CoverageReport {
        scopes: Vec<ScopeCoverage>,
    }

    impl CoverageReport {
        pub const fn new(scopes: Vec<ScopeCoverage>) -> Self {
            Self { scopes }
        }
        pub const fn scopes(&self) -> &[ScopeCoverage] {
            &self.scopes
        }
        pub fn is_complete_for(
            &self,
            subject: Subject,
            account: Option<&str>,
            region: Option<&str>,
        ) -> bool {
            decision::coverage_complete_by_scopes(self, subject, account, region)
        }
    }
}

#[cfg(inventory_verus)]
use inventory_core::inventory::Kind;
#[cfg(inventory_verus)]
use projection::{CoverageFailure, CoverageReport, ScopeCoverage, ScopeStatus, Subject};
#[cfg(inventory_verus)]
use vstd::prelude::*;

#[cfg(inventory_verus)]
verus! {
    pub open spec fn bucket_kind_text() -> &'static str {
        "AWS::S3::Bucket"
    }

    pub open spec fn instance_kind_text() -> &'static str {
        "AWS::EC2::Instance"
    }

    pub open spec fn account_a_text() -> &'static str {
        "111111111111"
    }

    pub open spec fn account_b_text() -> &'static str {
        "222222222222"
    }

    pub open spec fn account_uncovered_text() -> &'static str {
        "333333333333"
    }

    pub open spec fn global_region_text() -> &'static str {
        "global"
    }

    pub open spec fn bucket_kind() -> Kind {
        Kind {
            text: "AWS::S3::Bucket",
        }
    }

    pub open spec fn instance_kind() -> Kind {
        Kind {
            text: "AWS::EC2::Instance",
        }
    }

    pub open spec fn complete_scope(account: &'static str) -> ScopeCoverage {
        ScopeCoverage {
            account,
            region: "global",
            kind: bucket_kind(),
            status: ScopeStatus::Complete,
        }
    }

    fn full_selection_admitted_with_complete_two_account_coverage() {
        let report = CoverageReport::new(vec![
            ScopeCoverage::new(
                "111111111111",
                "global",
                Kind::new("AWS::S3::Bucket"),
                ScopeStatus::Complete,
            ),
            ScopeCoverage::new(
                "222222222222",
                "global",
                Kind::new("AWS::S3::Bucket"),
                ScopeStatus::Complete,
            ),
        ]);
        let admitted = decision::coverage_complete_by_scopes(&report, Subject::Buckets, None, None);
        proof {
            assert(admitted == decision::coverage_result_is_complete(true, true));
            assert(admitted);
        }
    }

    fn account_filter_selects_exact_scope_only() {
        let report = CoverageReport::new(vec![
            ScopeCoverage::new(
                "111111111111",
                "global",
                Kind::new("AWS::S3::Bucket"),
                ScopeStatus::Complete,
            ),
            ScopeCoverage::new(
                "222222222222",
                "global",
                Kind::new("AWS::S3::Bucket"),
                ScopeStatus::Complete,
            ),
        ]);
        let a = decision::coverage_complete_by_scopes(
            &report,
            Subject::Buckets,
            Some("111111111111"),
            None,
        );
        let b = decision::coverage_complete_by_scopes(
            &report,
            Subject::Buckets,
            Some("222222222222"),
            None,
        );
        let other = decision::coverage_complete_by_scopes(
            &report,
            Subject::Buckets,
            Some("333333333333"),
            None,
        );
        proof {
            assert(a);
            assert(b);
            assert(!other);
        }
    }

    fn removed_coverage_rejects_without_invented_zero_or_cross_account_match() {
        let report = CoverageReport::new(vec![
            ScopeCoverage::new(
                "111111111111",
                "global",
                Kind::new("AWS::S3::Bucket"),
                ScopeStatus::Unknown(CoverageFailure::MissingScope),
            ),
            ScopeCoverage::new(
                "222222222222",
                "global",
                Kind::new("AWS::S3::Bucket"),
                ScopeStatus::Complete,
            ),
        ]);
        let full = decision::coverage_complete_by_scopes(&report, Subject::Buckets, None, None);
        let removed = decision::coverage_complete_by_scopes(
            &report,
            Subject::Buckets,
            Some("111111111111"),
            None,
        );
        let covered = decision::coverage_complete_by_scopes(
            &report,
            Subject::Buckets,
            Some("222222222222"),
            None,
        );
        let unmatched = decision::coverage_complete_by_scopes(
            &report,
            Subject::Buckets,
            Some("333333333333"),
            None,
        );
        proof {
            assert(!full);
            assert(!removed);
            assert(covered);
            assert(!unmatched);
        }
    }

    fn coverage_gate_requires_matching_and_complete_scopes() {
        proof {
            assert(decision::coverage_result_is_complete(true, true));
            assert(!decision::coverage_result_is_complete(true, false));
            assert(!decision::coverage_result_is_complete(false, true));
            assert(
                decision::coverage_scope_result(true, false)
                    == decision::coverage_result_is_complete(true, false)
            );
            assert(
                decision::coverage_scope_result(false, true)
                    == decision::coverage_result_is_complete(false, true)
            );
        }
    }

    fn bucket_kind_binds_only_exact_native_kind() {
        let buckets = Kind::new("AWS::S3::Bucket");
        let instance = Kind::new("AWS::EC2::Instance");
        proof {
            assert(decision::subject_kind_matches(Subject::Buckets, &buckets));
            assert(!decision::subject_kind_matches(Subject::Buckets, &instance));
            assert(!decision::subject_kind_matches(Subject::Instances, &buckets));
            assert(decision::native_kind_equality(
                "AWS::S3::Bucket",
                "AWS::S3::Bucket",
            ));
            assert(!decision::native_kind_equality(
                "AWS::S3::Bucket",
                "AWS::EC2::Instance",
            ));
        }
    }

    fn repeated_identity_deduplicates_without_duplicate_aggregates() {
        proof {
            assert(decision::identity_repeat_is_consistent(true, true));
            assert(!decision::identity_repeat_is_consistent(true, false));
            assert(decision::identity_repeat_is_consistent(false, false));
        }
    }

    fn projected_row_requires_every_gate() {
        proof {
            assert(decision::projection_is_safe(true, true, true, true, true));
            assert(!decision::projection_is_safe(false, true, true, true, true));
            assert(!decision::projection_is_safe(true, false, true, true, true));
            assert(!decision::projection_is_safe(true, true, false, true, true));
            assert(!decision::projection_is_safe(true, true, true, false, true));
            assert(!decision::projection_is_safe(true, true, true, true, false));
        }
    }

    fn main() {}
}