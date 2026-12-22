#![feature(proc_macro_hygiene)]

#[path = "../../crates/assessment/src/waste/wml01/decision.rs"]
mod decision;

use decision::{
    CheckId, Classification, EndpointEvidence, RateQuote, classify_spec, either_side, idle_matches,
    oversized_matches, quantities_valid, required_present,
};
use vstd::prelude::*;

verus! {

pub open spec fn witness_idle_evidence(
    subject: [u8; 32],
    instance_type: [u8; 32],
) -> EndpointEvidence {
    EndpointEvidence {
        deployed_digest: Some(subject),
        period: Some(7u64),
        kind: decision::ELIGIBLE_KIND,
        source: Some(decision::SignalSource::InvocationMeter),
        invocations_per_minute: Some(0i128),
        lookback_minutes: Some(decision::MIN_LOOKBACK_MINUTES),
        instance_hours_per_instance: Some(168i128),
        deployed_instances: Some(2u64),
        instance_type_digest: Some(instance_type),
        instance_line_observed: true,
        protection_blocks_cleanup: false,
        dependency_scope: Some(decision::DependencyScope::Complete),
    }
}

pub open spec fn witness_oversized_evidence(
    subject: [u8; 32],
    instance_type: [u8; 32],
) -> EndpointEvidence {
    EndpointEvidence {
        deployed_digest: Some(subject),
        period: Some(7u64),
        kind: decision::ELIGIBLE_KIND,
        source: Some(decision::SignalSource::InvocationMeter),
        invocations_per_minute: Some(5i128),
        lookback_minutes: Some(decision::MIN_LOOKBACK_MINUTES),
        instance_hours_per_instance: Some(168i128),
        deployed_instances: Some(3u64),
        instance_type_digest: Some(instance_type),
        instance_line_observed: true,
        protection_blocks_cleanup: false,
        dependency_scope: Some(decision::DependencyScope::Complete),
    }
}

pub open spec fn witness_rate() -> RateQuote {
    RateQuote { usd_micros_per_instance_hour: Some(1_000i128) }
}

pub open spec fn no_field(e: EndpointEvidence, which: u8) -> EndpointEvidence {
    match which {
        0 => EndpointEvidence { deployed_digest: None, ..e },
        1 => EndpointEvidence { period: None, ..e },
        2 => EndpointEvidence { source: None, ..e },
        3 => EndpointEvidence { invocations_per_minute: None, ..e },
        4 => EndpointEvidence { lookback_minutes: None, ..e },
        5 => EndpointEvidence { instance_hours_per_instance: None, ..e },
        6 => EndpointEvidence { deployed_instances: None, ..e },
        7 => EndpointEvidence { instance_type_digest: None, ..e },
        8 => EndpointEvidence { kind: "", ..e },
        9 => EndpointEvidence { instance_line_observed: false, ..e },
        10 => EndpointEvidence { dependency_scope: None, ..e },
        _ => e,
    }
}

proof fn witness_idle_prices_for_its_own_id(subject: [u8; 32], instance_type: [u8; 32])
    ensures
        classify_spec(
            CheckId::IdleEndpoint,
            witness_idle_evidence(subject, instance_type),
            witness_rate(),
            336_000,
        ) == (Classification::Priced { period_savings_micros: 336_000 }),
{
    let e = witness_idle_evidence(subject, instance_type);
    let rate = witness_rate();
    assert(quantities_valid(e));
    assert(idle_matches(e));
    assert(classify_spec(CheckId::IdleEndpoint, e, rate, 336_000) == (Classification::Priced {
        period_savings_micros: 336_000,
    }));
}

proof fn witness_oversized_prices_for_its_own_id(subject: [u8; 32], instance_type: [u8; 32])
    ensures
        classify_spec(
            CheckId::OversizedInferenceMinimum,
            witness_oversized_evidence(subject, instance_type),
            witness_rate(),
            decision::MIN_OVERSIZED_SAVINGS_MICROS,
        ) == (Classification::Priced { period_savings_micros: 336_000 }),
{
    let e = witness_oversized_evidence(subject, instance_type);
    let rate = witness_rate();
    assert(quantities_valid(e));
    assert(oversized_matches(e));
    assert(classify_spec(CheckId::OversizedInferenceMinimum, e, rate, 336_000) == (
    Classification::Priced { period_savings_micros: 336_000 }));
}

proof fn dependency_scope_is_required_for_both_ids(
    check: CheckId,
    subject: [u8; 32],
    instance_type: [u8; 32],
    rate: RateQuote,
    threshold: i128,
)
    requires
        decision::resolved_rate(rate).is_some(),
    ensures
        classify_spec(
            check,
            EndpointEvidence {
                dependency_scope: None,
                ..witness_idle_evidence(subject, instance_type)
            },
            rate,
            threshold,
        ) == Classification::NotAssessed(decision::NotAssessedReason::MissingDependencyScope),
{
    let e = EndpointEvidence {
        dependency_scope: None,
        ..witness_idle_evidence(subject, instance_type)
    };
    assert(required_present(e) == false);
    assert(classify_spec(check, e, rate, threshold) == Classification::NotAssessed(
        decision::NotAssessedReason::MissingDependencyScope,
    ));
}

proof fn priced_idle_implies_idle_signal(
    check: CheckId,
    e: EndpointEvidence,
    rate: RateQuote,
    threshold: i128,
)
    requires
        match classify_spec(check, e, rate, threshold) {
            Classification::Priced { .. } => true,
            _ => false,
        },
    ensures
        check == CheckId::IdleEndpoint ==> idle_matches(e) && decision::resolved_rate(
            rate,
        ).is_some(),
        check == CheckId::OversizedInferenceMinimum ==> oversized_matches(e)
            && decision::resolved_rate(rate).is_some(),
{
    match check {
        CheckId::IdleEndpoint => {
            if match classify_spec(check, e, rate, threshold) {
                Classification::Priced { .. } => true,
                _ => false,
            } {
                assert(idle_matches(e));
                assert(match rate.usd_micros_per_instance_hour {
                    Some(value) => value >= 0,
                    None => false,
                });
            }
        },
        CheckId::OversizedInferenceMinimum => {
            if match classify_spec(check, e, rate, threshold) {
                Classification::Priced { .. } => true,
                _ => false,
            } {
                assert(oversized_matches(e));
                assert(match rate.usd_micros_per_instance_hour {
                    Some(value) => value >= 0,
                    None => false,
                });
            }
        },
    }
}

proof fn instance_hours_are_bounded_by_lookback(subject: [u8; 32], instance_type: [u8; 32])
    ensures
        !quantities_valid(
            EndpointEvidence {
                instance_hours_per_instance: Some(169i128),
                ..witness_idle_evidence(subject, instance_type)
            },
        ),
        classify_spec(
            CheckId::IdleEndpoint,
            EndpointEvidence {
                instance_hours_per_instance: Some(169i128),
                ..witness_idle_evidence(subject, instance_type)
            },
            witness_rate(),
            336_000,
        ) == Classification::NotAssessed(decision::NotAssessedReason::InvalidQuantity),
{
    let e = EndpointEvidence {
        instance_hours_per_instance: Some(169i128),
        ..witness_idle_evidence(subject, instance_type)
    };
    assert(!quantities_valid(e));
    assert(classify_spec(CheckId::IdleEndpoint, e, witness_rate(), 336_000)
        == Classification::NotAssessed(decision::NotAssessedReason::InvalidQuantity));
}

proof fn missing_required_field_is_never_priced(
    check: CheckId,
    e: EndpointEvidence,
    rate: RateQuote,
    threshold: i128,
    which: u8,
)
    requires
        which <= 10,
        required_present(e),
        quantities_valid(e),
        e.kind@ == decision::ELIGIBLE_KIND@,
        decision::resolved_rate(rate).is_some(),
    ensures
        !required_present(no_field(e, which)) ==> match classify_spec(
            check,
            no_field(e, which),
            rate,
            threshold,
        ) {
            Classification::NotAssessed(_) => true,
            _ => false,
        },
{
    let removed = no_field(e, which);
    if !required_present(removed) {
        assert(match classify_spec(check, removed, rate, threshold) {
            Classification::NotAssessed(_) => true,
            _ => false,
        });
    }
}

proof fn recognized_other_kind_is_not_eligible(
    check: CheckId,
    subject: [u8; 32],
    instance_type: [u8; 32],
    rate: RateQuote,
    threshold: i128,
)
    ensures
        classify_spec(
            check,
            EndpointEvidence { kind: "other", ..witness_idle_evidence(subject, instance_type) },
            rate,
            threshold,
        ) == Classification::NotEligible,
{
    let e = EndpointEvidence { kind: "other", ..witness_idle_evidence(subject, instance_type) };
    assert(classify_spec(check, e, rate, threshold) == Classification::NotEligible);
}

proof fn active_endpoint_never_matches_idle(
    subject: [u8; 32],
    instance_type: [u8; 32],
    rate: RateQuote,
    threshold: i128,
)
    requires
        decision::resolved_rate(rate).is_some(),
    ensures
        classify_spec(
            CheckId::IdleEndpoint,
            EndpointEvidence {
                invocations_per_minute: Some(1i128),
                ..witness_idle_evidence(subject, instance_type)
            },
            rate,
            threshold,
        ) == Classification::NotEligible,
{
    let e = EndpointEvidence {
        invocations_per_minute: Some(1i128),
        ..witness_idle_evidence(subject, instance_type)
    };
    assert(quantities_valid(e));
    assert(!idle_matches(e));
    assert(classify_spec(CheckId::IdleEndpoint, e, rate, threshold) == Classification::NotEligible);
}

proof fn traffic_above_minimum_never_matches_oversized(
    subject: [u8; 32],
    instance_type: [u8; 32],
    rate: RateQuote,
    threshold: i128,
)
    requires
        threshold >= 0,
        decision::resolved_rate(rate).is_some(),
    ensures
        classify_spec(
            CheckId::OversizedInferenceMinimum,
            EndpointEvidence {
                invocations_per_minute: Some(
                    (decision::MAX_OVERSIZED_INVOCATIONS_PER_MINUTE + 1) as i128,
                ),
                ..witness_oversized_evidence(subject, instance_type)
            },
            rate,
            threshold,
        ) == Classification::NotEligible,
{
    let e = EndpointEvidence {
        invocations_per_minute: Some((decision::MAX_OVERSIZED_INVOCATIONS_PER_MINUTE + 1) as i128),
        ..witness_oversized_evidence(subject, instance_type)
    };
    assert(quantities_valid(e));
    assert(!oversized_matches(e));
    assert(classify_spec(CheckId::OversizedInferenceMinimum, e, rate, threshold)
        == Classification::NotEligible);
}

proof fn zero_traffic_cannot_be_double_counted(subject: [u8; 32], instance_type: [u8; 32])
    ensures
        classify_spec(
            CheckId::IdleEndpoint,
            witness_idle_evidence(subject, instance_type),
            RateQuote { usd_micros_per_instance_hour: Some(2_000i128) },
            336_000,
        ) == (Classification::Priced { period_savings_micros: 672_000 }),
        classify_spec(
            CheckId::OversizedInferenceMinimum,
            witness_idle_evidence(subject, instance_type),
            RateQuote { usd_micros_per_instance_hour: Some(2_000i128) },
            336_000,
        ) == Classification::NotEligible,
        classify_spec(
            CheckId::OversizedInferenceMinimum,
            EndpointEvidence {
                invocations_per_minute: Some(5i128),
                ..witness_idle_evidence(subject, instance_type)
            },
            RateQuote { usd_micros_per_instance_hour: Some(2_000i128) },
            336_000,
        ) == (Classification::Priced { period_savings_micros: 336_000 }),
{
    let zero = witness_idle_evidence(subject, instance_type);
    let low = EndpointEvidence { invocations_per_minute: Some(5i128), ..zero };
    let rate = RateQuote { usd_micros_per_instance_hour: Some(2_000i128) };
    assert(quantities_valid(zero));
    assert(quantities_valid(low));
    assert(idle_matches(zero));
    assert(!oversized_matches(zero));
    assert(oversized_matches(low));
    assert(classify_spec(CheckId::IdleEndpoint, zero, rate, 336_000) == (Classification::Priced {
        period_savings_micros: 672_000,
    }));
    assert(classify_spec(CheckId::OversizedInferenceMinimum, zero, rate, 336_000)
        == Classification::NotEligible);
    assert(classify_spec(CheckId::OversizedInferenceMinimum, low, rate, 336_000) == (
    Classification::Priced { period_savings_micros: 336_000 }));
}

proof fn lowered_oversized_threshold_cannot_bypass_floor(subject: [u8; 32], instance_type: [u8; 32])
    ensures
        decision::oversized_policy_threshold(1) == decision::MIN_OVERSIZED_SAVINGS_MICROS,
        classify_spec(
            CheckId::OversizedInferenceMinimum,
            witness_oversized_evidence(subject, instance_type),
            RateQuote { usd_micros_per_instance_hour: Some(999i128) },
            1,
        ) == Classification::BelowThreshold,
{
    let e = witness_oversized_evidence(subject, instance_type);
    let rate = RateQuote { usd_micros_per_instance_hour: Some(999i128) };
    assert(quantities_valid(e));
    assert(oversized_matches(e));
    assert(decision::oversized_policy_threshold(1) == decision::MIN_OVERSIZED_SAVINGS_MICROS);
    assert(classify_spec(CheckId::OversizedInferenceMinimum, e, rate, 1)
        == Classification::BelowThreshold);
}

fn exec_idle_classifier_witness() -> (result: Classification)
    ensures
        result == (Classification::Priced { period_savings_micros: 336_000 }),
{
    let evidence = decision::EndpointEvidence {
        deployed_digest: Some([7;32]),
        period: Some(7u64),
        kind: decision::ELIGIBLE_KIND,
        source: Some(decision::SignalSource::InvocationMeter),
        invocations_per_minute: Some(0i128),
        lookback_minutes: Some(decision::MIN_LOOKBACK_MINUTES),
        instance_hours_per_instance: Some(168i128),
        deployed_instances: Some(2u64),
        instance_type_digest: Some([11;32]),
        instance_line_observed: true,
        protection_blocks_cleanup: false,
        dependency_scope: Some(decision::DependencyScope::Complete),
    };
    let rate = RateQuote { usd_micros_per_instance_hour: Some(1_000i128) };
    let result = decision::classify(CheckId::IdleEndpoint, &evidence, rate, 336_000);
    assert(decision::classify_spec(CheckId::IdleEndpoint, evidence, rate, 336_000) == (
    Classification::Priced { period_savings_micros: 336_000 }));
    assert(result == (Classification::Priced { period_savings_micros: 336_000 }));
    result
}

fn exec_oversized_classifier_witness() -> (result: Classification)
    ensures
        result == (Classification::Priced { period_savings_micros: 336_000 }),
{
    let evidence = decision::EndpointEvidence {
        deployed_digest: Some([7;32]),
        period: Some(7u64),
        kind: decision::ELIGIBLE_KIND,
        source: Some(decision::SignalSource::InvocationMeter),
        invocations_per_minute: Some(5i128),
        lookback_minutes: Some(decision::MIN_LOOKBACK_MINUTES),
        instance_hours_per_instance: Some(168i128),
        deployed_instances: Some(3u64),
        instance_type_digest: Some([11;32]),
        instance_line_observed: true,
        protection_blocks_cleanup: false,
        dependency_scope: Some(decision::DependencyScope::Complete),
    };
    let rate = RateQuote { usd_micros_per_instance_hour: Some(1_000i128) };
    let result = decision::classify(
        CheckId::OversizedInferenceMinimum,
        &evidence,
        rate,
        decision::MIN_OVERSIZED_SAVINGS_MICROS,
    );
    assert(decision::classify_spec(
        CheckId::OversizedInferenceMinimum,
        evidence,
        rate,
        decision::MIN_OVERSIZED_SAVINGS_MICROS,
    ) == (Classification::Priced { period_savings_micros: 336_000 }));
    assert(result == (Classification::Priced { period_savings_micros: 336_000 }));
    result
}

fn exec_zero_traffic_has_only_idle_price() -> (result: (Classification, Classification))
    ensures
        result.0 == (Classification::Priced { period_savings_micros: 672_000 }),
        result.1 == Classification::NotEligible,
{
    let evidence = decision::EndpointEvidence {
        deployed_digest: Some([7;32]),
        period: Some(7u64),
        kind: decision::ELIGIBLE_KIND,
        source: Some(decision::SignalSource::InvocationMeter),
        invocations_per_minute: Some(0i128),
        lookback_minutes: Some(decision::MIN_LOOKBACK_MINUTES),
        instance_hours_per_instance: Some(168i128),
        deployed_instances: Some(2u64),
        instance_type_digest: Some([11;32]),
        instance_line_observed: true,
        protection_blocks_cleanup: false,
        dependency_scope: Some(decision::DependencyScope::Complete),
    };
    let rate = RateQuote { usd_micros_per_instance_hour: Some(2_000i128) };
    let idle = decision::classify(CheckId::IdleEndpoint, &evidence, rate, 336_000);
    let oversized = decision::classify(
        CheckId::OversizedInferenceMinimum,
        &evidence,
        rate,
        336_000,
    );
    assert(idle == (Classification::Priced { period_savings_micros: 672_000 }));
    assert(oversized == Classification::NotEligible);
    (idle, oversized)
}

fn exec_oversized_missing_instance_line() -> (result: Classification)
    ensures
        result == Classification::NotAssessed(decision::NotAssessedReason::MissingInstanceLine),
{
    let evidence = decision::EndpointEvidence {
        deployed_digest: Some([7;32]),
        period: Some(7u64),
        kind: decision::ELIGIBLE_KIND,
        source: Some(decision::SignalSource::InvocationMeter),
        invocations_per_minute: Some(5i128),
        lookback_minutes: Some(decision::MIN_LOOKBACK_MINUTES),
        instance_hours_per_instance: Some(168i128),
        deployed_instances: Some(3u64),
        instance_type_digest: Some([11;32]),
        instance_line_observed: false,
        protection_blocks_cleanup: false,
        dependency_scope: Some(decision::DependencyScope::Complete),
    };
    let result = decision::classify(
        CheckId::OversizedInferenceMinimum,
        &evidence,
        RateQuote { usd_micros_per_instance_hour: Some(1_000i128) },
        decision::MIN_OVERSIZED_SAVINGS_MICROS,
    );
    assert(result == Classification::NotAssessed(decision::NotAssessedReason::MissingInstanceLine));
    result
}

fn exec_oversized_missing_dependency_scope() -> (result: Classification)
    ensures
        result == Classification::NotAssessed(decision::NotAssessedReason::MissingDependencyScope),
{
    let evidence = decision::EndpointEvidence {
        deployed_digest: Some([7;32]),
        period: Some(7u64),
        kind: decision::ELIGIBLE_KIND,
        source: Some(decision::SignalSource::InvocationMeter),
        invocations_per_minute: Some(5i128),
        lookback_minutes: Some(decision::MIN_LOOKBACK_MINUTES),
        instance_hours_per_instance: Some(168i128),
        deployed_instances: Some(3u64),
        instance_type_digest: Some([11;32]),
        instance_line_observed: true,
        protection_blocks_cleanup: false,
        dependency_scope: None,
    };
    let result = decision::classify(
        CheckId::OversizedInferenceMinimum,
        &evidence,
        RateQuote { usd_micros_per_instance_hour: Some(1_000i128) },
        decision::MIN_OVERSIZED_SAVINGS_MICROS,
    );
    assert(result == Classification::NotAssessed(
        decision::NotAssessedReason::MissingDependencyScope,
    ));
    result
}

fn exec_interval_bound_rejects_excess_hours() -> (result: Classification)
    ensures
        result == Classification::NotAssessed(decision::NotAssessedReason::InvalidQuantity),
{
    let result = decision::classify(
        CheckId::IdleEndpoint,
        &decision::EndpointEvidence {
            deployed_digest: Some([7;32]),
            period: Some(7u64),
            kind: decision::ELIGIBLE_KIND,
            source: Some(decision::SignalSource::InvocationMeter),
            invocations_per_minute: Some(0i128),
            lookback_minutes: Some(decision::MIN_LOOKBACK_MINUTES),
            instance_hours_per_instance: Some(169i128),
            deployed_instances: Some(2u64),
            instance_type_digest: Some([11;32]),
            instance_line_observed: true,
            protection_blocks_cleanup: false,
            dependency_scope: Some(decision::DependencyScope::Complete),
        },
        RateQuote { usd_micros_per_instance_hour: Some(1_000i128) },
        336_000,
    );
    assert(result == Classification::NotAssessed(decision::NotAssessedReason::InvalidQuantity));
    result
}

fn exec_priced_product_witness() -> (result: Option<i128>)
    ensures
        result == Some(336_000i128),
{
    let result = decision::priced_delta(168, 2, 1_000);
    assert!(result == Some(336_000i128));
    result
}

fn exec_overflow_product_witness() -> (result: Option<i128>)
    ensures
        result == None,
{
    let result = decision::priced_delta(i128::MAX, 2, 1);
    assert!(result == None);
    result
}

fn exec_lowered_oversized_threshold_is_below_floor() -> (result: Classification)
    ensures
        result == Classification::BelowThreshold,
{
    let result = decision::classify(
        CheckId::OversizedInferenceMinimum,
        &decision::EndpointEvidence {
            deployed_digest: Some([7;32]),
            period: Some(7u64),
            kind: decision::ELIGIBLE_KIND,
            source: Some(decision::SignalSource::InvocationMeter),
            invocations_per_minute: Some(5i128),
            lookback_minutes: Some(decision::MIN_LOOKBACK_MINUTES),
            instance_hours_per_instance: Some(168i128),
            deployed_instances: Some(3u64),
            instance_type_digest: Some([11;32]),
            instance_line_observed: true,
            protection_blocks_cleanup: false,
            dependency_scope: Some(decision::DependencyScope::Complete),
        },
        RateQuote { usd_micros_per_instance_hour: Some(999i128) },
        1,
    );
    assert(result == Classification::BelowThreshold);
    result
}

proof fn threshold_boundary_exact(delta: i128, threshold: i128)
    ensures
        match decision::threshold_class(delta, threshold) {
            Classification::Priced { period_savings_micros } => {
                period_savings_micros == delta && delta > 0 && delta >= threshold
            },
            Classification::BelowThreshold => delta <= 0 || delta < threshold,
            _ => false,
        },
{
    assert(either_side(delta, threshold));
}

proof fn protection_blocks_cleanup_guidance(
    subject: [u8; 32],
    instance_type: [u8; 32],
    rate: RateQuote,
    threshold: i128,
)
    requires
        decision::resolved_rate(rate).is_some(),
    ensures
        classify_spec(
            CheckId::IdleEndpoint,
            EndpointEvidence {
                protection_blocks_cleanup: true,
                ..witness_idle_evidence(subject, instance_type)
            },
            rate,
            threshold,
        ) == Classification::NotEligible,
        classify_spec(
            CheckId::OversizedInferenceMinimum,
            EndpointEvidence {
                protection_blocks_cleanup: true,
                ..witness_oversized_evidence(subject, instance_type)
            },
            rate,
            threshold,
        ) == Classification::NotEligible,
{
    let idle = EndpointEvidence {
        protection_blocks_cleanup: true,
        ..witness_idle_evidence(subject, instance_type)
    };
    let oversized = EndpointEvidence {
        protection_blocks_cleanup: true,
        ..witness_oversized_evidence(subject, instance_type)
    };
    assert(quantities_valid(idle));
    assert(quantities_valid(oversized));
    assert(!idle_matches(idle));
    assert(!oversized_matches(oversized));
    assert(classify_spec(CheckId::IdleEndpoint, idle, rate, threshold)
        == Classification::NotEligible);
    assert(classify_spec(CheckId::OversizedInferenceMinimum, oversized, rate, threshold)
        == Classification::NotEligible);
}

}
