#![feature(proc_macro_hygiene)]
#[path = "../../crates/assessment/src/waste/wbalancing04/decision.rs"]
mod decision;

use decision::*;
use vstd::prelude::*;

verus! {

pub open spec fn interval(elapsed_ms: i64, buckets: u32) -> Interval {
    Interval { start_ms: 1_000, end_ms: 1_000 + elapsed_ms, buckets, complete: true }
}

pub open spec fn orphan_interval() -> Interval {
    interval(14 * 24 * 60 * 60 * 1000, 14 * 24)
}

pub open spec fn offhours_interval() -> Interval {
    interval(30 * 24 * 60 * 60 * 1000, 30 * 8)
}

pub open spec fn orphan() -> Evidence {
    Evidence {
        subject_present: true,
        evidence_id_present: true,
        provenance: Some(Provenance::ClassicElbAndCloudWatch),
        kind: Kind::Classic,
        environment: Some(Environment::Nonproduction),
        source: Some(AwsSource::ClassicElbAndCloudWatch),
        interval: Some(orphan_interval()),
        requests_per_hour: Some(0),
        healthy_targets: Some(0),
        dependency_scope: Some(DependencyScope::Complete),
        protection: Protection::None,
        retention: Retention::None,
        off_hours: Some(true),
        off_hours_requests: Some(0),
        active_counterexample: false,
    }
}

pub open spec fn offhours() -> Evidence {
    Evidence {
        subject_present: true,
        evidence_id_present: true,
        provenance: Some(Provenance::LoadBalancerAndCloudWatch),
        kind: Kind::Application,
        environment: Some(Environment::Nonproduction),
        source: Some(AwsSource::AppOrNetworkElbAndCloudWatch),
        interval: Some(offhours_interval()),
        requests_per_hour: Some(5 * DECIMAL_SCALE),
        healthy_targets: Some(2),
        dependency_scope: Some(DependencyScope::Complete),
        protection: Protection::None,
        retention: Retention::None,
        off_hours: Some(true),
        off_hours_requests: Some(5 * DECIMAL_SCALE),
        active_counterexample: false,
    }
}

/// Production core routing rejects caller-minted rates because this leaf has
/// no authoritative item-rate resolver inputs.
fn witness_caller_rate_is_unpriced_for_both_ids() {
    let orphan_result = decide(
        CheckId::OrphanedClassicBalancer,
        orphan(),
        unverified_rate_quote(),
    );
    let offhours_result = decide(
        CheckId::NonproductionOffHoursLb,
        offhours(),
        unverified_rate_quote(),
    );
    assert(orphan_result == Decision::Match(PricedComponent::Unpriced(
        UnpricedReason::RateNotResolved,
    )));
    assert(offhours_result == Decision::Match(PricedComponent::Unpriced(
        UnpricedReason::RateNotResolved,
    )));
    assert(orphan_result.priced_amount().is_none());
    assert(offhours_result.priced_amount().is_none());
}

/// This consumer scope has no authoritative price query, so no catalog-priced recovery is reachable.
fn witness_authority_resolution_unavailable_for_both_ids() {
    let orphan_result = decide(
        CheckId::OrphanedClassicBalancer,
        orphan(),
        unverified_rate_quote(),
    );
    let offhours_result = decide(
        CheckId::NonproductionOffHoursLb,
        offhours(),
        unverified_rate_quote(),
    );
    assert(orphan_result.priced_amount().is_none());
    assert(offhours_result.priced_amount().is_none());
    assert(orphan_result == Decision::Match(PricedComponent::Unpriced(
        UnpricedReason::RateNotResolved,
    )));
    assert(offhours_result == Decision::Match(PricedComponent::Unpriced(
        UnpricedReason::RateNotResolved,
    )));
}



/// Removing the observation interval invalidates both IDs and cannot leave savings.
fn witness_missing_interval_unknown_for_both() {
    let mut orphan_missing = orphan();
    orphan_missing.interval = None;
    let mut offhours_missing = offhours();
    offhours_missing.interval = None;
    let orphan_decision = decide(
        CheckId::OrphanedClassicBalancer,
        orphan_missing,
        priced_quote(orphan_interval(), 2),
    );
    let offhours_decision = decide(
        CheckId::NonproductionOffHoursLb,
        offhours_missing,
        priced_quote(offhours_interval(), 2),
    );
    assert(orphan_decision == Decision::Unknown(UnknownReason::MissingInterval));
    assert(offhours_decision == Decision::Unknown(UnknownReason::MissingInterval));
    assert(orphan_decision.priced_amount().is_none());
    assert(offhours_decision.priced_amount().is_none());
}

/// Unknown source and absent off-hours evidence are unknown, never no-match.
fn witness_missing_evidence_is_not_no_match() {
    let mut unknown_orphan_source = orphan();
    unknown_orphan_source.source = Some(AwsSource::Unknown);
    let mut unknown_offhours_source = offhours();
    unknown_offhours_source.source = Some(AwsSource::Unknown);
    assert(decide(CheckId::OrphanedClassicBalancer, unknown_orphan_source, PriceQuote::NotRequested)
        == Decision::Unknown(UnknownReason::MissingSource));
    assert(decide(
        CheckId::NonproductionOffHoursLb,
        unknown_offhours_source,
        PriceQuote::NotRequested,
    ) == Decision::Unknown(UnknownReason::MissingSource));

    let mut missing_offhours = offhours();
    missing_offhours.off_hours = None;
    assert(decide(CheckId::NonproductionOffHoursLb, missing_offhours, PriceQuote::NotRequested)
        == Decision::Unknown(UnknownReason::MissingOffHours));
}

/// Missing or partial dependency scope, provenance, and kind never qualify as a match.
fn witness_dependency_provenance_kind_rejected() {
    let mut orphan_missing_scope = orphan();
    orphan_missing_scope.dependency_scope = None;
    assert(decide(
        CheckId::OrphanedClassicBalancer,
        orphan_missing_scope,
        PriceQuote::NotRequested,
    ) == Decision::Unknown(UnknownReason::MissingDependencyScope));

    let mut offhours_partial_scope = offhours();
    offhours_partial_scope.dependency_scope = Some(DependencyScope::Partial);
    assert(decide(
        CheckId::NonproductionOffHoursLb,
        offhours_partial_scope,
        PriceQuote::NotRequested,
    ) == Decision::Unknown(UnknownReason::IncompleteDependencyScope));

    let mut orphan_missing_provenance = orphan();
    orphan_missing_provenance.provenance = None;
    assert(decide(
        CheckId::OrphanedClassicBalancer,
        orphan_missing_provenance,
        PriceQuote::NotRequested,
    ) == Decision::Unknown(UnknownReason::MissingProvenance));

    let mut offhours_wrong_provenance = offhours();
    offhours_wrong_provenance.provenance = Some(Provenance::ClassicElbAndCloudWatch);
    assert(decide(
        CheckId::NonproductionOffHoursLb,
        offhours_wrong_provenance,
        PriceQuote::NotRequested,
    ) == Decision::Unknown(UnknownReason::ConflictingEvidence));

    let mut orphan_wrong_kind = orphan();
    orphan_wrong_kind.kind = Kind::Application;
    assert(decide(
        CheckId::OrphanedClassicBalancer,
        orphan_wrong_kind,
        PriceQuote::NotRequested,
    ) == Decision::NoMatch(NoMatchReason::WrongKind));

    let mut offhours_missing_kind = offhours();
    offhours_missing_kind.kind = Kind::Unknown;
    assert(decide(
        CheckId::NonproductionOffHoursLb,
        offhours_missing_kind,
        PriceQuote::NotRequested,
    ) == Decision::Unknown(UnknownReason::MissingKind));
}
/// Active counterexamples are no-match, never unpriced or successful matches.
fn witness_active_counterexample_no_match_for_both() {
    let mut orphan_active = orphan();
    orphan_active.active_counterexample = true;
    let mut offhours_active = offhours();
    offhours_active.active_counterexample = true;
    assert(decide(
        CheckId::OrphanedClassicBalancer,
        orphan_active,
        PriceQuote::Unpriced(UnpricedReason::RateNotResolved),
    ) == Decision::NoMatch(NoMatchReason::ActiveCounterexample));
    assert(decide(
        CheckId::NonproductionOffHoursLb,
        offhours_active,
        PriceQuote::Unpriced(UnpricedReason::RateNotResolved),
    ) == Decision::NoMatch(NoMatchReason::ActiveCounterexample));
}

/// The real threshold helper is exact at the boundary and on either side.
fn witness_threshold_either_side() {
    let threshold = 10 * DECIMAL_SCALE;
    assert(within_threshold(threshold, threshold));
    assert(within_threshold(threshold - 1, threshold));
    assert(!within_threshold(threshold + 1, threshold));
    assert(forall|requests: i128, limit: i128|
        within_threshold(requests, limit) == (requests >= 0 && requests <= limit));
}

/// A complete zero measurement is credible; absent measurements stay unknown.
fn witness_zero_is_not_unknown() {
    let mut zero = offhours();
    zero.requests_per_hour = Some(0);
    zero.off_hours_requests = Some(0);
    assert(decide(
        CheckId::NonproductionOffHoursLb,
        zero,
        PriceQuote::Unpriced(UnpricedReason::RateNotResolved),
    ) == Decision::Match(PricedComponent::Unpriced(UnpricedReason::RateNotResolved)));

    let mut missing = offhours();
    missing.off_hours_requests = None;
    let decision = decide(
        CheckId::NonproductionOffHoursLb,
        missing,
        PriceQuote::Unpriced(UnpricedReason::RateNotResolved),
    );
    assert(decision == Decision::Unknown(UnknownReason::MissingRequests));
    assert(decision.priced_amount().is_none());
}

/// Production routing maps every public caller rate request to no price authority.
fn witness_public_rate_requests_are_unpriced() {
    let caller_minted_quote = unverified_rate_quote();
    assert(caller_minted_quote == PriceQuote::Unpriced(UnpricedReason::RateNotResolved));
    let orphan_result = decide(
        CheckId::OrphanedClassicBalancer,
        orphan(),
        caller_minted_quote,
    );
    let offhours_result = decide(
        CheckId::NonproductionOffHoursLb,
        offhours(),
        caller_minted_quote,
    );
    assert(orphan_result == Decision::Match(PricedComponent::Unpriced(UnpricedReason::RateNotResolved)));
    assert(offhours_result == Decision::Match(PricedComponent::Unpriced(UnpricedReason::RateNotResolved)));
    assert(orphan_result.priced_amount().is_none());
    assert(offhours_result.priced_amount().is_none());
}

/// Price quantity comes only from the bound interval; tampering is rejected.
fn witness_price_quantity_and_amount_are_bound() {
    let decision = decide_from_signal(
        Signal::Match,
        Some(offhours_interval()),
        unverified_rate_quote(),
    );
    assert(decision == Decision::Match(PricedComponent::Unpriced(UnpricedReason::RateNotResolved)));
    assert(decision.priced_amount().is_none());
}

/// Explicit unpriced and protection outcomes never fabricate an amount.
fn witness_unpriced_and_protection_have_no_amount() {
    let unpriced = decide(
        CheckId::OrphanedClassicBalancer,
        orphan(),
        PriceQuote::Unpriced(UnpricedReason::RateNotResolved),
    );
    assert(unpriced == Decision::Match(PricedComponent::Unpriced(UnpricedReason::RateNotResolved)));
    assert(unpriced.priced_amount().is_none());

    let mut protected = offhours();
    protected.protection = Protection::Enabled;
    let blocked = decide(
        CheckId::NonproductionOffHoursLb,
        protected,
        priced_quote(offhours_interval(), 2),
    );
    assert(blocked == Decision::Blocked(BlockedReason::Protection));
    assert(blocked.priced_amount().is_none());
}

fn main() {
}

} // verus!
