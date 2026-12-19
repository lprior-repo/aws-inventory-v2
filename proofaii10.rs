#[cfg(inventory_verus)]
use vstd::prelude::*;
#[path = "crates/assessment/src/iac/pulumi_matching/decision.rs"]
mod decision;

fn main() {
    assert!(decision::aws_type_facts_match(
        "s3", "Bucket", "aws", "s3", "Bucket",
    ));
    assert!(!decision::aws_type_facts_match(
        "s3", "Bucket", "aws", "ec2", "Instance",
    ));
    assert!(!decision::aws_type_facts_match(
        "s3", "Bucket", "pulumi", "s3", "Bucket",
    ));
    assert!(decision::exact_scoped_identity(
        "bucket-1", "bucket-1", "123456789012", "123456789012", "us-east-1", "us-east-1",
    ));
    assert!(!decision::exact_scoped_identity(
        "bucket-1", "bucket-1", "123456789012", "123456789012", "us-east-1", "us-west-2",
    ));
    assert!(decision::exact_id_matches("bucket-1", "bucket-1"));
    assert!(!decision::exact_id_matches("bucket-1", "bucket-10"));
    assert_eq!(
        decision::resolve_candidate(true, true, true, false, true, false),
        decision::CandidateDecision::Linked,
    );
    assert_eq!(
        decision::resolve_candidate(false, false, false, false, false, false),
        decision::CandidateDecision::UnknownId,
    );
    assert_eq!(
        decision::resolve_candidate(true, true, true, false, false, false),
        decision::CandidateDecision::UnverifiedEvidence,
    );
    assert_eq!(
        decision::resolve_candidate(false, false, false, false, false, true),
        decision::CandidateDecision::IncompleteInventory,
    );
    assert_eq!(
        decision::resolve_candidate(false, true, true, true, true, false),
        decision::CandidateDecision::AmbiguousInventoryIdentity,
    );
    assert_eq!(
        decision::resolve_candidate(false, true, true, false, true, false),
        decision::CandidateDecision::Linked,
    );
    assert_eq!(
        decision::observe_identity(decision::IdentityObservation::Ambiguous),
        decision::IdentityObservation::Ambiguous,
    );
}

#[cfg(inventory_verus)]
verus! {
    fn exact_aws_type_facts_resolve() -> (result: bool)
        ensures result == decision::aws_type_facts_match_spec(
            "s3", "Bucket", "aws", "s3", "Bucket",
        ),
    {
        decision::aws_type_facts_match("s3", "Bucket", "aws", "s3", "Bucket")
    }

    fn provider_namespace_never_matches_inventory() -> (result: bool)
        ensures result == decision::aws_type_facts_match_spec(
            "s3", "Bucket", "pulumi", "s3", "Bucket",
        )
            && !result,
    {
        decision::aws_type_facts_match("s3", "Bucket", "pulumi", "s3", "Bucket")
    }

    fn exact_physical_id_and_scope_resolve_linked(
        id: &str,
        account: &str,
        region: &str,
    ) -> (result: decision::CandidateDecision)
        ensures decision::exact_scoped_identity_spec(id, id, account, account, region, region)
            && result == decision::resolve_candidate_spec(true, true, true, false, true, false)
            && result == decision::CandidateDecision::Linked,
    {
        let exact_scope = decision::exact_scoped_identity(
            id, id, account, account, region, region,
        );
        proof {
            assert(decision::exact_scoped_identity_spec(
                id, id, account, account, region, region,
            ));
            assert(exact_scope);
        }
        let result = decision::resolve_candidate(true, exact_scope, true, false, true, false);
        result
    }

    fn cross_region_is_rejected(
        id: &str,
        account: &str,
        expected_region: &str,
        other_region: &str,
    ) -> (exact: bool)
        requires expected_region@ != other_region@
        ensures exact == decision::exact_scoped_identity_spec(
            id, id, account, account, expected_region, other_region,
        )
            && !exact,
    {
        decision::exact_scoped_identity(
            id, id, account, account, expected_region, other_region,
        )
    }

    fn unverified_candidate_is_not_linked()
        -> (result: decision::CandidateDecision)
        ensures result == decision::resolve_candidate_spec(
                true, true, true, false, false, false,
            )
            && result == decision::CandidateDecision::UnverifiedEvidence,
    {
        decision::resolve_candidate(true, true, true, false, false, false)
    }

    fn candidate_requires_exact_identity_and_verified_edge(
        id_in_scope: bool,
        exact_identity_matches: bool,
        kind_matches: bool,
        identity_ambiguous: bool,
        has_verified_edge: bool,
        inventory_partial: bool,
    ) -> (result: decision::CandidateDecision)
        ensures (result == decision::CandidateDecision::Linked)
            == (!identity_ambiguous && exact_identity_matches && kind_matches && has_verified_edge),
    {
        proof {
            reveal(decision::resolve_candidate_spec);
        }
        decision::resolve_candidate(
            id_in_scope,
            exact_identity_matches,
            kind_matches,
            identity_ambiguous,
            has_verified_edge,
            inventory_partial,
        )
    }

    fn unknown_id_remains_unresolved()
        -> (result: decision::CandidateDecision)
        ensures result == decision::CandidateDecision::UnknownId,
    {
        decision::resolve_candidate(false, false, false, false, false, false)
    }

    fn ambiguous_inventory_identity_never_links()
        -> (result: decision::CandidateDecision)
        ensures result == decision::resolve_candidate_spec(
                false, true, true, true, true, false,
            )
            && result == decision::CandidateDecision::AmbiguousInventoryIdentity,
    {
        decision::resolve_candidate(false, true, true, true, true, false)
    }

    fn ambiguous_identity_stays_ambiguous()
        -> (result: decision::IdentityObservation)
        ensures result == decision::observe_identity_spec(decision::IdentityObservation::Ambiguous)
            && result == decision::IdentityObservation::Ambiguous,
    {
        decision::observe_identity(decision::IdentityObservation::Ambiguous)
    }
}
