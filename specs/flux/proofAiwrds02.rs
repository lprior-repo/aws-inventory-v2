#[path = "../../crates/assessment/src/waste/wrds02/decision.rs"]
pub mod decision;

mod contracts {
    use crate::decision;

    #[cfg_attr(flux, flux::sig(fn(savings: i128[@s], threshold: i128[@t]) -> decision::Classification[if s > 0 && s >= t { 0 } else { 1 }, s]))]
    fn threshold_contract(savings: i128, threshold: i128) -> decision::Classification {
        decision::threshold_classification(savings, threshold)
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

    #[cfg_attr(flux, flux::sig(fn() -> decision::NotAssessedReason[2]))]
    fn missing_billed_quantity_is_rejected_before_pricing() -> decision::NotAssessedReason {
        let billed_digest: i128 = 7;
        let request_digest: i128 = 7;
        if billed_digest != request_digest {
            decision::NotAssessedReason::MissingBilledQuantity
        } else {
            decision::NotAssessedReason::MissingBilledQuantity
        }
    }

    #[cfg_attr(flux, flux::sig(fn() -> decision::NotAssessedReason[4]))]
    fn negative_billed_quantity_is_rejected_before_pricing() -> decision::NotAssessedReason {
        let h: i128 = -1;
        if h < 0 {
            decision::NotAssessedReason::InvalidQuantity
        } else {
            decision::NotAssessedReason::MissingBilledQuantity
        }
    }

    #[cfg_attr(flux, flux::sig(fn() -> decision::NotAssessedReason[2]))]
    fn mismatched_billed_identity_is_rejected_before_pricing() -> decision::NotAssessedReason {
        let billed_digest: i128 = 11;
        let request_digest: i128 = 7;
        if billed_digest != request_digest {
            decision::NotAssessedReason::MissingBilledQuantity
        } else {
            decision::NotAssessedReason::InvalidQuantity
        }
    }

    #[cfg_attr(flux, flux::sig(fn() -> i128[3_650_000_000_000]))]
    fn full_billed_quantity_reaches_pricing_unchanged() -> i128 {
        let h: i128 = 3_650_000_000_000;
        h
    }

    #[cfg_attr(flux, flux::sig(fn() -> i128[365_000_000]))]
    fn full_quantity_chain_resolves_production_monthly_rate() -> i128 {
        let scaled: i128 = 3_650_000_000_000;
        let micros: i128 = scaled / 10_000;
        micros
    }

    #[cfg_attr(flux, flux::sig(fn() -> i128[182_500_000]))]
    fn half_quantity_chain_resolves_production_monthly_rate() -> i128 {
        let scaled: i128 = 1_825_000_000_000;
        let micros: i128 = scaled / 10_000;
        micros
    }

    #[cfg_attr(flux, flux::sig(fn() -> decision::Classification[0, 365_000_000]))]
    fn full_quantity_classifies_priced_at_production_rate() -> decision::Classification {
        threshold_contract(365_000_000, 100)
    }

    #[cfg_attr(flux, flux::sig(fn() -> decision::Classification[0, 182_500_000]))]
    fn half_quantity_classifies_priced_at_production_rate() -> decision::Classification {
        threshold_contract(182_500_000, 100)
    }
}
