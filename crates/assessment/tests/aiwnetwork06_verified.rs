use inventory_assessment::evidence::edge::{
    NeighborhoodAssessment, NeighborhoodDecision, NeighborhoodIdentity, ReferenceState, ScopeState,
    UntrustedNeighborhoodClaims,
};
use inventory_assessment::snapshot::s05::Endpoint;
use inventory_assessment::waste::wnetwork06::{
    PolicyId, VerifiedNetworkError, VerifiedNetworkObservation, VerifiedRoute53Dependency,
};
use inventory_core::inventory::Observation;
use inventory_core::record::{Exclusions, FieldId, KeyRef, RecordBuilder, ValueRef};
use std::error::Error;

#[test]
fn caller_supplied_hour_quantity_is_rejected_before_verified_savings() -> Result<(), Box<dyn Error>>
{
    for (id, quantity) in [
        ("rslvr-endpoint-at-threshold", 10_000_000_000_i64),
        ("rslvr-endpoint-above-threshold", 100_000_000_000_i64),
    ] {
        let endpoint = Endpoint::new(
            "123456789012",
            "us-east-1",
            "AWS::Route53Resolver::ResolverEndpoint",
            id,
        )?;
        let mut record = RecordBuilder::new(4096, 32, 8)?;
        record.begin_map(None)?;
        record.scalar(
            Some(KeyRef::Field(FieldId::new(9_006)?)),
            ValueRef::Int(quantity),
        )?;
        record.end()?;
        let observation = Observation::new(
            endpoint.resource_key()?,
            record.finish()?,
            &Exclusions::none(),
            None,
        )?;
        let assessment =
            NeighborhoodAssessment::from_untrusted_claims(UntrustedNeighborhoodClaims {
                identity: NeighborhoodIdentity::from_endpoint(endpoint),
                forward: &[],
                reverse: &[],
                reference_state: ReferenceState::UnverifiedClaim,
                scope_state: ScopeState::Missing,
                expected_scope_count: None,
                scope_outcomes: None,
                authority_scope: None,
                decision: NeighborhoodDecision::Indeterminate,
                ambiguous_claims: 0,
                missing_scope: true,
            });
        let dependency =
            VerifiedRoute53Dependency::from_assessment(observation.key(), &assessment)?;
        if !matches!(
            VerifiedNetworkObservation::from_record(
                PolicyId::UnreferencedResolverEndpoint,
                &observation,
                dependency,
                None,
                1_000,
                2_000,
                "caller-supplied-observation",
            ),
            Err(VerifiedNetworkError::UnverifiedQuantity)
        ) {
            return Err("caller-supplied billed hours were not rejected".into());
        }
    }
    Ok(())
}
