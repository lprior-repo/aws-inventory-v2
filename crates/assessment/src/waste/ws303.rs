#![cfg_attr(inventory_verus, feature(proc_macro_hygiene))]

//! ws303 — S3 hygiene checks: `unbounded version accumulation` and
//! `cold standard objects`.
//!
//! Pure, deterministic, table-driven; no I/O. No production S3 price resolver
//! currently binds rates to region, currency, and effective interval. The
//! public API therefore exposes unresolved rates only and cannot emit savings.
//! Internal arithmetic fixtures are not AWS pricing evidence. Unknown or partial
//! evidence is not proof of completion.
//! A hygiene flag alone never produces a billing claim: flagged
//! evidence with unproven quantities or rates is `NotAssessed`, never a zero,
//! a negative, or an invented savings figure. Unknown or partial evidence is
//! not a negative, a zero, or proof of completion.
//!
//! Each check ID is isolated: a bucket only ever matches the check whose
//! signal it actually exhibits, and only its own evidence and priced
//! component are emitted. Object-lock retention blocks cleanup guidance for
//! both checks.

#[cfg(inventory_verus)]
use vstd::prelude::*;

// The pure core is one executable implementation under Cargo and Verus. The

#[path = "ws303/flux_core.rs"]
mod ws303_arithmetic;

// specifications below describe its checked i128 operations; they do not
// replace it with unbounded arithmetic.

#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CheckId {
    /// Noncurrent S3 object versions accumulate without a lifecycle rule.
    S3VersionAccumulation,
    /// Standard-class objects never touched within the lookback window.
    S3ColdStandardObjects,
}

#[cfg(not(inventory_verus))]
impl CheckId {
    /// Stable registration key.
    pub const fn as_str(&self) -> &'static str {
        match self {
            CheckId::S3VersionAccumulation => "s3.unbounded_version_accumulation",
            CheckId::S3ColdStandardObjects => "s3.cold_standard_objects",
        }
    }
}

/// S3 versioning state as observed.
#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Versioning {
    Enabled,
    Suspended,
    Disabled,
    /// Versioning state was not observed; absence is unknown, not disabled.
    Unknown,
}

/// Proven per-bucket evidence. All quantities are proven; absent means
/// unknown, never zero.
#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct BucketEvidence {
    pub versioning: Versioning,
    /// Noncurrent-version percentage growth for each of the last three
    /// complete calendar months, in basis points. `None` means a month is
    /// incomplete or was not observed.
    pub monthly_growth_basis_points: Option<[i128; 3]>,
    /// Stored GiB of noncurrent versions; `None` when not observed.
    pub noncurrent_version_bytes_gib: Option<i128>,
    /// Stored GiB of STANDARD-class objects; `None` when not observed.
    pub standard_object_bytes_gib: Option<i128>,
    /// Whole days since the most recent STANDARD-class access; `None` when
    /// the lookback signal was not observed.
    pub days_since_last_access: Option<i128>,
    /// Days covered by the inventory observation supporting the access signal.
    /// `None` or less than the policy window means the signal is unverified.
    pub lookback_coverage_days: Option<i128>,
    /// A lifecycle rule expiring noncurrent versions exists? `None` unknown.
    pub has_noncurrent_expiration_rule: Option<bool>,
    /// A lifecycle rule transitioning STANDARD objects to a colder class
    /// exists? `None` unknown.
    pub has_cold_transition_rule: Option<bool>,
    /// Object-lock retention or legal hold protects the bucket's objects?
    /// `None` unknown; `Some(true)` blocks cleanup guidance for both checks.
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
    /// A quantity (count, GiB, days) is negative.
    InvalidQuantity,
    /// A resolved USD-micros-per-GiB-month rate is negative.
    InvalidRate,
    /// The versioning state was not observed.
    MissingVersioningState,
    /// The check's evidenced signal (count or last-access lookback) was not
    /// observed, or the required lifecycle-rule fact is unknown.
    MissingSignal,
    /// The flagged signal needs a stored quantity that was not proven.
    MissingQuantity,
    /// The flagged signal needs a rate that was not resolved.
    MissingRate,
    /// Multiplication or subtraction would overflow i128.
    ArithmeticOverflow,
    /// Object-lock retention or legal hold blocks cleanup guidance.
    RetentionProtected,
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(flux, flux::refined_by(kind: int))]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Classification {
    /// Priced monthly savings in USD micros per month for this check ID only.
    #[cfg_attr(flux, flux::variant((i128) -> Classification[0]))]
    Priced { monthly_savings: i128 },
    /// The evidenced signal is below the threshold, or the priced delta is
    /// not a positive saving; the signal value is carried for audit.
    #[cfg_attr(flux, flux::variant((i128) -> Classification[1]))]
    BelowThreshold { signal: i128 },
    /// Evidence insufficient — no savings claim is made.
    #[cfg_attr(flux, flux::variant((NotAssessedReason) -> Classification[2]))]
    NotAssessed(NotAssessedReason),
    /// The bucket does not exhibit this check's signal.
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

    /// Non-negative quantity fields. Monthly growth is a signed change, so a
/// decrease is valid evidence and naturally remains below the positive threshold.
    pub open spec fn quantities_valid(evidence: BucketEvidence) -> bool {
        opt_nonneg(evidence.noncurrent_version_bytes_gib)
            && opt_nonneg(evidence.standard_object_bytes_gib)
            && opt_nonneg(evidence.days_since_last_access)
            && opt_nonneg(evidence.lookback_coverage_days)
    }

    /// Mirrors the cargo quantity half of `classify`.
    pub closed spec fn evidence_quantities_valid(evidence: BucketEvidence) -> bool {
        quantities_valid(evidence)
    }

    /// A negative resolved rate would invent or erase savings.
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

    /// Mirrors the cargo rate validation half of `classify`.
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

    /// Exact checked specification of version pricing. The mathematical
    /// product is bounded before it becomes an executable i128 result.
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

    /// Exact specification of the deployed cold calculation: check both
    /// products, then check their subtraction. In particular, an overflowing
    /// intermediate product is `ArithmeticOverflow` even if the final delta
    /// would fit in i128.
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

    /// The single threshold decision in USD micros per month: a strictly positive
    /// delta at or above the threshold flags; anything else does not.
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

    /// Mirrors cargo `classify_version_accumulation` ordering: retention gate,
    /// versioning eligibility, signal presence, threshold, then priced join.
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

    /// Mirrors cargo `classify_cold_standard_objects` ordering.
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

    /// One (check, bucket) classification, mirroring cargo `classify` exactly.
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

    /// The either-side invariant, with delta and threshold in USD micros per
    /// month: Priced always has positive savings >= threshold and equals the
    /// delta; BelowThreshold never does.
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

/// Every quantity must be non-negative; absent means unknown, not zero.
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

/// Caller-supplied rates cannot authorize S3 savings claims; no production
/// resolver binds a price to region, currency, and effective interval.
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

/// The single threshold decision in USD micros per month: a strictly positive
/// delta at or above the threshold flags; anything else (below threshold, zero
/// or negative) does not, so a non-positive threshold can never turn a zero or
/// a loss into a savings claim.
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

/// Price the version-accumulation check on proven quantities only. Stored GiB
/// × USD micros/(GiB·month) produces monthly savings in USD micros.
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

/// Classify one bucket against the unbounded version accumulation check.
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

/// Classify one bucket against the cold standard objects check. The priced
/// delta is GiB × (standard − cold) USD micros/(GiB·month), in USD micros per
/// month. Both products and the subtraction are checked, matching the spec.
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

/// Classify one bucket against one check. Returns `NotEligible` when the
/// bucket does not exhibit the check's signal, `NotAssessed` when required
/// evidence is missing, otherwise the threshold comparison decides `Priced`
/// vs `BelowThreshold`.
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

// =====================================================================
// Cargo-native table-driven policy slice. The classifier API above is shared;
// string-valued policy metadata remains outside the verified core.
// =====================================================================

/// Table-driven policy slice: eligible kind, AWS source and units, evidenced
/// signal, threshold, lookback, exclusions, and remediation per check ID.
#[cfg(not(inventory_verus))]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct PolicyEntry {
    pub check: CheckId,
    pub id: &'static str,
    /// Resource kind this check applies to.
    pub eligible_kind: &'static str,
    /// AWS source the signal is read from.
    pub aws_source: &'static str,
    /// Units of the evidenced signal.
    pub signal_units: &'static str,
    /// Human description of the evidenced signal.
    pub signal: &'static str,
    /// Conditions that suppress a match or block cleanup guidance.
    pub exclusions: &'static str,
    /// Numeric signal threshold in the signal's declared units; growth compares
    /// strictly greater than this value.
    pub signal_threshold: i128,
    /// Observation lookback required by this check.
    pub lookback: &'static str,
    /// Remediation taken when the check flags.
    pub remediation: &'static str,
}

#[cfg(not(inventory_verus))]
pub const VERSION_GROWTH_THRESHOLD_BASIS_POINTS: i128 = 1_000;
#[cfg(not(inventory_verus))]
pub const COLD_DAYS_THRESHOLD: i128 = 90;
#[cfg(not(inventory_verus))]
pub const LOOKBACK_DAYS: i128 = 90;
/// Minimum positive monthly savings delta in USD micros per month required
/// before a flagged check is priced. One unit is 0.000001 USD per month.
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
