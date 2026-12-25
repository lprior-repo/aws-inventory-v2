#[path = "../../crates/assessment/src/waste/wrds02/decision.rs"]
pub mod decision;

mod contracts {
    use crate::decision;
    use crate::decision::NotAssessedReason;
    const FULL_HOURS: i128 = 1_000_000_000;
    const HOURLY_RATE: i128 = 10_000_000;
    const FULL_PRICED: i128 = 1_000_000;
    const HALF_PRICED: i128 = 500_000;

    // decision::billed_hours_for_pricing: production fn, flux refines the Result
    // discriminant and payload from the scalar params production consumes.
    #[cfg_attr(flux, flux::sig(fn(
        digest_matches: bool,
        has_billed: bool,
        billed_hours_scalar: i128,
    ) -> Result<
        i128[if digest_matches && has_billed && billed_hours_scalar >= 0 {
            billed_hours_scalar
        } else {
            0
        }],
        NotAssessedReason[if !digest_matches {
            2
        } else if !has_billed {
            2
        } else if billed_hours_scalar < 0 {
            4
        } else {
            0
        }]
    >))]
    fn billed_hours_contract(
        digest_matches: bool,
        has_billed: bool,
        billed_hours_scalar: i128,
    ) -> Result<i128, NotAssessedReason> {
        decision::billed_hours_for_pricing(digest_matches, has_billed, billed_hours_scalar)
    }

    #[cfg_attr(flux, flux::sig(fn() -> Result<i128[FULL_HOURS], NotAssessedReason[0]>))]
    fn full_billed_quantity_reaches_pricing_unchanged() -> Result<i128, NotAssessedReason> {
        billed_hours_contract(true, true, FULL_HOURS)
    }

    #[cfg_attr(flux, flux::sig(fn() -> Result<i128[0], NotAssessedReason[4]>))]
    fn negative_billed_quantity_is_rejected_before_pricing() -> Result<i128, NotAssessedReason> {
        billed_hours_contract(true, true, -1)
    }

    #[cfg_attr(flux, flux::sig(fn() -> Result<i128[0], NotAssessedReason[2]>))]
    fn mismatched_billed_identity_is_rejected_before_pricing() -> Result<i128, NotAssessedReason> {
        billed_hours_contract(false, true, FULL_HOURS)
    }

    #[cfg_attr(flux, flux::sig(fn() -> Result<i128[0], NotAssessedReason[2]>))]
    fn missing_billed_quantity_is_rejected_before_pricing() -> Result<i128, NotAssessedReason> {
        billed_hours_contract(true, false, 0)
    }

    // decision::priced_amount_from_hours: production fn called directly; flux proves the
    // concrete product resolves to Some without a payload refinement.
    #[cfg_attr(flux, flux::sig(fn() -> Option<i128>))]
    fn full_quantity_priced_at_production_rate() -> Option<i128> {
        decision::priced_amount_from_hours(FULL_HOURS * HOURLY_RATE)
    }

    #[cfg_attr(flux, flux::sig(fn() -> Option<i128>))]
    fn half_quantity_priced_at_production_rate() -> Option<i128> {
        decision::priced_amount_from_hours((FULL_HOURS / 2) * HOURLY_RATE)
    }

    // decision::monthly_rate_from_scaled_amount: production fn called directly on the
    // priced micros; flux evaluates the exact division.
    #[cfg_attr(flux, flux::sig(fn() -> Option<i128[FULL_PRICED / 10_000]>))]
    fn full_quantity_chain_resolves_production_monthly_rate() -> Option<i128> {
        decision::monthly_rate_from_scaled_amount(FULL_PRICED)
    }

    #[cfg_attr(flux, flux::sig(fn() -> Option<i128[HALF_PRICED / 10_000]>))]
    fn half_quantity_chain_resolves_production_monthly_rate() -> Option<i128> {
        decision::monthly_rate_from_scaled_amount(HALF_PRICED)
    }

    // decision::threshold_classification: production fn, flux refines the classification.
    #[cfg_attr(flux, flux::sig(fn(savings: i128[@s], threshold: i128[@t]) -> decision::Classification[if s > 0 && s >= t { 0 } else { 1 }, s]))]
    fn threshold_contract(savings: i128, threshold: i128) -> decision::Classification {
        decision::threshold_classification(savings, threshold)
    }

    #[cfg_attr(flux, flux::sig(fn() -> decision::Classification[0, FULL_PRICED]))]
    fn full_quantity_classifies_priced_at_production_rate() -> decision::Classification {
        threshold_contract(FULL_PRICED, 100)
    }

    #[cfg_attr(flux, flux::sig(fn() -> decision::Classification[0, HALF_PRICED]))]
    fn half_quantity_classifies_priced_at_production_rate() -> decision::Classification {
        threshold_contract(HALF_PRICED, 100)
    }

    #[cfg_attr(flux, flux::sig(fn() -> decision::Classification[0, 100]))]
    fn exact_threshold_is_priced() -> decision::Classification {
        threshold_contract(100, 100)
    }

    #[cfg_attr(flux, flux::sig(fn() -> decision::Classification[1, 99]))]
    fn one_below_threshold_is_unpriced() -> decision::Classification {
        threshold_contract(99, 100)
    }

    #[cfg_attr(flux, flux::sig(fn() -> decision::Classification[1, 0]))]
    fn zero_is_not_a_savings_claim() -> decision::Classification {
        threshold_contract(0, 0)
    }

    #[cfg_attr(flux, flux::sig(fn() -> decision::Classification[1, -1]))]
    fn negative_delta_is_not_a_savings_claim() -> decision::Classification {
        threshold_contract(-1, -1)
    }
}
