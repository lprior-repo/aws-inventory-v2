#![feature(proc_macro_hygiene)]
#[path = "../../crates/assessment/src/waste/wbalancing02.rs"]
mod wbalancing02;

use vstd::prelude::*;
use wbalancing02::*;

verus! {

fn observation(
    kind: BalancerKind,
    signal: Signal,
    provenance: Provenance,
    value: Option<u64>,
    interval: Option<Interval>,
    scope: Scope,
    protection: Protection,
    retention: Retention,
) -> (result: Observation)
    ensures
        result == (Observation {
            kind: kind,
            signal: signal,
            source: AwsSource::CloudWatch,
            unit: Unit::Count,
            value: value,
            interval: interval,
            observed_at_ms: 605_800_000,
            scope: scope,
            provenance,
            completeness: Completeness::Complete,
            conflicts: 0,
            protection: protection,
            retention: retention,
        }),
{
    Observation {
        kind,
        signal,
        source: AwsSource::CloudWatch,
        unit: Unit::Count,
        value,
        interval,
        observed_at_ms: 605_800_000,
        scope,
        provenance,
        completeness: Completeness::Complete,
        conflicts: 0,
        protection,
        retention,
    }
}

fn complete_interval() -> (result: Option<Interval>)
    ensures
        result == Some(Interval { start_ms: 1_000_000, end_ms: 605_800_000 }),
{
    Some(Interval { start_ms: 1_000_000, end_ms: 605_800_000 })
}

fn proven_price() -> (result: PriceEvidence)
    ensures
        result == (PriceEvidence {
            component: Some(Component::LoadBalancer),
            hours_scaled: Some(1_680_000_000_000),
            amount_micros: Some(4_200_000),
            amount_precise: true,
            currency_usd: true,
            unpriced: false,
        }),
{
    PriceEvidence {
        component: Some(Component::LoadBalancer),
        hours_scaled: Some(1_680_000_000_000),
        amount_micros: Some(4_200_000),
        amount_precise: true,
        currency_usd: true,
        unpriced: false,
    }
}

pub open spec fn no_savings(result: Classification) -> bool {
    match result {
        Classification::Matched(finding) => match finding.amount {
            Amount::Priced { .. } => false,
            Amount::NotAssessed(_) => true,
        },
        _ => true,
    }
}

pub open spec fn valid_active(observed: Observation) -> bool {
    observed.source == AwsSource::CloudWatch && observed.unit == Unit::Count && observed.provenance
        == (match observed.signal {
        Signal::Requests => Provenance::VerifiedRequests,
        Signal::NewFlows => Provenance::VerifiedNewFlows,
        Signal::Other => Provenance::Unverified,
    }) && observed.scope == Scope::Known && observed.completeness == Completeness::Complete
        && observed.conflicts == 0 && observed.protection == Protection::None && observed.retention
        == Retention::None && (match observed.value {
        Some(value) => value != 0,
        None => false,
    }) && (match observed.interval {
        Some(interval) => observed.observed_at_ms == interval.end_ms && interval.end_ms
            > interval.start_ms && (interval.end_ms as int) - (interval.start_ms as int)
            == LOOKBACK_MS as int,
        None => false,
    })
}

fn witness_zero_requests_priced_and_isolated() {
    let result = classify(
        CheckId::ZeroRequests,
        observation(
            BalancerKind::Application,
            Signal::Requests,
            Provenance::VerifiedRequests,
            Some(0),
            complete_interval(),
            Scope::Known,
            Protection::None,
            Retention::None,
        ),
        proven_price(),
    );
    let isolated = classify(
        CheckId::ZeroConnections,
        observation(
            BalancerKind::Application,
            Signal::Requests,
            Provenance::VerifiedRequests,
            Some(0),
            complete_interval(),
            Scope::Known,
            Protection::None,
            Retention::None,
        ),
        proven_price(),
    );
    proof! {
        reveal(classify_spec);
        reveal(policy_spec);
        reveal(interval_spec);
        reveal(price_spec);
    }
    assert!(match result {
        Classification::Matched(MatchedFinding {
            component: Component::LoadBalancer,
            amount: Amount::Priced { usd_micros: 4_200_000 },
        }) => true,
        _ => false,
    });
    assert!(match isolated {
        Classification::NotMatched => true,
        _ => false,
    });
}

fn witness_zero_connections_priced_and_isolated() {
    let result = classify(
        CheckId::ZeroConnections,
        observation(
            BalancerKind::Network,
            Signal::NewFlows,
            Provenance::VerifiedNewFlows,
            Some(0),
            complete_interval(),
            Scope::Known,
            Protection::None,
            Retention::None,
        ),
        proven_price(),
    );
    let isolated = classify(
        CheckId::ZeroRequests,
        observation(
            BalancerKind::Network,
            Signal::NewFlows,
            Provenance::VerifiedNewFlows,
            Some(0),
            complete_interval(),
            Scope::Known,
            Protection::None,
            Retention::None,
        ),
        proven_price(),
    );
    proof! {
        reveal(classify_spec);
        reveal(policy_spec);
        reveal(interval_spec);
        reveal(price_spec);
    }
    assert!(match result {
        Classification::Matched(MatchedFinding {
            component: Component::LoadBalancer,
            amount: Amount::Priced { usd_micros: 4_200_000 },
        }) => true,
        _ => false,
    });
    assert!(match isolated {
        Classification::NotMatched => true,
        _ => false,
    });
}

fn witness_required_evidence_removal_has_no_savings() {
    let missing_requests_value = classify(
        CheckId::ZeroRequests,
        observation(
            BalancerKind::Application,
            Signal::Requests,
            Provenance::VerifiedRequests,
            None,
            complete_interval(),
            Scope::Known,
            Protection::None,
            Retention::None,
        ),
        proven_price(),
    );
    let missing_connections_value = classify(
        CheckId::ZeroConnections,
        observation(
            BalancerKind::Network,
            Signal::NewFlows,
            Provenance::VerifiedNewFlows,
            None,
            complete_interval(),
            Scope::Known,
            Protection::None,
            Retention::None,
        ),
        proven_price(),
    );
    let missing_requests_interval = classify(
        CheckId::ZeroRequests,
        observation(
            BalancerKind::Application,
            Signal::Requests,
            Provenance::VerifiedRequests,
            Some(0),
            None,
            Scope::Known,
            Protection::None,
            Retention::None,
        ),
        proven_price(),
    );
    let missing_connections_interval = classify(
        CheckId::ZeroConnections,
        observation(
            BalancerKind::Network,
            Signal::NewFlows,
            Provenance::VerifiedNewFlows,
            Some(0),
            None,
            Scope::Known,
            Protection::None,
            Retention::None,
        ),
        proven_price(),
    );
    let missing_requests_scope = classify(
        CheckId::ZeroRequests,
        observation(
            BalancerKind::Application,
            Signal::Requests,
            Provenance::VerifiedRequests,
            Some(0),
            complete_interval(),
            Scope::Unknown,
            Protection::None,
            Retention::None,
        ),
        proven_price(),
    );
    let missing_connections_scope = classify(
        CheckId::ZeroConnections,
        observation(
            BalancerKind::Network,
            Signal::NewFlows,
            Provenance::VerifiedNewFlows,
            Some(0),
            complete_interval(),
            Scope::Unknown,
            Protection::None,
            Retention::None,
        ),
        proven_price(),
    );
    assert!(matches!(missing_requests_value, Classification::Unknown(UnknownReason::MissingValue)));
    assert!(matches!(missing_connections_value, Classification::Unknown(UnknownReason::MissingValue)));
    assert!(matches!(missing_requests_interval, Classification::Unknown(UnknownReason::MissingInterval)));
    assert!(matches!(missing_connections_interval, Classification::Unknown(UnknownReason::MissingInterval)));
    assert!(matches!(missing_requests_scope, Classification::Unknown(UnknownReason::UnknownScope)));
    assert!(matches!(missing_connections_scope, Classification::Unknown(UnknownReason::UnknownScope)));
    proof! {
        reveal(no_savings);
        assert(no_savings(missing_requests_value));
        assert(no_savings(missing_connections_value));
        assert(no_savings(missing_requests_interval));
        assert(no_savings(missing_connections_interval));
        assert(no_savings(missing_requests_scope));
        assert(no_savings(missing_connections_scope));
    }
}

fn witness_active_counterexample_has_no_match_or_savings() {
    let active_requests = classify(
        CheckId::ZeroRequests,
        observation(
            BalancerKind::Application,
            Signal::Requests,
            Provenance::VerifiedRequests,
            Some(1),
            complete_interval(),
            Scope::Known,
            Protection::None,
            Retention::None,
        ),
        proven_price(),
    );
    let active_connections = classify(
        CheckId::ZeroConnections,
        observation(
            BalancerKind::Network,
            Signal::NewFlows,
            Provenance::VerifiedNewFlows,
            Some(1),
            complete_interval(),
            Scope::Known,
            Protection::None,
            Retention::None,
        ),
        proven_price(),
    );
    assert!(matches!(active_requests, Classification::NotMatched));
    assert!(matches!(active_connections, Classification::NotMatched));
    proof! {
        reveal(no_savings);
        assert(no_savings(active_requests));
        assert(no_savings(active_connections));
    }
}

fn witness_missing_price_is_not_assessed() {
    let price = PriceEvidence {
        component: Some(Component::LoadBalancer),
        hours_scaled: Some(1_680_000_000_000),
        amount_micros: None,
        amount_precise: true,
        currency_usd: true,
        unpriced: false,
    };
    let requests_result = classify(
        CheckId::ZeroRequests,
        observation(
            BalancerKind::Application,
            Signal::Requests,
            Provenance::VerifiedRequests,
            Some(0),
            complete_interval(),
            Scope::Known,
            Protection::None,
            Retention::None,
        ),
        price,
    );
    let connections_result = classify(
        CheckId::ZeroConnections,
        observation(
            BalancerKind::Network,
            Signal::NewFlows,
            Provenance::VerifiedNewFlows,
            Some(0),
            complete_interval(),
            Scope::Known,
            Protection::None,
            Retention::None,
        ),
        price,
    );
    assert!(matches!(requests_result, Classification::Matched(MatchedFinding {
        component: Component::LoadBalancer,
        amount: Amount::NotAssessed(PriceReason::MissingAmount),
    })));
    assert!(matches!(connections_result, Classification::Matched(MatchedFinding {
        component: Component::LoadBalancer,
        amount: Amount::NotAssessed(PriceReason::MissingAmount),
    })));
    proof! {
        reveal(no_savings);
        assert(no_savings(requests_result));
        assert(no_savings(connections_result));
    }
}

fn witness_protection_and_retention_exclude_cleanup() {
    let protected = classify(
        CheckId::ZeroRequests,
        observation(
            BalancerKind::Application,
            Signal::Requests,
            Provenance::VerifiedRequests,
            Some(0),
            complete_interval(),
            Scope::Known,
            Protection::Protected,
            Retention::None,
        ),
        proven_price(),
    );
    let retained = classify(
        CheckId::ZeroConnections,
        observation(
            BalancerKind::Network,
            Signal::NewFlows,
            Provenance::VerifiedNewFlows,
            Some(0),
            complete_interval(),
            Scope::Known,
            Protection::None,
            Retention::Required,
        ),
        proven_price(),
    );
    assert!(matches!(protected, Classification::Excluded(Exclusion::Protection)));
    assert!(matches!(retained, Classification::Excluded(Exclusion::Retention)));
    proof! {
        reveal(no_savings);
        assert(no_savings(protected));
        assert(no_savings(retained));
    }
}

fn missing_value_never_has_savings(
    id: CheckId,
    observed: Observation,
    price: PriceEvidence,
) -> (result: Classification)
    requires
        observed.value.is_none(),
    ensures
        no_savings(result),
{
    let result = classify(id, observed, price);
    proof! {
        reveal(no_savings);
        assert(no_savings(result));
    }
    result
}

fn protected_or_retained_never_has_savings(
    id: CheckId,
    observed: Observation,
    price: PriceEvidence,
) -> (result: Classification)
    requires
        observed.protection == Protection::Protected || observed.retention == Retention::Required,
    ensures
        no_savings(result),
{
    let result = classify(id, observed, price);
    proof! {
        reveal(no_savings);
        assert(no_savings(result));
    }
    result
}

fn active_requests_never_match(observed: Observation, price: PriceEvidence) -> (result:
    Classification)
    requires
        observed.kind == BalancerKind::Application,
        observed.signal == Signal::Requests,
        valid_active(observed),
    ensures
        result == Classification::NotMatched,
{
    let result = classify(CheckId::ZeroRequests, observed, price);
    assert!(matches!(result, Classification::NotMatched));
    result
}

fn active_connections_never_match(observed: Observation, price: PriceEvidence) -> (result:
    Classification)
    requires
        observed.kind == BalancerKind::Network,
        observed.signal == Signal::NewFlows,
        observed.provenance == Provenance::VerifiedNewFlows,
        valid_active(observed),
    ensures
        result == Classification::NotMatched,
{
    let result = classify(CheckId::ZeroConnections, observed, price);
    assert!(matches!(result, Classification::NotMatched));
    result
}

fn main() {
}

}
