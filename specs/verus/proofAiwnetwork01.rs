#![cfg_attr(inventory_verus, feature(proc_macro_hygiene))]

#[path = "../../crates/assessment/src/waste/wnetwork01/decision.rs"]
mod network_decision;

use network_decision::*;

#[cfg(inventory_verus)]
use vstd::prelude::*;

// This target verifies the pure `decision::classify` boundary only. Its
// synthetic subjects and absent resource identities are not deployed resource
// attestations; the real `assess_deployed` identity/dispatch boundary is
// exercised separately by the ID-local API fixtures.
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
            subject: Some(if check == CheckId::UnassociatedElasticIp { 41 } else { 42 }),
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

} // spec model

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures result == witness_interval()))]
fn witness_interval_exec() -> Interval {
    Interval { start_ms: 1_748_649_600_000, end_ms: 1_748_736_000_000 }
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures result == eip_evidence_spec()))]
fn eip_evidence() -> Evidence {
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
    PriceEvidence::Priced(PriceObservation {
        check,
        subject: Some(if check == CheckId::UnassociatedElasticIp { 41 } else { 42 }),
        interval: Some(witness_interval_exec()),
        quantity: Some(10_000_000_000),
        unit: Some(Unit::Hours),
        source: Some(Source::AwsPriceIndex),
        provenance: Some(Provenance::Observed),
        currency: CurrencyCode::Usd,
        amount,
    })
}

/// Classifier witness: each policy kind produces only its own ID and the
/// exact shape of the accepted quantity/amount binding. This is not evidence
/// that deployed identity dispatch or a production p06 lookup succeeded.
#[cfg_attr(inventory_verus, verus_verify)]
fn ClassifierHappyWitness() -> (Decision, Decision) {
    let eip = classify(
        CheckId::UnassociatedElasticIp,
        eip_evidence(),
        witness_price(CheckId::UnassociatedElasticIp, 50_000_000),
    );
    #[cfg(inventory_verus)]
    assert!(eip == classify_spec(
        CheckId::UnassociatedElasticIp,
        eip_evidence_spec(),
        witness_price_spec(CheckId::UnassociatedElasticIp, 50_000_000),
    ));
    match eip {
        Decision::Priced { evidence, component } => {
            assert!(evidence.check == CheckId::UnassociatedElasticIp);
            assert!(evidence.subject == 41);
            assert!(evidence.kind == NetworkKind::ElasticIp);
            assert!(evidence.source == Source::Ec2Addresses);
            assert!(evidence.signal == Signal::UnassociatedElasticIp);
            assert!(component.amount == 50_000_000);
            assert!(component.quantity == 10_000_000_000);
            assert!(component.interval == witness_interval_exec());
            assert!(component.source == Source::Ec2Addresses);
            assert!(component.price_source == Source::AwsPriceIndex);
            assert!(component.price_provenance == Provenance::Observed);
            assert!(component.currency == CurrencyCode::Usd);
        },
        _ => assert!(false),
    }
    let nat_decision = classify(
        CheckId::NatWithoutRouteReferences,
        nat_evidence(),
        witness_price(CheckId::NatWithoutRouteReferences, 450_000_000),
    );
    #[cfg(inventory_verus)]
    assert!(nat_decision == classify_spec(
        CheckId::NatWithoutRouteReferences,
        nat_evidence_spec(),
        witness_price_spec(CheckId::NatWithoutRouteReferences, 450_000_000),
    ));
    match nat_decision {
        Decision::Priced { evidence, component } => {
            assert!(evidence.check == CheckId::NatWithoutRouteReferences);
            assert!(evidence.subject == 42);
            assert!(evidence.kind == NetworkKind::NatGateway);
            assert!(evidence.source == Source::Ec2NatGateways);
            assert!(evidence.signal == Signal::NatWithoutRouteReferences);
            assert!(component.amount == 450_000_000);
            assert!(component.quantity == 10_000_000_000);
            assert!(component.interval == witness_interval_exec());
            assert!(component.source == Source::Ec2NatGateways);
            assert!(component.price_source == Source::AwsPriceIndex);
        },
        _ => assert!(false),
    }
    assert!(classify(
        CheckId::NatWithoutRouteReferences,
        eip_evidence(),
        witness_price(CheckId::NatWithoutRouteReferences, 450_000_000),
    ) == Decision::NoMatch);
    assert!(classify(
        CheckId::UnassociatedElasticIp,
        nat_evidence(),
        witness_price(CheckId::UnassociatedElasticIp, 50_000_000),
    ) == Decision::NoMatch);
    (eip, nat_decision)
}

/// Classifier failure witness: removing the interval or scope makes the
/// affected policy ID unknown, and an active counterexample is not a match.
#[cfg_attr(inventory_verus, verus_verify)]
fn ClassifierFailureWitness() {
    let missing_interval = Evidence { interval: None, ..eip_evidence() };
    let expected = Decision::Unknown {
        check: CheckId::UnassociatedElasticIp,
        reason: UnknownReason::MissingInterval,
    };
    let result = classify(
        CheckId::UnassociatedElasticIp,
        missing_interval,
        witness_price(CheckId::UnassociatedElasticIp, 50_000_000),
    );
    assert!(result == expected);
    assert!(result.savings() == None);
    let missing_scope = Evidence { dependency_scope: None, ..nat_evidence() };
    assert!(classify(
        CheckId::NatWithoutRouteReferences,
        missing_scope,
        witness_price(CheckId::NatWithoutRouteReferences, 450_000_000),
    ) == Decision::Unknown {
        check: CheckId::NatWithoutRouteReferences,
        reason: UnknownReason::MissingDependencyScope,
    });
    let missing_nat_routes = Evidence { route_references: None, ..nat_evidence() };
    let missing_nat_decision = classify(
        CheckId::NatWithoutRouteReferences,
        missing_nat_routes,
        witness_price(CheckId::NatWithoutRouteReferences, 450_000_000),
    );
    assert!(missing_nat_decision == Decision::Unknown {
        check: CheckId::NatWithoutRouteReferences,
        reason: UnknownReason::MissingSignal,
    });
    assert!(missing_nat_decision.savings() == None);
    let recovered_nat = classify(
        CheckId::NatWithoutRouteReferences,
        nat_evidence(),
        witness_price(CheckId::NatWithoutRouteReferences, 450_000_000),
    );
    assert!(recovered_nat.savings() == Some(450_000_000));
    let missing_active = Evidence { active_counterexample: None, ..eip_evidence() };
    assert!(classify(
        CheckId::UnassociatedElasticIp,
        missing_active,
        witness_price(CheckId::UnassociatedElasticIp, 50_000_000),
    ) == Decision::Unknown {
        check: CheckId::UnassociatedElasticIp,
        reason: UnknownReason::MissingActiveCounterexample,
    });
    let interval = witness_interval_exec();
    let check = CheckId::UnassociatedElasticIp;
    let expected = Decision::Unknown { check, reason: UnknownReason::PriceInstantMismatch };
    assert!(price_instant_error(check, Some(interval), Some(interval.end_ms), Some(interval.end_ms))
        == None);
    assert!(price_instant_error(
        check,
        Some(interval),
        Some(interval.end_ms),
        Some(1_748_822_400_000i64),
    ) == Some(expected));
    assert!(price_instant_error(check, Some(interval), Some(interval.end_ms), None) == Some(
        expected,
    ));
    assert!(price_instant_error(
        check,
        Some(interval),
        Some(1_748_649_600_000i64),
        Some(interval.end_ms),
    ) == Some(expected));
    let active = Evidence { active_counterexample: Some(true), ..eip_evidence() };
    assert!(classify(
        CheckId::UnassociatedElasticIp,
        active,
        witness_price(CheckId::UnassociatedElasticIp, 50_000_000),
    ) == Decision::NoMatch);
    let active_nat = Evidence {
        active_counterexample: Some(true),
        route_references: Some(0),
        ..nat_evidence()
    };
    assert!(classify(
        CheckId::NatWithoutRouteReferences,
        active_nat,
        witness_price(CheckId::NatWithoutRouteReferences, 450_000_000),
    ) == Decision::NoMatch);
}

/// Classifier edge witness: exact threshold, either side, explicit unpriced
/// evidence, and protection/retention behavior are distinct outcomes.
#[cfg_attr(inventory_verus, verus_verify)]
fn ClassifierEdgeWitness() {
    let check = CheckId::UnassociatedElasticIp;
    assert!(classify(check, eip_evidence(), witness_price(check, 49_999_999)).savings()
        == Some(0));
    assert!(classify(check, eip_evidence(), witness_price(check, 50_000_000)).savings()
        == Some(50_000_000));
    assert!(classify(check, eip_evidence(), witness_price(check, 50_000_001)).savings()
        == Some(50_000_001));
    assert!(classify(check, eip_evidence(), PriceEvidence::Unpriced(UnpricedReason::SkuAbsent))
        == Decision::NotAssessed {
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
    });
    assert!(match classify(check, eip_evidence(), PriceEvidence::Missing) {
        Decision::NotAssessed { reason: UnpricedReason::EvidenceUnavailable, .. } => true,
        _ => false,
    });
    let protected = Evidence { protection: Some(Protection::RetentionBlocked), ..eip_evidence() };
    assert!(match classify(check, protected, witness_price(check, 50_000_000)) {
        Decision::Protected { .. } => true,
        _ => false,
    });
}

// Native harness entry point for the classifier-only witnesses. This does not
// invoke or claim success from the deployed consumer or real pricing resolver.
fn main() {
    let (eip, nat) = ClassifierHappyWitness();
    assert!(eip.savings() == Some(50_000_000));
    assert!(nat.savings() == Some(450_000_000));
    ClassifierFailureWitness();
    ClassifierEdgeWitness();
}
