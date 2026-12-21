#![feature(proc_macro_hygiene)]

#[path = "../../crates/assessment/src/waste/wbalancing05/core.rs"]
mod balancing_core;

use balancing_core::*;
use vstd::prelude::*;

verus! {

pub closed spec fn rate_date() -> RateDate {
    RateDate::new(2026, 12, 19)
}

pub closed spec fn interval() -> Interval {
    Interval {
        start_ms: 1_797_638_400_000,
        end_ms: 1_797_638_400_000 + 604_800_000,
        complete: true,
        date: rate_date(),
    }
}

pub closed spec fn provenance() -> Provenance {
    Provenance { evidence_id: 41, scope_digest: 42, observation_digest: 43 }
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
    let core = id.core();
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
            },
        ),
        protection: Protection::None,
    }
}

pub closed spec fn rate_provenance(id: CheckId) -> RateProvenance {
    RateProvenance {
        source_sha256: [7;32],
        product: id.core().price_unit,
        verification: RateVerification::Verified,
        rate_minor_per_scaled_hour: 25,
        quantity_scaled: 10_000_000_000,
        currency: *b"USD",
        rate_date: rate_date(),
        interval: interval(),
        effective_start: RateDate::new(2026, 1, 1),
        effective_end: None,
        region: region(),
    }
}

pub closed spec fn price(id: CheckId, subject: u64) -> Price<u64> {
    Price {
        id,
        subject,
        interval: interval(),
        unit: id.core().price_unit,
        source: PriceSource::AwsPriceList,
        rate_provenance: Some(rate_provenance(id)),
        quantity_scaled: 10_000_000_000,
        rate_minor_per_scaled_hour: 25,
        amount_minor: 25,
    }
}

/// The shared-listener signal has no independently metered avoidable
/// charge, so even an otherwise valid synthetic price is explicitly
/// unpriced and cannot produce a remediation decision.
fn witness_unreferenced_shared_listener_unpriced() {
    let observed = evidence(CheckId::UnreferencedSharedListener, 7);
    let own_price = price(CheckId::UnreferencedSharedListener, 7);
    let first = balancing_core::classify_spec(observed, Some(own_price));
    let second = balancing_core::classify_spec(observed, Some(own_price));
    assert(first == second);
    match first {
        Classification::Match(assessment) => {
            assert(assessment.id == CheckId::UnreferencedSharedListener);
            assert(assessment.subject == 7);
            assert(assessment.evidence == observed);
            assert(assessment.pricing == Pricing::Unpriced(UnpricedReason::NoAvoidableCharge));
            assert(assessment.decision == Decision::NotAssessed);
        },
        _ => assert(false),
    }
}

/// The deployed duplicate-footprint example independently satisfies its
/// own threshold and emits only its own evidence and priced component.
fn witness_duplicate_overlapping_load_balancer_priced() {
    let observed = evidence(CheckId::DuplicateOverlappingLoadBalancer, 8);
    let own_price = price(CheckId::DuplicateOverlappingLoadBalancer, 8);
    match balancing_core::classify_spec(observed, Some(own_price)) {
        Classification::Match(assessment) => {
            assert(assessment.id == CheckId::DuplicateOverlappingLoadBalancer);
            assert(assessment.subject == 8);
            assert(assessment.evidence == observed);
            assert(assessment.pricing == Pricing::Priced(own_price));
            assert(assessment.decision == Decision::RemediationRecommended);
        },
        _ => assert(false),
    }
}

/// A price carrying the other stable ID cannot become this subject's
/// priced component; the mismatch is explicit and has no savings decision.
fn witness_other_id_price_is_not_joined() {
    let observed = evidence(CheckId::UnreferencedSharedListener, 7);
    let wrong = price(CheckId::DuplicateOverlappingLoadBalancer, 7);
    match balancing_core::classify_spec(observed, Some(wrong)) {
        Classification::Match(assessment) => {
            assert(assessment.id == CheckId::UnreferencedSharedListener);
            assert(assessment.pricing == Pricing::Unpriced(UnpricedReason::CheckMismatch));
            assert(assessment.decision == Decision::NotAssessed);
        },
        _ => assert(false),
    }
}

/// Removing a required source field makes the affected result unknown.
fn witness_missing_required_field_unknown() {
    let mut observed = evidence(CheckId::UnreferencedSharedListener, 7);
    observed.source = None;
    assert(balancing_core::classify_spec(
        observed,
        Some(price(CheckId::UnreferencedSharedListener, 7)),
    ) == Classification::Unknown(NotAssessedReason::MissingSource));
}

/// Removing the observation interval immediately after a valid input cannot
/// reuse the earlier priced result or manufacture zero savings.
fn witness_missing_interval_unknown_after_success() {
    let valid = evidence(CheckId::DuplicateOverlappingLoadBalancer, 8);
    match balancing_core::classify_spec(
        valid,
        Some(price(CheckId::DuplicateOverlappingLoadBalancer, 8)),
    ) {
        Classification::Match(assessment) => {
            assert(assessment.decision == Decision::RemediationRecommended);
        },
        _ => assert(false),
    }
    let mut missing = valid;
    missing.interval = None;
    assert(balancing_core::classify_spec(
        missing,
        Some(price(CheckId::DuplicateOverlappingLoadBalancer, 8)),
    ) == Classification::Unknown(NotAssessedReason::MissingInterval));
}

/// Partial dependency scope is insufficient evidence, not a negative.
fn witness_partial_dependency_scope_unknown() {
    let mut observed = evidence(CheckId::DuplicateOverlappingLoadBalancer, 8);
    observed.scope = EvidenceScope::Partial;
    assert(balancing_core::classify_spec(
        observed,
        Some(price(CheckId::DuplicateOverlappingLoadBalancer, 8)),
    ) == Classification::Unknown(NotAssessedReason::IncompleteScope));
}

/// An active counterexample is NoMatch even when a price is supplied.
fn witness_active_counterexample_no_match() {
    let mut observed = evidence(CheckId::UnreferencedSharedListener, 7);
    let core = observed.id.core();
    observed.signal = Some(
        Signal {
            unit: core.unit,
            state: core.state,
            count: core.threshold,
            billable_quantity_scaled: Some(10_000_000_000),
            active_counterexample: true,
        },
    );
    assert(balancing_core::classify_spec(
        observed,
        Some(price(CheckId::UnreferencedSharedListener, 7)),
    ) == Classification::NoMatch);
}

/// The executable threshold itself is witnessed at, below, and above the
/// threshold for both policy shapes; these are not spec-only mirror calls.
fn witness_threshold_either_side() {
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
}

/// Missing pricing is an explicit unpriced match, never a billing claim.
fn witness_missing_price_explicitly_unpriced() {
    let observed = evidence(CheckId::UnreferencedSharedListener, 7);
    match balancing_core::classify_spec(observed, None) {
        Classification::Match(assessment) => {
            assert(assessment.pricing == Pricing::Unpriced(UnpricedReason::MissingPrice));
            assert(assessment.decision == Decision::NotAssessed);
        },
        _ => assert(false),
    }
}

/// A proven zero amount is credible NoSavings and remains distinct from
/// unknown evidence and an active no-match.
fn witness_credible_zero_no_savings() {
    let mut observed = evidence(CheckId::DuplicateOverlappingLoadBalancer, 7);
    let core = observed.id.core();
    observed.signal = Some(
        Signal {
            unit: core.unit,
            state: core.state,
            count: core.threshold,
            billable_quantity_scaled: Some(0),
            active_counterexample: false,
        },
    );
    let mut zero = price(CheckId::DuplicateOverlappingLoadBalancer, 7);
    zero.quantity_scaled = 0;
    zero.amount_minor = 0;
    zero.rate_provenance = Some(
        RateProvenance {
            quantity_scaled: 0,
            ..rate_provenance(CheckId::DuplicateOverlappingLoadBalancer)
        },
    );
    match balancing_core::classify_spec(observed, Some(zero)) {
        Classification::Match(assessment) => {
            assert(assessment.pricing == Pricing::Priced(zero));
            assert(assessment.decision == Decision::NoSavings);
        },
        _ => assert(false),
    }
}

/// Protection and retention suppress cleanup guidance even when priced.
fn witness_protection_blocks_remediation() {
    let mut protected = evidence(CheckId::DuplicateOverlappingLoadBalancer, 8);
    protected.protection = Protection::Protected;
    match balancing_core::classify_spec(
        protected,
        Some(price(CheckId::DuplicateOverlappingLoadBalancer, 8)),
    ) {
        Classification::Match(assessment) => {
            assert(assessment.decision == Decision::Protected);
        },
        _ => assert(false),
    }
    let mut retained = evidence(CheckId::DuplicateOverlappingLoadBalancer, 8);
    retained.protection = Protection::RetentionLocked;
    match balancing_core::classify_spec(
        retained,
        Some(price(CheckId::DuplicateOverlappingLoadBalancer, 8)),
    ) {
        Classification::Match(assessment) => {
            assert(assessment.decision == Decision::RetentionBlocked);
        },
        _ => assert(false),
    }
}

/// The public publication entry point recomputes classification. A forged
/// rate cannot inherit the earlier valid publication, and valid input
/// recovers only through the same verified provenance.
fn witness_publication_rejects_forged_rate_and_recovers() {
    let observed = evidence(CheckId::DuplicateOverlappingLoadBalancer, 7);
    let valid = price(CheckId::DuplicateOverlappingLoadBalancer, 7);
    match balancing_core::publication_spec(observed, Some(valid)) {
        Some(published) => {
            assert(published.id == CheckId::DuplicateOverlappingLoadBalancer);
            assert(published.subject == 7);
            assert(published.amount_minor == 25);
            assert(published.rate_provenance == rate_provenance(
                CheckId::DuplicateOverlappingLoadBalancer,
            ));
        },
        None => assert(false),
    }

    let mut forged = valid;
    forged.rate_minor_per_scaled_hour = 26;
    forged.amount_minor = 26;
    assert(balancing_core::publication_spec(observed, Some(forged)).is_none());
    match balancing_core::classify_spec(observed, Some(forged)) {
        Classification::Match(assessment) => {
            assert(assessment.pricing == Pricing::Unpriced(UnpricedReason::RateMismatch));
            assert(assessment.decision == Decision::NotAssessed);
        },
        _ => assert(false),
    }
    assert(balancing_core::publication_spec(observed, Some(valid)).is_some());
}

/// A foreign rate region cannot be joined to the observation, while its original
/// region quote still recovers a verified publishable amount.
fn witness_region_binding_rejects_foreign_rate_and_recovers() {
    let observed = evidence(CheckId::DuplicateOverlappingLoadBalancer, 7);
    let valid = price(CheckId::DuplicateOverlappingLoadBalancer, 7);
    let mut foreign_provenance = rate_provenance(CheckId::DuplicateOverlappingLoadBalancer);
    foreign_provenance.region.bytes[3] = b'w';
    foreign_provenance.region.bytes[4] = b'e';
    foreign_provenance.region.bytes[8] = b'2';
    let mut foreign = valid;
    foreign.rate_provenance = Some(foreign_provenance);
    assert(balancing_core::publication_spec(observed, Some(foreign)).is_none());
    match balancing_core::classify_spec(observed, Some(foreign)) {
        Classification::Match(assessment) => {
            assert(assessment.pricing == Pricing::Unpriced(UnpricedReason::RegionMismatch));
            assert(assessment.decision == Decision::NotAssessed);
        },
        _ => assert(false),
    }
    assert(balancing_core::publication_spec(observed, Some(valid)).is_some());
}

/// Stale and unverified rates are adverse typed outcomes, never detached
/// positive projections. Protection also suppresses publication even when
/// the exact valid price is present.
fn witness_stale_unverified_and_protected_are_not_published() {
    let observed = evidence(CheckId::DuplicateOverlappingLoadBalancer, 7);
    let valid = price(CheckId::DuplicateOverlappingLoadBalancer, 7);
    let mut stale = valid;
    stale.rate_provenance = Some(
        RateProvenance {
            effective_end: Some(rate_date()),
            ..rate_provenance(CheckId::DuplicateOverlappingLoadBalancer)
        },
    );
    assert(balancing_core::publication_spec(observed, Some(stale)).is_none());
    match balancing_core::classify_spec(observed, Some(stale)) {
        Classification::Match(assessment) => {
            assert(assessment.pricing == Pricing::Unpriced(UnpricedReason::StaleRate));
        },
        _ => assert(false),
    }

    let mut unverified = valid;
    unverified.rate_provenance = Some(
        RateProvenance {
            verification: RateVerification::Unverified,
            ..rate_provenance(CheckId::DuplicateOverlappingLoadBalancer)
        },
    );
    assert(balancing_core::publication_spec(observed, Some(unverified)).is_none());
    match balancing_core::classify_spec(observed, Some(unverified)) {
        Classification::Match(assessment) => {
            assert(assessment.pricing == Pricing::Unpriced(UnpricedReason::UnverifiedRate));
        },
        _ => assert(false),
    }

    let mut protected = observed;
    protected.protection = Protection::Protected;
    assert(balancing_core::publication_spec(protected, Some(valid)).is_none());
}

fn main() {
}

} // verus!
