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

    #[cfg_attr(flux, flux::sig(fn(
        check: decision::CheckId,
        evidence: &decision::RdsEvidence,
        rate: &decision::MonthlyRate,
        ceiling: i128,
        threshold: i128,
    ) -> decision::Classification))]
    fn classify_contract(
        check: decision::CheckId,
        evidence: &decision::RdsEvidence,
        rate: &decision::MonthlyRate,
        ceiling: i128,
        threshold: i128,
    ) -> decision::Classification {
        decision::classify(check, *evidence, *rate, ceiling, threshold)
    }
}
