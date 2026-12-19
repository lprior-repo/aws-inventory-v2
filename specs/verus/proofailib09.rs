#![feature(proc_macro_hygiene)]
extern crate self as inventory_core;

#[path = "../../crates/assessment/src/query/library/decision.rs"]
mod library_decision;

use vstd::prelude::*;

pub mod inventory {
    #[derive(Clone, Copy, Debug, PartialEq, Eq)]
    pub struct Kind(pub &'static str);

    impl Kind {
        pub fn as_str(&self) -> &'static str {
            self.0
        }
    }
}

mod projection {
    use super::inventory::Kind;

    #[derive(Clone, Copy, Debug, PartialEq, Eq)]
    pub enum ScopeStatus {
        Complete,
        Unknown,
    }

    #[derive(Clone, Copy, Debug, PartialEq, Eq)]
    pub struct AccountId(pub &'static str);

    impl AccountId {
        pub fn as_str(&self) -> &'static str {
            self.0
        }
    }

    #[derive(Clone, Copy, Debug, PartialEq, Eq)]
    pub struct Region(pub &'static str);

    impl Region {
        pub fn as_str(&self) -> &'static str {
            self.0
        }
    }

    #[derive(Clone, Copy, Debug, PartialEq, Eq)]
    pub enum Subject {
        Databases,
    }

    impl Subject {
        pub const fn catalog_kind(self) -> &'static str {
            "AWS::RDS::DBInstance"
        }
    }

    #[derive(Clone, Copy, Debug, PartialEq, Eq)]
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

        pub fn account(&self) -> &AccountId {
            &self.account
        }

        pub fn region(&self) -> &Region {
            &self.region
        }

        pub fn kind(&self) -> &Kind {
            &self.kind
        }

        pub const fn status(&self) -> ScopeStatus {
            self.status
        }
    }

    #[derive(Clone, Debug, PartialEq, Eq)]
    pub struct CoverageReport {
        scopes: Vec<ScopeCoverage>,
    }

    impl CoverageReport {
        pub fn new(scopes: Vec<ScopeCoverage>) -> Self {
            Self { scopes }
        }

        pub fn scopes(&self) -> &[ScopeCoverage] {
            &self.scopes
        }

        pub fn is_complete_for(
            &self,
            subject: Subject,
            account: Option<&str>,
            region: Option<&str>,
        ) -> bool {
            super::library_decision::coverage_complete_by_scopes(self, subject, account, region)
        }
    }
}

verus! {
    const ACCOUNT_A: &'static str = "111111111111";
    const ACCOUNT_B: &'static str = "222222222222";
    const REGION_EAST: &'static str = "us-east-1";
    const REGION_WEST: &'static str = "us-west-2";
    const RDS_KIND: &'static str = "AWS::RDS::DBInstance";

    fn scope_coverage(
        account: &'static str,
        region: &'static str,
        kind: &'static str,
        status: projection::ScopeStatus,
    ) -> (coverage: projection::ScopeCoverage)
    ensures coverage.account().as_str()@ == account
        && coverage.region().as_str()@ == region
        && coverage.kind().as_str()@ == kind
        && coverage.status() == status,
    {
        projection::ScopeCoverage::new(
            projection::AccountId(account),
            projection::Region(region),
            inventory_core::inventory::Kind(kind),
            status,
        )
    }

    fn fixture_report(status_a: projection::ScopeStatus)
        -> (report: projection::CoverageReport)
    ensures report.scopes().len() == 2,
    {
        projection::CoverageReport::new(vec![
            scope_coverage(ACCOUNT_A, REGION_EAST, RDS_KIND, status_a),
            scope_coverage(ACCOUNT_B, REGION_WEST, RDS_KIND, projection::ScopeStatus::Complete),
        ])
    }

    /// Both captured scopes complete and unfiltered: every selected scope is
    /// complete, so the five-question run is admitted with the full fixture.
    fn both_scopes_complete_admits_unfiltered_run() {
        let report = fixture_report(projection::ScopeStatus::Complete);
        let admitted = projection::Subject::Databases.is_complete_for(
            report,
            None,
            None,
        );
        assert(admitted == true);
        proof {
            assert(library_decision::coverage_scope_result(true, true) == true);
        }
    }

    /// Scope A coverage removed while B stays complete: the unfiltered run
    /// selects both scopes, so it must reject instead of inventing zeros.
    fn removed_scope_rejects_unfiltered_run() {
        let report = fixture_report(projection::ScopeStatus::Unknown);
        let admitted = projection::Subject::Databases.is_complete_for(report, None, None);
        assert(admitted == false);
        let scoped = projection::Subject::Databases.is_complete_for(
            report,
            Some(ACCOUNT_B),
            Some(REGION_WEST),
        );
        assert(scoped == true);
    }

    /// Exact account+region selection admits only the matching complete scope.
    fn exact_scope_selection_admits() {
        let report = fixture_report(projection::ScopeStatus::Unknown);
        let admitted = projection::Subject::Databases.is_complete_for(
            report,
            Some(ACCOUNT_B),
            Some(REGION_WEST),
        );
        assert(admitted == true);
        let wrong_account = projection::Subject::Databases.is_complete_for(
            report,
            Some(ACCOUNT_A),
            Some(REGION_WEST),
        );
        assert(wrong_account == false);
    }

    /// A cross account/region pair matches no captured scope and rejects.
    fn cross_account_region_pair_rejects() {
        let report = fixture_report(projection::ScopeStatus::Complete);
        let admitted = projection::Subject::Databases.is_complete_for(
            report,
            Some(ACCOUNT_A),
            Some(REGION_WEST),
        );
        assert(admitted == false);
        let unmatched = projection::Subject::Databases.is_complete_for(
            report,
            Some("999999999999"),
            None,
        );
        assert(unmatched == false);
    }

    /// The native-kind gate admits only the exact database kind.
    fn native_kind_gate_is_exact() {
        let databases = library_decision::subject_kind_matches(
            projection::Subject::Databases,
            &inventory_core::inventory::Kind(RDS_KIND),
        );
        assert(databases == true);
        let ec2 = library_decision::subject_kind_matches(
            projection::Subject::Databases,
            &inventory_core::inventory::Kind("AWS::EC2::Instance"),
        );
        assert(ec2 == false);
    }

    /// The admission composition is exactly has_matching && all_complete.
    fn admission_composition_is_exact(has: bool, complete: bool)
        -> (accepted: bool)
    ensures accepted == (has && complete)
        && accepted == library_decision::coverage_scope_result(has, complete)
        && accepted == library_decision::coverage_result_is_complete(has, complete),
    {
        library_decision::coverage_scope_result(has, complete)
    }

    /// Repeated identity rows are deduplicated only when payloads agree.
    fn repeat_identity_is_consistent(same_identity: bool, same_payload: bool)
        -> (consistent: bool)
    ensures consistent == (!same_identity || same_payload)
        && consistent == library_decision::identity_repeat_is_consistent(
            same_identity,
            same_payload,
        ),
    {
        library_decision::identity_repeat_is_consistent(same_identity, same_payload)
    }

    /// The five-question row gate is the conjunction of the five checks.
    fn projection_gate_conjunction(
        subject_match: bool,
        contract_valid: bool,
        coverage_complete: bool,
        identity_consistent: bool,
        detail_supported: bool,
    ) -> (safe: bool)
    ensures safe == (subject_match && contract_valid && coverage_complete
            && identity_consistent && detail_supported)
        && safe == library_decision::projection_is_safe(
            subject_match,
            contract_valid,
            coverage_complete,
            identity_consistent,
            detail_supported,
        ),
    {
        library_decision::projection_is_safe(
            subject_match,
            contract_valid,
            coverage_complete,
            identity_consistent,
            detail_supported,
        )
    }

    /// Native-kind equality is exact string equality.
    fn kind_equality_is_exact(native: &'static str, expected: &'static str)
        -> (equal: bool)
    ensures equal == (native == expected)
        && equal == library_decision::native_kind_equality(native, expected),
    {
        library_decision::native_kind_equality(native, expected)
    }
}

#[cfg(flux)]
#[flux::sig(fn(status: bool) -> bool[status])]
fn flux_scope_admission(status: bool) -> bool {
    library_decision::coverage_scope_result(status, true)
}

fn main() {}
