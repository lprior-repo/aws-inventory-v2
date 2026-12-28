#![feature(proc_macro_hygiene)]
#[path = "../../crates/assessment/src/waste/micros.rs"]
mod micros;
#[path = "../../crates/assessment/src/waste/ws301.rs"]
mod ws301;

use vstd::prelude::*;
use ws301::*;

verus! {

const FIVE_GIB: i128 = 5i128 * 1_073_741_824i128;

const FIVE_GIB_PLUS_ONE: i128 = FIVE_GIB + 1i128;

const NEG_FIVE: i128 = -5i128;

const NEG_TEN: i128 = -10i128;

fn abandoned_ev(bytes: i128, age: i128, lookback: i128) -> (result: MultipartEvidence)
    requires
        bytes >= 0,
        age >= 0,
        lookback >= 0,
    ensures
        result.incomplete_part_bytes == bytes,
        result.age_qualified_bytes == Some(
            AgeQualifiedBytes {
                bytes: if age >= lookback {
                    bytes
                } else {
                    0
                },
                aggregate_bytes: bytes,
                lookback_days: lookback,
            },
        ),
        result.standard_storage == Some(true),
        result.has_abort_rule == Some(false),
        result.protection == None,
        result.incomplete_upload_count == Some(1i128),
        result.oldest_incomplete_upload_age_days == Some(age),
{
    let qualified = age_qualified_from_single_upload(bytes, age, bytes, lookback);
    assert(qualified == Some(
        AgeQualifiedBytes {
            bytes: if age >= lookback {
                bytes
            } else {
                0
            },
            aggregate_bytes: bytes,
            lookback_days: lookback,
        },
    ));
    MultipartEvidence {
        incomplete_part_bytes: bytes,
        age_qualified_bytes: qualified,
        standard_storage: Some(true),
        has_abort_rule: Some(false),
        protection: None,
        incomplete_upload_count: Some(1i128),
        oldest_incomplete_upload_age_days: Some(age),
    }
}

fn policy_ev(
    rule: Option<bool>,
    upload_count: Option<i128>,
    oldest_age: Option<i128>,
) -> (result: MultipartEvidence)
    ensures
        result.has_abort_rule == rule,
        result.incomplete_upload_count == upload_count,
        result.oldest_incomplete_upload_age_days == oldest_age,
{
    MultipartEvidence {
        incomplete_part_bytes: 0i128,
        age_qualified_bytes: None,
        standard_storage: Some(true),
        has_abort_rule: rule,
        protection: None,
        incomplete_upload_count: upload_count,
        oldest_incomplete_upload_age_days: oldest_age,
    }
}

fn rates_unavailable() -> (result: MultipartRates)
    ensures
        result.standard_per_gib_month == None,
{
    MultipartRates { standard_per_gib_month: None }
}

fn rates_for_arithmetic_fixture() -> (result: MultipartRates)
    ensures
        result.standard_per_gib_month == Some(23),
{
    MultipartRates { standard_per_gib_month: Some(23) }
}

fn arithmetic_only_witness() {
    let ev = abandoned_ev(FIVE_GIB, 45, 30);
    let rates = rates_for_arithmetic_fixture();
    let result = classify(CheckId::AbandonedMultipartBytes, ev, rates, 30, 100);
    assert(result == Classification::Priced { monthly_savings: 115 });
}

fn good_rate_facts() -> (facts: ResolvedRateFacts)
    ensures
        facts.aws_partition,
        facts.matching_region,
        facts.source_not_future,
        facts.exact_sku,
        facts.exact_dimension,
        facts.standard_storage,
        facts.exact_term,
        facts.usd_currency,
        facts.effective_at_observation,
        facts.gb_month_unit,
        facts.base_tier,
{
    ResolvedRateFacts {
        aws_partition: true,
        matching_region: true,
        source_not_future: true,
        exact_sku: true,
        exact_dimension: true,
        standard_storage: true,
        exact_term: true,
        usd_currency: true,
        effective_at_observation: true,
        gb_month_unit: true,
        base_tier: true,
    }
}

fn witness_every_rate_fact_is_required() {
    let good = good_rate_facts();
    let admitted_result = resolved_rate_admitted(good);
    assert(admitted_result);
    let aws_partition_result = resolved_rate_admitted(
        ResolvedRateFacts { aws_partition: false, ..good },
    );
    assert(!aws_partition_result);
    let matching_region_result = resolved_rate_admitted(
        ResolvedRateFacts { matching_region: false, ..good },
    );
    assert(!matching_region_result);
    let source_not_future_result = resolved_rate_admitted(
        ResolvedRateFacts { source_not_future: false, ..good },
    );
    assert(!source_not_future_result);
    let exact_sku_result = resolved_rate_admitted(ResolvedRateFacts { exact_sku: false, ..good });
    assert(!exact_sku_result);
    let exact_dimension_result = resolved_rate_admitted(
        ResolvedRateFacts { exact_dimension: false, ..good },
    );
    assert(!exact_dimension_result);
    let standard_storage_result = resolved_rate_admitted(
        ResolvedRateFacts { standard_storage: false, ..good },
    );
    assert(!standard_storage_result);
    let exact_term_result = resolved_rate_admitted(ResolvedRateFacts { exact_term: false, ..good });
    assert(!exact_term_result);
    let usd_currency_result = resolved_rate_admitted(
        ResolvedRateFacts { usd_currency: false, ..good },
    );
    assert(!usd_currency_result);
    let effective_at_observation_result = resolved_rate_admitted(
        ResolvedRateFacts { effective_at_observation: false, ..good },
    );
    assert(!effective_at_observation_result);
    let gb_month_unit_result = resolved_rate_admitted(
        ResolvedRateFacts { gb_month_unit: false, ..good },
    );
    assert(!gb_month_unit_result);
    let base_tier_result = resolved_rate_admitted(ResolvedRateFacts { base_tier: false, ..good });
    assert(!base_tier_result);
}

fn witness_price_contract_recovery() {
    let ev = abandoned_ev(FIVE_GIB, 45, 30);
    let admission_result = resolved_rate_admitted(
        ResolvedRateFacts {
            aws_partition: true,
            matching_region: true,
            source_not_future: true,
            exact_sku: true,
            exact_dimension: true,
            standard_storage: true,
            exact_term: true,
            usd_currency: true,
            effective_at_observation: true,
            gb_month_unit: false,
            base_tier: true,
        },
    );
    assert(!admission_result);
    let unavailable = classify(CheckId::AbandonedMultipartBytes, ev, rates_unavailable(), 30, 100);
    assert(unavailable == Classification::NotAssessed(NotAssessedReason::MissingRate));
    let good = good_rate_facts();
    let admitted_result = resolved_rate_admitted(good);
    assert(admitted_result);
    let recovered = classify(
        CheckId::AbandonedMultipartBytes,
        ev,
        rates_for_arithmetic_fixture(),
        30,
        100,
    );
    assert(recovered == Classification::Priced { monthly_savings: 115 });
}

fn witness_price_absent_is_not_assessed() {
    let absent_result = price_absence_reason(false);
    assert(absent_result == NotAssessedReason::MissingPriceContext);
    let present_result = price_absence_reason(true);
    assert(present_result == NotAssessedReason::MissingRate);
    let result = classify(
        CheckId::AbandonedMultipartBytes,
        abandoned_ev(FIVE_GIB, 45, 30),
        rates_unavailable(),
        30,
        100,
    );
    assert(result == Classification::NotAssessed(NotAssessedReason::MissingRate));
}

fn witness_policy_gap_no_billing_claim() {
    let result = classify(
        CheckId::IncompleteMultipartPolicyGap,
        abandoned_ev(FIVE_GIB, 45, 30),
        rates_unavailable(),
        30,
        100,
    );
    assert(result == Classification::PolicyGap);
}

fn witness_policy_gap_unknown_rule_is_not_assessed() {
    let result = classify(
        CheckId::IncompleteMultipartPolicyGap,
        policy_ev(None, Some(1i128), Some(8i128)),
        rates_unavailable(),
        30,
        100,
    );
    assert(result == Classification::NotAssessed(NotAssessedReason::MissingPolicyEvidence));
}

fn witness_policy_gap_requires_upload_older_than_seven_days() {
    let older = classify(
        CheckId::IncompleteMultipartPolicyGap,
        policy_ev(Some(false), Some(1i128), Some(8i128)),
        rates_unavailable(),
        30,
        100,
    );
    assert(older == Classification::PolicyGap);
    let exactly_seven = classify(
        CheckId::IncompleteMultipartPolicyGap,
        policy_ev(Some(false), Some(1i128), Some(7i128)),
        rates_unavailable(),
        30,
        100,
    );
    assert(exactly_seven == Classification::NotEligible);
    let no_upload = classify(
        CheckId::IncompleteMultipartPolicyGap,
        policy_ev(Some(false), Some(0i128), None),
        rates_unavailable(),
        30,
        100,
    );
    assert(no_upload == Classification::NotEligible);
    let missing_age = classify(
        CheckId::IncompleteMultipartPolicyGap,
        policy_ev(Some(false), Some(1i128), None),
        rates_unavailable(),
        30,
        100,
    );
    assert(missing_age == Classification::NotAssessed(NotAssessedReason::MissingAgeEvidence));
    let missing_listing = classify(
        CheckId::IncompleteMultipartPolicyGap,
        policy_ev(Some(false), None, None),
        rates_unavailable(),
        30,
        100,
    );
    assert(missing_listing == Classification::NotAssessed(NotAssessedReason::MissingAgeEvidence));
    let abort_present = classify(
        CheckId::IncompleteMultipartPolicyGap,
        policy_ev(Some(true), Some(1i128), Some(8i128)),
        rates_unavailable(),
        30,
        100,
    );
    assert(abort_present == Classification::NotEligible);
}

fn witness_ids_are_isolated() {
    let absent_rule = classify(
        CheckId::IncompleteMultipartPolicyGap,
        abandoned_ev(0i128, 45, 30),
        rates_unavailable(),
        30,
        100,
    );
    assert(absent_rule == Classification::PolicyGap);
    let unknown_rule = classify(
        CheckId::IncompleteMultipartPolicyGap,
        policy_ev(None, Some(1i128), Some(8i128)),
        rates_unavailable(),
        30,
        100,
    );
    assert(unknown_rule == Classification::NotAssessed(NotAssessedReason::MissingPolicyEvidence));
    let present_rule = classify(
        CheckId::IncompleteMultipartPolicyGap,
        policy_ev(Some(true), Some(1i128), Some(8i128)),
        rates_unavailable(),
        30,
        100,
    );
    assert(present_rule == Classification::NotEligible);
}

fn witness_negative_bytes_invalid_before_zero_no_match() {
    let negative = classify(
        CheckId::AbandonedMultipartBytes,
        MultipartEvidence {
            incomplete_part_bytes: -1,
            age_qualified_bytes: None,
            standard_storage: Some(true),
            has_abort_rule: Some(false),
            protection: None,
            incomplete_upload_count: None,
            oldest_incomplete_upload_age_days: None,
        },
        rates_unavailable(),
        30,
        100,
    );
    assert(negative == Classification::NotAssessed(NotAssessedReason::InvalidQuantity));
    let zero = classify(
        CheckId::AbandonedMultipartBytes,
        abandoned_ev(0i128, 45, 30),
        rates_unavailable(),
        30,
        100,
    );
    assert(zero == Classification::NotEligible);
}

fn witness_missing_age_not_assessed() {
    let ev = MultipartEvidence {
        incomplete_part_bytes: FIVE_GIB,
        age_qualified_bytes: None,
        standard_storage: Some(true),
        has_abort_rule: Some(false),
        protection: None,
        incomplete_upload_count: None,
        oldest_incomplete_upload_age_days: None,
    };
    let result = classify(CheckId::AbandonedMultipartBytes, ev, rates_unavailable(), 30, 100);
    assert(result == Classification::NotAssessed(NotAssessedReason::MissingAgeEvidence));
}

fn witness_missing_rate_not_assessed() {
    let rates = MultipartRates { standard_per_gib_month: None };
    let result = classify(
        CheckId::AbandonedMultipartBytes,
        abandoned_ev(FIVE_GIB, 45, 30),
        rates,
        30,
        100,
    );
    assert(result == Classification::NotAssessed(NotAssessedReason::MissingRate));
}

fn witness_rate_recovery_restores_priced_outcome() {
    let ev = abandoned_ev(FIVE_GIB, 45, 30);
    let unavailable = classify(
        CheckId::AbandonedMultipartBytes,
        ev,
        MultipartRates { standard_per_gib_month: None },
        30,
        100,
    );
    assert(unavailable == Classification::NotAssessed(NotAssessedReason::MissingRate));
    let recovered = classify(
        CheckId::AbandonedMultipartBytes,
        ev,
        rates_for_arithmetic_fixture(),
        30,
        100,
    );
    assert(recovered == Classification::Priced { monthly_savings: 115 });
}

fn witness_future_source_cannot_authorize_a_rate() {
    let future = ResolvedRateFacts { source_not_future: false, ..good_rate_facts() };
    let admitted_result = resolved_rate_admitted(future);
    assert(!admitted_result);
    let authorized_rate_result = authorized_monthly_rate(future, 230_000_000);
    assert(authorized_rate_result == None);
}

fn witness_younger_than_lookback_not_eligible() {
    let result = classify(
        CheckId::AbandonedMultipartBytes,
        abandoned_ev(FIVE_GIB, 29, 30),
        rates_unavailable(),
        30,
        100,
    );
    assert(result == Classification::NotEligible);
}

fn witness_lookback_boundary() {
    let at_lookback = classify(
        CheckId::AbandonedMultipartBytes,
        abandoned_ev(1073741824i128, 30, 30),
        rates_for_arithmetic_fixture(),
        30,
        23,
    );
    assert(at_lookback == Classification::Priced { monthly_savings: 23 });
    let below_lookback = classify(
        CheckId::AbandonedMultipartBytes,
        abandoned_ev(1073741824i128, 29, 30),
        rates_unavailable(),
        30,
        100,
    );
    assert(below_lookback == Classification::NotEligible);
}

fn witness_truncation_never_overstates() {
    let result = classify(
        CheckId::AbandonedMultipartBytes,
        abandoned_ev(FIVE_GIB_PLUS_ONE, 45, 30),
        rates_for_arithmetic_fixture(),
        30,
        100,
    );
    assert(result == Classification::Priced { monthly_savings: 115 });
}

fn witness_threshold_either_side_symbolic() {
    assert(forall|delta: i128, threshold: i128| either_side(delta, threshold));
}

fn witness_checked_multiply_overflow_not_assessed() {
    let rates = MultipartRates { standard_per_gib_month: Some(i128::MAX) };
    let result = classify(
        CheckId::AbandonedMultipartBytes,
        abandoned_ev(FIVE_GIB, 45, 30),
        rates,
        30,
        100,
    );
    assert(result == Classification::NotAssessed(NotAssessedReason::ArithmeticOverflow));
}

fn witness_threshold_boundary() {
    let at_result = threshold_classification(115, 115);
    assert(at_result == Classification::Priced { monthly_savings: 115 });
    let below_result = threshold_classification(114, 115);
    assert(below_result == Classification::BelowThreshold { delta: 114 });
    let above_result = threshold_classification(116, 115);
    assert(above_result == Classification::Priced { monthly_savings: 116 });
}

fn witness_guidance_block_boundary() {
    let protected_result = cleanup_guidance(Some(true));
    assert(protected_result == CleanupGuidance::Blocked);
    let unprotected_result = cleanup_guidance(Some(false));
    assert(unprotected_result == CleanupGuidance::Allowed);
    let unknown_result = cleanup_guidance(None);
    assert(unknown_result == CleanupGuidance::Unknown);
}

fn witness_protection_does_not_alter_classification() {
    let with = MultipartEvidence {
        incomplete_part_bytes: FIVE_GIB,
        age_qualified_bytes: Some(
            AgeQualifiedBytes { bytes: FIVE_GIB, aggregate_bytes: FIVE_GIB, lookback_days: 30 },
        ),
        standard_storage: Some(true),
        has_abort_rule: Some(false),
        protection: Some(true),
        incomplete_upload_count: None,
        oldest_incomplete_upload_age_days: None,
    };
    let bare = MultipartEvidence { protection: None, ..with };
    let protected = classify(
        CheckId::AbandonedMultipartBytes,
        with,
        rates_for_arithmetic_fixture(),
        30,
        100,
    );
    assert(protected == Classification::Priced { monthly_savings: 115 });
    let bare = classify(
        CheckId::AbandonedMultipartBytes,
        bare,
        rates_for_arithmetic_fixture(),
        30,
        100,
    );
    assert(bare == Classification::Priced { monthly_savings: 115 });
}

fn witness_zero_delta_zero_threshold() {
    let zero_result = threshold_classification(0, 0);
    assert(zero_result == Classification::BelowThreshold { delta: 0 });
    let negative_result = threshold_classification(NEG_FIVE, NEG_TEN);
    assert(negative_result == Classification::BelowThreshold { delta: NEG_FIVE });
}

fn main() {
}

}
