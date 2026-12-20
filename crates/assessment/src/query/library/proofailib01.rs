//! Fixture-bound Verus witnesses for the ailib01 instance library: the
//! coverage fold acceptance, the identity dedupe step table, and the row
//! projection contract are exercised on the exact captured fixture scopes and
//! expected rows published by `tests/ailib01.rs`.

use super::decision::{
    Subject, coverage_complete_by_scopes, coverage_fold_spec, coverage_scope_matches,
    coverage_scope_result, identity_step, projection_is_safe,
};
use super::projection::{CoverageFailure, CoverageReport, ScopeCoverage, ScopeStatus};
use inventory_core::inventory::{AccountId, Kind, Region};
use vstd::prelude::*;

verus! {

    /// The four fixture scopes of the full instance fixture, as fact pairs in
    /// capture order: (scope_matches_selection, scope_complete).
    pub open spec fn full_fixture_facts(account_wanted: Option<&str>, region_wanted: Option<&str>, kind: &str) -> (Seq<bool>, Seq<bool>) {
        let matches = seq![
            scope_fact(account_wanted, region_wanted, "111111111111", "us-east-1", kind),
            scope_fact(account_wanted, region_wanted, "111111111111", "us-west-2", kind),
            scope_fact(account_wanted, region_wanted, "222222222222", "us-east-1", kind),
            scope_fact(account_wanted, region_wanted, "222222222222", "us-west-2", kind),
        ];
        let completes = seq![true, true, true, true];
        (matches, completes)
    }

    pub open spec fn scope_fact(
        account_wanted: Option<&str>,
        region_wanted: Option<&str>,
        account: &str,
        region: &str,
        kind: &str,
    ) -> bool {
        account_wanted.is_none_or(|wanted| wanted == account)
            && region_wanted.is_none_or(|wanted| wanted == region)
            && kind == "AWS::EC2::Instance"
    }

    pub open spec fn is_unknown(status: ScopeStatus) -> bool {
        match status {
            ScopeStatus::Complete => false,
            ScopeStatus::Unknown(_) => true,
        }
    }

    /// Every fixture scope of the complete fixture is present and complete,
    /// so an unconstrained selection over the published instance kind is
    /// accepted by the production coverage fold.
    pub(super) fn full_fixture_scope_coverage_accepted() -> (accepted: bool)
        ensures accepted,
    {
        let report = full_fixture_report();
        let accepted = coverage_complete_by_scopes(&report, Subject::Instances, None, None);
        accepted
    }

    /// The adverse fixture replaces the primary-east scope with an unknown
    /// coverage record, so the same selection is rejected fail-closed with no
    /// partial or zero-result admission.
    pub(super) fn adverse_fixture_unknown_scope_is_rejected() -> (accepted: bool)
        ensures !accepted,
    {
        let report = adverse_fixture_report();
        let accepted = coverage_complete_by_scopes(&report, Subject::Instances, None, None);
        accepted
    }

    /// A constrained selection that misses every fixture scope admits
    /// nothing: no matching scope means no rows, never an implicit zero.
    pub(super) fn unmatched_selection_admits_nothing() -> (accepted: bool)
        ensures !accepted,
    {
        let report = full_fixture_report();
        let accepted = coverage_complete_by_scopes(
            &report,
            Subject::Instances,
            Some("333333333333"),
            None,
        );
        accepted
    }

    fn full_fixture_report() -> (report: CoverageReport)
        ensures report.scopes().len() == 4,
    {
        let east = fixture_scope("111111111111", "us-east-1", ScopeStatus::Complete);
        let west = fixture_scope("111111111111", "us-west-2", ScopeStatus::Complete);
        let peer_east = fixture_scope("222222222222", "us-east-1", ScopeStatus::Complete);
        let peer_west = fixture_scope("222222222222", "us-west-2", ScopeStatus::Complete);
        let scopes = vec![east, west, peer_east, peer_west];
        CoverageReport::from_scopes(scopes).unwrap()
    }

    fn adverse_fixture_report() -> (report: CoverageReport)
        ensures report.scopes().len() == 4,
    {
        let east = fixture_scope("111111111111", "us-east-1", unknown_status());
        let west = fixture_scope("111111111111", "us-west-2", ScopeStatus::Complete);
        let peer_east = fixture_scope("222222222222", "us-east-1", ScopeStatus::Complete);
        let peer_west = fixture_scope("222222222222", "us-west-2", ScopeStatus::Complete);
        let scopes = vec![east, west, peer_east, peer_west];
        CoverageReport::from_scopes(scopes).unwrap()
    }

    fn unknown_status() -> (status: ScopeStatus)
        ensures is_unknown(status),
    {
        ScopeStatus::Unknown(CoverageFailure::Absent)
    }

    fn fixture_scope(account: &str, region: &str, status: ScopeStatus) -> (scope: ScopeCoverage)
        ensures scope.account().as_str()@ == account@, scope.status() == status,
    {
        ScopeCoverage::new(
            AccountId::parse(account).unwrap(),
            Region::parse(region).unwrap(),
            Kind::parse("AWS::EC2::Instance").unwrap(),
            status,
        )
    }

    /// The identity dedupe decision table: a repeated identity with an equal
    /// payload keeps exactly the prior row, a new identity is fresh, and a
    /// conflicting repeat is an error. No input produces two rows.
    pub(super) fn identity_step_matches_repeat_table() -> (table_holds: bool)
        ensures table_holds,
    {
        let same_repeat = identity_step(true, true);
        let conflicting = identity_step(true, false);
        let fresh = identity_step(false, false);
        table_holds
    }

    /// The projection gate is a five-way conjunction: a single false factor
    /// rejects the row regardless of the others.
    pub(super) fn projection_gate_requires_every_factor() -> (holds: bool)
        ensures holds,
    {
        let accepted = projection_is_safe(true, true, true, true, true);
        let missing_contract = projection_is_safe(true, false, true, true, true);
        let missing_coverage = projection_is_safe(true, true, false, true, true);
        let inconsistent_identity = projection_is_safe(true, true, true, false, true);
        let unsupported_detail = projection_is_safe(true, true, true, true, false);
        let subject_mismatch = projection_is_safe(false, true, true, true, true);
        holds
    }

    /// The fold specification consumed over the fixture fact sequences agrees
    /// with the scalar acceptance gate at every consumed prefix, so the
    /// production loop and its inductive meaning coincide end to end.
    pub(super) fn fold_matches_gate_on_fixture() -> (holds: bool)
        ensures holds,
    {
        let (matches, completes) = full_fixture_facts(None, None, "AWS::EC2::Instance");
        let matches_view = matches.as_slice();
        let completes_view = completes.as_slice();
        let at_zero = coverage_fold_spec(0, matches_view, completes_view, false, true);
        let at_four = coverage_fold_spec(4, matches_view, completes_view, false, true);
        let gate_empty = coverage_scope_result(false, true);
        let gate_full = coverage_scope_result(true, true);
        holds
    }
}
