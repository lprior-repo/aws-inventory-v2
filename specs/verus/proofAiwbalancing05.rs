#![feature(proc_macro_hygiene)]

#[path = "../../crates/assessment/src/waste/wbalancing05/core.rs"]
mod balancing_core;

use balancing_core::*;
use vstd::prelude::ArrayAdditionalSpecFns;
use vstd::prelude::*;

verus! {

pub closed spec fn sample_rate_date() -> RateDate {
    RateDate { year: 2026, month: 12, day: 19 }
}

pub closed spec fn interval() -> Interval {
    Interval {
        start_ms: 1_797_638_400_000i128,
        end_ms: 1_800_230_400_000i128,
        complete: true,
        date: sample_rate_date(),
    }
}

pub closed spec fn provenance() -> Provenance {
    Provenance { evidence_id: 41, scope_digest: 42, observation_digest: 43 }
}
pub closed spec fn repeated_digest(value: u8) -> [u8; 32] {
    [value, value, value, value, value, value, value, value,
     value, value, value, value, value, value, value, value,
     value, value, value, value, value, value, value, value,
     value, value, value, value, value, value, value, value]
}
pub fn repeated_digest_exec(value: u8) -> (result: [u8; 32])
    ensures result == repeated_digest(value)
{
    [value, value, value, value, value, value, value, value,
     value, value, value, value, value, value, value, value,
     value, value, value, value, value, value, value, value,
     value, value, value, value, value, value, value, value]
}

pub closed spec fn region() -> RegionBinding {
    RegionBinding {
        bytes: [
            b'u',
            b's',
            b'-',
            b'e',
            b'a',
            b's',
            b't',
            b'-',
            b'1',
            0,
            0,
            0,
            0,
            0,
            0,
            0,
            0,
            0,
            0,
            0,
            0,
            0,
            0,
            0,
            0,
            0,
            0,
            0,
            0,
            0,
            0,
            0,
            0,
            0,
            0,
            0,
            0,
            0,
            0,
            0,
            0,
            0,
            0,
            0,
            0,
            0,
            0,
            0,
            0,
            0,
            0,
            0,
            0,
            0,
            0,
            0,
            0,
            0,
            0,
            0,
            0,
            0,
            0,
            0,
        ],
        length: 9,
    }
}

pub closed spec fn evidence(id: CheckId, subject: u64) -> Observation<u64> {
    let core = balancing_core::spec::policy_core_spec(id);
    Observation {
        id,
        subject,
        region: region(),
        kind: core.kind,
        source: Some(core.source),
        dependency_source: Some(core.dependency_source),
        provenance: Some(provenance()),
        interval: Some(interval()),
        scope: EvidenceScope::Complete,
        signal: Some(
            Signal {
                unit: core.unit,
                state: core.state,
                count: core.threshold,
                billable_quantity_scaled: Some(10_000_000_000),
                active_counterexample: false,
                listener_references: if id == CheckId::UnreferencedSharedListener {
                    Some(ListenerReferenceEvidence {
                        rule_count: Some(0),
                        target_count: Some(0),
                        service_count: Some(0),
                        owner_verified: Some(true),
                        shared: false,
                        health_check: false,
                    })
                } else { None },
                duplicate_pair: if id == CheckId::DuplicateOverlappingLoadBalancer {
                    Some(DuplicatePairEvidence {
                        first_load_balancer: if subject == 8 { 7 } else { subject },
                        second_load_balancer: if subject == 8 { 8u64 } else if subject == u64::MAX { subject } else { (subject + 1) as u64 },
                        first_configuration: Some(LoadBalancerConfiguration {
                            scheme: LoadBalancerScheme::InternetFacing,
                            availability_zones_digest: repeated_digest(1u8),
                            listener_rules_digest: repeated_digest(2u8),
                            target_set_digest: repeated_digest(3u8),
                        }),
                        second_configuration: Some(LoadBalancerConfiguration {
                            scheme: LoadBalancerScheme::InternetFacing,
                            availability_zones_digest: repeated_digest(1u8),
                            listener_rules_digest: repeated_digest(2u8),
                            target_set_digest: repeated_digest(3u8),
                        }),
                        configuration_window: Some(interval()),
                        ownership: PairOwnership::Redundant,
                    })
                } else { None },
            },
        ),
        protection: Protection::None,
    }
}

pub closed spec fn sample_rate_provenance(id: CheckId) -> RateProvenance {
    RateProvenance {
        source_sha256: [
            7u8,
            7u8,
            7u8,
            7u8,
            7u8,
            7u8,
            7u8,
            7u8,
            7u8,
            7u8,
            7u8,
            7u8,
            7u8,
            7u8,
            7u8,
            7u8,
            7u8,
            7u8,
            7u8,
            7u8,
            7u8,
            7u8,
            7u8,
            7u8,
            7u8,
            7u8,
            7u8,
            7u8,
            7u8,
            7u8,
            7u8,
            7u8,
        ],
        product: balancing_core::spec::policy_core_spec(id).price_unit,
        verification: RateVerification::Verified,
        rate_minor_per_scaled_hour: 25,
        quantity_scaled: 10_000_000_000,
        currency: *b"USD",
        rate_date: sample_rate_date(),
        interval: interval(),
        effective_start: RateDate { year: 2026, month: 1, day: 1 },
        effective_end: None,
        region: region(),
    }
}

pub closed spec fn sample_price(id: CheckId, subject: u64) -> Price<u64> {
    Price {
        id,
        subject,
        interval: interval(),
        unit: balancing_core::spec::policy_core_spec(id).price_unit,
        source: PriceSource::AwsPriceList,
        rate_provenance: Some(sample_rate_provenance(id)),
        quantity_scaled: 10_000_000_000,
        rate_minor_per_scaled_hour: 25,
        amount_minor: 25,
    }
}

fn make_rate_date() -> (result: RateDate)
    ensures
        result == sample_rate_date(),
        result.year == 2026,
        result.month == 12,
        result.day == 19,
{
    let result = RateDate::new(2026, 12, 19);
    assert(result.year == 2026);
    assert(result.month == 12);
    assert(result.day == 19);
    assert(result == sample_rate_date());
    result
}

pub fn make_interval() -> (result: Interval)
    ensures
        result == interval(),
{
    Interval {
        start_ms: 1_797_638_400_000i128,
        end_ms: 1_800_230_400_000i128,
        complete: true,
        date: make_rate_date(),
    }
}

fn make_provenance() -> (result: Provenance)
    ensures
        result == provenance(),
{
    Provenance { evidence_id: 41, scope_digest: 42, observation_digest: 43 }
}

fn make_region() -> (result: RegionBinding)
    ensures
        result == region(),
{
    RegionBinding {
        bytes: [
            b'u',
            b's',
            b'-',
            b'e',
            b'a',
            b's',
            b't',
            b'-',
            b'1',
            0,
            0,
            0,
            0,
            0,
            0,
            0,
            0,
            0,
            0,
            0,
            0,
            0,
            0,
            0,
            0,
            0,
            0,
            0,
            0,
            0,
            0,
            0,
            0,
            0,
            0,
            0,
            0,
            0,
            0,
            0,
            0,
            0,
            0,
            0,
            0,
            0,
            0,
            0,
            0,
            0,
            0,
            0,
            0,
            0,
            0,
            0,
            0,
            0,
            0,
            0,
            0,
            0,
            0,
            0,
        ],
        length: 9,
    }
}

fn make_evidence(id: CheckId, subject: u64) -> (result: Observation<u64>)
    ensures result == evidence(id, subject),
{
    proof! {
        reveal(evidence);
        reveal(interval);
        reveal(provenance);
        reveal(region);
        reveal(repeated_digest);
    }
    let core = id.core();
    assert(core.kind == balancing_core::spec::policy_core_spec(id).kind);
    assert(core.source == balancing_core::spec::policy_core_spec(id).source);
    assert(core.dependency_source == balancing_core::spec::policy_core_spec(id).dependency_source);
    assert(core.unit == balancing_core::spec::policy_core_spec(id).unit);
    assert(core.state == balancing_core::spec::policy_core_spec(id).state);
    assert(core.threshold == balancing_core::spec::policy_core_spec(id).threshold);
    assert(core.at_least == balancing_core::spec::policy_core_spec(id).at_least);
    assert(core.price_unit == balancing_core::spec::policy_core_spec(id).price_unit);
    // Executable construction pairs each spec witness with its exec counterpart.
    let interval_value = make_interval();
    let region_value = make_region();
    let provenance_value = make_provenance();
    let first_load_balancer = if subject == 8 { 7 } else { subject };
    let second_load_balancer = if subject == 8 {
        8u64
    } else if subject == u64::MAX {
        subject
    } else {
        (subject + 1) as u64
    };
    let configuration = LoadBalancerConfiguration {
        scheme: LoadBalancerScheme::InternetFacing,
        availability_zones_digest: repeated_digest_exec(1u8),
        listener_rules_digest: repeated_digest_exec(2u8),
        target_set_digest: repeated_digest_exec(3u8),
    };
    let duplicate_pair = DuplicatePairEvidence {
        first_load_balancer,
        second_load_balancer,
        first_configuration: Some(configuration),
        second_configuration: Some(configuration),
        configuration_window: Some(interval_value),
        ownership: PairOwnership::Redundant,
    };
    let listener_references = ListenerReferenceEvidence {
        rule_count: Some(0),
        target_count: Some(0),
        service_count: Some(0),
        owner_verified: Some(true),
        shared: false,
        health_check: false,
    };
    let result = Observation {
        id,
        subject,
        region: region_value,
        kind: core.kind,
        source: Some(core.source),
        dependency_source: Some(core.dependency_source),
        provenance: Some(provenance_value),
        interval: Some(interval_value),
        scope: EvidenceScope::Complete,
        signal: Some(
            Signal {
                unit: core.unit,
                state: core.state,
                count: core.threshold,
                billable_quantity_scaled: Some(10_000_000_000),
                active_counterexample: false,
                listener_references: if matches!(id, CheckId::UnreferencedSharedListener) {
                    Some(listener_references)
                } else { None },
                duplicate_pair: if matches!(id, CheckId::DuplicateOverlappingLoadBalancer) {
                    Some(duplicate_pair)
                } else { None },
            },
        ),
        protection: Protection::None,
    };
    assert(interval_value == interval());
    assert(region_value == region());
    assert(provenance_value == provenance());
    assert(configuration == LoadBalancerConfiguration {
        scheme: LoadBalancerScheme::InternetFacing,
        availability_zones_digest: repeated_digest(1u8),
        listener_rules_digest: repeated_digest(2u8),
        target_set_digest: repeated_digest(3u8),
    });
    result
}

fn make_rate_provenance(id: CheckId) -> (result: RateProvenance)
    ensures
        result == sample_rate_provenance(id),
{
    let core = id.core();
    let result = RateProvenance {
        source_sha256: [7;32],
        product: core.price_unit,
        verification: RateVerification::Verified,
        rate_minor_per_scaled_hour: 25,
        quantity_scaled: 10_000_000_000,
        currency: *b"USD",
        rate_date: make_rate_date(),
        interval: make_interval(),
        effective_start: RateDate { year: 2026, month: 1, day: 1 },
        effective_end: None,
        region: make_region(),
    };
    assert(result.product == balancing_core::spec::policy_core_spec(id).price_unit);
    assert(result.verification == RateVerification::Verified);
    assert(result.source_sha256 == [
        7u8,
        7u8,
        7u8,
        7u8,
        7u8,
        7u8,
        7u8,
        7u8,
        7u8,
        7u8,
        7u8,
        7u8,
        7u8,
        7u8,
        7u8,
        7u8,
        7u8,
        7u8,
        7u8,
        7u8,
        7u8,
        7u8,
        7u8,
        7u8,
        7u8,
        7u8,
        7u8,
        7u8,
        7u8,
        7u8,
        7u8,
        7u8,
    ]);
    assert(result.region == region());
    assert(result == sample_rate_provenance(id));
    result
}

fn make_price(id: CheckId, subject: u64) -> (result: Price<u64>)
    ensures
        result == sample_price(id, subject),
{
    let core = id.core();
    Price {
        id,
        subject,
        interval: make_interval(),
        unit: core.price_unit,
        source: PriceSource::AwsPriceList,
        rate_provenance: Some(make_rate_provenance(id)),
        quantity_scaled: 10_000_000_000,
        rate_minor_per_scaled_hour: 25,
        amount_minor: 25,
    }
}

// Verified harness copies of the unverified consumer fact computation. They
// compare u64 subjects and whole configurations here, so the kernel only ever
// sees the resulting bools.
fn subject_facts_h(observation: &Observation<u64>, price_subject: Option<u64>) -> (result: SubjectFacts)
    ensures result == balancing_core::spec::subject_facts_spec(*observation, price_subject),
{
    let pair = match observation.signal {
        Some(signal) => signal.duplicate_pair,
        None => None,
    };
    let (pair_ids_equal, subject_in_pair, configurations_equal) = match pair {
        Some(pair) => (
            pair.first_load_balancer == pair.second_load_balancer,
            observation.subject == pair.first_load_balancer
                || observation.subject == pair.second_load_balancer,
            match (pair.first_configuration, pair.second_configuration) {
                (Some(first), Some(second)) => balancing_core::configuration_eq(first, second),
                _ => false,
            },
        ),
        None => (false, false, false),
    };
    let price_subject_matches = match price_subject {
        Some(subject) => subject == observation.subject,
        None => true,
    };
    SubjectFacts {
        pair_ids_equal,
        subject_in_pair,
        configurations_equal,
        price_subject_matches,
    }
}

fn classify_h(observation: Observation<u64>, price: Option<Price<u64>>) -> (result: Classification<u64>)
    ensures result == balancing_core::classify_spec(observation, price),
{
    let price_subject = match price {
        None => None,
        Some(price) => Some(price.subject),
    };
    let facts = subject_facts_h(&observation, price_subject);
    let selection = match price {
        Some(price) => PriceSelection::One(price),
        None => PriceSelection::Missing,
    };
    balancing_core::classify_selection(observation, selection, facts)
}

fn publication_h(observation: Observation<u64>, price: Option<Price<u64>>) -> (result: Option<Publication<u64>>)
    ensures result == balancing_core::publication_spec(observation, price),
{
    balancing_core::publication_of(classify_h(observation, price))
}

fn witness_unreferenced_shared_listener_unpriced() -> (result: Classification<u64>)
    ensures
        result == balancing_core::classify_spec(
            evidence(CheckId::UnreferencedSharedListener, 7),
            Some(sample_price(CheckId::UnreferencedSharedListener, 7)),
        ) && result == Classification::Match(
            Assessment {
                id: CheckId::UnreferencedSharedListener,
                subject: 7,
                evidence: evidence(CheckId::UnreferencedSharedListener, 7),
                pricing: Pricing::Unpriced(UnpricedReason::NoAvoidableCharge),
                decision: Decision::NotAssessed,
            },
        ),
{
    let observed = make_evidence(CheckId::UnreferencedSharedListener, 7);
    let own_price = make_price(CheckId::UnreferencedSharedListener, 7);
    let result = classify_h(observed, Some(own_price));
    proof! {
        reveal(balancing_core::classify_spec);
        assert(result == balancing_core::classify_spec(observed, Some(own_price)));
    }
    assert(result == Classification::Match(
        Assessment {
            id: CheckId::UnreferencedSharedListener,
            subject: 7,
            evidence: observed,
            pricing: Pricing::Unpriced(UnpricedReason::NoAvoidableCharge),
            decision: Decision::NotAssessed,
        },
    ));
    result
}

fn witness_duplicate_overlapping_load_balancer_unpriced() -> (result: Classification<u64>)
    ensures
        result == balancing_core::classify_spec(
            evidence(CheckId::DuplicateOverlappingLoadBalancer, 8),
            Some(sample_price(CheckId::DuplicateOverlappingLoadBalancer, 8)),
        ) && result == Classification::Match(
            Assessment {
                id: CheckId::DuplicateOverlappingLoadBalancer,
                subject: 8,
                evidence: evidence(CheckId::DuplicateOverlappingLoadBalancer, 8),
                pricing: Pricing::Unpriced(UnpricedReason::MissingQuantityEvidence),
                decision: Decision::NotAssessed,
            },
        ),
{
    let observed = make_evidence(CheckId::DuplicateOverlappingLoadBalancer, 8);
    let own_price = make_price(CheckId::DuplicateOverlappingLoadBalancer, 8);
    let result = classify_h(observed, Some(own_price));
    proof! {
        reveal(balancing_core::classify_spec);
        assert(result == balancing_core::classify_spec(observed, Some(own_price)));
    }
    assert(result == Classification::Match(
        Assessment {
            id: CheckId::DuplicateOverlappingLoadBalancer,
            subject: 8,
            evidence: observed,
            pricing: Pricing::Unpriced(UnpricedReason::MissingQuantityEvidence),
            decision: Decision::NotAssessed,
        },
    ));
    result
}

fn witness_other_id_price_is_not_joined() -> (result: Classification<u64>)
    ensures
        result == balancing_core::classify_spec(
            evidence(CheckId::UnreferencedSharedListener, 7),
            Some(sample_price(CheckId::DuplicateOverlappingLoadBalancer, 7)),
        ) && result == Classification::Match(
            Assessment {
                id: CheckId::UnreferencedSharedListener,
                subject: 7,
                evidence: evidence(CheckId::UnreferencedSharedListener, 7),
                pricing: Pricing::Unpriced(UnpricedReason::CheckMismatch),
                decision: Decision::NotAssessed,
            },
        ),
{
    let observed = make_evidence(CheckId::UnreferencedSharedListener, 7);
    let wrong = make_price(CheckId::DuplicateOverlappingLoadBalancer, 7);
    let result = classify_h(observed, Some(wrong));
    proof! {
        reveal(balancing_core::classify_spec);
        assert(result == balancing_core::classify_spec(observed, Some(wrong)));
    }
    assert(result == Classification::Match(
        Assessment {
            id: CheckId::UnreferencedSharedListener,
            subject: 7,
            evidence: observed,
            pricing: Pricing::Unpriced(UnpricedReason::CheckMismatch),
            decision: Decision::NotAssessed,
        },
    ));
    result
}

fn witness_missing_required_field_unknown() -> (result: Classification<u64>)
    ensures
        result == Classification::Unknown(NotAssessedReason::MissingSource),
{
    let mut observed = make_evidence(CheckId::UnreferencedSharedListener, 7);
    observed.source = None;
    let own_price = make_price(CheckId::UnreferencedSharedListener, 7);
    let result = classify_h(observed, Some(own_price));
    proof! {
        reveal(balancing_core::classify_spec);
        assert(result == balancing_core::classify_spec(observed, Some(own_price)));
    }
    assert(result == Classification::Unknown(NotAssessedReason::MissingSource));
    result
}

fn witness_missing_interval_unknown_after_success() -> (result: (
    Classification<u64>,
    Classification<u64>,
))
    ensures
        result.0 == Classification::Match(
            Assessment {
                id: CheckId::DuplicateOverlappingLoadBalancer,
                subject: 8,
                evidence: evidence(CheckId::DuplicateOverlappingLoadBalancer, 8),
                pricing: Pricing::Unpriced(UnpricedReason::MissingQuantityEvidence),
                decision: Decision::NotAssessed,
            },
        ) && result.1 == Classification::Unknown(NotAssessedReason::MissingInterval),
{
    let valid = make_evidence(CheckId::DuplicateOverlappingLoadBalancer, 8);
    let price = make_price(CheckId::DuplicateOverlappingLoadBalancer, 8);
    let accepted = classify_h(valid, Some(price));
    let missing_interval_result = {
        let mut missing = valid;
        missing.interval = None;
        let result = classify_h(missing, Some(price));
        result
    };
    assert(accepted == Classification::Match(
        Assessment {
            id: CheckId::DuplicateOverlappingLoadBalancer,
            subject: 8,
            evidence: valid,
            pricing: Pricing::Unpriced(UnpricedReason::MissingQuantityEvidence),
            decision: Decision::NotAssessed,
        },
    ));
    let rejected = missing_interval_result;
    assert(rejected == Classification::Unknown(NotAssessedReason::MissingInterval));
    (accepted, rejected)
}

fn witness_missing_quantity_unknown() -> (result: Classification<u64>)
    ensures
        result == Classification::Unknown(NotAssessedReason::MissingQuantity),
{
    let mut observed = make_evidence(CheckId::DuplicateOverlappingLoadBalancer, 8);
    let core = observed.id.core();
    let base_signal = observed.signal.unwrap();
    observed.signal = Some(
        Signal {
            unit: core.unit,
            state: core.state,
            count: core.threshold,
            billable_quantity_scaled: None,
            active_counterexample: false,
            ..base_signal
        },
    );
    let own_price = make_price(CheckId::DuplicateOverlappingLoadBalancer, 8);
    let result = classify_h(observed, Some(own_price));
    assert(result == Classification::Unknown(NotAssessedReason::MissingQuantity));
    result
}

fn witness_partial_dependency_scope_unknown() -> (result: Classification<u64>)
    ensures
        result == Classification::Unknown(NotAssessedReason::IncompleteScope),
{
    let mut observed = make_evidence(CheckId::DuplicateOverlappingLoadBalancer, 8);
    observed.scope = EvidenceScope::Partial;
    let result = classify_h(
        observed,
        Some(make_price(CheckId::DuplicateOverlappingLoadBalancer, 8)),
    );
    assert(result == Classification::Unknown(NotAssessedReason::IncompleteScope));
    result
}

fn witness_active_counterexample_no_match() -> (result: Classification<u64>)
    ensures
        result == Classification::NoMatch,
{
    let mut observed = make_evidence(CheckId::UnreferencedSharedListener, 7);
    let core = observed.id.core();
    let base_signal = observed.signal.unwrap();
    observed.signal = Some(
        Signal {
            unit: core.unit,
            state: core.state,
            count: core.threshold,
            billable_quantity_scaled: Some(10_000_000_000),
            active_counterexample: true,
            ..base_signal
        },
    );
    let result = classify_h(
        observed,
        Some(make_price(CheckId::UnreferencedSharedListener, 7)),
    );
    assert(result == Classification::NoMatch);
    result
}

fn witness_threshold_either_side() -> (result: (bool, bool, bool, bool, bool, bool))
    ensures
        result.0 == true && result.1 == false && result.2 == false && result.3 == true && result.4
            == false && result.5 == true,
{
    let listener_at = balancing_core::decision::threshold_met(0, 0, false);
    let listener_below = balancing_core::decision::threshold_met(-1, 0, false);
    let listener_above = balancing_core::decision::threshold_met(1, 0, false);
    let duplicate_at = balancing_core::decision::threshold_met(1, 1, true);
    let duplicate_below = balancing_core::decision::threshold_met(0, 1, true);
    let duplicate_above = balancing_core::decision::threshold_met(2, 1, true);
    assert(listener_at);
    assert(!listener_below);
    assert(!listener_above);
    assert(duplicate_at);
    assert(!duplicate_below);
    assert(duplicate_above);
    (listener_at, listener_below, listener_above, duplicate_at, duplicate_below, duplicate_above)
}

fn witness_missing_price_explicitly_unpriced() -> (result: Classification<u64>)
    ensures
        result == balancing_core::classify_spec(
            evidence(CheckId::UnreferencedSharedListener, 7),
            None,
        ) && result == Classification::Match(
            Assessment {
                id: CheckId::UnreferencedSharedListener,
                subject: 7,
                evidence: evidence(CheckId::UnreferencedSharedListener, 7),
                pricing: Pricing::Unpriced(UnpricedReason::NoAvoidableCharge),
                decision: Decision::NotAssessed,
            },
        ),
{
    let observed = make_evidence(CheckId::UnreferencedSharedListener, 7);
    let result = classify_h(observed, None);
    proof! {
        reveal(balancing_core::classify_spec);
        reveal(balancing_core::spec::matched_selection_spec);
        assert(result == balancing_core::classify_spec(observed, None));
    }
    assert(result == Classification::Match(
        Assessment {
            id: CheckId::UnreferencedSharedListener,
            subject: 7,
            evidence: observed,
            pricing: Pricing::Unpriced(UnpricedReason::NoAvoidableCharge),
            decision: Decision::NotAssessed,
        },
    ));
    result
}

fn witness_duplicate_pair_membership_and_single_publication() -> (result: bool)
    ensures result,
{
    let first = make_evidence(CheckId::DuplicateOverlappingLoadBalancer, 7);
    let second = make_evidence(CheckId::DuplicateOverlappingLoadBalancer, 8);
    assert(matches!(balancing_core::classify_spec(first, None), Classification::Match(_)));
    assert(matches!(balancing_core::classify_spec(second, None), Classification::Match(_)));

    let mut unrelated = first;
    unrelated.subject = 9;
    assert(balancing_core::classify_spec(unrelated, None) == Classification::Unknown(
        NotAssessedReason::MissingPairConfiguration,
    ));

    let mut changed = first;
    let mut changed_signal = first.signal.unwrap();
    changed_signal.duplicate_pair = Some(DuplicatePairEvidence {
        second_configuration: Some(LoadBalancerConfiguration {
            scheme: LoadBalancerScheme::InternetFacing,
            availability_zones_digest: repeated_digest_exec(1u8),
            listener_rules_digest: repeated_digest_exec(2u8),
            target_set_digest: repeated_digest_exec(4u8),
        }),
        ..first.signal.unwrap().duplicate_pair.unwrap()
    });
    changed.signal = Some(changed_signal);
    assert(balancing_core::classify_spec(changed, None) == Classification::NoMatch);

    let first_pair = first.signal.unwrap().duplicate_pair.unwrap();
    let second_pair = second.signal.unwrap().duplicate_pair.unwrap();
    assert(first_pair.first_load_balancer == second_pair.first_load_balancer);
    assert(first_pair.second_load_balancer == second_pair.second_load_balancer);
    true
}

fn witness_duplicate_zero_quantity_unpriced() -> (result: Classification<u64>)
    ensures
        result == balancing_core::classify_spec(
            Observation {
                signal: Some(
                    Signal {
                        unit: SignalUnit::OverlappingLoadBalancers,
                        state: SignalState::Overlapping,
                        count: 1,
                        billable_quantity_scaled: Some(0),
                        active_counterexample: false,
                        listener_references: None,
                        duplicate_pair: Some(DuplicatePairEvidence {
                            first_load_balancer: 7,
                            second_load_balancer: 8,
                            first_configuration: Some(LoadBalancerConfiguration {
                                scheme: LoadBalancerScheme::InternetFacing,
                                availability_zones_digest: repeated_digest(1u8),
                                listener_rules_digest: repeated_digest(2u8),
                                target_set_digest: repeated_digest(3u8),
                            }),
                            second_configuration: Some(LoadBalancerConfiguration {
                                scheme: LoadBalancerScheme::InternetFacing,
                                availability_zones_digest: repeated_digest(1u8),
                                listener_rules_digest: repeated_digest(2u8),
                                target_set_digest: repeated_digest(3u8),
                            }),
                            configuration_window: Some(interval()),
                            ownership: PairOwnership::Redundant,
                        }),
                    },
                ),
                ..evidence(CheckId::DuplicateOverlappingLoadBalancer, 7)
            },
            Some(
                Price {
                    quantity_scaled: 0,
                    amount_minor: 0,
                    rate_provenance: Some(
                        RateProvenance {
                            quantity_scaled: 0,
                            ..sample_rate_provenance(CheckId::DuplicateOverlappingLoadBalancer)
                        },
                    ),
                    ..sample_price(CheckId::DuplicateOverlappingLoadBalancer, 7)
                },
            ),
        ) && result == Classification::Match(
            Assessment {
                id: CheckId::DuplicateOverlappingLoadBalancer,
                subject: 7,
                evidence: Observation {
                    signal: Some(
                        Signal {
                            unit: SignalUnit::OverlappingLoadBalancers,
                            state: SignalState::Overlapping,
                        count: 1,
                        billable_quantity_scaled: Some(0),
                        active_counterexample: false,
                        listener_references: None,
                        duplicate_pair: Some(DuplicatePairEvidence {
                            first_load_balancer: 7,
                            second_load_balancer: 8,
                            first_configuration: Some(LoadBalancerConfiguration {
                                scheme: LoadBalancerScheme::InternetFacing,
                                availability_zones_digest: repeated_digest(1u8),
                                listener_rules_digest: repeated_digest(2u8),
                                target_set_digest: repeated_digest(3u8),
                            }),
                            second_configuration: Some(LoadBalancerConfiguration {
                                scheme: LoadBalancerScheme::InternetFacing,
                                availability_zones_digest: repeated_digest(1u8),
                                listener_rules_digest: repeated_digest(2u8),
                                target_set_digest: repeated_digest(3u8),
                            }),
                            configuration_window: Some(interval()),
                            ownership: PairOwnership::Redundant,
                        }),
                        },
                    ),
                    ..evidence(CheckId::DuplicateOverlappingLoadBalancer, 7)
                },
                pricing: Pricing::Unpriced(UnpricedReason::MissingQuantityEvidence),
                decision: Decision::NotAssessed,
            },
        ),
{
    let mut observed = make_evidence(CheckId::DuplicateOverlappingLoadBalancer, 7);
    let core = observed.id.core();
    let base_signal = observed.signal.unwrap();
    observed.signal = Some(
        Signal {
            unit: core.unit,
            state: core.state,
            count: core.threshold,
            billable_quantity_scaled: Some(0),
            active_counterexample: false,
            listener_references: None,
            duplicate_pair: Some(DuplicatePairEvidence {
                first_load_balancer: 7,
                second_load_balancer: 8,
                first_configuration: Some(LoadBalancerConfiguration {
                    scheme: LoadBalancerScheme::InternetFacing,
                    availability_zones_digest: repeated_digest_exec(1u8),
                    listener_rules_digest: repeated_digest_exec(2u8),
                    target_set_digest: repeated_digest_exec(3u8),
                }),
                second_configuration: Some(LoadBalancerConfiguration {
                    scheme: LoadBalancerScheme::InternetFacing,
                    availability_zones_digest: repeated_digest_exec(1u8),
                    listener_rules_digest: repeated_digest_exec(2u8),
                    target_set_digest: repeated_digest_exec(3u8),
                }),
                configuration_window: Some(make_interval()),
                ownership: PairOwnership::Redundant,
            }),
        },
    );
    let mut zero = make_price(CheckId::DuplicateOverlappingLoadBalancer, 7);
    zero.quantity_scaled = 0;
    zero.amount_minor = 0;
    zero.rate_provenance = Some(
        RateProvenance {
            quantity_scaled: 0,
            ..make_rate_provenance(CheckId::DuplicateOverlappingLoadBalancer)
        },
    );
    let result = classify_h(observed, Some(zero));
    proof! {
        reveal(balancing_core::classify_spec);
        reveal(balancing_core::spec::matched_selection_spec);
        reveal(balancing_core::spec::decision_spec);
        reveal(balancing_core::spec::price_fault_spec);
        assert(result == balancing_core::classify_spec(observed, Some(zero)));
    }
    assert(result == Classification::Match(
        Assessment {
            id: CheckId::DuplicateOverlappingLoadBalancer,
            subject: 7,
            evidence: observed,
            pricing: Pricing::Unpriced(UnpricedReason::MissingQuantityEvidence),
            decision: Decision::NotAssessed,
        },
    ));
    result
}

fn witness_protection_blocks_remediation() -> (result: (Classification<u64>, Classification<u64>))
    ensures
        result.0 == balancing_core::classify_spec(
            Observation {
                protection: Protection::Protected,
                ..evidence(CheckId::DuplicateOverlappingLoadBalancer, 8)
            },
            Some(sample_price(CheckId::DuplicateOverlappingLoadBalancer, 8)),
        ) && result.1 == balancing_core::classify_spec(
            Observation {
                protection: Protection::RetentionLocked,
                ..evidence(CheckId::DuplicateOverlappingLoadBalancer, 8)
            },
            Some(sample_price(CheckId::DuplicateOverlappingLoadBalancer, 8)),
        ) && result.0 == Classification::Match(
            Assessment {
                id: CheckId::DuplicateOverlappingLoadBalancer,
                subject: 8,
                evidence: Observation {
                    protection: Protection::Protected,
                    ..evidence(CheckId::DuplicateOverlappingLoadBalancer, 8)
                },
                pricing: Pricing::Unpriced(UnpricedReason::MissingQuantityEvidence),
                decision: Decision::NotAssessed,
            },
        ) && result.1 == Classification::Match(
            Assessment {
                id: CheckId::DuplicateOverlappingLoadBalancer,
                subject: 8,
                evidence: Observation {
                    protection: Protection::RetentionLocked,
                    ..evidence(CheckId::DuplicateOverlappingLoadBalancer, 8)
                },
                pricing: Pricing::Unpriced(UnpricedReason::MissingQuantityEvidence),
                decision: Decision::NotAssessed,
            },
        ),
{
    let mut protected = make_evidence(CheckId::DuplicateOverlappingLoadBalancer, 8);
    protected.protection = Protection::Protected;
    let own_price = make_price(CheckId::DuplicateOverlappingLoadBalancer, 8);
    let protected_result = classify_h(protected, Some(own_price));
    proof! {
        reveal(balancing_core::classify_spec);
        reveal(balancing_core::spec::matched_selection_spec);
        reveal(balancing_core::spec::decision_spec);
        reveal(balancing_core::spec::price_fault_spec);
        assert(protected_result == balancing_core::classify_spec(protected, Some(own_price)));
    }
    assert(protected_result == Classification::Match(
        Assessment {
            id: CheckId::DuplicateOverlappingLoadBalancer,
            subject: 8,
            evidence: protected,
            pricing: Pricing::Unpriced(UnpricedReason::MissingQuantityEvidence),
            decision: Decision::NotAssessed,
        },
    ));
    let mut retained = make_evidence(CheckId::DuplicateOverlappingLoadBalancer, 8);
    retained.protection = Protection::RetentionLocked;
    let retained_result = classify_h(retained, Some(own_price));
    proof! {
        reveal(balancing_core::classify_spec);
        reveal(balancing_core::spec::matched_selection_spec);
        reveal(balancing_core::spec::decision_spec);
        reveal(balancing_core::spec::price_fault_spec);
        assert(retained_result == balancing_core::classify_spec(retained, Some(own_price)));
    }
    assert(retained_result == Classification::Match(
        Assessment {
            id: CheckId::DuplicateOverlappingLoadBalancer,
            subject: 8,
            evidence: retained,
            pricing: Pricing::Unpriced(UnpricedReason::MissingQuantityEvidence),
            decision: Decision::NotAssessed,
        },
    ));
    (protected_result, retained_result)
}

fn witness_publication_rejects_forged_rate_and_recovers() -> (result: (
    Option<Publication<u64>>,
    Option<Publication<u64>>,
    Option<Publication<u64>>,
    Classification<u64>,
))
    ensures
        result.0 == None && result.1 == None && result.2 == result.0 && result.3
            == Classification::Match(
            Assessment {
                id: CheckId::DuplicateOverlappingLoadBalancer,
                subject: 7,
                evidence: evidence(CheckId::DuplicateOverlappingLoadBalancer, 7),
                pricing: Pricing::Unpriced(UnpricedReason::RateMismatch),
                decision: Decision::NotAssessed,
            },
        ),
{
    let observed = make_evidence(CheckId::DuplicateOverlappingLoadBalancer, 7);
    let valid = make_price(CheckId::DuplicateOverlappingLoadBalancer, 7);
    let accepted = publication_h(observed, Some(valid));
    assert(accepted.is_none());
    let mut forged = valid;
    forged.rate_minor_per_scaled_hour = 26;
    forged.amount_minor = 26;
    let rejected = publication_h(observed, Some(forged));
    assert(rejected.is_none());
    let adverse = classify_h(observed, Some(forged));
    assert(adverse == Classification::Match(
        Assessment {
            id: CheckId::DuplicateOverlappingLoadBalancer,
            subject: 7,
            evidence: observed,
            pricing: Pricing::Unpriced(UnpricedReason::RateMismatch),
            decision: Decision::NotAssessed,
        },
    ));
    let recovered = publication_h(observed, Some(valid));
    assert(recovered == accepted);
    (accepted, rejected, recovered, adverse)
}

fn witness_region_binding_rejects_foreign_rate_and_recovers() -> (result: (
    Option<Publication<u64>>,
    Option<Publication<u64>>,
    Classification<u64>,
))
    ensures
        result.0 == None && result.1 == None && result.2 == Classification::Match(
            Assessment {
                id: CheckId::DuplicateOverlappingLoadBalancer,
                subject: 7,
                evidence: evidence(CheckId::DuplicateOverlappingLoadBalancer, 7),
                pricing: Pricing::Unpriced(UnpricedReason::RegionMismatch),
                decision: Decision::NotAssessed,
            },
        ),
{
    let observed = make_evidence(CheckId::DuplicateOverlappingLoadBalancer, 7);
    let valid = make_price(CheckId::DuplicateOverlappingLoadBalancer, 7);
    let mut foreign_provenance = make_rate_provenance(CheckId::DuplicateOverlappingLoadBalancer);
    foreign_provenance.region.bytes[3] = b'w';
    foreign_provenance.region.bytes[4] = b'e';
    foreign_provenance.region.bytes[8] = b'2';
    let mut foreign = valid;
    foreign.rate_provenance = Some(foreign_provenance);
    let rejected = publication_h(observed, Some(foreign));
    assert(rejected.is_none());
    let adverse = classify_h(observed, Some(foreign));
    assert(adverse == Classification::Match(
        Assessment {
            id: CheckId::DuplicateOverlappingLoadBalancer,
            subject: 7,
            evidence: observed,
            pricing: Pricing::Unpriced(UnpricedReason::RegionMismatch),
            decision: Decision::NotAssessed,
        },
    ));
    let recovered = publication_h(observed, Some(valid));
    assert(recovered.is_none());
    (rejected, recovered, adverse)
}

fn witness_stale_unverified_and_protected_are_not_published() -> (result: (
    Option<Publication<u64>>,
    Option<Publication<u64>>,
    Option<Publication<u64>>,
    Classification<u64>,
    Classification<u64>,
))
    ensures
        result.0 == None && result.1 == None && result.2 == None && result.3
            == Classification::Match(
            Assessment {
                id: CheckId::DuplicateOverlappingLoadBalancer,
                subject: 7,
                evidence: evidence(CheckId::DuplicateOverlappingLoadBalancer, 7),
                pricing: Pricing::Unpriced(UnpricedReason::StaleRate),
                decision: Decision::NotAssessed,
            },
        ) && result.4 == Classification::Match(
            Assessment {
                id: CheckId::DuplicateOverlappingLoadBalancer,
                subject: 7,
                evidence: evidence(CheckId::DuplicateOverlappingLoadBalancer, 7),
                pricing: Pricing::Unpriced(UnpricedReason::UnverifiedRate),
                decision: Decision::NotAssessed,
            },
        ),
{
    let observed = make_evidence(CheckId::DuplicateOverlappingLoadBalancer, 7);
    let valid = make_price(CheckId::DuplicateOverlappingLoadBalancer, 7);
    let mut stale = valid;
    stale.rate_provenance = Some(
        RateProvenance {
            effective_end: Some(make_rate_date()),
            ..make_rate_provenance(CheckId::DuplicateOverlappingLoadBalancer)
        },
    );
    let stale_result = publication_h(observed, Some(stale));
    assert(stale_result.is_none());
    let stale_classification = classify_h(observed, Some(stale));
    assert(stale_classification == Classification::Match(
        Assessment {
            id: CheckId::DuplicateOverlappingLoadBalancer,
            subject: 7,
            evidence: observed,
            pricing: Pricing::Unpriced(UnpricedReason::StaleRate),
            decision: Decision::NotAssessed,
        },
    ));

    let mut unverified = valid;
    unverified.rate_provenance = Some(
        RateProvenance {
            verification: RateVerification::Unverified,
            ..make_rate_provenance(CheckId::DuplicateOverlappingLoadBalancer)
        },
    );
    let unverified_result = publication_h(observed, Some(unverified));
    assert(unverified_result.is_none());
    let unverified_classification = classify_h(observed, Some(unverified));
    assert(unverified_classification == Classification::Match(
        Assessment {
            id: CheckId::DuplicateOverlappingLoadBalancer,
            subject: 7,
            evidence: observed,
            pricing: Pricing::Unpriced(UnpricedReason::UnverifiedRate),
            decision: Decision::NotAssessed,
        },
    ));

    let mut protected = observed;
    protected.protection = Protection::Protected;
    let protected_result = publication_h(protected, Some(valid));
    assert(protected_result.is_none());
    (
        stale_result,
        unverified_result,
        protected_result,
        stale_classification,
        unverified_classification,
    )
}

fn main() {
}

}
