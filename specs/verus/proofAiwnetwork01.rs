#![cfg_attr(inventory_verus, feature(proc_macro_hygiene))]

#[path = "../../crates/assessment/src/waste/micros.rs"]
mod micros;
#[path = "../../crates/assessment/src/waste/wnetwork01/decision.rs"]
mod network_decision;

use network_decision::*;

#[cfg(inventory_verus)]
use vstd::prelude::*;

#[cfg(inventory_verus)]
verus! {

pub open spec fn witness_interval() -> Interval {
    Interval { start_ms: 1_748_649_600_000, end_ms: 1_748_736_000_000 }
}

pub open spec fn eip_evidence_spec() -> Evidence {
    Evidence {
        subject: Some(41),
        resource_identity: None,
        kind: Some(NetworkKind::ElasticIp),
        association: Some(Association::Unassociated),
        route_references: None,
        interval: Some(witness_interval()),
        observed_at_ms: Some(1_748_736_000_000),
        dependency_scope: Some(DependencyScope::Complete),
        source: Some(Source::Ec2Addresses),
        provenance: Some(Provenance::Observed),
        unit: Some(Unit::Hours),
        quantity: Some(10_000_000_000),
        protection: Some(Protection::Unprotected),
        active_counterexample: Some(false),
    }
}

pub open spec fn nat_evidence_spec() -> Evidence {
    Evidence {
        subject: Some(42),
        resource_identity: None,
        kind: Some(NetworkKind::NatGateway),
        association: None,
        route_references: Some(0),
        interval: Some(witness_interval()),
        observed_at_ms: Some(1_748_736_000_000),
        dependency_scope: Some(DependencyScope::Complete),
        source: Some(Source::Ec2NatGateways),
        provenance: Some(Provenance::Observed),
        unit: Some(Unit::Hours),
        quantity: Some(10_000_000_000),
        protection: Some(Protection::Unprotected),
        active_counterexample: Some(false),
    }
}

pub open spec fn witness_price_spec(check: CheckId, amount: i128) -> PriceEvidence {
    PriceEvidence::Priced(
        PriceObservation {
            check,
            subject: Some(
                if check == CheckId::UnassociatedElasticIp {
                    41
                } else {
                    42
                },
            ),
            interval: Some(witness_interval()),
            quantity: Some(10_000_000_000),
            unit: Some(Unit::Hours),
            source: Some(Source::AwsPriceIndex),
            provenance: Some(Provenance::Observed),
            currency: CurrencyCode::Usd,
            amount,
        },
    )
}

}
#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures result == witness_interval()))]
fn witness_interval_exec() -> Interval {
    proof! { reveal(witness_interval); }
    Interval {
        start_ms: 1_748_649_600_000,
        end_ms: 1_748_736_000_000,
    }
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures result == eip_evidence_spec()))]
fn eip_evidence() -> Evidence {
    proof! {
        reveal(eip_evidence_spec);
        reveal(witness_interval);
    }
    Evidence {
        subject: Some(41),
        resource_identity: None,
        kind: Some(NetworkKind::ElasticIp),
        association: Some(Association::Unassociated),
        route_references: None,
        interval: Some(witness_interval_exec()),
        observed_at_ms: Some(1_748_736_000_000),
        dependency_scope: Some(DependencyScope::Complete),
        source: Some(Source::Ec2Addresses),
        provenance: Some(Provenance::Observed),
        unit: Some(Unit::Hours),
        quantity: Some(10_000_000_000),
        protection: Some(Protection::Unprotected),
        active_counterexample: Some(false),
    }
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures result == nat_evidence_spec()))]
fn nat_evidence() -> Evidence {
    proof! {
        reveal(nat_evidence_spec);
        reveal(witness_interval);
    }
    Evidence {
        subject: Some(42),
        resource_identity: None,
        kind: Some(NetworkKind::NatGateway),
        association: None,
        route_references: Some(0),
        interval: Some(witness_interval_exec()),
        observed_at_ms: Some(1_748_736_000_000),
        dependency_scope: Some(DependencyScope::Complete),
        source: Some(Source::Ec2NatGateways),
        provenance: Some(Provenance::Observed),
        unit: Some(Unit::Hours),
        quantity: Some(10_000_000_000),
        protection: Some(Protection::Unprotected),
        active_counterexample: Some(false),
    }
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures result == witness_price_spec(check, amount)))]
fn witness_price(check: CheckId, amount: i128) -> PriceEvidence {
    proof! {
        reveal(witness_price_spec);
        reveal(witness_interval);
    }
    let subject = match check {
        CheckId::UnassociatedElasticIp => 41,
        CheckId::NatWithoutRouteReferences => 42,
    };
    let result = PriceEvidence::Priced(PriceObservation {
        check,
        subject: Some(subject),
        interval: Some(witness_interval_exec()),
        quantity: Some(10_000_000_000),
        unit: Some(Unit::Hours),
        source: Some(Source::AwsPriceIndex),
        provenance: Some(Provenance::Observed),
        currency: CurrencyCode::Usd,
        amount,
    });
    proof! {
        reveal(witness_price_spec);
        reveal(witness_interval);
        assert(subject == match check {
            CheckId::UnassociatedElasticIp => 41u64,
            CheckId::NatWithoutRouteReferences => 42u64,
        });
        assert(result == witness_price_spec(check, amount));
    }
    result
}

#[cfg(inventory_verus)]
verus! {

pub open spec fn decision_savings_spec(decision: Decision) -> Option<i128> {
    match decision {
        Decision::Priced { component, .. } => Some(component.amount),
        Decision::BelowThreshold { .. } => Some(0),
        Decision::NoMatch
        | Decision::Unknown { .. }
        | Decision::Protected { .. }
        | Decision::NotAssessed { .. } => None,
    }
}

}
#[cfg_attr(inventory_verus, verus_verify)]
fn classifier_happy_witness() -> (Decision, Decision) {
    let eip_input = eip_evidence();
    let eip_price = witness_price(CheckId::UnassociatedElasticIp, 50_000_000);
    let eip_result = classify(CheckId::UnassociatedElasticIp, eip_input, eip_price);
    proof! { assert(eip_result == classify_spec(CheckId::UnassociatedElasticIp, eip_input, eip_price)); }
    let eip = eip_result;
    match eip {
        Decision::Priced {
            evidence,
            component,
        } => {
            proof! {
                assert(evidence.check == CheckId::UnassociatedElasticIp);
                assert(evidence.subject == 41);
                assert(evidence.kind == NetworkKind::ElasticIp);
                assert(evidence.source == Source::Ec2Addresses);
                assert(evidence.signal == Signal::UnassociatedElasticIp);
                assert(component.amount == 50_000_000);
                assert(component.quantity == 10_000_000_000);
                assert(component.interval == witness_interval());
                assert(component.source == Source::Ec2Addresses);
                assert(component.price_source == Source::AwsPriceIndex);
                assert(component.price_provenance == Provenance::Observed);
                assert(component.currency == CurrencyCode::Usd);
            }
        }
        _ => {
            proof! { assert(false); }
        }
    }
    let nat_input = nat_evidence();
    let nat_price = witness_price(CheckId::NatWithoutRouteReferences, 450_000_000);
    let nat_result = classify(CheckId::NatWithoutRouteReferences, nat_input, nat_price);
    proof! { assert(nat_result == classify_spec(CheckId::NatWithoutRouteReferences, nat_input, nat_price)); }
    let nat_decision = nat_result;
    match nat_decision {
        Decision::Priced {
            evidence,
            component,
        } => {
            proof! {
                assert(evidence.check == CheckId::NatWithoutRouteReferences);
                assert(evidence.subject == 42);
                assert(evidence.kind == NetworkKind::NatGateway);
                assert(evidence.source == Source::Ec2NatGateways);
                assert(evidence.signal == Signal::NatWithoutRouteReferences);
                assert(component.amount == 450_000_000);
                assert(component.quantity == 10_000_000_000);
                assert(component.interval == witness_interval());
                assert(component.source == Source::Ec2NatGateways);
                assert(component.price_source == Source::AwsPriceIndex);
            }
        }
        _ => {
            proof! { assert(false); }
        }
    }
    let wrong_check_eip_evidence = eip_evidence();
    let wrong_check_eip_price = witness_price(CheckId::NatWithoutRouteReferences, 450_000_000);
    let wrong_check_eip = classify(
        CheckId::NatWithoutRouteReferences,
        wrong_check_eip_evidence,
        wrong_check_eip_price,
    );
    proof! { assert(wrong_check_eip == Decision::NoMatch); }
    let wrong_check_nat_evidence = nat_evidence();
    let wrong_check_nat_price = witness_price(CheckId::UnassociatedElasticIp, 50_000_000);
    let wrong_check_nat = classify(
        CheckId::UnassociatedElasticIp,
        wrong_check_nat_evidence,
        wrong_check_nat_price,
    );
    proof! { assert(wrong_check_nat == Decision::NoMatch); }
    (eip, nat_decision)
}

#[cfg_attr(inventory_verus, verus_verify)]
fn classifier_failure_witness() {
    let good_eip_evidence = eip_evidence();
    let good_eip_price = witness_price(CheckId::UnassociatedElasticIp, 50_000_000);
    let good_eip = classify(
        CheckId::UnassociatedElasticIp,
        good_eip_evidence,
        good_eip_price,
    );
    proof! { assert(good_eip == classify_spec(CheckId::UnassociatedElasticIp, good_eip_evidence, good_eip_price)); }
    let good_nat_evidence = nat_evidence();
    let good_nat_price = witness_price(CheckId::NatWithoutRouteReferences, 450_000_000);
    let good_nat = classify(
        CheckId::NatWithoutRouteReferences,
        good_nat_evidence,
        good_nat_price,
    );
    let missing_interval = Evidence {
        interval: None,
        ..eip_evidence()
    };
    proof! { assert(good_eip.savings_model() == Some(50_000_000)); }
    proof! { assert(good_nat.savings_model() == Some(450_000_000)); }
    let missing_interval_price = witness_price(CheckId::UnassociatedElasticIp, 50_000_000);
    let result = classify(
        CheckId::UnassociatedElasticIp,
        missing_interval,
        missing_interval_price,
    );
    proof! { assert(result == classify_spec(CheckId::UnassociatedElasticIp, missing_interval, missing_interval_price)); }
    match result {
        Decision::Unknown { check, reason } => {
            proof! { assert(check == CheckId::UnassociatedElasticIp); }
            proof! { assert(reason == UnknownReason::MissingInterval); }
        }
        _ => {
            proof! { assert(false); }
        }
    }
    proof! { assert(result.savings_model() == None); }
    let missing_scope = Evidence {
        dependency_scope: None,
        ..nat_evidence()
    };
    let missing_scope_price = witness_price(CheckId::NatWithoutRouteReferences, 450_000_000);
    let missing_scope_result = classify(
        CheckId::NatWithoutRouteReferences,
        missing_scope,
        missing_scope_price,
    );
    match missing_scope_result {
        Decision::Unknown { check, reason } => {
            proof! { assert(check == CheckId::NatWithoutRouteReferences); }
            proof! { assert(reason == UnknownReason::MissingDependencyScope); }
        }
        _ => {
            proof! { assert(false); }
        }
    }
    proof! { assert(missing_scope_result.savings_model() == None); }
    let missing_nat_routes = Evidence {
        route_references: None,
        ..nat_evidence()
    };
    let missing_nat_price = witness_price(CheckId::NatWithoutRouteReferences, 450_000_000);
    let missing_nat_decision = classify(
        CheckId::NatWithoutRouteReferences,
        missing_nat_routes,
        missing_nat_price,
    );
    match missing_nat_decision {
        Decision::Unknown { check, reason } => {
            proof! { assert(check == CheckId::NatWithoutRouteReferences); }
            proof! { assert(reason == UnknownReason::MissingSignal); }
        }
        _ => {
            proof! { assert(false); }
        }
    }
    proof! { assert(missing_nat_decision.savings_model() == None); }
    let recovered_nat_evidence = nat_evidence();
    let recovered_nat_price = witness_price(CheckId::NatWithoutRouteReferences, 450_000_000);
    let recovered_nat = classify(
        CheckId::NatWithoutRouteReferences,
        recovered_nat_evidence,
        recovered_nat_price,
    );
    proof! { assert(recovered_nat.savings_model() == Some(450_000_000)); }
    let missing_active = Evidence {
        active_counterexample: None,
        ..eip_evidence()
    };
    let missing_active_price = witness_price(CheckId::UnassociatedElasticIp, 50_000_000);
    let missing_active_result = classify(
        CheckId::UnassociatedElasticIp,
        missing_active,
        missing_active_price,
    );
    proof! { assert(
        missing_active_result
            == Decision::Unknown {
                check: CheckId::UnassociatedElasticIp,
                reason: UnknownReason::MissingActiveCounterexample,
            }
    ); }
    proof! { assert(missing_active_result.savings_model() == None); }
    let interval = witness_interval_exec();
    let check = CheckId::UnassociatedElasticIp;
    let expected = Decision::Unknown {
        check,
        reason: UnknownReason::PriceInstantMismatch,
    };
    let matching_instant = price_instant_error(
        check,
        Some(interval),
        Some(interval.end_ms),
        Some(interval.end_ms),
    );
    proof! { assert(matching_instant == None); }
    let forged_instant = price_instant_error(
        check,
        Some(interval),
        Some(interval.end_ms),
        Some(1_748_822_400_000i64),
    );
    proof! { assert(forged_instant == Some(expected)); }
    let absent_price_instant =
        price_instant_error(check, Some(interval), Some(interval.end_ms), None);
    proof! { assert(absent_price_instant == Some(expected)); }
    let stale_observation_instant = price_instant_error(
        check,
        Some(interval),
        Some(1_748_649_600_000i64),
        Some(interval.end_ms),
    );
    proof! { assert(stale_observation_instant == Some(expected)); }
    let active = Evidence {
        active_counterexample: Some(true),
        ..eip_evidence()
    };
    let active_price = witness_price(CheckId::UnassociatedElasticIp, 50_000_000);
    let active_result = classify(CheckId::UnassociatedElasticIp, active, active_price);
    proof! { assert(active_result == Decision::NoMatch); }
    proof! { assert(active_result.savings_model() == None); }
    let active_nat = Evidence {
        active_counterexample: Some(true),
        route_references: Some(0),
        ..nat_evidence()
    };
    let active_nat_price = witness_price(CheckId::NatWithoutRouteReferences, 450_000_000);
    let active_nat_result = classify(
        CheckId::NatWithoutRouteReferences,
        active_nat,
        active_nat_price,
    );
    proof! { assert(active_nat_result == Decision::NoMatch); }
    proof! { assert(active_nat_result.savings_model() == None); }
    let mut active_incomplete_nat = nat_evidence();
    active_incomplete_nat.dependency_scope = Some(DependencyScope::Partial);
    active_incomplete_nat.active_counterexample = Some(true);
    let active_incomplete_nat_result = classify(
        CheckId::NatWithoutRouteReferences,
        active_incomplete_nat,
        active_nat_price,
    );
    proof! { assert(active_incomplete_nat_result == Decision::NoMatch); }
    proof! { assert(active_incomplete_nat_result.savings_model() == None); }
}

#[cfg_attr(inventory_verus, verus_verify)]
fn classifier_edge_witness() {
    let good_case = classify(
        CheckId::UnassociatedElasticIp,
        eip_evidence(),
        witness_price(CheckId::UnassociatedElasticIp, 50_000_000),
    );
    proof! { assert(good_case.savings_model() == Some(50_000_000)); }
    let check = CheckId::UnassociatedElasticIp;
    let below_evidence = eip_evidence();
    let below_price = witness_price(check, 49_999_999);
    let below = classify(check, below_evidence, below_price);
    proof! { assert(below.savings_model() == Some(0)); }
    let exact_evidence = eip_evidence();
    let exact_price = witness_price(check, 50_000_000);
    let exact = classify(check, exact_evidence, exact_price);
    proof! { assert(exact.savings_model() == Some(50_000_000)); }
    let above_evidence = eip_evidence();
    let above_price = witness_price(check, 50_000_001);
    let above = classify(check, above_evidence, above_price);
    proof! { assert(above.savings_model() == Some(50_000_001)); }
    let unpriced_evidence = eip_evidence();
    let unpriced_price = PriceEvidence::Unpriced(UnpricedReason::SkuAbsent);
    let unpriced = classify(check, unpriced_evidence, unpriced_price);
    let unpriced_expected = Decision::NotAssessed {
        evidence: EvidenceBinding {
            check,
            subject: 41,
            kind: NetworkKind::ElasticIp,
            signal: Signal::UnassociatedElasticIp,
            interval: witness_interval_exec(),
            unit: Unit::Hours,
            source: Source::Ec2Addresses,
            provenance: Provenance::Observed,
            quantity: 10_000_000_000,
            protection: Protection::Unprotected,
        },
        reason: UnpricedReason::SkuAbsent,
    };
    proof! { assert(unpriced == unpriced_expected); }
    let missing_price_evidence = eip_evidence();
    let missing_price = classify(check, missing_price_evidence, PriceEvidence::Missing);
    proof! { assert(match missing_price {
        Decision::NotAssessed {
            reason: UnpricedReason::EvidenceUnavailable,
            ..
        } => true,
        _ => false,
    }); }
    let protected = Evidence {
        protection: Some(Protection::RetentionBlocked),
        ..eip_evidence()
    };
    let protected_price = witness_price(check, 50_000_000);
    let protected_result = classify(check, protected, protected_price);
    proof! { assert(match protected_result {
        Decision::Protected { .. } => true,
        _ => false,
    }); }
}

#[cfg_attr(inventory_verus, verus_verify)]
fn valid_then_missing_witness() {
    let valid_evidence = eip_evidence();
    let valid_price = witness_price(CheckId::UnassociatedElasticIp, 50_000_000);
    let valid = classify(CheckId::UnassociatedElasticIp, valid_evidence, valid_price);
    proof! { assert(valid.savings_model() == Some(50_000_000)); }

    let missing_evidence = Evidence {
        interval: None,
        ..eip_evidence()
    };
    let missing_price = witness_price(CheckId::UnassociatedElasticIp, 50_000_000);
    let missing = classify(
        CheckId::UnassociatedElasticIp,
        missing_evidence,
        missing_price,
    );
    proof! { assert(
        missing
            == Decision::Unknown {
                check: CheckId::UnassociatedElasticIp,
                reason: UnknownReason::MissingInterval,
            }
    ); }
    proof! { assert(missing.savings_model() == None); }
}

fn main() {
    let (eip, nat_decision) = classifier_happy_witness();
    assert!(eip.savings() == Some(50_000_000));
    assert!(nat_decision.savings() == Some(450_000_000));
    classifier_failure_witness();
    classifier_edge_witness();
}
