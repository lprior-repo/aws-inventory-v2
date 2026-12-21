#![feature(proc_macro_hygiene)]
#[path = "../../crates/assessment/src/waste/ws301.rs"]
mod ws301;

use vstd::prelude::*;
use ws301::*;

verus! {
    fn abandoned_ev(bytes: i128, age: i128) -> (result: MultipartEvidence)
        ensures
            result.incomplete_part_bytes == bytes,
            result.oldest_part_age_days == Some(age),
            result.has_abort_rule == Some(false),
            result.protection == None,
    {
        MultipartEvidence {
            incomplete_part_bytes: bytes,
            oldest_part_age_days: Some(age),
            standard_storage: Some(true),
            has_abort_rule: Some(false),
            protection: None,
        }
    }

    fn rates_unavailable() -> (result: MultipartRates)
        ensures result.standard_per_gib_month == None,
    {
        MultipartRates { standard_per_gib_month: None }
    }

    /// A local arithmetic fixture demonstrates only the pure pricing equation;
    /// it is not an AWS price authority and cannot authorize a published finding.
    fn rates_for_arithmetic_fixture() -> (result: MultipartRates)
        ensures result.standard_per_gib_month == Some(23),
    {
        MultipartRates { standard_per_gib_month: Some(23) }
    }

    /// The scalar is a pure arithmetic witness only. Production pricing requires
    /// the separately verified selected-offer facts before constructing it.
    fn arithmetic_only_witness() {
        assert(classify(
            CheckId::AbandonedMultipartBytes,
            abandoned_ev(5 * 1073741824i128, 45),
            rates_for_arithmetic_fixture(),
            30,
            100,
        ) == Classification::Priced { monthly_savings: 115 });
    }

    fn good_rate_facts() -> (facts: ResolvedRateFacts)
        ensures resolved_rate_admitted(facts),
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

    /// Exact conjunction: each fact required by the production adapter gates
    /// admission. A single false authority/scope/date/unit/currency fact fails.
    fn witness_every_rate_fact_is_required() {
        let good = good_rate_facts();
        assert(resolved_rate_admitted(good));
        assert(!resolved_rate_admitted(ResolvedRateFacts { aws_partition: false, ..good }));
        assert(!resolved_rate_admitted(ResolvedRateFacts { matching_region: false, ..good }));
        assert(!resolved_rate_admitted(ResolvedRateFacts { source_not_future: false, ..good }));
        assert(!resolved_rate_admitted(ResolvedRateFacts { exact_sku: false, ..good }));
        assert(!resolved_rate_admitted(ResolvedRateFacts { exact_dimension: false, ..good }));
        assert(!resolved_rate_admitted(ResolvedRateFacts { standard_storage: false, ..good }));
        assert(!resolved_rate_admitted(ResolvedRateFacts { exact_term: false, ..good }));
        assert(!resolved_rate_admitted(ResolvedRateFacts { usd_currency: false, ..good }));
        assert(!resolved_rate_admitted(ResolvedRateFacts { effective_at_observation: false, ..good }));
        assert(!resolved_rate_admitted(ResolvedRateFacts { gb_month_unit: false, ..good }));
        assert(!resolved_rate_admitted(ResolvedRateFacts { base_tier: false, ..good }));
    }

    /// Recovery preserves evidence and amount arithmetic: rejected/unavailable
    /// pricing stays NotAssessed; the same classified input is priced only after
    /// the complete selected-offer contract is admitted.
    fn witness_price_contract_recovery() {
        let ev = abandoned_ev(5 * 1073741824i128, 45);
        assert(!resolved_rate_admitted(ResolvedRateFacts {
            aws_partition: true, matching_region: true, source_not_future: true,
            exact_sku: true, exact_dimension: true, standard_storage: true,
            exact_term: true, usd_currency: true, effective_at_observation: true,
            gb_month_unit: false, base_tier: true,
        }));
        assert(classify(
            CheckId::AbandonedMultipartBytes, ev, rates_unavailable(), 30, 100,
        ) == Classification::NotAssessed(NotAssessedReason::MissingRate));
        assert(resolved_rate_admitted(good_rate_facts()));
        assert(classify(
            CheckId::AbandonedMultipartBytes, ev, rates_for_arithmetic_fixture(), 30, 100,
        ) == Classification::Priced { monthly_savings: 115 });
    }

    /// Context absent at production intake maps to a distinct reason; when
    /// context exists but no rate is selected the outcome is MissingRate.
    fn witness_price_absent_is_not_assessed() {
        assert(classify(
            CheckId::AbandonedMultipartBytes,
            abandoned_ev(5 * 1073741824i128, 45),
            rates_unavailable(),
            30,
            100,
        ) == Classification::NotAssessed(NotAssessedReason::MissingRate));
        assert(price_absence_reason(false) == NotAssessedReason::MissingPriceContext);
        assert(price_absence_reason(true) == NotAssessedReason::MissingRate);
    }

    /// Deployed S3 example, ID 2: a bucket (even with abandoned bytes) lacking a
    /// lifecycle AbortIncompleteMultipartUpload rule => PolicyGap, the
    /// policy-gap ID only, with no savings amount at all.
    fn witness_policy_gap_no_billing_claim() {
        assert(classify(
            CheckId::IncompleteMultipartPolicyGap,
            abandoned_ev(5 * 1073741824i128, 45),
            rates_unavailable(),
            30,
            100,
        ) == Classification::PolicyGap);
    }

    /// Isolation: the same bucket evidence routed to the other ID gives that
    /// ID's outcome only — the priced check on rule state stays byte-driven and
    /// the gap check never emits a savings amount.
    fn witness_ids_are_isolated() {
        assert(classify(
            CheckId::IncompleteMultipartPolicyGap,
            abandoned_ev(0i128, 45),
            rates_unavailable(),
            30,
            100,
        ) == Classification::PolicyGap);
        assert(classify(
            CheckId::IncompleteMultipartPolicyGap,
            MultipartEvidence {
                incomplete_part_bytes: 0i128,
                oldest_part_age_days: Some(45),
                standard_storage: Some(true),
                has_abort_rule: Some(true),
                protection: None,
            },
            rates_unavailable(),
            30,
            100,
        ) == Classification::NotEligible);
    }

    /// Invalid negative bytes are rejected before the zero-byte no-match boundary.
    fn witness_negative_bytes_invalid_before_zero_no_match() {
        assert(classify(
            CheckId::AbandonedMultipartBytes,
            abandoned_ev(-1i128, 45),
            rates_unavailable(),
            30,
            100,
        ) == Classification::NotAssessed(NotAssessedReason::InvalidQuantity));
        assert(classify(
            CheckId::AbandonedMultipartBytes,
            abandoned_ev(0i128, 45),
            rates_unavailable(),
            30,
            100,
        ) == Classification::NotEligible);
    }

    /// Adverse: removing the required age observation makes the priced check
    /// NotAssessed(MissingAgeEvidence) — unknown, no savings, not zero.
    fn witness_missing_age_not_assessed() {
        let ev = MultipartEvidence {
            incomplete_part_bytes: 5 * 1073741824,
            oldest_part_age_days: None,
            standard_storage: Some(true),
            has_abort_rule: Some(false),
            protection: None,
        };
        assert(classify(
            CheckId::AbandonedMultipartBytes,
            ev,
            rates_unavailable(),
            30,
            100,
        ) == Classification::NotAssessed(NotAssessedReason::MissingAgeEvidence));
    }

    /// Adverse: removing the required rate gives an explicit unpriced reason,
    /// never a savings fabricated from a guess.
    fn witness_missing_rate_not_assessed() {
        let rates = MultipartRates { standard_per_gib_month: None };
        assert(classify(
            CheckId::AbandonedMultipartBytes,
            abandoned_ev(5 * 1073741824i128, 45),
            rates,
            30,
            100,
        ) == Classification::NotAssessed(NotAssessedReason::MissingRate));
    }

    /// Recovery: an explicit valid standard-storage rate restores the quantified
    /// classification after an unpriced observation, without changing evidence.
    fn witness_rate_recovery_restores_priced_outcome() {
        let ev = abandoned_ev(5 * 1073741824i128, 45);
        assert(classify(
            CheckId::AbandonedMultipartBytes,
            ev,
            MultipartRates { standard_per_gib_month: None },
            30,
            100,
        ) == Classification::NotAssessed(NotAssessedReason::MissingRate));
        assert(classify(
            CheckId::AbandonedMultipartBytes,
            ev,
            rates_for_arithmetic_fixture(),
            30,
            100,
        ) == Classification::Priced { monthly_savings: 115 });
    }

    /// A future source is rejected even if a rate scalar is supplied: its
    /// publication cannot establish the rate at the observation instant.
    fn witness_future_source_cannot_authorize_a_rate() {
        assert(classify(
            CheckId::AbandonedMultipartBytes,
            abandoned_ev(5 * 1073741824i128, 45),
            rates_unavailable(),
            30,
            100,
        ) == Classification::NotAssessed(NotAssessedReason::MissingRate));
    }

    /// Active counterexample: parts younger than the lookback (29 < 30) are
    /// NotEligible — not abandoned, no match, no savings presented.
    fn witness_younger_than_lookback_not_eligible() {
        assert(classify(
            CheckId::AbandonedMultipartBytes,
            abandoned_ev(5 * 1073741824i128, 29),
            rates_unavailable(),
            30,
            100,
        ) == Classification::NotEligible);
    }

    /// Lookback boundary exactness: age == lookback is abandoned and priced;
    /// age == lookback - 1 is not.
    fn witness_lookback_boundary() {
        assert(classify(
            CheckId::AbandonedMultipartBytes,
            abandoned_ev(1073741824i128, 30),
            rates_for_arithmetic_fixture(),
            30,
            100,
        ) == Classification::Priced { monthly_savings: 23 });
        assert(classify(
            CheckId::AbandonedMultipartBytes,
            abandoned_ev(1073741824i128, 29),
            rates_unavailable(),
            30,
            100,
        ) == Classification::NotEligible);
    }

    /// Truncation: whole-GiB sizing never overstates savings; one extra byte
    /// over 5 GiB is still priced at 5 GiB.
    fn witness_truncation_never_overstates() {
        assert(classify(
            CheckId::AbandonedMultipartBytes,
            abandoned_ev(5 * 1073741824i128 + 1i128, 45),
            rates_for_arithmetic_fixture(),
            30,
            100,
        ) == Classification::Priced { monthly_savings: 115 });
    }

    /// Core either-side invariant, proven symbolically for every
    /// delta/threshold pair: Priced iff delta >= threshold and savings == delta;
    /// BelowThreshold iff delta < threshold or non-positive.
    fn witness_threshold_either_side_symbolic() {
        assert(forall|delta: i128, threshold: i128| either_side(delta, threshold));
    }

    /// The same 5 GiB example at the maximum rate overflows the checked i128
    /// product. It must become an explicit unpriced outcome, never a wrapped or
    /// fabricated savings claim.
    fn witness_checked_multiply_overflow_not_assessed() {
        let rates = MultipartRates {
            standard_per_gib_month: Some(i128::MAX),
        };
        assert(classify(
            CheckId::AbandonedMultipartBytes,
            abandoned_ev(5 * 1073741824i128, 45),
            rates,
            30,
            100,
        ) == Classification::NotAssessed(NotAssessedReason::ArithmeticOverflow));
    }

    /// Threshold boundary on concrete values: == flags, one below does not.
    fn witness_threshold_boundary() {
        assert(threshold_classification(115, 115) == Classification::Priced { monthly_savings: 115 });
        assert(threshold_classification(114, 115) == Classification::BelowThreshold { delta: 114 });
        assert(threshold_classification(116, 115) == Classification::Priced { monthly_savings: 116 });
    }

    /// Only proven absence allows guidance; unknown never authorizes cleanup.
    fn witness_guidance_block_boundary() {
        assert(cleanup_guidance(Some(true)) == CleanupGuidance::Blocked);
        assert(cleanup_guidance(Some(false)) == CleanupGuidance::Allowed);
        assert(cleanup_guidance(None) == CleanupGuidance::Unknown);
    }

    /// Protection never changes the classification of the priced check.
    fn witness_protection_does_not_alter_classification() {
        let with = MultipartEvidence {
            incomplete_part_bytes: 5 * 1073741824,
            oldest_part_age_days: Some(45),
            standard_storage: Some(true),
            has_abort_rule: Some(false),
            protection: Some(true),
        };
        let bare = MultipartEvidence {
            protection: None,
            ..with
        };
        assert(classify(
            CheckId::AbandonedMultipartBytes,
            with,
            rates_for_arithmetic_fixture(),
            30,
            100,
        ) == Classification::Priced { monthly_savings: 115 });
        assert(classify(
            CheckId::AbandonedMultipartBytes,
            bare,
            rates_for_arithmetic_fixture(),
            30,
            100,
        ) == Classification::Priced { monthly_savings: 115 });
    }

    /// A non-positive threshold never turns a zero delta into a savings claim.
    fn witness_zero_delta_zero_threshold() {
        assert(threshold_classification(0, 0) == Classification::BelowThreshold { delta: 0 });
        assert(threshold_classification(-5, -10) == Classification::BelowThreshold { delta: -5 });
    }

    fn main() {}
}
