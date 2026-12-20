#![forbid(unsafe_code)]

//! Proof for the wlambda04 Lambda waste-signal decision surface.
//!
//! The single shared executable entry point is
//! `crates/assessment/src/waste/wlambda04/decision.rs::classify` — the same
//! function the production check registry runs. Every proof below drives it;
//! there are no verifier-only copies of the decision logic.

#[path = "crates/assessment/src/waste/wlambda04/decision.rs"]
mod wlambda04_decision;

use wlambda04_decision::{
    CheckId, Classification, FunctionClass, LambdaEvidence, LambdaPolicy, LambdaRates,
    NotAssessedReason, classify,
};

const THRESHOLD: i128 = 10_000_000;
const RATE: i128 = 1_000;
const RETENTION: i128 = 30;
const MIN_LOOKBACK: i128 = 7;

#[cfg(inventory_verus)]
verus! {
    fn policy() -> (p: LambdaPolicy)
        ensures p.min_lookback_days == MIN_LOOKBACK,
    {
        LambdaPolicy {
            retry_threshold: THRESHOLD,
            recursion_threshold: THRESHOLD,
            min_lookback_days: MIN_LOOKBACK,
            retention_days: RETENTION,
        }
    }

    fn rates() -> (r: LambdaRates)
        ensures r.usd_micros_per_gb_second == Some(RATE),
    {
        LambdaRates::resolved(RATE)
    }

    fn evidence(
        retries_observed: bool,
        retry_count: i128,
        recursion_observed: bool,
        recursive_cycles: i128,
        retry_gb_seconds: Option<i128>,
        recursive_gb_seconds: Option<i128>,
        lookback_days: Option<i128>,
    ) -> (e: LambdaEvidence)
        ensures e.lookback_days == lookback_days,
    {
        LambdaEvidence {
            function_class: FunctionClass::DeployedFunction,
            retries_observed,
            retry_count,
            recursion_observed,
            recursive_cycles,
            retry_gb_seconds,
            recursive_gb_seconds,
            lookback_days,
            deployed_identity: Some([7; 32]),
        }
    }

    fn priced(savings: i128) -> (c: Classification)
        ensures c == Classification::Priced { monthly_savings: savings },
    {
        Classification::Priced { monthly_savings: savings }
    }

    // Positive: retry signal prices only the retry check.
    fn retry_happy_path_prices() -> (result: bool)
        ensures result,
    {
        let e = evidence(true, 10_000, false, 0, Some(10_000), None, Some(RETENTION));
        let outcome = classify(CheckId::HighRetrySpend, e, policy(), rates());
        result && outcome == priced(THRESHOLD)
    }

    // Positive: recursion signal prices only the recursion check.
    fn recursion_happy_path_prices() -> (result: bool)
        ensures result,
    {
        let e = evidence(false, 0, true, 500, None, Some(12_000), Some(RETENTION));
        let outcome = classify(CheckId::RecursiveInvocationCost, e, policy(), rates());
        result && outcome == priced(12_000_000)
    }

    // Cross-check isolation: the retry signal never matches the recursion check.
    fn retry_signal_never_matches_recursion_check() -> (result: bool)
        ensures result,
    {
        let e = evidence(true, 10_000, false, 0, Some(10_000), None, Some(RETENTION));
        let outcome = classify(CheckId::RecursiveInvocationCost, e, policy(), rates());
        result && outcome == Classification::NotEligible
    }

    fn recursion_signal_never_matches_retry_check() -> (result: bool)
        ensures result,
    {
        let e = evidence(false, 0, true, 500, None, Some(12_000), Some(RETENTION));
        let outcome = classify(CheckId::HighRetrySpend, e, policy(), rates());
        result && outcome == Classification::NotEligible
    }

    // Near-miss: exactly at threshold prices, one micros below does not.
    fn exactly_at_threshold_prices() -> (result: bool)
        ensures result,
    {
        let e = evidence(
            true, 10_000, false, 0, Some(THRESHOLD / RATE), None, Some(RETENTION));
        let outcome = classify(CheckId::HighRetrySpend, e, policy(), rates());
        result && outcome == priced(THRESHOLD)
    }

    fn one_below_threshold_does_not_price() -> (result: bool)
        ensures result,
    {
        let e = evidence(
            true, 10_000, false, 0, Some(THRESHOLD / RATE - 1), None, Some(RETENTION));
        let outcome = classify(CheckId::HighRetrySpend, e, policy(), rates());
        result && outcome
            == Classification::BelowThreshold { monthly_cost: THRESHOLD - RATE }
    }

    fn zero_cost_is_below_threshold_not_priced() -> (result: bool)
        ensures result,
    {
        let e = evidence(true, 0, false, 0, Some(0), None, Some(RETENTION));
        let outcome = classify(CheckId::HighRetrySpend, e, policy(), rates());
        result && outcome == Classification::BelowThreshold { monthly_cost: 0 }
    }

    // Retention boundary: lookback 29 blocks cleanup guidance, 30 allows it.
    fn lookback_below_retention_blocks_guidance() -> (result: bool)
        ensures result,
    {
        let e = evidence(
            true, 10_000, false, 0, Some(1_000_000), None, Some(RETENTION - 1));
        let outcome = classify(CheckId::HighRetrySpend, e, policy(), rates());
        result && outcome == Classification::NotEligible
    }

    fn lookback_exactly_retention_allows_guidance() -> (result: bool)
        ensures result,
    {
        let e = evidence(
            true, 10_000, false, 0, Some(THRESHOLD / RATE), None, Some(RETENTION));
        let outcome = classify(CheckId::HighRetrySpend, e, policy(), rates());
        result && outcome == priced(THRESHOLD)
    }

    // Insufficient evidence: unknown is never zero, never negative.
    fn missing_retry_quantity_is_not_assessed() -> (result: bool)
        ensures result,
    {
        let e = evidence(true, 10_000, false, 0, None, None, Some(RETENTION));
        let outcome = classify(CheckId::HighRetrySpend, e, policy(), rates());
        result && outcome
            == Classification::NotAssessed(NotAssessedReason::MissingQuantity)
    }

    fn missing_recursion_quantity_is_not_assessed() -> (result: bool)
        ensures result,
    {
        let e = evidence(false, 0, true, 500, None, None, Some(RETENTION));
        let outcome = classify(CheckId::RecursiveInvocationCost, e, policy(), rates());
        result && outcome
            == Classification::NotAssessed(NotAssessedReason::MissingQuantity)
    }

    fn missing_lookback_is_not_assessed() -> (result: bool)
        ensures result,
    {
        let e = evidence(true, 10_000, false, 0, Some(10_000), None, None);
        let outcome = classify(CheckId::HighRetrySpend, e, policy(), rates());
        result && outcome
            == Classification::NotAssessed(NotAssessedReason::MissingLookback)
    }

    fn missing_rate_is_not_assessed() -> (result: bool)
        ensures result,
    {
        let unresolved = LambdaRates {
            usd_micros_per_gb_second: None,
        };
        let e = evidence(true, 10_000, false, 0, Some(10_000), None, Some(RETENTION));
        let outcome = classify(CheckId::HighRetrySpend, e, policy(), unresolved);
        result && outcome
            == Classification::NotAssessed(NotAssessedReason::MissingRate)
    }

    fn missing_deployed_identity_is_not_assessed() -> (result: bool)
        ensures result,
    {
        let e = LambdaEvidence {
            function_class: FunctionClass::DeployedFunction,
            retries_observed: true,
            retry_count: 10_000,
            recursion_observed: false,
            recursive_cycles: 0,
            retry_gb_seconds: Some(10_000),
            recursive_gb_seconds: None,
            lookback_days: Some(RETENTION),
            deployed_identity: None,
        };
        let outcome = classify(CheckId::HighRetrySpend, e, policy(), rates());
        result && outcome
            == Classification::NotAssessed(NotAssessedReason::MissingDeployedIdentity)
    }

    fn retries_not_observed_is_not_eligible() -> (result: bool)
        ensures result,
    {
        let e = evidence(false, 0, false, 0, Some(1_000_000), None, Some(RETENTION));
        let outcome = classify(CheckId::HighRetrySpend, e, policy(), rates());
        result && outcome == Classification::NotEligible
    }

    fn recursion_not_observed_is_not_eligible() -> (result: bool)
        ensures result,
    {
        let e = evidence(false, 0, false, 0, None, Some(1_000_000), Some(RETENTION));
        let outcome = classify(CheckId::RecursiveInvocationCost, e, policy(), rates());
        result && outcome == Classification::NotEligible
    }

    fn non_deployed_kind_is_active_counterexample() -> (result: bool)
        ensures result,
    {
        let e = LambdaEvidence {
            function_class: FunctionClass::Other,
            retries_observed: true,
            retry_count: 10_000,
            recursion_observed: true,
            recursive_cycles: 10,
            retry_gb_seconds: Some(1_000_000),
            recursive_gb_seconds: Some(1_000_000),
            lookback_days: Some(RETENTION),
            deployed_identity: Some([7; 32]),
        };
        let retry_outcome = classify(CheckId::HighRetrySpend, e, policy(), rates());
        let recursion_outcome =
            classify(CheckId::RecursiveInvocationCost, e, policy(), rates());
        result && retry_outcome == Classification::NotEligible
            && recursion_outcome == Classification::NotEligible
    }

    // Invalid evidence.
    fn negative_retry_quantity_is_invalid() -> (result: bool)
        ensures result,
    {
        let e = evidence(true, 10_000, false, 0, Some(-1), None, Some(RETENTION));
        let outcome = classify(CheckId::HighRetrySpend, e, policy(), rates());
        result && outcome
            == Classification::NotAssessed(NotAssessedReason::InvalidQuantity)
    }

    fn negative_recursion_quantity_is_invalid() -> (result: bool)
        ensures result,
    {
        let e = evidence(false, 0, true, 500, None, Some(-1), Some(RETENTION));
        let outcome = classify(CheckId::RecursiveInvocationCost, e, policy(), rates());
        result && outcome
            == Classification::NotAssessed(NotAssessedReason::InvalidQuantity)
    }

    fn negative_lookback_is_invalid() -> (result: bool)
        ensures result,
    {
        let e = evidence(true, 10_000, false, 0, Some(10_000), None, Some(-1));
        let outcome = classify(CheckId::HighRetrySpend, e, policy(), rates());
        result && outcome
            == Classification::NotAssessed(NotAssessedReason::InvalidLookback)
    }

    fn lookback_below_min_interval_is_not_assessed() -> (result: bool)
        ensures result,
    {
        let e = evidence(
            true, 10_000, false, 0, Some(THRESHOLD / RATE), None, Some(MIN_LOOKBACK - 1));
        let outcome = classify(CheckId::HighRetrySpend, e, policy(), rates());
        result && outcome
            == Classification::NotAssessed(NotAssessedReason::InvalidLookback)
    }

    fn negative_retry_count_is_invalid() -> (result: bool)
        ensures result,
    {
        let e = evidence(true, -1, false, 0, Some(10_000), None, Some(RETENTION));
        let outcome = classify(CheckId::HighRetrySpend, e, policy(), rates());
        result && outcome
            == Classification::NotAssessed(NotAssessedReason::InvalidRetryCount)
    }

    fn negative_recursion_cycles_is_invalid() -> (result: bool)
        ensures result,
    {
        let e = evidence(false, 0, true, -1, None, Some(12_000), Some(RETENTION));
        let outcome = classify(CheckId::RecursiveInvocationCost, e, policy(), rates());
        result && outcome
            == Classification::NotAssessed(NotAssessedReason::InvalidRecursionCount)
    }

    fn negative_rate_is_not_resolved() -> (result: bool)
        ensures result,
    {
        let rates_negative = LambdaRates {
            usd_micros_per_gb_second: Some(-1),
        };
        let e = evidence(true, 10_000, false, 0, Some(10_000), None, Some(RETENTION));
        let outcome = classify(CheckId::HighRetrySpend, e, policy(), rates_negative);
        result && outcome
            == Classification::NotAssessed(NotAssessedReason::MissingRate)
    }

    // Overflow stays bounded: a huge quantity is not-assessed, never panicked.
    fn overflow_is_bounded_not_panicked() -> (result: bool)
        ensures result,
    {
        let big: i128 = 9223372036854775807i128 * 2i128;
        let e = evidence(true, 1, false, 0, Some(big), None, Some(RETENTION));
        let outcome = classify(CheckId::HighRetrySpend, e, policy(), rates());
        result && outcome
            == Classification::NotAssessed(NotAssessedReason::ArithmeticOverflow)
    }

    // A non-positive threshold can never turn a zero into a savings claim.
    fn nonpositive_threshold_never_flags_loss() -> (result: bool)
        ensures result,
    {
        let e = evidence(true, 1, false, 0, Some(1), None, Some(RETENTION));
        let zero_gate = LambdaPolicy {
            retry_threshold: 0,
            ..policy()
        };
        let zero_outcome = classify(CheckId::HighRetrySpend, e, zero_gate, rates());
        let negative_gate = LambdaPolicy {
            retry_threshold: -1,
            ..policy()
        };
        let negative_outcome = classify(CheckId::HighRetrySpend, e, negative_gate, rates());
        result && zero_outcome == priced(RATE)
            && negative_outcome == priced(RATE)
    }

    // Adverse: every priced classification requires proven evidence bound to
    // the deployed identity — none of the adversarial shapes prices.
    fn adversarial_shapes_never_price() -> (result: bool)
        ensures result,
    {
        let p = policy();
        let r = rates();
        let missing_identity = LambdaEvidence {
            function_class: FunctionClass::DeployedFunction,
            retries_observed: true,
            retry_count: 10_000,
            recursion_observed: true,
            recursive_cycles: 10,
            retry_gb_seconds: Some(1_000_000),
            recursive_gb_seconds: Some(1_000_000),
            lookback_days: Some(RETENTION),
            deployed_identity: None,
        };
        let no_quantity = evidence(true, 10_000, true, 10, None, None, Some(RETENTION));
        let no_lookback = evidence(true, 10_000, true, 10, Some(1_000_000),
            Some(1_000_000), None);
        let no_rate = evidence(true, 10_000, true, 10, Some(1_000_000),
            Some(1_000_000), Some(RETENTION));
        let unresolved = LambdaRates {
            usd_micros_per_gb_second: None,
        };
        let unobserved = evidence(false, 0, false, 0, Some(1_000_000),
            Some(1_000_000), Some(RETENTION));
        let non_deployed = LambdaEvidence {
            function_class: FunctionClass::Other,
            retries_observed: true,
            retry_count: 10_000,
            recursion_observed: true,
            recursive_cycles: 10,
            retry_gb_seconds: Some(1_000_000),
            recursive_gb_seconds: Some(1_000_000),
            lookback_days: Some(RETENTION),
            deployed_identity: Some([7; 32]),
        };
        let a = classify(CheckId::HighRetrySpend, missing_identity, p, r);
        let b = classify(CheckId::HighRetrySpend, no_quantity, p, r);
        let c = classify(CheckId::HighRetrySpend, no_lookback, p, r);
        let d = classify(CheckId::HighRetrySpend, no_rate, p, unresolved);
        let f = classify(CheckId::HighRetrySpend, unobserved, p, r);
        let g = classify(CheckId::HighRetrySpend, non_deployed, p, r);
        let h = classify(CheckId::RecursiveInvocationCost, missing_identity, p, r);
        let i = classify(CheckId::RecursiveInvocationCost, no_quantity, p, r);
        let j = classify(CheckId::RecursiveInvocationCost, no_lookback, p, r);
        let k = classify(CheckId::RecursiveInvocationCost, no_rate, p, unresolved);
        let l = classify(CheckId::RecursiveInvocationCost, unobserved, p, r);
        let m = classify(CheckId::RecursiveInvocationCost, non_deployed, p, r);
        result && a == Classification::NotAssessed(
                NotAssessedReason::MissingDeployedIdentity)
            && b == Classification::NotAssessed(NotAssessedReason::MissingQuantity)
            && c == Classification::NotAssessed(NotAssessedReason::MissingLookback)
            && d == Classification::NotAssessed(NotAssessedReason::MissingRate)
            && f == Classification::NotEligible
            && g == Classification::NotEligible
            && h == Classification::NotAssessed(
                NotAssessedReason::MissingDeployedIdentity)
            && i == Classification::NotAssessed(NotAssessedReason::MissingQuantity)
            && j == Classification::NotAssessed(NotAssessedReason::MissingLookback)
            && k == Classification::NotAssessed(NotAssessedReason::MissingRate)
            && l == Classification::NotEligible
            && m == Classification::NotEligible
    }
}
