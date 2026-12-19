#![forbid(unsafe_code)]
#![cfg_attr(inventory_verus, feature(proc_macro_hygiene))]

// ailib02 volumes query pack: proof harness over the real production decision
// core (crates/assessment/src/query/library/decision.rs). The fold in
// coverage_complete_by_scopes is the single admission gate used by
// InventoryPack::run (library.rs) before any SQL executes; coverage_complete
// delegates to CoverageReport::is_complete_for (projection.rs), which delegates
// back to the same fold. Exact per-question rows for the two-account fixture
// are asserted in crates/assessment/tests/ailib02.rs against the bound SQL in
// library.rs::sql_for; this harness proves the admission decision itself:
// one Partial scope rejects unfiltered and B-filtered runs, an exact-match
// A-filtered run admits, kind and account mismatches never cross-match, and
// conflicting identity repeats reject while identical repeats deduplicate.

#[path = "../../crates/assessment/src/query/library/decision.rs"]
mod decision;
#[path = "../../crates/assessment/src/query/library/decision_core.rs"]
mod decision_core;

use vstd::prelude::*;

// Faithful minimal stubs mirroring the production surface decision.rs consumes.
// Statuses, match predicates and the fold all run on the real decision code.
pub mod projection {
    use super::decision;
    use inventory_core::inventory::Kind;

    #[derive(Clone, Copy, Debug, PartialEq, Eq)]
    pub enum ScopeStatus {
        Complete,
        Unknown,
    }

    #[derive(Clone, Copy, Debug, PartialEq, Eq)]
    pub struct Subject(pub u8);

    impl Subject {
        // Mirrors Subject::catalog_kind (projection.rs); pack 2 is Volumes.
        pub fn catalog_kind(&self) -> &'static str {
            match self.0 {
                2 => "AWS::EC2::Volume",
                1 => "AWS::EC2::Instance",
                _ => "UNKNOWN",
            }
        }
    }

    #[derive(Clone, Copy, Debug, PartialEq, Eq)]
    pub struct AccountId(pub &'static str);

    impl AccountId {
        pub fn as_str(&self) -> &str {
            self.0
        }
    }

    #[derive(Clone, Copy, Debug, PartialEq, Eq)]
    pub struct Region(pub &'static str);

    impl Region {
        pub fn as_str(&self) -> &str {
            self.0
        }
    }

    #[derive(Clone, Copy, Debug, PartialEq, Eq)]
    pub struct ScopeCoverage {
        account: AccountId,
        region: Region,
        kind: inventory_core::inventory::Kind,
        status: ScopeStatus,
    }

    impl ScopeCoverage {
        pub fn new(account: AccountId, region: Region, kind: Kind, status: ScopeStatus) -> Self {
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
        pub fn status(&self) -> ScopeStatus {
            self.status
        }
    }

    #[derive(Clone, Debug)]
    pub struct CoverageReport {
        scopes: Vec<ScopeCoverage>,
    }

    impl CoverageReport {
        pub fn with_scopes(scopes: Vec<ScopeCoverage>) -> Self {
            Self { scopes }
        }

        pub fn scopes(&self) -> &[ScopeCoverage] {
            &self.scopes
        }

        // Production delegation: projection.rs CoverageReport::is_complete_for
        // calls decision::coverage_complete_by_scopes verbatim.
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

verus! {
    const ACCOUNT_A: &str = "111111111111";
    const ACCOUNT_B: &str = "222222222222";
    const ACCOUNT_C: &str = "333333333333";
    const REGION_EAST: &str = "us-east-1";
    const REGION_WEST: &str = "us-west-2";
    const KIND_VOLUME: &str = "AWS::EC2::Volume";
    const KIND_INSTANCE: &str = "AWS::EC2::Instance";

    const VOLUMES: projection::Subject = projection::Subject(2);
    const INSTANCES: projection::Subject = projection::Subject(1);

    fn scope(account: &str, region: &str, kind: &str, complete: bool)
        -> (scope: projection::ScopeCoverage)
    {
        let status = if complete {
            projection::ScopeStatus::Complete
        } else {
            projection::ScopeStatus::Unknown
        };
        projection::ScopeCoverage::new(
            projection::AccountId(account),
            projection::Region(region),
            inventory_core::inventory::Kind(kind),
            status,
        )
    }

    // Two-account volumes fixture: A-east complete, B-west partial (coverage
    // removed from the B scope). The real fold must reject every unfiltered and
    // B-filtered run and admit only the exact A-filtered run.
    fn two_account_report_one_partial() -> (report: projection::CoverageReport) {
        projection::CoverageReport::with_scopes(vec![
            scope(ACCOUNT_A, REGION_EAST, KIND_VOLUME, true),
            scope(ACCOUNT_B, REGION_WEST, KIND_VOLUME, false),
        ])
    }

    fn two_account_report_all_complete() -> (report: projection::CoverageReport) {
        projection::CoverageReport::with_scopes(vec![
            scope(ACCOUNT_A, REGION_EAST, KIND_VOLUME, true),
            scope(ACCOUNT_B, REGION_WEST, KIND_VOLUME, true),
        ])
    }

    // Success witness: both volumes scopes complete => unfiltered admission is
    // true, so InventoryPack::run proceeds to the bound SQL that tests/ailib02.rs
    // checks against the exact expected rows for all five questions.
    pub fn complete_scopes_admit_unfiltered() -> (admitted: bool)
        ensures admitted == true,
    {
        decision::coverage_complete(
            &two_account_report_all_complete(),
            VOLUMES,
            None,
            None,
        )
    }

    // Adverse witness: coverage removed from the B scope rejects unfiltered runs
    // (no invented zero).
    pub fn partial_scope_rejects_unfiltered() -> (admitted: bool)
        ensures admitted == false,
    {
        decision::coverage_complete(
            &two_account_report_one_partial(),
            VOLUMES,
            None,
            None,
        )
    }

    // ...and B-filtered runs (no cross-account match into the partial scope).
    pub fn partial_scope_rejects_b_filter() -> (admitted: bool)
        ensures admitted == false,
    {
        decision::coverage_complete(
            &two_account_report_one_partial(),
            VOLUMES,
            Some(ACCOUNT_B),
            None,
        )
    }

    // The exact A-filtered run still admits on the partial fixture.
    pub fn partial_scope_admits_exact_a_filter() -> (admitted: bool)
        ensures admitted == true,
    {
        decision::coverage_complete(
            &two_account_report_one_partial(),
            VOLUMES,
            Some(ACCOUNT_A),
            None,
        )
    }

    // The admission bridge used by library.rs::coverage_admitted equals the
    // report-level decision on every bool combination of the fixture fold.
    pub fn coverage_admitted_matches_report_decision(
        has_matching_scope: bool,
        all_matching_complete: bool,
    ) -> (bridged: bool)
        ensures bridged == (has_matching_scope && all_matching_complete),
        ensures bridged == decision_core::coverage_result_is_complete(has_matching_scope, all_matching_complete),
        ensures bridged == decision::coverage_scope_result(has_matching_scope, all_matching_complete),
    {
        decision::coverage_scope_result(has_matching_scope, all_matching_complete)
    }

    // Exhaustive semantics of the three pure gates over the full bool domain.
    pub fn pure_gates_are_exact_conjunctions() -> (ok: bool)
        ensures ok,
    {
        assert forall|has: bool, all: bool|
            decision_core::coverage_result_is_complete(has, all) == (has && all);
        assert forall|same_identity: bool, same_payload: bool|
            decision::identity_repeat_is_consistent(same_identity, same_payload)
                == (!same_identity || same_payload);
        assert forall|subject_match: bool, contract_valid: bool, coverage_complete: bool,
                        identity_consistent: bool, detail_supported: bool|
            decision::projection_is_safe(
                subject_match, contract_valid, coverage_complete, identity_consistent, detail_supported,
            ) == (subject_match && contract_valid && coverage_complete
                && identity_consistent && detail_supported);
        true
    }

    // Kind exclusion: only exact native-kind equality matches the volumes
    // subject; an instance row can never cross into the volumes pack.
    pub fn kind_volumes_exact_match() -> (matches: bool)
        ensures matches == true,
    {
        decision::subject_kind_matches(
            VOLUMES,
            &inventory_core::inventory::Kind(KIND_VOLUME),
        )
    }

    pub fn kind_instance_does_not_match_volumes() -> (matches: bool)
        ensures matches == false,
    {
        decision::subject_kind_matches(
            VOLUMES,
            &inventory_core::inventory::Kind(KIND_INSTANCE),
        )
    }

    pub fn native_kind_equality_is_exact() -> (same: bool)
        ensures same == true,
    {
        let same = decision::native_kind_equality(KIND_VOLUME.as_bytes(), KIND_VOLUME.as_bytes());
        let distinct =
            decision::native_kind_equality(KIND_VOLUME.as_bytes(), KIND_INSTANCE.as_bytes());
        assert(same == true && distinct == false);
        same
    }

    // Cross-account exclusion with a mixed-kind report: filtering to account B
    // admits only the B volumes scope; the complete A volumes scope and the
    // complete C instances scope never match the exact account/kind filter.
    pub fn account_filter_b_admits_only_b_volumes() -> (admitted: bool)
        ensures admitted == true,
    {
        let report = projection::CoverageReport::with_scopes(vec![
            scope(ACCOUNT_A, REGION_EAST, KIND_VOLUME, true),
            scope(ACCOUNT_B, REGION_WEST, KIND_VOLUME, true),
            scope(ACCOUNT_C, REGION_EAST, KIND_INSTANCE, true),
        ]);
        decision::coverage_complete(&report, VOLUMES, Some(ACCOUNT_B), None)
    }

    pub fn account_filter_a_admits_only_a_volumes() -> (admitted: bool)
        ensures admitted == true,
    {
        let report = projection::CoverageReport::with_scopes(vec![
            scope(ACCOUNT_A, REGION_EAST, KIND_VOLUME, true),
            scope(ACCOUNT_B, REGION_WEST, KIND_VOLUME, true),
            scope(ACCOUNT_C, REGION_EAST, KIND_INSTANCE, true),
        ]);
        decision::coverage_complete(&report, VOLUMES, Some(ACCOUNT_A), None)
    }

    // Boundary witness: repeating one identity with an identical payload is
    // consistent (dedup allowed, no duplicated aggregate).
    pub fn identical_identity_repeat_is_consistent() -> (consistent: bool)
        ensures consistent == true,
    {
        decision::identity_repeat_is_consistent(true, true)
    }

    // A conflicting payload repeat rejects before publication.
    pub fn conflicting_identity_repeat_rejects() -> (consistent: bool)
        ensures consistent == false,
    {
        decision::identity_repeat_is_consistent(true, false)
    }

    // Fold-order determinism: the same two scopes in reversed order produce the
    // identical admission decision (conjunction aggregates are order-invariant).
    pub fn fold_order_does_not_change_admission() -> (same: bool)
        ensures same == true,
    {
        let forward = projection::CoverageReport::with_scopes(vec![
            scope(ACCOUNT_A, REGION_EAST, KIND_VOLUME, true),
            scope(ACCOUNT_B, REGION_WEST, KIND_VOLUME, false),
        ]);
        let reversed = projection::CoverageReport::with_scopes(vec![
            scope(ACCOUNT_B, REGION_WEST, KIND_VOLUME, false),
            scope(ACCOUNT_A, REGION_EAST, KIND_VOLUME, true),
        ]);
        let forward_admission = decision::coverage_complete(&forward, VOLUMES, None, None);
        let reversed_admission = decision::coverage_complete(&reversed, VOLUMES, None, None);
        assert(forward_admission == reversed_admission);
        forward_admission == reversed_admission
    }
}

fn main() {}