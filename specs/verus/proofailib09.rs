#![feature(proc_macro_hygiene)]
extern crate self as inventory_core;

#[path = "../../crates/assessment/src/query/library/decision_core.rs"]
mod decision_core;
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
    const EC2_KIND: &'static str = "AWS::EC2::Instance";

    fn scope_coverage(
        account: &'static str,
        region: &'static str,
        kind: &'static str,
        status: projection::ScopeStatus,
    ) -> (coverage: projection::ScopeCoverage)
    ensures coverage.account().as_str() == account
        && coverage.region().as_str() == region
        && coverage.kind().as_str() == kind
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
        let admitted = report.is_complete_for(projection::Subject::Databases, None, None);
        assert(admitted == true);
    }

    /// Scope A coverage removed while B stays complete: the unfiltered run
    /// selects both scopes, so it must reject instead of inventing zeros.
    fn removed_scope_rejects_unfiltered_run() {
        let report = fixture_report(projection::ScopeStatus::Unknown);
        let admitted = report.is_complete_for(projection::Subject::Databases, None, None);
        assert(admitted == false);
        let scoped = report.is_complete_for(
            projection::Subject::Databases,
            Some(ACCOUNT_B),
            Some(REGION_WEST),
        );
        assert(scoped == true);
    }

    /// Exact account+region selection admits only the matching complete scope.
    fn exact_scope_selection_admits() {
        let report = fixture_report(projection::ScopeStatus::Unknown);
        let admitted = report.is_complete_for(
            projection::Subject::Databases,
            Some(ACCOUNT_B),
            Some(REGION_WEST),
        );
        assert(admitted == true);
        let wrong_account = report.is_complete_for(
            projection::Subject::Databases,
            Some(ACCOUNT_A),
            Some(REGION_WEST),
        );
        assert(wrong_account == false);
    }

    /// A cross account/region pair matches no captured scope and rejects.
    fn cross_account_region_pair_rejects() {
        let report = fixture_report(projection::ScopeStatus::Complete);
        let admitted = report.is_complete_for(
            projection::Subject::Databases,
            Some(ACCOUNT_A),
            Some(REGION_WEST),
        );
        assert(admitted == false);
        let unmatched = report.is_complete_for(
            projection::Subject::Databases,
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
            &inventory_core::inventory::Kind(EC2_KIND),
        );
        assert(ec2 == false);
    }

    /// Native-kind byte equality matches literal string equality.
    fn kind_equality_matches_literal_equality() {
        assert(
            library_decision::native_kind_equality(RDS_KIND.as_bytes(), RDS_KIND.as_bytes())
                == true,
        );
        assert(
            library_decision::native_kind_equality(RDS_KIND.as_bytes(), EC2_KIND.as_bytes())
                == false,
        );
    }

    /// The admission composition is exactly has_matching && all_complete.
    fn admission_composition_is_exact(has: bool, complete: bool)
        -> (accepted: bool)
    ensures accepted == (has && complete)
        && accepted == decision_core::coverage_result_is_complete(has, complete),
    {
        let accepted = library_decision::coverage_scope_result(has, complete);
        assert(accepted == decision_core::coverage_result_is_complete(has, complete));
        accepted
    }

    /// The bounded fold step composes has/all-complete exactly as documented.
    fn scope_step_semantics(
        has: bool,
        all_complete: bool,
        scope_matches: bool,
        scope_complete: bool,
    ) -> (step: (bool, bool))
    ensures step.0 == (has || scope_matches)
        && step.1 == (all_complete && (!scope_matches || scope_complete)),
    {
        decision_core::coverage_scope_step(has, all_complete, scope_matches, scope_complete)
    }

    /// Repeated identity rows are deduplicated only when payloads agree.
    fn repeat_identity_is_consistent(same_identity: bool, same_payload: bool)
        -> (consistent: bool)
    ensures consistent == (!same_identity || same_payload),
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
            && identity_consistent && detail_supported),
    {
        library_decision::projection_is_safe(
            subject_match,
            contract_valid,
            coverage_complete,
            identity_consistent,
            detail_supported,
        )
    }

    /// The scope match composition is the conjunction of kind, account and region matches.
    fn scope_match_composition_is_exact(
        subject_matches: bool,
        account_matches: bool,
        region_matches: bool,
    ) -> (matched: bool)
    ensures matched == (subject_matches && account_matches && region_matches),
    {
        decision_core::coverage_scope_matches(subject_matches, account_matches, region_matches)
    }
}

#[cfg(flux)]
#[flux::sig(fn(status: bool) -> bool[status])]
fn flux_scope_admission(status: bool) -> bool {
    library_decision::coverage_scope_result(status, true)
}

fn main() {}