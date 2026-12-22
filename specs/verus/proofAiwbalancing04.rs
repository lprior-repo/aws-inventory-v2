#![feature(proc_macro_hygiene)]
#[path = "../../crates/assessment/src/waste/wbalancing04/decision.rs"]
mod decision;

use decision::*;
use vstd::prelude::*;

verus! {

fn orphan_interval() -> (result: Interval)
    ensures
        result == (Interval {
            start_ms: 1_000i64,
            end_ms: 1_209_601_000i64,
            buckets: 336u32,
            complete: true,
        }),
{
    let start_ms = 1_000i64;
    let lookback_ms = 1_209_600_000i64;
    let buckets = 336u32;
    let complete = true;
    let result = duration_matches(lookback_ms, lookback_ms, buckets, buckets, complete);
    assert(result == duration_matches_spec(lookback_ms, lookback_ms, buckets, buckets, complete));
    assert(result);
    let end_ms = start_ms + lookback_ms;
    assert(end_ms == 1_209_601_000i64);
    Interval { start_ms, end_ms, buckets, complete }
}

fn offhours_interval() -> (result: Interval)
    ensures
        result == (Interval {
            start_ms: 1_000i64,
            end_ms: 2_592_001_000i64,
            buckets: 240u32,
            complete: true,
        }),
{
    let start_ms = 1_000i64;
    let lookback_ms = 2_592_000_000i64;
    let buckets = 240u32;
    let complete = true;
    let result = duration_matches(lookback_ms, lookback_ms, buckets, buckets, complete);
    assert(result == duration_matches_spec(lookback_ms, lookback_ms, buckets, buckets, complete));
    assert(result);
    let end_ms = start_ms + lookback_ms;
    assert(end_ms == 2_592_001_000i64);
    Interval { start_ms, end_ms, buckets, complete }
}

fn orphan() -> (result: Evidence)
    ensures
        result == (Evidence {
            subject_present: true,
            evidence_id_present: true,
            provenance: Some(Provenance::ClassicElbAndCloudWatch),
            kind: Kind::Classic,
            environment: Some(Environment::Nonproduction),
            source: Some(AwsSource::ClassicElbAndCloudWatch),
            interval: Some(
                Interval {
                    start_ms: 1_000i64,
                    end_ms: 1_209_601_000i64,
                    buckets: 336u32,
                    complete: true,
                },
            ),
            requests_per_hour: Some(0i128),
            healthy_targets: Some(0u64),
            dependency_scope: Some(DependencyScope::Complete),
            protection: Protection::None,
            retention: Retention::None,
            off_hours: Some(true),
            off_hours_total_requests_across_hourly_buckets_scaled_1e10: Some(0i128),
            active_counterexample: false,
        }),
{
    Evidence {
        subject_present: true,
        evidence_id_present: true,
        provenance: Some(Provenance::ClassicElbAndCloudWatch),
        kind: Kind::Classic,
        environment: Some(Environment::Nonproduction),
        source: Some(AwsSource::ClassicElbAndCloudWatch),
        interval: Some(
            Interval {
                start_ms: 1_000i64,
                end_ms: 1_209_601_000i64,
                buckets: 336u32,
                complete: true,
            },
        ),
        requests_per_hour: Some(0i128),
        healthy_targets: Some(0u64),
        dependency_scope: Some(DependencyScope::Complete),
        protection: Protection::None,
        retention: Retention::None,
        off_hours: Some(true),
        off_hours_total_requests_across_hourly_buckets_scaled_1e10: Some(0i128),
        active_counterexample: false,
    }
}

fn offhours() -> (result: Evidence)
    ensures
        result == (Evidence {
            subject_present: true,
            evidence_id_present: true,
            provenance: Some(Provenance::LoadBalancerAndCloudWatch),
            kind: Kind::Application,
            environment: Some(Environment::Nonproduction),
            source: Some(AwsSource::AppOrNetworkElbAndCloudWatch),
            interval: Some(
                Interval {
                    start_ms: 1_000i64,
                    end_ms: 2_592_001_000i64,
                    buckets: 240u32,
                    complete: true,
                },
            ),
            requests_per_hour: Some(50_000_000_000i128),
            healthy_targets: Some(2u64),
            dependency_scope: Some(DependencyScope::Complete),
            protection: Protection::None,
            retention: Retention::None,
            off_hours: Some(true),
            off_hours_total_requests_across_hourly_buckets_scaled_1e10: Some(0i128),
            active_counterexample: false,
        }),
{
    Evidence {
        subject_present: true,
        evidence_id_present: true,
        provenance: Some(Provenance::LoadBalancerAndCloudWatch),
        kind: Kind::Application,
        environment: Some(Environment::Nonproduction),
        source: Some(AwsSource::AppOrNetworkElbAndCloudWatch),
        interval: Some(
            Interval {
                start_ms: 1_000i64,
                end_ms: 2_592_001_000i64,
                buckets: 240u32,
                complete: true,
            },
        ),
        requests_per_hour: Some(50_000_000_000i128),
        healthy_targets: Some(2u64),
        dependency_scope: Some(DependencyScope::Complete),
        protection: Protection::None,
        retention: Retention::None,
        off_hours: Some(true),
        off_hours_total_requests_across_hourly_buckets_scaled_1e10: Some(0i128),
        active_counterexample: false,
    }
}

fn witness_caller_rate_is_unpriced_for_both_ids() {
    let orphan_evidence = orphan();
    let orphan_signal = signal(CheckId::OrphanedClassicBalancer, &orphan_evidence);
    assert(orphan_signal == Signal::Match);
    let orphan_quote = unverified_rate_quote();
    let orphan_result = decide(CheckId::OrphanedClassicBalancer, orphan_evidence, orphan_quote);
    assert(orphan_result == Decision::Match(
        PricedComponent::Unpriced(UnpricedReason::RateNotResolved),
    ));
    proof! {
        reveal(decision_spec);
        reveal(signal_spec);
        assert(orphan_result == decision_spec(CheckId::OrphanedClassicBalancer, orphan_evidence, orphan_quote));
    }
    assert(orphan_result == Decision::Match(
        PricedComponent::Unpriced(UnpricedReason::RateNotResolved),
    ));
    let orphan_amount = orphan_result.priced_amount();
    assert(orphan_amount == None);

    let offhours_evidence = offhours();
    let offhours_signal = signal(CheckId::NonproductionOffHoursLb, &offhours_evidence);
    assert(offhours_signal == Signal::Match);
    let offhours_quote = unverified_rate_quote();
    let offhours_result = decide(
        CheckId::NonproductionOffHoursLb,
        offhours_evidence,
        offhours_quote,
    );
    assert(offhours_result == Decision::Match(
        PricedComponent::Unpriced(UnpricedReason::RateNotResolved),
    ));
    proof! {
        reveal(decision_spec);
        reveal(decision_from_signal_spec);
        reveal(signal_spec);
        reveal(signal_measurement_spec);
        reveal(required_signal_spec);
        reveal(policy_spec);
        reveal(common_signal_spec);
        assert(offhours_signal == Signal::Match);
        assert(signal_spec(CheckId::NonproductionOffHoursLb, offhours_evidence) == Signal::Match);
        assert(decision_spec(CheckId::NonproductionOffHoursLb, offhours_evidence, offhours_quote) == Decision::Match(
            PricedComponent::Unpriced(UnpricedReason::RateNotResolved),
        ));
        assert(offhours_result == Decision::Match(
            PricedComponent::Unpriced(UnpricedReason::RateNotResolved),
        ));
        assert(offhours_result == decision_spec(CheckId::NonproductionOffHoursLb, offhours_evidence, offhours_quote));
    }
    let offhours_amount = offhours_result.priced_amount();
    assert(offhours_amount == None);
}

fn witness_authority_resolution_unavailable_for_both_ids() {
    let orphan_evidence = orphan();
    let orphan_quote = unverified_rate_quote();
    let orphan_result = decide(CheckId::OrphanedClassicBalancer, orphan_evidence, orphan_quote);
    let offhours_evidence = offhours();
    let offhours_signal = signal(CheckId::NonproductionOffHoursLb, &offhours_evidence);
    proof! {
        reveal(signal_spec);
        reveal(required_signal_spec);
        reveal(common_signal_spec);
        reveal(signal_measurement_spec);
        reveal(policy_spec);
        reveal(provenance_matches_spec);
        reveal(kind_matches_spec);
        reveal(interval_signal_spec);
        reveal(duration_matches_spec);
        assert(match offhours_evidence.requests_per_hour { Some(_) => true, None => false });
        assert(match offhours_evidence.interval { Some(_) => true, None => false });
        assert(offhours_evidence.off_hours == Some(true));
        assert(match offhours_evidence.off_hours_total_requests_across_hourly_buckets_scaled_1e10 { Some(_) => true, None => false });
        assert(match offhours_evidence.healthy_targets { Some(_) => true, None => false });
        assert(offhours_evidence.dependency_scope == Some(DependencyScope::Complete));
        assert(policy_spec(CheckId::NonproductionOffHoursLb).threshold_requests_per_hour == 10i128 * DECIMAL_SCALE);
        assert(required_signal_spec(CheckId::NonproductionOffHoursLb, offhours_evidence) == Signal::Match);
    }
    assert(offhours_signal == Signal::Match);
    let offhours_quote = unverified_rate_quote();
    let offhours_result = decide(
        CheckId::NonproductionOffHoursLb,
        offhours_evidence,
        offhours_quote,
    );
    assert(offhours_result == Decision::Match(
        PricedComponent::Unpriced(UnpricedReason::RateNotResolved),
    ));
    proof! {
        reveal(decision_spec);
        reveal(decision_from_signal_spec);
        reveal(signal_spec);
        reveal(signal_measurement_spec);
        reveal(required_signal_spec);
        reveal(policy_spec);
        reveal(common_signal_spec);
        assert(offhours_signal == Signal::Match);
        assert(signal_spec(CheckId::NonproductionOffHoursLb, offhours_evidence) == Signal::Match);
        assert(decision_spec(CheckId::NonproductionOffHoursLb, offhours_evidence, offhours_quote) == Decision::Match(
            PricedComponent::Unpriced(UnpricedReason::RateNotResolved),
        ));
        assert(offhours_result == Decision::Match(
            PricedComponent::Unpriced(UnpricedReason::RateNotResolved),
        ));
        assert(offhours_result == decision_spec(CheckId::NonproductionOffHoursLb, offhours_evidence, offhours_quote));
    }
    let orphan_amount = orphan_result.priced_amount();
    let offhours_amount = offhours_result.priced_amount();
    assert(orphan_amount == None);
    assert(offhours_amount == None);
    assert(orphan_result == Decision::Match(
        PricedComponent::Unpriced(UnpricedReason::RateNotResolved),
    ));
    assert(offhours_result == Decision::Match(
        PricedComponent::Unpriced(UnpricedReason::RateNotResolved),
    ));
}

fn witness_missing_interval_unknown_for_both() {
    let mut orphan_missing = orphan();
    orphan_missing.interval = None;
    let mut offhours_missing = offhours();
    offhours_missing.interval = None;
    let orphan_decision = decide(
        CheckId::OrphanedClassicBalancer,
        orphan_missing,
        unverified_rate_quote(),
    );
    let offhours_decision = decide(
        CheckId::NonproductionOffHoursLb,
        offhours_missing,
        unverified_rate_quote(),
    );
    assert(orphan_decision == Decision::Unknown(UnknownReason::MissingInterval));
    assert(offhours_decision == Decision::Unknown(UnknownReason::MissingInterval));
    let orphan_amount = orphan_decision.priced_amount();
    let offhours_amount = offhours_decision.priced_amount();
    assert(orphan_amount == None);
    assert(offhours_amount == None);
}

fn witness_missing_evidence_is_not_no_match() {
    let mut unknown_orphan_source = orphan();
    unknown_orphan_source.source = Some(AwsSource::Unknown);
    let orphan_source_result = decide(
        CheckId::OrphanedClassicBalancer,
        unknown_orphan_source,
        PriceQuote::NotRequested,
    );
    let mut unknown_offhours_source = offhours();
    unknown_offhours_source.source = Some(AwsSource::Unknown);
    let offhours_source_result = decide(
        CheckId::NonproductionOffHoursLb,
        unknown_offhours_source,
        PriceQuote::NotRequested,
    );
    assert(orphan_source_result == Decision::Unknown(UnknownReason::MissingSource));
    assert(offhours_source_result == Decision::Unknown(UnknownReason::MissingSource));

    let mut missing_offhours = offhours();
    missing_offhours.off_hours = None;
    let missing_offhours_result = decide(
        CheckId::NonproductionOffHoursLb,
        missing_offhours,
        PriceQuote::NotRequested,
    );
    assert(missing_offhours_result == Decision::Unknown(UnknownReason::MissingOffHours));
}

fn witness_dependency_provenance_kind_rejected() {
    let mut orphan_missing_scope = orphan();
    orphan_missing_scope.dependency_scope = None;
    let orphan_scope_result = decide(
        CheckId::OrphanedClassicBalancer,
        orphan_missing_scope,
        PriceQuote::NotRequested,
    );
    assert(orphan_scope_result == Decision::Unknown(UnknownReason::MissingDependencyScope));

    let mut offhours_partial_scope = offhours();
    offhours_partial_scope.dependency_scope = Some(DependencyScope::Partial);
    let offhours_scope_result = decide(
        CheckId::NonproductionOffHoursLb,
        offhours_partial_scope,
        PriceQuote::NotRequested,
    );
    assert(offhours_scope_result == Decision::Unknown(UnknownReason::IncompleteDependencyScope));

    let mut orphan_missing_provenance = orphan();
    orphan_missing_provenance.provenance = None;
    let orphan_provenance_result = decide(
        CheckId::OrphanedClassicBalancer,
        orphan_missing_provenance,
        PriceQuote::NotRequested,
    );
    assert(orphan_provenance_result == Decision::Unknown(UnknownReason::MissingProvenance));

    let mut offhours_wrong_provenance = offhours();
    offhours_wrong_provenance.provenance = Some(Provenance::ClassicElbAndCloudWatch);
    let offhours_provenance_result = decide(
        CheckId::NonproductionOffHoursLb,
        offhours_wrong_provenance,
        PriceQuote::NotRequested,
    );
    assert(offhours_provenance_result == Decision::Unknown(UnknownReason::ConflictingEvidence));

    let mut orphan_wrong_kind = orphan();
    orphan_wrong_kind.kind = Kind::Application;
    let orphan_kind_result = decide(
        CheckId::OrphanedClassicBalancer,
        orphan_wrong_kind,
        PriceQuote::NotRequested,
    );
    assert(orphan_kind_result == Decision::NoMatch(NoMatchReason::WrongKind));

    let mut offhours_missing_kind = offhours();
    offhours_missing_kind.kind = Kind::Unknown;
    let offhours_kind_result = decide(
        CheckId::NonproductionOffHoursLb,
        offhours_missing_kind,
        PriceQuote::NotRequested,
    );
    assert(offhours_kind_result == Decision::Unknown(UnknownReason::MissingKind));
}

fn witness_active_counterexample_no_match_for_both() {
    let mut orphan_active = orphan();
    orphan_active.active_counterexample = true;
    let mut offhours_active = offhours();
    offhours_active.active_counterexample = true;
    let orphan_result = decide(
        CheckId::OrphanedClassicBalancer,
        orphan_active,
        PriceQuote::Unpriced(UnpricedReason::RateNotResolved),
    );
    let offhours_result = decide(
        CheckId::NonproductionOffHoursLb,
        offhours_active,
        PriceQuote::Unpriced(UnpricedReason::RateNotResolved),
    );
    assert(orphan_result == Decision::NoMatch(NoMatchReason::ActiveCounterexample));
    assert(offhours_result == Decision::NoMatch(NoMatchReason::ActiveCounterexample));
}

fn witness_threshold_either_side() {
    let threshold: i128 = 100_000_000_000i128;
    let exact = within_threshold(threshold, threshold);
    assert(exact == true);
    let below_requests: i128 = threshold - 1i128;
    let below = within_threshold(below_requests, threshold);
    assert(below == true);
    proof! {
        reveal(within_threshold_spec);
        assert(exact == within_threshold_spec(threshold, threshold));
        assert(below == within_threshold_spec(below_requests, threshold));
    }
    let above_requests: i128 = threshold + 1i128;
    let above = within_threshold(above_requests, threshold);
    assert(above == false);

    let policy_value = policy(CheckId::NonproductionOffHoursLb);
    let production_threshold = policy_value.threshold_requests_per_hour;
    let exact_interval_value = offhours_interval();
    let exact_evidence = Evidence {
        requests_per_hour: Some(production_threshold),
        off_hours_total_requests_across_hourly_buckets_scaled_1e10: Some(
            production_threshold * i128::from(exact_interval_value.buckets),
        ),
        ..offhours()
    };
    let exact_signal = signal(CheckId::NonproductionOffHoursLb, &exact_evidence);
    assert(exact_signal == Signal::Match);

    let below_evidence = Evidence {
        requests_per_hour: Some(production_threshold - 1i128),
        off_hours_total_requests_across_hourly_buckets_scaled_1e10: Some(
            (production_threshold - 1i128) * i128::from(exact_interval_value.buckets),
        ),
        ..offhours()
    };
    let below_signal = signal(CheckId::NonproductionOffHoursLb, &below_evidence);
    assert(below_signal == Signal::Match);

    let mut above_evidence = offhours();
    above_evidence.requests_per_hour = Some(production_threshold + 1i128);
    above_evidence.off_hours_total_requests_across_hourly_buckets_scaled_1e10 = Some(
        24_000_000_024_000i128,
    );
    let above_signal = signal(CheckId::NonproductionOffHoursLb, &above_evidence);
    proof! {
        reveal(signal_spec);
        reveal(required_signal_spec);
        reveal(common_signal_spec);
        reveal(provenance_matches_spec);
        reveal(kind_matches_spec);
        reveal(interval_signal_spec);
        reveal(signal_measurement_spec);
        reveal(policy_spec);
    }
    assert(above_signal == Signal::NoMatch(NoMatchReason::AboveThreshold));
}

fn witness_zero_is_not_unknown() {
    let mut zero = offhours();
    zero.requests_per_hour = Some(0);
    zero.off_hours_total_requests_across_hourly_buckets_scaled_1e10 = Some(0);
    let zero_result = decide(
        CheckId::NonproductionOffHoursLb,
        zero,
        PriceQuote::Unpriced(UnpricedReason::RateNotResolved),
    );
    assert(zero_result == Decision::Match(
        PricedComponent::Unpriced(UnpricedReason::RateNotResolved),
    ));

    let mut missing = offhours();
    missing.off_hours_total_requests_across_hourly_buckets_scaled_1e10 = None;
    let decision = decide(
        CheckId::NonproductionOffHoursLb,
        missing,
        PriceQuote::Unpriced(UnpricedReason::RateNotResolved),
    );
    assert(decision == Decision::Unknown(UnknownReason::MissingRequests));
    let missing_amount = decision.priced_amount();
    assert(missing_amount == None);
}

fn witness_public_rate_requests_are_unpriced() {
    let caller_minted_quote = unverified_rate_quote();
    assert(caller_minted_quote == PriceQuote::Unpriced(UnpricedReason::RateNotResolved));
    let orphan_result = decide(CheckId::OrphanedClassicBalancer, orphan(), caller_minted_quote);
    let offhours_evidence = offhours();
    let offhours_signal = signal(CheckId::NonproductionOffHoursLb, &offhours_evidence);
    assert(offhours_signal == Signal::Match);
    let offhours_result = decide(
        CheckId::NonproductionOffHoursLb,
        offhours_evidence,
        caller_minted_quote,
    );
    assert(offhours_result == Decision::Match(
        PricedComponent::Unpriced(UnpricedReason::RateNotResolved),
    ));
    assert(orphan_result == Decision::Match(
        PricedComponent::Unpriced(UnpricedReason::RateNotResolved),
    ));
    assert(offhours_result == Decision::Match(
        PricedComponent::Unpriced(UnpricedReason::RateNotResolved),
    ));
    let orphan_amount = orphan_result.priced_amount();
    let offhours_amount = offhours_result.priced_amount();
    assert(orphan_amount == None);
    assert(offhours_amount == None);
}

fn witness_price_quantity_and_amount_are_bound() {
    let interval = Some(offhours_interval());
    let decision = decide_from_signal(Signal::Match, interval, unverified_rate_quote());
    assert(decision == Decision::Match(PricedComponent::Unpriced(UnpricedReason::RateNotResolved)));
    let priced_amount = decision.priced_amount();
    assert(priced_amount == None);
}

fn witness_unpriced_and_protection_have_no_amount() {
    let unpriced = decide(
        CheckId::OrphanedClassicBalancer,
        orphan(),
        PriceQuote::Unpriced(UnpricedReason::RateNotResolved),
    );
    assert(unpriced == Decision::Match(PricedComponent::Unpriced(UnpricedReason::RateNotResolved)));
    let unpriced_amount = unpriced.priced_amount();
    assert(unpriced_amount == None);

    let mut protected = offhours();
    protected.protection = Protection::Enabled;
    let blocked = decide(CheckId::NonproductionOffHoursLb, protected, unverified_rate_quote());
    assert(blocked == Decision::Blocked(BlockedReason::Protection));
    let blocked_amount = blocked.priced_amount();
    assert(blocked_amount == None);
}

fn main() {
}

}
