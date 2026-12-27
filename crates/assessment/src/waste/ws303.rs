#![cfg_attr(inventory_verus, feature(proc_macro_hygiene))]

#[cfg(inventory_verus)]
use vstd::prelude::*;

#[path = "ws303/flux_core.rs"]
mod ws303_arithmetic;

#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CheckId {
    S3VersionAccumulation,
    S3ColdStandardObjects,
}

#[cfg(not(inventory_verus))]
impl CheckId {
    pub const fn as_str(&self) -> &'static str {
        match self {
            CheckId::S3VersionAccumulation => "s3.unbounded_version_accumulation",
            CheckId::S3ColdStandardObjects => "s3.cold_standard_objects",
        }
    }
}

#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Versioning {
    Enabled,
    Suspended,
    Disabled,
    Unknown,
}

#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct BucketEvidence {
    pub versioning: Versioning,
    pub monthly_growth_basis_points: Option<[i128; 3]>,
    pub noncurrent_version_bytes_gib: Option<i128>,
    pub standard_object_bytes_gib: Option<i128>,
    pub days_since_last_access: Option<i128>,
    pub lookback_coverage_days: Option<i128>,
    pub has_noncurrent_expiration_rule: Option<bool>,
    pub has_cold_transition_rule: Option<bool>,
    pub retention_protection: Option<bool>,
}

#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Rates {
    pub noncurrent_per_gib_month: Option<i128>,
    pub standard_per_gib_month: Option<i128>,
    pub cold_per_gib_month: Option<i128>,
    authoritative_s3_scope: bool,
}

#[cfg(not(inventory_verus))]
impl Rates {
    pub const fn unresolved() -> Self {
        let result = Self {
            noncurrent_per_gib_month: None,
            standard_per_gib_month: None,
            cold_per_gib_month: None,
            authoritative_s3_scope: false,
        };
        #[cfg(inventory_verus)]
        proof! {
            assert(noncurrent_rate_spec(result) == None) by { reveal(noncurrent_rate_spec); }
            assert(standard_rate_spec(result) == None) by { reveal(standard_rate_spec); }
            assert(cold_rate_spec(result) == None) by { reveal(cold_rate_spec); }
            assert(!rates_are_authoritative(result)) by { reveal(rates_are_authoritative); }
        }
        result
    }
}

#[cfg(inventory_verus)]
#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    noncurrent_rate_spec(result).is_none(),
    standard_rate_spec(result).is_none(),
    cold_rate_spec(result).is_none(),
    !rates_are_authoritative(result),
))]
pub fn unresolved_rates() -> Rates {
    Rates {
        noncurrent_per_gib_month: None,
        standard_per_gib_month: None,
        cold_per_gib_month: None,
        authoritative_s3_scope: false,
    }
}

#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum NotAssessedReason {
    InvalidQuantity,
    InvalidRate,
    MissingVersioningState,
    MissingSignal,
    MissingQuantity,
    MissingRate,
    ArithmeticOverflow,
    RetentionProtected,
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(flux, flux::refined_by(kind: int))]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Classification {
    #[cfg_attr(flux, flux::variant((i128) -> Classification[0]))]
    Priced { monthly_savings: i128 },
    #[cfg_attr(flux, flux::variant((i128) -> Classification[1]))]
    BelowThreshold { signal: i128 },
    #[cfg_attr(flux, flux::variant((NotAssessedReason) -> Classification[2]))]
    NotAssessed(NotAssessedReason),
    #[cfg_attr(flux, flux::variant(Classification[3]))]
    NotEligible,
}
#[cfg(inventory_verus)]
verus! {
    pub open spec fn opt_nonneg(value: Option<i128>) -> bool {
        match value {
            Some(v) => v >= 0,
            None => true,
        }
    }

    pub open spec fn monthly_growth_signal_spec(evidence: BucketEvidence) -> Option<i128> {
        match evidence.monthly_growth_basis_points {
            None => None,
            Some(months) => {
                let month_1 = months[0];
                let month_2 = months[1];
                let month_3 = months[2];
                Some(if month_1 <= month_2 && month_1 <= month_3 {
                    month_1
                } else if month_2 <= month_3 {
                    month_2
                } else {
                    month_3
                })
            }
        }
    }

    pub open spec fn option_negative_spec(value: Option<i128>) -> bool {
        match value {
            Some(v) => v < 0,
            None => false,
        }
    }

    pub open spec fn quantities_valid(evidence: BucketEvidence) -> bool {
        opt_nonneg(evidence.noncurrent_version_bytes_gib)
            && opt_nonneg(evidence.standard_object_bytes_gib)
            && opt_nonneg(evidence.days_since_last_access)
            && opt_nonneg(evidence.lookback_coverage_days)
    }

    pub closed spec fn evidence_quantities_valid(evidence: BucketEvidence) -> bool {
        quantities_valid(evidence)
    }

    pub closed spec fn noncurrent_rate_spec(rates: Rates) -> Option<i128> {
        rates.noncurrent_per_gib_month
    }

    pub closed spec fn standard_rate_spec(rates: Rates) -> Option<i128> {
        rates.standard_per_gib_month
    }

    pub closed spec fn cold_rate_spec(rates: Rates) -> Option<i128> {
        rates.cold_per_gib_month
    }

    pub open spec fn rates_valid(rates: Rates) -> bool {
        !option_negative_spec(noncurrent_rate_spec(rates))
            && !option_negative_spec(standard_rate_spec(rates))
            && !option_negative_spec(cold_rate_spec(rates))
    }

    pub closed spec fn rates_are_authoritative(rates: Rates) -> bool {
        rates.authoritative_s3_scope
    }

    pub closed spec fn classification_rates_valid(rates: Rates) -> bool {
        rates_are_authoritative(rates) && rates_valid(rates)
    }
    pub open spec fn rates_validation_spec(rates: Rates) -> Result<(), NotAssessedReason> {
        if !rates_are_authoritative(rates) {
            Err(NotAssessedReason::MissingRate)
        } else if rates_valid(rates) {
            Ok(())
        } else {
            Err(NotAssessedReason::InvalidRate)
        }
    }

    pub open spec fn fits_i128(value: int) -> bool {
        i128::MIN as int <= value && value <= i128::MAX as int
    }

    pub open spec fn version_savings(
        bytes_gib: i128,
        rate: i128,
    ) -> Result<i128, NotAssessedReason> {
        let savings = bytes_gib as int * rate as int;
        if fits_i128(savings) {
            Ok(savings as i128)
        } else {
            Err(NotAssessedReason::ArithmeticOverflow)
        }
    }

    pub open spec fn cold_savings(
        bytes_gib: i128,
        standard_rate: i128,
        cold_rate: i128,
    ) -> Result<i128, NotAssessedReason> {
        let standard_cost = bytes_gib as int * standard_rate as int;
        let cold_cost = bytes_gib as int * cold_rate as int;
        let delta = standard_cost - cold_cost;
        if fits_i128(standard_cost) && fits_i128(cold_cost) && fits_i128(delta) {
            Ok(delta as i128)
        } else {
            Err(NotAssessedReason::ArithmeticOverflow)
        }
    }

    pub open spec fn threshold_classification_spec(delta: i128, threshold: i128) -> Classification {
        if delta > 0 && delta >= threshold {
            Classification::Priced { monthly_savings: delta }
        } else {
            Classification::BelowThreshold { signal: delta }
        }
    }

    pub open spec fn version_signal_flagged_spec(
        evidence: BucketEvidence,
        count_threshold: i128,
    ) -> Result<Option<i128>, NotAssessedReason> {
        match monthly_growth_signal_spec(evidence) {
            None => Err(NotAssessedReason::MissingSignal),
            Some(growth) if growth <= count_threshold => Ok(None),
            Some(growth) => Ok(Some(growth)),
        }
    }

    pub open spec fn price_version_accumulation_spec(
        evidence: BucketEvidence,
        rates: Rates,
        savings_threshold: i128,
    ) -> Result<Classification, NotAssessedReason> {
        match (evidence.noncurrent_version_bytes_gib, noncurrent_rate_spec(rates)) {
            (None, _) => Err(NotAssessedReason::MissingQuantity),
            (Some(_), None) => Err(NotAssessedReason::MissingRate),
            (Some(bytes), Some(rate)) => {
                match version_savings(bytes, rate) {
                    Ok(savings) => Ok(threshold_classification_spec(savings, savings_threshold)),
                    Err(reason) => Err(reason),
                }
            }
        }
    }

    pub open spec fn classify_version_accumulation_spec(
        evidence: BucketEvidence,
        rates: Rates,
        count_threshold: i128,
        savings_threshold: i128,
    ) -> Classification {
        if evidence.retention_protection == Some(true) {
            Classification::NotAssessed(NotAssessedReason::RetentionProtected)
        } else if evidence.versioning == Versioning::Unknown {
            Classification::NotAssessed(NotAssessedReason::MissingVersioningState)
        } else if evidence.versioning != Versioning::Enabled {
            Classification::NotEligible
        } else if evidence.has_noncurrent_expiration_rule.is_none() {
            Classification::NotAssessed(NotAssessedReason::MissingSignal)
        } else if evidence.has_noncurrent_expiration_rule == Some(true) {
            Classification::NotEligible
        } else if !quantities_valid(evidence) {
            Classification::NotAssessed(NotAssessedReason::InvalidQuantity)
        } else {
            match monthly_growth_signal_spec(evidence) {
                None => Classification::NotAssessed(NotAssessedReason::MissingSignal),
                Some(growth) if growth <= count_threshold => {
                    Classification::BelowThreshold { signal: growth }
                }
                Some(_growth) => {
                    match rates_validation_spec(rates) {
                        Err(reason) => Classification::NotAssessed(reason),
                        Ok(()) => match price_version_accumulation_spec(
                            evidence,
                            rates,
                            savings_threshold,
                        ) {
                            Ok(classification) => classification,
                            Err(reason) => Classification::NotAssessed(reason),
                        },
                    }
                }
            }
        }
    }

    pub open spec fn classify_cold_standard_objects_spec(
        evidence: BucketEvidence,
        rates: Rates,
        days_threshold: i128,
        savings_threshold: i128,
    ) -> Classification {
        if evidence.retention_protection == Some(true) {
            Classification::NotAssessed(NotAssessedReason::RetentionProtected)
        } else if !quantities_valid(evidence) {
            Classification::NotAssessed(NotAssessedReason::InvalidQuantity)
        } else {
            match evidence.days_since_last_access {
                None => Classification::NotAssessed(NotAssessedReason::MissingSignal),
                Some(_) if match evidence.lookback_coverage_days {
                    None => true,
                    Some(coverage) => coverage < days_threshold,
                } => Classification::NotAssessed(NotAssessedReason::MissingSignal),
                Some(days) if days < days_threshold => Classification::BelowThreshold { signal: days },
                Some(_) => {
                    if evidence.has_cold_transition_rule.is_none() {
                        Classification::NotAssessed(NotAssessedReason::MissingSignal)
                    } else if evidence.has_cold_transition_rule == Some(true) {
                        Classification::NotEligible
                    } else {
                        match (
                            evidence.standard_object_bytes_gib,
                            standard_rate_spec(rates),
                            cold_rate_spec(rates),
                        ) {
                            (None, _, _) => Classification::NotAssessed(NotAssessedReason::MissingQuantity),
                            (Some(bytes), _, _) => match rates_validation_spec(rates) {
                                Err(reason) => Classification::NotAssessed(reason),
                                Ok(()) => match (standard_rate_spec(rates), cold_rate_spec(rates)) {
                                    (None, _) | (_, None) => Classification::NotAssessed(NotAssessedReason::MissingRate),
                                    (Some(standard), Some(cold)) => match cold_savings(bytes, standard, cold) {
                                        Ok(delta) => threshold_classification_spec(delta, savings_threshold),
                                        Err(reason) => Classification::NotAssessed(reason),
                                    },
                                },
                            },
                        }
                    }
                }
            }
        }
    }

    pub open spec fn classify_spec(
        check: CheckId,
        evidence: BucketEvidence,
        rates: Rates,
        count_threshold: i128,
        days_threshold: i128,
        savings_threshold: i128,
    ) -> Classification {
        match check {
            CheckId::S3VersionAccumulation => {
                classify_version_accumulation_spec(evidence, rates, count_threshold, savings_threshold)
            }
            CheckId::S3ColdStandardObjects => {
                classify_cold_standard_objects_spec(evidence, rates, days_threshold, savings_threshold)
            }
        }
    }

    pub closed spec fn either_side(delta: i128, threshold: i128) -> bool {
        match threshold_classification_spec(delta, threshold) {
            Classification::Priced { monthly_savings } => {
                monthly_savings == delta && delta > 0 && delta >= threshold
            }
            Classification::BelowThreshold { signal } => {
                signal == delta && (delta <= 0 || delta < threshold)
            }
            _ => false,
        }
    }
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verifier::when_used_as_spec(option_negative_spec))]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    result == (match value {
        Some(v) => v < 0,
        None => false,
    }),
))]
fn option_negative(value: Option<i128>) -> bool {
    match value {
        Some(v) => v < 0,
        None => false,
    }
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    result == monthly_growth_signal_spec(evidence),
))]
fn monthly_growth_signal(evidence: BucketEvidence) -> Option<i128> {
    let result = match evidence.monthly_growth_basis_points {
        Some(months) => {
            let month_1 = months[0];
            let month_2 = months[1];
            let month_3 = months[2];
            Some(if month_1 <= month_2 && month_1 <= month_3 {
                month_1
            } else if month_2 <= month_3 {
                month_2
            } else {
                month_3
            })
        }
        None => None,
    };
    #[cfg(inventory_verus)]
    proof! {
        assert(result == monthly_growth_signal_spec(evidence)) by {
            reveal(monthly_growth_signal_spec);
        }
    }
    result
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    result == if quantities_valid(evidence) { Ok(()) } else { Err(NotAssessedReason::InvalidQuantity) },
))]
fn validate_quantities(evidence: BucketEvidence) -> Result<(), NotAssessedReason> {
    let negative = option_negative(evidence.noncurrent_version_bytes_gib)
        || option_negative(evidence.standard_object_bytes_gib)
        || option_negative(evidence.days_since_last_access)
        || option_negative(evidence.lookback_coverage_days);
    if negative {
        Err(NotAssessedReason::InvalidQuantity)
    } else {
        Ok(())
    }
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verifier::when_used_as_spec(rates_validation_spec))]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    result == rates_validation_spec(rates),
))]
fn validate_rates(rates: Rates) -> Result<(), NotAssessedReason> {
    if !rates.authoritative_s3_scope {
        return Err(NotAssessedReason::MissingRate);
    }
    let negative = option_negative(rates.noncurrent_per_gib_month)
        || option_negative(rates.standard_per_gib_month)
        || option_negative(rates.cold_per_gib_month);
    if negative {
        Err(NotAssessedReason::InvalidRate)
    } else {
        Ok(())
    }
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(
    inventory_verus,
    verifier::when_used_as_spec(threshold_classification_spec)
)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    result == threshold_classification_spec(delta, threshold),
))]
#[cfg_attr(flux, flux::sig(fn(delta: i128, threshold: i128) -> Classification[
    if delta > 0 && delta >= threshold { 0 } else { 1 }
]))]
pub fn threshold_classification(delta: i128, threshold: i128) -> Classification {
    if ws303_arithmetic::positive_savings_at_threshold(delta, threshold) {
        Classification::Priced {
            monthly_savings: delta,
        }
    } else {
        Classification::BelowThreshold { signal: delta }
    }
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verifier::when_used_as_spec(version_savings))]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    result == version_savings(bytes_gib, rate),
))]
fn checked_version_savings(bytes_gib: i128, rate: i128) -> Result<i128, NotAssessedReason> {
    match ws303_arithmetic::checked_product(bytes_gib, rate) {
        Some(savings) => Ok(savings),
        None => Err(NotAssessedReason::ArithmeticOverflow),
    }
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verifier::when_used_as_spec(cold_savings))]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    result == cold_savings(bytes_gib, standard_rate, cold_rate),
))]
fn checked_cold_savings(
    bytes_gib: i128,
    standard_rate: i128,
    cold_rate: i128,
) -> Result<i128, NotAssessedReason> {
    match ws303_arithmetic::checked_cold_delta(bytes_gib, standard_rate, cold_rate) {
        Some(delta) => Ok(delta),
        None => Err(NotAssessedReason::ArithmeticOverflow),
    }
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(
    inventory_verus,
    verifier::when_used_as_spec(price_version_accumulation_spec)
)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    result == price_version_accumulation_spec(evidence, rates, savings_threshold),
))]
fn price_version_accumulation(
    evidence: BucketEvidence,
    rates: Rates,
    savings_threshold: i128,
) -> Result<Classification, NotAssessedReason> {
    let bytes = evidence
        .noncurrent_version_bytes_gib
        .ok_or(NotAssessedReason::MissingQuantity)?;
    let rate = match rates.noncurrent_per_gib_month {
        Some(rate) => rate,
        None => return Err(NotAssessedReason::MissingRate),
    };
    let savings_result = checked_version_savings(bytes, rate);
    #[cfg(inventory_verus)]
    proof! {
        assert(savings_result == version_savings(bytes, rate));
    }
    let savings = savings_result?;
    let classification = threshold_classification(savings, savings_threshold);
    Ok(classification)
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    result == classify_version_accumulation_spec(evidence, rates, count_threshold, savings_threshold),
))]
pub fn classify_version_accumulation(
    evidence: BucketEvidence,
    rates: Rates,
    count_threshold: i128,
    savings_threshold: i128,
) -> Classification {
    let result = if evidence.retention_protection == Some(true) {
        Classification::NotAssessed(NotAssessedReason::RetentionProtected)
    } else {
        match evidence.versioning {
            Versioning::Unknown => {
                Classification::NotAssessed(NotAssessedReason::MissingVersioningState)
            }
            Versioning::Suspended | Versioning::Disabled => Classification::NotEligible,
            Versioning::Enabled => match evidence.has_noncurrent_expiration_rule {
                None => Classification::NotAssessed(NotAssessedReason::MissingSignal),
                Some(true) => Classification::NotEligible,
                Some(false) => {
                    let quantity_result = validate_quantities(evidence);
                    #[cfg(inventory_verus)]
                    proof! {
                        assert(quantity_result == if quantities_valid(evidence) {
                            Ok(())
                        } else {
                            Err(NotAssessedReason::InvalidQuantity)
                        });
                        assert(quantities_valid(evidence) == evidence_quantities_valid(evidence));
                        reveal(evidence_quantities_valid);
                    }
                    match quantity_result {
                        Err(reason) => Classification::NotAssessed(reason),
                        Ok(()) => match monthly_growth_signal(evidence) {
                            None => Classification::NotAssessed(NotAssessedReason::MissingSignal),
                            Some(growth) if growth <= count_threshold => {
                                Classification::BelowThreshold { signal: growth }
                            }
                            Some(_growth) => {
                                let validated_rates = validate_rates(rates);
                                #[cfg(inventory_verus)]
                                proof! {
                                    assert(validated_rates == rates_validation_spec(rates));
                                    assert(validated_rates == if !rates_are_authoritative(rates) {
                                        Err(NotAssessedReason::MissingRate)
                                    } else if rates_valid(rates) {
                                        Ok(())
                                    } else {
                                        Err(NotAssessedReason::InvalidRate)
                                    });
                                }
                                match validated_rates {
                                    Err(reason) => Classification::NotAssessed(reason),
                                    Ok(()) => {
                                        let priced = price_version_accumulation(
                                            evidence,
                                            rates,
                                            savings_threshold,
                                        );
                                        #[cfg(inventory_verus)]
                                        proof! {
                                            assert(priced == price_version_accumulation_spec(
                                                evidence,
                                                rates,
                                                savings_threshold,
                                            ));
                                        }
                                        match priced {
                                            Ok(classification) => classification,
                                            Err(reason) => Classification::NotAssessed(reason),
                                        }
                                    }
                                }
                            }
                        },
                    }
                }
            },
        }
    };
    #[cfg(inventory_verus)]
    proof! {
        assert(result == classify_version_accumulation_spec(
            evidence,
            rates,
            count_threshold,
            savings_threshold,
        )) by {
            reveal(classify_version_accumulation_spec);
            reveal(quantities_valid);
            reveal(opt_nonneg);
            reveal(rates_validation_spec);
            reveal(rates_are_authoritative);
            reveal(rates_valid);
            reveal(option_negative_spec);
            reveal(noncurrent_rate_spec);
            reveal(version_savings);
            reveal(price_version_accumulation_spec);
            reveal(threshold_classification_spec);
        }
    }
    result
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    result == classify_cold_standard_objects_spec(evidence, rates, days_threshold, savings_threshold),
))]
pub fn classify_cold_standard_objects(
    evidence: BucketEvidence,
    rates: Rates,
    days_threshold: i128,
    savings_threshold: i128,
) -> Classification {
    let result = if evidence.retention_protection == Some(true) {
        Classification::NotAssessed(NotAssessedReason::RetentionProtected)
    } else {
        match validate_quantities(evidence) {
            Err(reason) => Classification::NotAssessed(reason),
            Ok(()) => match evidence.days_since_last_access {
                None => Classification::NotAssessed(NotAssessedReason::MissingSignal),
                Some(_days)
                    if match evidence.lookback_coverage_days {
                        None => true,
                        Some(coverage) => coverage < days_threshold,
                    } =>
                {
                    Classification::NotAssessed(NotAssessedReason::MissingSignal)
                }
                Some(days) if !ws303_arithmetic::at_or_above(days, days_threshold) => {
                    Classification::BelowThreshold { signal: days }
                }
                Some(_) => match evidence.has_cold_transition_rule {
                    None => Classification::NotAssessed(NotAssessedReason::MissingSignal),
                    Some(true) => Classification::NotEligible,
                    Some(false) => match evidence.standard_object_bytes_gib {
                        None => Classification::NotAssessed(NotAssessedReason::MissingQuantity),
                        Some(bytes) => match validate_rates(rates) {
                            Err(reason) => Classification::NotAssessed(reason),
                            Ok(()) => {
                                match (rates.standard_per_gib_month, rates.cold_per_gib_month) {
                                    (None, _) | (_, None) => {
                                        Classification::NotAssessed(NotAssessedReason::MissingRate)
                                    }
                                    (Some(standard), Some(cold)) => {
                                        match checked_cold_savings(bytes, standard, cold) {
                                            Ok(delta) => {
                                                threshold_classification(delta, savings_threshold)
                                            }
                                            Err(reason) => Classification::NotAssessed(reason),
                                        }
                                    }
                                }
                            }
                        },
                    },
                },
            },
        }
    };
    #[cfg(inventory_verus)]
    proof! {
        assert(result == classify_cold_standard_objects_spec(evidence, rates, days_threshold, savings_threshold)) by {
            reveal(classify_cold_standard_objects_spec);
            reveal(quantities_valid);
            reveal(opt_nonneg);
            reveal(rates_validation_spec);
            reveal(rates_are_authoritative);
            reveal(rates_valid);
            reveal(option_negative_spec);
            reveal(standard_rate_spec);
            reveal(cold_rate_spec);
            reveal(cold_savings);
            reveal(threshold_classification_spec);
        }
    }
    result
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    result == classify_spec(check, evidence, rates, count_threshold, days_threshold, savings_threshold),
))]
pub fn classify(
    check: CheckId,
    evidence: BucketEvidence,
    rates: Rates,
    count_threshold: i128,
    days_threshold: i128,
    savings_threshold: i128,
) -> Classification {
    let result = match check {
        CheckId::S3VersionAccumulation => {
            classify_version_accumulation(evidence, rates, count_threshold, savings_threshold)
        }
        CheckId::S3ColdStandardObjects => {
            classify_cold_standard_objects(evidence, rates, days_threshold, savings_threshold)
        }
    };
    #[cfg(inventory_verus)]
    proof! {
        assert(result == classify_spec(check, evidence, rates, count_threshold, days_threshold, savings_threshold)) by {
            reveal(classify_spec);
            reveal(noncurrent_rate_spec);
            reveal(standard_rate_spec);
            reveal(cold_rate_spec);
        }
    }
    result
}

#[cfg(not(inventory_verus))]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct PolicyEntry {
    pub check: CheckId,
    pub id: &'static str,
    pub eligible_kind: &'static str,
    pub aws_source: &'static str,
    pub signal_units: &'static str,
    pub signal: &'static str,
    pub exclusions: &'static str,
    pub signal_threshold: i128,
    pub lookback: &'static str,
    pub remediation: &'static str,
}

#[cfg(not(inventory_verus))]
pub const VERSION_GROWTH_THRESHOLD_BASIS_POINTS: i128 = 1_000;
#[cfg(not(inventory_verus))]
pub const COLD_DAYS_THRESHOLD: i128 = 90;
#[cfg(not(inventory_verus))]
pub const LOOKBACK_DAYS: i128 = 90;
#[cfg(not(inventory_verus))]
pub const SAVINGS_THRESHOLD: i128 = 1;

#[cfg(not(inventory_verus))]
pub fn policy_for(check: CheckId) -> PolicyEntry {
    match check {
        CheckId::S3VersionAccumulation => PolicyEntry {
            check,
            id: check.as_str(),
            eligible_kind: "AWS::S3::Bucket",
            aws_source: "S3 ListObjectVersions plus complete monthly inventory",
            signal_units: "basis points of noncurrent-version count change/month",
            signal: "noncurrent version growth strictly above 10% in each of three complete months without an expiration rule",
            exclusions: "existing noncurrent expiration rule; object-lock retention or legal hold; incomplete calendar month",
            signal_threshold: VERSION_GROWTH_THRESHOLD_BASIS_POINTS,
            lookback: "3 consecutive complete calendar months",
            remediation: "add a noncurrent version expiration lifecycle rule",
        },
        CheckId::S3ColdStandardObjects => PolicyEntry {
            check,
            id: check.as_str(),
            eligible_kind: "AWS::S3::Bucket",
            aws_source: "S3 Inventory/access logs and s3:GetObject metadata",
            signal_units: "object age in days, object size in bytes, GB-month",
            signal: "STANDARD objects untouched for the full 90-day lookback window",
            exclusions: "active access; retrieval or minimum-duration constraints; existing STANDARD-to-cold transition rule; object-lock retention or legal hold",
            signal_threshold: COLD_DAYS_THRESHOLD,
            lookback: "90 complete days",
            remediation: "owner tests a lower storage tier with a matching quote before changing lifecycle policy",
        },
    }
}

#[cfg(not(inventory_verus))]
#[path = "ws303/projection.rs"]
pub mod projection;

#[cfg(test)]
#[path = "ws303/tests.rs"]
mod tests;
