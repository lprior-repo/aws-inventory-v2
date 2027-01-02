#![forbid(unsafe_code)]

#[cfg(inventory_verus)]
use vstd::prelude::*;

#[path = "../../crates/assessment/src/waste/wnetwork06/decision.rs"]
mod network06_decision;

#[cfg(inventory_verus)]
verus! {

fn main() {
    let resolver = network06_decision::resolver_priced_witness();
    assert(resolver.policy_id == network06_decision::PolicyId::UnreferencedResolverEndpoint);
    assert(resolver.subject == Some(network06_decision::SubjectId(7)));
    assert(resolver.decision == network06_decision::Decision::Match);
    assert(resolver.evidence.is_some());
    assert(resolver.amount_minor == Some(42));
    assert(resolver.provenance == Some(network06_decision::PriceProvenance::AwsPriceList));

    let unadmitted = network06_decision::unadmitted_provenance_witness();
    assert(unadmitted.policy_id == network06_decision::PolicyId::UnreferencedResolverEndpoint);
    assert(unadmitted.decision == network06_decision::Decision::Match);
    assert(unadmitted.evidence.is_some());
    assert(unadmitted.amount_minor.is_none());
    assert(unadmitted.provenance.is_none());
    assert(
        unadmitted.unpriced_reason
            == Some(network06_decision::UnpricedReason::UnadmittedProvenance)
    );

    let accepted_again = network06_decision::resolver_priced_witness();
    assert(accepted_again.subject == Some(network06_decision::SubjectId(7)));
    assert(accepted_again.policy_id == network06_decision::PolicyId::UnreferencedResolverEndpoint);
    assert(accepted_again.decision == network06_decision::Decision::Match);
    assert(accepted_again.evidence.is_some());
    assert(accepted_again.amount_minor == Some(42));
    let admitted = network06_decision::verified_savings_admitted(
        accepted_again.decision,
        accepted_again.policy_id,
        network06_decision::PolicyId::UnreferencedResolverEndpoint,
        accepted_again.subject,
        network06_decision::SubjectId(7),
        accepted_again.provenance,
        42i128,
    );
    assert(admitted);

    let mut rejected_evidence = network06_decision::witness_evidence(
        network06_decision::PolicyId::UnreferencedResolverEndpoint,
    );
    rejected_evidence.signal = network06_decision::NetworkSignal::Active;
    let rejected = network06_decision::evaluate(
        network06_decision::PolicyId::UnreferencedResolverEndpoint,
        rejected_evidence,
        Some(
            network06_decision::witness_price(
                network06_decision::PolicyId::UnreferencedResolverEndpoint,
            ),
        ),
    );
    assert(rejected.decision == network06_decision::Decision::NoMatch);
    assert(rejected.amount_minor.is_none());
    assert(rejected.evidence.is_none());
    assert(rejected.no_match_reason == Some(
        network06_decision::NoMatchReason::DependencyObserved,
    ));
    let rejected_admitted = network06_decision::verified_savings_admitted(
        rejected.decision,
        rejected.policy_id,
        network06_decision::PolicyId::UnreferencedResolverEndpoint,
        rejected.subject,
        network06_decision::SubjectId(7),
        Some(network06_decision::PriceProvenance::AwsPriceList),
        42i128,
    );
    assert(!rejected_admitted);

    let hosted_zone = network06_decision::hosted_zone_unpriced_witness();
    assert(hosted_zone.subject == Some(network06_decision::SubjectId(7)));
    let deployed_hosted_zone = network06_decision::evaluate(
        network06_decision::PolicyId::UnusedPrivateHostedZone,
        network06_decision::witness_evidence(network06_decision::PolicyId::UnusedPrivateHostedZone),
        None,
    );
    assert(deployed_hosted_zone.decision == network06_decision::Decision::Match);
    assert(deployed_hosted_zone.policy_id == network06_decision::PolicyId::UnusedPrivateHostedZone);
    assert(deployed_hosted_zone.evidence.is_some());
    assert(deployed_hosted_zone.amount_minor.is_none());
    assert(deployed_hosted_zone.provenance.is_none());
    assert(deployed_hosted_zone.unpriced_reason == Some(
        network06_decision::UnpricedReason::MissingPrice,
    ));
    let deployed_unpriced_admitted = network06_decision::verified_savings_admitted(
        deployed_hosted_zone.decision,
        deployed_hosted_zone.policy_id,
        network06_decision::PolicyId::UnusedPrivateHostedZone,
        deployed_hosted_zone.subject,
        network06_decision::SubjectId(7),
        deployed_hosted_zone.provenance,
        match deployed_hosted_zone.amount_minor {
            Some(amount) => amount,
            None => 0,
        },
    );
    assert(!deployed_unpriced_admitted);
    assert(hosted_zone.policy_id == network06_decision::PolicyId::UnusedPrivateHostedZone);
    assert(hosted_zone.decision == network06_decision::Decision::Match);
    assert(hosted_zone.evidence.is_some());
    assert(hosted_zone.amount_minor.is_none());
    assert(hosted_zone.unpriced_reason == Some(network06_decision::UnpricedReason::MissingPrice));
    let hosted_unpriced_admitted = network06_decision::verified_savings_admitted(
        hosted_zone.decision,
        hosted_zone.policy_id,
        network06_decision::PolicyId::UnusedPrivateHostedZone,
        hosted_zone.subject,
        network06_decision::SubjectId(7),
        hosted_zone.provenance,
        match hosted_zone.amount_minor {
            Some(amount) => amount,
            None => 0,
        },
    );
    assert(!hosted_unpriced_admitted);

    let missing_required = network06_decision::missing_required_witness();
    assert(missing_required.subject == Some(network06_decision::SubjectId(7)));
    assert(missing_required.decision == network06_decision::Decision::Unknown);
    assert(missing_required.unknown_reason == Some(
        network06_decision::UnknownReason::MissingRequiredField,
    ));
    assert(missing_required.amount_minor.is_none());
    assert(missing_required.evidence.is_none());
    let missing_required_admitted = network06_decision::verified_savings_admitted(
        missing_required.decision,
        missing_required.policy_id,
        network06_decision::PolicyId::UnreferencedResolverEndpoint,
        missing_required.subject,
        network06_decision::SubjectId(7),
        Some(network06_decision::PriceProvenance::AwsPriceList),
        42i128,
    );
    assert(!missing_required_admitted);

    let resolver_zero_time = network06_decision::zero_observation_time_witness(
        network06_decision::PolicyId::UnreferencedResolverEndpoint,
    );
    assert(resolver_zero_time.policy_id
        == network06_decision::PolicyId::UnreferencedResolverEndpoint);
    assert(resolver_zero_time.subject == Some(network06_decision::SubjectId(7)));
    assert(resolver_zero_time.decision == network06_decision::Decision::Unknown);
    assert(resolver_zero_time.unknown_reason == Some(
        network06_decision::UnknownReason::InvalidObservation,
    ));
    assert(resolver_zero_time.evidence.is_none());
    assert(resolver_zero_time.amount_minor.is_none());
    let resolver_zero_time_admitted = network06_decision::verified_savings_admitted(
        resolver_zero_time.decision,
        resolver_zero_time.policy_id,
        network06_decision::PolicyId::UnreferencedResolverEndpoint,
        resolver_zero_time.subject,
        network06_decision::SubjectId(7),
        Some(network06_decision::PriceProvenance::AwsPriceList),
        42i128,
    );
    assert(!resolver_zero_time_admitted);

    let hosted_zero_time = network06_decision::zero_observation_time_witness(
        network06_decision::PolicyId::UnusedPrivateHostedZone,
    );
    assert(hosted_zero_time.policy_id == network06_decision::PolicyId::UnusedPrivateHostedZone);
    assert(hosted_zero_time.subject == Some(network06_decision::SubjectId(7)));
    assert(hosted_zero_time.decision == network06_decision::Decision::Unknown);
    assert(hosted_zero_time.unknown_reason == Some(
        network06_decision::UnknownReason::InvalidObservation,
    ));
    assert(hosted_zero_time.evidence.is_none());
    assert(hosted_zero_time.amount_minor.is_none());
    let hosted_zero_time_admitted = network06_decision::verified_savings_admitted(
        hosted_zero_time.decision,
        hosted_zero_time.policy_id,
        network06_decision::PolicyId::UnusedPrivateHostedZone,
        hosted_zero_time.subject,
        network06_decision::SubjectId(7),
        Some(network06_decision::PriceProvenance::AwsPriceList),
        42i128,
    );
    assert(!hosted_zero_time_admitted);

    let missing_interval = network06_decision::missing_interval_witness();
    assert(missing_interval.subject == Some(network06_decision::SubjectId(7)));
    assert(missing_interval.decision == network06_decision::Decision::Unknown);
    assert(missing_interval.unknown_reason == Some(
        network06_decision::UnknownReason::MissingObservationInterval,
    ));
    assert(missing_interval.amount_minor.is_none());
    assert(missing_interval.evidence.is_none());
    let missing_interval_admitted = network06_decision::verified_savings_admitted(
        missing_interval.decision,
        missing_interval.policy_id,
        network06_decision::PolicyId::UnreferencedResolverEndpoint,
        missing_interval.subject,
        network06_decision::SubjectId(7),
        Some(network06_decision::PriceProvenance::AwsPriceList),
        42i128,
    );
    assert(!missing_interval_admitted);

    let missing_scope = network06_decision::missing_scope_witness();
    assert(missing_scope.subject == Some(network06_decision::SubjectId(7)));
    assert(missing_scope.decision == network06_decision::Decision::Unknown);
    assert(missing_scope.unknown_reason == Some(
        network06_decision::UnknownReason::MissingDependencyScope,
    ));
    assert(missing_scope.amount_minor.is_none());
    let missing_scope_admitted = network06_decision::verified_savings_admitted(
        missing_scope.decision,
        missing_scope.policy_id,
        network06_decision::PolicyId::UnreferencedResolverEndpoint,
        missing_scope.subject,
        network06_decision::SubjectId(7),
        Some(network06_decision::PriceProvenance::AwsPriceList),
        42i128,
    );
    assert(!missing_scope_admitted);
    let resolver_missing_scope = network06_decision::resolver_missing_scope_active_witness();
    assert(resolver_missing_scope.subject == Some(network06_decision::SubjectId(7)));
    assert(resolver_missing_scope.no_match_reason == Some(
        network06_decision::NoMatchReason::DependencyObserved,
    ));
    assert(resolver_missing_scope.policy_id
        == network06_decision::PolicyId::UnreferencedResolverEndpoint);
    assert(resolver_missing_scope.decision == network06_decision::Decision::NoMatch);
    assert(resolver_missing_scope.evidence.is_none());
    assert(resolver_missing_scope.amount_minor.is_none());

    let hosted_missing_scope_active =
        network06_decision::hosted_zone_missing_scope_active_witness();
    assert(hosted_missing_scope_active.subject == Some(network06_decision::SubjectId(7)));
    assert(hosted_missing_scope_active.decision == network06_decision::Decision::NoMatch);
    assert(hosted_missing_scope_active.no_match_reason == Some(
        network06_decision::NoMatchReason::DependencyObserved,
    ));
    assert(hosted_missing_scope_active.amount_minor.is_none());
    assert(hosted_missing_scope_active.evidence.is_none());
    assert(hosted_missing_scope_active.policy_id
        == network06_decision::PolicyId::UnusedPrivateHostedZone);

    let active = network06_decision::active_counterexample_witness();
    assert(active.subject == Some(network06_decision::SubjectId(7)));
    assert(active.decision == network06_decision::Decision::NoMatch);
    assert(active.no_match_reason == Some(network06_decision::NoMatchReason::DependencyObserved));
    assert(active.amount_minor.is_none());
    assert(active.evidence.is_none());

    let mut rejected_evidence = network06_decision::witness_evidence(
        network06_decision::PolicyId::UnreferencedResolverEndpoint,
    );
    rejected_evidence.signal = network06_decision::NetworkSignal::Active;
    let rejected = network06_decision::evaluate(
        network06_decision::PolicyId::UnreferencedResolverEndpoint,
        rejected_evidence,
        Some(
            network06_decision::witness_price(
                network06_decision::PolicyId::UnreferencedResolverEndpoint,
            ),
        ),
    );
    let mut hosted_active_evidence = network06_decision::witness_evidence(
        network06_decision::PolicyId::UnusedPrivateHostedZone,
    );
    hosted_active_evidence.signal = network06_decision::NetworkSignal::Active;
    let hosted_active = network06_decision::evaluate(
        network06_decision::PolicyId::UnusedPrivateHostedZone,
        hosted_active_evidence,
        Some(
            network06_decision::witness_price(
                network06_decision::PolicyId::UnusedPrivateHostedZone,
            ),
        ),
    );
    assert(hosted_active.subject == Some(network06_decision::SubjectId(7)));
    assert(hosted_active.decision == network06_decision::Decision::NoMatch);
    assert(hosted_active.no_match_reason == Some(
        network06_decision::NoMatchReason::DependencyObserved,
    ));
    assert(hosted_active.amount_minor.is_none());
    let active_admitted = network06_decision::verified_savings_admitted(
        rejected.decision,
        rejected.policy_id,
        network06_decision::PolicyId::UnreferencedResolverEndpoint,
        rejected.subject,
        network06_decision::SubjectId(42),
        Some(network06_decision::PriceProvenance::AwsPriceList),
        42i128,
    );
    assert(!active_admitted);
    let resolver_recovered = network06_decision::resolver_priced_witness();
    assert(resolver_recovered.subject == Some(network06_decision::SubjectId(7)));
    assert(resolver_recovered.decision == network06_decision::Decision::Match);
    assert(resolver_recovered.amount_minor == Some(42));
    assert(resolver_recovered.provenance == Some(
        network06_decision::PriceProvenance::AwsPriceList,
    ));
    let resolver_recovered_admitted = network06_decision::verified_savings_admitted(
        resolver_recovered.decision,
        resolver_recovered.policy_id,
        network06_decision::PolicyId::UnreferencedResolverEndpoint,
        resolver_recovered.subject,
        network06_decision::SubjectId(7),
        resolver_recovered.provenance,
        42i128,
    );
    assert(resolver_recovered_admitted);

    let wrong_provenance_admitted = network06_decision::verified_savings_admitted(
        network06_decision::Decision::Match,
        network06_decision::PolicyId::UnreferencedResolverEndpoint,
        network06_decision::PolicyId::UnreferencedResolverEndpoint,
        Some(network06_decision::SubjectId(42)),
        network06_decision::SubjectId(42),
        Some(network06_decision::PriceProvenance::CostAndUsageReport),
        999i128,
    );
    assert(!wrong_provenance_admitted);

    let protected = network06_decision::protected_witness();
    assert(protected.decision == network06_decision::Decision::Excluded);
    assert(protected.excluded_reason == Some(network06_decision::ExcludedReason::Protection));
    assert(protected.remediation == network06_decision::Remediation::NoneBlocked);
    assert(protected.amount_minor.is_none());
}

fn verify_evidence_boundaries() {
    let hosted_lookback: u64 = network06_decision::HOSTED_ZONE_LOOKBACK_MS;
    let before_hosted_lookback: u64 = hosted_lookback - 1u64;
    assert(hosted_lookback > 0);
    let hosted_accepts = network06_decision::evidence_window_sufficient(
        hosted_lookback,
        Some(hosted_lookback),
        hosted_lookback,
    );
    assert(hosted_accepts);
    let before_interval_rejects = network06_decision::evidence_window_sufficient(
        before_hosted_lookback,
        Some(hosted_lookback),
        hosted_lookback,
    );
    assert(!before_interval_rejects);
    let before_lookback_rejects = network06_decision::evidence_window_sufficient(
        hosted_lookback,
        Some(before_hosted_lookback),
        hosted_lookback,
    );
    assert(!before_lookback_rejects);
    let no_lookback_needed = network06_decision::evidence_window_sufficient(1, None, 0);
    assert(no_lookback_needed);
    let zero_interval_rejects = network06_decision::evidence_window_sufficient(0, None, 0);
    assert(!zero_interval_rejects);

    let mut invalid_quantity = network06_decision::witness_evidence(
        network06_decision::PolicyId::UnreferencedResolverEndpoint,
    );
    invalid_quantity.quantity_scaled = Some(-1i128);
    let rejected = network06_decision::evaluate(
        network06_decision::PolicyId::UnreferencedResolverEndpoint,
        invalid_quantity,
        Some(network06_decision::witness_price(
            network06_decision::PolicyId::UnreferencedResolverEndpoint,
        )),
    );
    assert(rejected.decision == network06_decision::Decision::Unknown);
    assert(rejected.unknown_reason == Some(
        network06_decision::UnknownReason::InvalidObservation,
    ));
    assert(rejected.amount_minor.is_none());
    assert(rejected.evidence.is_none());

    let mut hosted_in_use = network06_decision::witness_evidence(
        network06_decision::PolicyId::UnusedPrivateHostedZone,
    );
    hosted_in_use.quantity_scaled = Some(1i128);
    let in_use = network06_decision::evaluate(
        network06_decision::PolicyId::UnusedPrivateHostedZone,
        hosted_in_use,
        Some(network06_decision::witness_price(
            network06_decision::PolicyId::UnusedPrivateHostedZone,
        )),
    );
    assert(in_use.decision == network06_decision::Decision::NoMatch);
    assert(in_use.no_match_reason == Some(
        network06_decision::NoMatchReason::DependencyObserved,
    ));
    assert(in_use.amount_minor.is_none());
}

}
