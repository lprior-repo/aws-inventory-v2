//! wlambda03 — Lambda low measured memory / overallocated ephemeral storage
//! waste checks.
//!
//! Pure, deterministic, table-driven; no I/O. Pricing is joined only on proven
//! quantities: a resolved AWS Lambda GB-second quote (with source currency,
//! unit, region, date, product dimensions, and tier bound) and proven billed
//! GB-seconds with measured peak usage are supplied as evidence.
//! The priced component is the measured over-allocation delta — the billed
//! share the subject no longer needs — never the whole bill and never a
//! hygiene flag alone. Missing required evidence yields
//! [`Classification::NotAssessed`], never a zero or a savings claim.
//!
//! Each check ID is isolated: only its own evidence dimension is read, only
//! its own priced component is emitted, and the two IDs classify
//! independently.

#[cfg(not(inventory_verus))]
use crate::prices::{
    p01::Currency,
    p02::{PriceIndex, PriceInstant},
    rate::{RateQuery, resolve_rate},
};
#[cfg(not(inventory_verus))]
use inventory_core::inventory::Region;
#[cfg(inventory_verus)]
use vstd::prelude::*;

/// Stable check IDs — one per Lambda waste signal. Never renumbered.
#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CheckId {
    /// Function memory allocation far exceeds its measured peak usage.
    LowMeasuredMemory,
    /// Ephemeral storage allocation far exceeds its measured peak usage.
    OverallocatedEphemeralStorage,
}

#[cfg_attr(inventory_verus, verus_verify)]
impl CheckId {
    /// Stable registration key; never renumbered.
    #[cfg_attr(inventory_verus, verus_verify)]
    #[cfg_attr(inventory_verus, verus_spec(result => ensures
        result@ == match self {
            CheckId::LowMeasuredMemory => "wlambda03.low_measured_memory"@,
            CheckId::OverallocatedEphemeralStorage => "wlambda03.overallocated_ephemeral_storage"@,
        },
    ))]
    pub const fn as_str(&self) -> &'static str {
        match self {
            CheckId::LowMeasuredMemory => "wlambda03.low_measured_memory",
            CheckId::OverallocatedEphemeralStorage => "wlambda03.overallocated_ephemeral_storage",
        }
    }

    /// AWS source and billable unit described by the check.
    #[cfg_attr(inventory_verus, verus_verify)]
    #[cfg_attr(inventory_verus, verus_spec(result => ensures
        result.0 == "cloudwatch:Lambda+Lambda:GetFunctionConfiguration"@,
        result.1 == "GB-second"@,
    ))]
    pub const fn source_unit(&self) -> (&'static str, &'static str) {
        match self {
            CheckId::LowMeasuredMemory => (
                "cloudwatch:Lambda+Lambda:GetFunctionConfiguration",
                "GB-second",
            ),
            CheckId::OverallocatedEphemeralStorage => (
                "cloudwatch:Lambda+Lambda:GetFunctionConfiguration",
                "GB-second",
            ),
        }
    }
}

/// Why a check could not be assessed; always maps to "no savings claim".
#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum NotAssessedReason {
    /// Required quantity is malformed (negative usage/billing).
    InvalidQuantity,
    /// Threshold is negative and cannot represent a savings gate.
    InvalidThreshold,
    /// Observation interval is missing or empty.
    MissingObservation,
    /// Rate evidence is unresolved for this subject.
    MissingRate,
    /// Arithmetic overflow during the priced product.
    ArithmeticOverflow,
    /// The deployed subject identifier is empty.
    MissingSubject,
    /// A required allocated, measured, or billed quantity is absent.
    MissingEvidence,
    /// The observation does not cover the policy lookback.
    IncompleteLookback,
    /// The pricing dependency scope is absent.
    MissingDependencyScope,
    /// The pricing dependency scope belongs to another check.
    DependencyScopeMismatch,
    /// Deployment age required for the retention exclusion is absent.
    MissingDeployedAge,
    /// Repeated evidence for one subject and check is inconsistent.
    ConflictingEvidence,
    /// The table-driven policy contains an invalid bound.
    InvalidPolicy,
}

/// The outcome for one (check, subject) pair.
#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Classification {
    Priced { monthly_savings: i128 },
    BelowThreshold { monthly_cost: i128 },
    NotAssessed(NotAssessedReason),
    NotEligible,
}
impl Classification {
    pub const fn monthly_savings(self) -> Option<i128> {
        match self {
            Classification::Priced { monthly_savings } => Some(monthly_savings),
            _ => None,
        }
    }
}

/// Proven per-subject evidence. Absent observations are never zero.
#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct LambdaEvidence {
    /// Allocated function memory in MB (the memory check reads this).
    pub allocated_memory_mb: i128,
    /// Measured peak memory usage in MB (the memory check reads this).
    pub measured_memory_mb: i128,
    /// Allocated ephemeral storage in MB (the storage check reads this).
    pub allocated_storage_mb: i128,
    /// Measured peak ephemeral usage in MB (the storage check reads this).
    pub measured_storage_mb: i128,
    /// Proven billed monthly GB-seconds for the selected dimension.
    pub billed_gb_seconds: i128,
    /// Proven observation interval in seconds; zero means unobserved.
    pub observation_seconds: i128,
}

/// An authenticated AWS price-list quote bound to one Lambda check.
/// Fields are private so callers cannot turn an arbitrary scalar into a rate.
#[cfg(not(inventory_verus))]
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct LambdaRateQuote {
    check: CheckId,
    usd_scaled_units_per_gb_second: i128,
    sku: String,
    dimensions: Vec<(String, String)>,
    dimension_code: String,
    dimension_description: String,
    region: Region,
    at: PriceInstant,
    published_on: crate::prices::p01::PriceDate,
    source_sha256: [u8; 32],
    partition: inventory_fleet_core::Partition,
    unit: String,
    currency: Currency,
    term_type: String,
    tier: u64,
    effective: crate::prices::p02::EffectiveInterval,
}

/// Rate authority used by the classifier. Missing or invalid quote evidence
/// remains not-assessed. Price amounts stay at the source's exact 10-decimal
/// USD scale; conversion to micros is performed with the savings quotient.
#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct LambdaRates {
    #[cfg(not(inventory_verus))]
    quote: Option<LambdaRateQuote>,
    #[cfg(inventory_verus)]
    verified_usd_scaled_units_per_gb_second: Option<i128>,
}

#[cfg(not(inventory_verus))]
impl LambdaRates {
    pub const fn unpriced() -> Self {
        Self { quote: None }
    }

    /// Resolve an exact AWS Lambda price-list rate for this check. Only a
    /// regional AWS product with dimension description evidence specific to
    /// the check, active USD on-demand quote, zero-tier GB-second dimension,
    /// and empty `appliesTo` list can authorize savings.
    pub fn resolve(index: &PriceIndex, check: CheckId, query: RateQuery<'_>) -> Self {
        let product = index.sku(query.sku, query.dimensions);
        let product_is_lambda = product.is_some_and(|offer| {
            offer
                .dimensions()
                .iter()
                .any(|(key, value)| key == "servicecode" && value == "AWSLambda")
                && offer
                    .dimensions()
                    .iter()
                    .any(|(key, value)| key == "regionCode" && value == query.region.as_str())
        });
        if index.region() != query.region
            || index.partition() != inventory_fleet_core::Partition::Aws
            || !product_is_lambda
            || query.currency != Currency::USD
            || query.term_type != "OnDemand"
            || query.tier != 0
            || index.source_date() != query.at.date()
        {
            return Self::unpriced();
        }
        let Ok(resolved) = resolve_rate(index, query) else {
            return Self::unpriced();
        };
        let rate = resolved.rate();
        let metadata = resolved.metadata();
        if resolved.sku() != query.sku
            || resolved.dimension_code() != query.dimension_code
            || resolved.region() != query.region
            || resolved.term_type() != query.term_type
            || resolved.currency() != query.currency
        {
            return Self::unpriced();
        }
        if rate.unit() != "Lambda-GB-Second"
            || rate.amount().currency() != Currency::USD
            || rate.amount().scaled_units() <= 0
            || rate.begin_range().bytes().any(|byte| byte != b'0')
            || rate.end_range() != "Inf"
            || !metadata.applies_to().is_empty()
            || !dimension_description_matches(check, rate.description())
        {
            return Self::unpriced();
        }
        Self {
            quote: Some(LambdaRateQuote {
                check,
                usd_scaled_units_per_gb_second: rate.amount().scaled_units(),
                sku: query.sku.to_owned(),
                dimensions: query
                    .dimensions
                    .iter()
                    .map(|(name, value)| ((*name).to_owned(), (*value).to_owned()))
                    .collect(),
                dimension_code: query.dimension_code.to_owned(),
                dimension_description: rate.description().to_owned(),
                region: query.region.clone(),
                at: query.at,
                published_on: index.source_date(),
                source_sha256: *index.source_sha256(),
                partition: index.partition(),
                unit: rate.unit().to_owned(),
                currency: rate.amount().currency(),
                term_type: rate.term_type().to_owned(),
                tier: query.tier,
                effective: rate.effective_interval(),
            }),
        }
    }

    pub fn quote(&self) -> Option<&LambdaRateQuote> {
        self.quote.as_ref()
    }
}

#[cfg(not(inventory_verus))]
impl LambdaRates {
    fn rate_for(&self, check: CheckId) -> Option<i128> {
        self.quote
            .as_ref()
            .filter(|quote| {
                quote.check == check
                    && quote.partition == inventory_fleet_core::Partition::Aws
                    && quote.currency == Currency::USD
                    && !quote.sku.is_empty()
                    && !quote.dimension_code.is_empty()
                    && dimension_description_matches(check, &quote.dimension_description)
                    && quote
                        .dimensions
                        .iter()
                        .any(|(key, value)| key == "servicecode" && value == "AWSLambda")
                    && quote
                        .dimensions
                        .iter()
                        .any(|(key, value)| key == "regionCode" && value == quote.region.as_str())
                    && quote
                        .dimensions
                        .iter()
                        .any(|(key, value)| key == "location" && !value.is_empty())
                    && quote.term_type == "OnDemand"
                    && quote.unit == "Lambda-GB-Second"
                    && quote.tier == 0
                    && quote.effective.contains_instant(quote.at)
                    && quote.published_on >= quote.at.date()
                    && quote.source_sha256.iter().any(|byte| *byte != 0)
                    && quote.usd_scaled_units_per_gb_second > 0
            })
            .map(|quote| quote.usd_scaled_units_per_gb_second)
    }
}

#[cfg(not(inventory_verus))]
impl LambdaRateQuote {
    pub const fn check(&self) -> CheckId {
        self.check
    }
    pub fn dimensions(&self) -> &[(String, String)] {
        &self.dimensions
    }
    pub const fn usd_scaled_units_per_gb_second(&self) -> i128 {
        self.usd_scaled_units_per_gb_second
    }
    pub fn sku(&self) -> &str {
        &self.sku
    }
    pub fn dimension_code(&self) -> &str {
        self.dimension_code
    }
    pub fn dimension_description(&self) -> &str {
        self.dimension_description
    }
    pub fn region(&self) -> &Region {
        &self.region
    }
    pub const fn at(&self) -> PriceInstant {
        self.at
    }
    pub const fn published_on(&self) -> crate::prices::p01::PriceDate {
        self.published_on
    }
    pub const fn source_sha256(&self) -> &[u8; 32] {
        &self.source_sha256
    }
    pub const fn partition(&self) -> inventory_fleet_core::Partition {
        self.partition
    }
    pub fn unit(&self) -> &str {
        &self.unit
    }
    pub const fn currency(&self) -> Currency {
        self.currency
    }
    pub fn term_type(&self) -> &str {
        &self.term_type
    }
    pub const fn tier(&self) -> u64 {
        self.tier
    }
    pub const fn effective_interval(&self) -> crate::prices::p02::EffectiveInterval {
        self.effective
    }
}

#[cfg(inventory_verus)]
impl LambdaRates {
    /// Proof abstraction only: models the validated output of the quote
    /// resolver. Concrete offer authentication and scope checks are enforced
    /// by the non-Verus resolver and are not proved by this scalar abstraction.
    pub fn modeled_verified_quote(rate: i128) -> Self {
        Self {
            verified_usd_scaled_units_per_gb_second: Some(rate),
        }
    }

    pub fn unpriced() -> Self {
        Self {
            verified_usd_scaled_units_per_gb_second: None,
        }
    }

    fn rate_for(&self, _check: CheckId) -> Option<i128> {
        self.verified_usd_scaled_units_per_gb_second
    }
}

#[cfg(inventory_verus)]
verus! {

#[verifier::opaque]
pub open spec fn checked_waste_numerator_spec(billed: i128, excess: i128) -> Option<i128> {
    billed.checked_mul(excess)
}

#[verifier::opaque]
pub open spec fn checked_scaled_numerator_spec(numerator: i128, rate: i128) -> Option<i128> {
    numerator.checked_mul(rate)
}

pub open spec fn measured_delta_spec(
    billed: i128,
    allocated: i128,
    measured: i128,
    rate: i128,
) -> Option<i128> {
    if allocated <= 0 || measured < 0 || measured > allocated || billed < 0 || rate <= 0 {
        None
    } else {
        match checked_waste_numerator_spec(billed, allocated - measured) {
            None => None,
            Some(numerator) => match checked_scaled_numerator_spec(numerator, rate) {
                None => None,
                Some(scaled_numerator) => match allocated.checked_mul(10_000i128) {
                    None => None,
                    Some(denominator) => Some(scaled_numerator / denominator),
                },
            },
        }
    }
}

pub open spec fn classify_spec(
    check: CheckId,
    e: LambdaEvidence,
    rates: LambdaRates,
    threshold: i128,
) -> Classification {
    let (allocated, measured) = match check {
        CheckId::LowMeasuredMemory => (e.allocated_memory_mb, e.measured_memory_mb),
        CheckId::OverallocatedEphemeralStorage => (e.allocated_storage_mb, e.measured_storage_mb),
    };
    if threshold < 0 {
        Classification::NotAssessed(NotAssessedReason::InvalidThreshold)
    } else if allocated <= 0 || measured < 0 || e.billed_gb_seconds < 0 || measured > allocated {
        Classification::NotAssessed(NotAssessedReason::InvalidQuantity)
    } else if e.observation_seconds <= 0 {
        Classification::NotAssessed(NotAssessedReason::MissingObservation)
    } else {
        match rates.verified_usd_scaled_units_per_gb_second {
            None => Classification::NotAssessed(NotAssessedReason::MissingRate),
            Some(rate) if rate <= 0 => Classification::NotAssessed(NotAssessedReason::MissingRate),
            Some(_) if measured == allocated => Classification::NotEligible,
            Some(rate) => match measured_delta_spec(e.billed_gb_seconds, allocated, measured, rate) {
                None => Classification::NotAssessed(NotAssessedReason::ArithmeticOverflow),
                Some(savings) if savings > 0 && savings >= threshold =>
                    Classification::Priced { monthly_savings: savings },
                Some(savings) => Classification::BelowThreshold { monthly_cost: savings },
            },
        }
    }
}

} // verus!

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    result == measured_delta_spec(billed, allocated, measured, rate),
))]
fn measured_delta(billed: i128, allocated: i128, measured: i128, rate: i128) -> Option<i128> {
    #[cfg(inventory_verus)]
    proof! {
        reveal(checked_waste_numerator_spec);
        reveal(checked_scaled_numerator_spec);
    }
    if allocated <= 0 || measured < 0 || measured > allocated || billed < 0 || rate <= 0 {
        return None;
    }
    let Some(numerator) = billed.checked_mul(allocated - measured) else {
        return None;
    };
    let Some(scaled_numerator) = numerator.checked_mul(rate) else {
        return None;
    };
    // Divide in source scale, then convert the USD 10-decimal amount to micros.
    let Some(denominator) = allocated.checked_mul(10_000) else {
        return None;
    };
    Some(scaled_numerator / denominator)
}

#[cfg_attr(inventory_verus, verus_spec(result => ensures
    result == classify_spec(check, e, rates, threshold),
))]
#[cfg_attr(inventory_verus, verus_verify)]
pub fn classify(
    check: CheckId,
    e: LambdaEvidence,
    rates: LambdaRates,
    threshold: i128,
) -> Classification {
    let (allocated, measured) = match check {
        CheckId::LowMeasuredMemory => (e.allocated_memory_mb, e.measured_memory_mb),
        CheckId::OverallocatedEphemeralStorage => (e.allocated_storage_mb, e.measured_storage_mb),
    };
    if threshold < 0 {
        return Classification::NotAssessed(NotAssessedReason::InvalidThreshold);
    }
    if allocated <= 0 || measured < 0 || e.billed_gb_seconds < 0 {
        return Classification::NotAssessed(NotAssessedReason::InvalidQuantity);
    }
    if measured > allocated {
        return Classification::NotAssessed(NotAssessedReason::InvalidQuantity);
    }
    if e.observation_seconds <= 0 {
        return Classification::NotAssessed(NotAssessedReason::MissingObservation);
    }
    let Some(rate) = rates.rate_for(check) else {
        return Classification::NotAssessed(NotAssessedReason::MissingRate);
    };
    if rate <= 0 {
        return Classification::NotAssessed(NotAssessedReason::MissingRate);
    }
    if measured == allocated {
        return Classification::NotEligible;
    }
    let Some(savings) = measured_delta(e.billed_gb_seconds, allocated, measured, rate) else {
        return Classification::NotAssessed(NotAssessedReason::ArithmeticOverflow);
    };
    if savings > 0 && savings >= threshold {
        Classification::Priced {
            monthly_savings: savings,
        }
    } else {
        Classification::BelowThreshold {
            monthly_cost: savings,
        }
    }
}

#[cfg(not(inventory_verus))]
fn dimension_description_matches(check: CheckId, description: &str) -> bool {
    let has_word = |expected: &str| {
        description
            .split(|character: char| !character.is_ascii_alphanumeric())
            .any(|word| word.eq_ignore_ascii_case(expected))
    };
    match check {
        CheckId::LowMeasuredMemory => {
            has_word("compute") && !has_word("ephemeral") && !has_word("storage")
        }
        CheckId::OverallocatedEphemeralStorage => {
            has_word("ephemeral") && has_word("storage") && !has_word("compute")
        }
    }
}

#[cfg(not(inventory_verus))]

fn same_relevant_evidence(check: CheckId, left: &LambdaEvidence, right: &LambdaEvidence) -> bool {
    let dimensions_match = match check {
        CheckId::LowMeasuredMemory => {
            left.allocated_memory_mb == right.allocated_memory_mb
                && left.measured_memory_mb == right.measured_memory_mb
        }
        CheckId::OverallocatedEphemeralStorage => {
            left.allocated_storage_mb == right.allocated_storage_mb
                && left.measured_storage_mb == right.measured_storage_mb
        }
    };
    dimensions_match
        && left.billed_gb_seconds == right.billed_gb_seconds
        && left.observation_seconds == right.observation_seconds
}

/// Consuming boundary: exact check-relevant repeats within a check's scope are
/// idempotent; the other check's dimensions do not conflict. Conflicting
/// relevant evidence for a repeated (subject, check) pair rejects that pair in
/// either order; a later independent call can still supply valid evidence.
/// Only verified priced outcomes reach the consumer.
pub fn select_priced<I>(inputs: I) -> Vec<(String, CheckId, i128)>
where
    I: IntoIterator<Item = (String, CheckId, LambdaEvidence, LambdaRates, i128)>,
{
    struct SeenInput {
        subject: String,
        check: CheckId,
        evidence: LambdaEvidence,
        rates: LambdaRates,
        threshold: i128,
        conflict: bool,
    }

    let mut seen: Vec<SeenInput> = Vec::new();
    for (subject, check, evidence, rates, threshold) in inputs {
        if let Some(index) = seen
            .iter()
            .position(|entry| entry.subject == subject && entry.check == check)
        {
            let entry = &mut seen[index];
            if !same_relevant_evidence(check, &evidence, &entry.evidence)
                || rates != entry.rates
                || threshold != entry.threshold
            {
                entry.conflict = true;
            }
            continue;
        }
        seen.push(SeenInput {
            subject,
            check,
            evidence,
            rates,
            threshold,
            conflict: false,
        });
    }

    seen.into_iter()
        .filter_map(|entry| {
            if entry.conflict {
                return None;
            }
            match classify(entry.check, entry.evidence, entry.rates, entry.threshold) {
                Classification::Priced { monthly_savings } => {
                    Some((entry.subject, entry.check, monthly_savings))
                }
                _ => None,
            }
        })
        .collect()
}

/// Deployed resource kinds understood by this policy slice.
#[cfg(not(inventory_verus))]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LambdaKind {
    Function,
    Other,
}

/// The resolved pricing dependency must belong to the check being assessed.
#[cfg(not(inventory_verus))]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DependencyScope {
    MemoryGbSecond,
    EphemeralStorageGbSecond,
}

/// Static policy metadata for one stable check ID.
#[cfg(not(inventory_verus))]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct LambdaPolicy {
    pub check: CheckId,
    pub eligible_kind: LambdaKind,
    pub aws_source: &'static str,
    pub allocated_unit: &'static str,
    pub measured_unit: &'static str,
    pub billing_unit: &'static str,
    pub savings_unit: &'static str,
    pub evidenced_signal: &'static str,
    pub threshold_usd_micros: i128,
    pub lookback_seconds: i128,
    pub retention_seconds: i128,
    pub required_dependency_scope: DependencyScope,
    pub required_price_dimension_evidence: &'static str,
    pub exclusions: &'static str,
    pub remediation: &'static str,
}

#[cfg(not(inventory_verus))]
pub const LAMBDA_POLICIES: [LambdaPolicy; 2] = [
    LambdaPolicy {
        check: CheckId::LowMeasuredMemory,
        eligible_kind: LambdaKind::Function,
        aws_source: "AWS Lambda GetFunctionConfiguration + CloudWatch Lambda metrics",
        allocated_unit: "MB",
        measured_unit: "MB",
        billing_unit: "GB-second",
        savings_unit: "USD micros/month",
        evidenced_signal: "measured peak memory MB is below allocated memory MB",
        threshold_usd_micros: 100,
        lookback_seconds: 2_592_000,
        retention_seconds: 604_800,
        required_dependency_scope: DependencyScope::MemoryGbSecond,
        required_price_dimension_evidence: "price dimension description contains compute and not ephemeral storage",
        exclusions: "non-Function kinds, protected functions, retention, and active counterexamples",
        remediation: "right-size memory toward the evidenced peak; do not delete the function",
    },
    LambdaPolicy {
        check: CheckId::OverallocatedEphemeralStorage,
        eligible_kind: LambdaKind::Function,
        aws_source: "AWS Lambda GetFunctionConfiguration + CloudWatch Lambda metrics",
        allocated_unit: "MB",
        measured_unit: "MB",
        billing_unit: "GB-second",
        savings_unit: "USD micros/month",
        evidenced_signal: "measured peak ephemeral storage MB is below allocated ephemeral storage MB",
        threshold_usd_micros: 100,
        lookback_seconds: 2_592_000,
        retention_seconds: 604_800,
        required_dependency_scope: DependencyScope::EphemeralStorageGbSecond,
        required_price_dimension_evidence: "price dimension description contains ephemeral and storage and not compute",
        exclusions: "non-Function kinds, protected functions, retention, and active counterexamples",
        remediation: "right-size ephemeral storage toward the evidenced peak; retain required /tmp data",
    },
];

#[cfg(not(inventory_verus))]
impl CheckId {
    /// Return the single authoritative policy row for this check.
    pub const fn policy(&self) -> &'static LambdaPolicy {
        match self {
            CheckId::LowMeasuredMemory => &LAMBDA_POLICIES[0],
            CheckId::OverallocatedEphemeralStorage => &LAMBDA_POLICIES[1],
        }
    }
}

/// Raw adapter observation. Every required quantity is optional at this trust
/// boundary; absence remains unknown rather than becoming zero.
#[cfg(not(inventory_verus))]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct LambdaObservation {
    pub allocated_memory_mb: Option<i128>,
    pub measured_memory_mb: Option<i128>,
    pub allocated_storage_mb: Option<i128>,
    pub measured_storage_mb: Option<i128>,
    pub billed_gb_seconds: Option<i128>,
    pub observation_seconds: Option<i128>,
}

/// One deployed Lambda subject/check row consumed by [`assess_lambda`].
#[cfg(not(inventory_verus))]
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct LambdaInput {
    pub subject: String,
    pub check: CheckId,
    pub kind: LambdaKind,
    pub evidence: LambdaObservation,
    pub rates: LambdaRates,
    pub dependency_scope: Option<DependencyScope>,
    pub deployed_age_seconds: Option<i128>,
    pub protected: bool,
}

/// One final subject/check result. The input is retained so consumers can
/// inspect the exact evidence and explicit unpriced outcome.
#[cfg(not(inventory_verus))]
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct LambdaResult {
    input: LambdaInput,
    classification: Classification,
    conflict: bool,
    blocked: bool,
    not_assessed: Option<NotAssessedReason>,
}

#[cfg(not(inventory_verus))]
impl LambdaResult {
    pub fn input(&self) -> &LambdaInput {
        &self.input
    }

    pub fn classification(&self) -> Classification {
        self.classification
    }

    pub fn monthly_savings(&self) -> Option<i128> {
        self.classification.monthly_savings()
    }
}

/// Completed pure assessment. Publication is derived only after every input
/// has been merged, so an adverse repeat cannot leave a stale priced row.
#[cfg(not(inventory_verus))]
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct LambdaAssessment {
    items: Vec<LambdaResult>,
}

#[cfg(not(inventory_verus))]
fn cleanup_excluded(input: &LambdaInput, policy: &LambdaPolicy) -> bool {
    input.protected
        || match input.deployed_age_seconds {
            Some(age) => age < policy.retention_seconds,
            None => false,
        }
}

#[cfg(not(inventory_verus))]
impl LambdaAssessment {
    /// All final subject/check outcomes, including explicit non-matches.
    pub fn items(&self) -> &[LambdaResult] {
        &self.items
    }

    /// Consumer matches: priced and explicitly unpriced outcomes, but no
    /// below-threshold row, active counterexample, wrong kind, protection, or
    /// retention exclusion.
    pub fn recommendations(&self) -> impl Iterator<Item = &LambdaResult> {
        self.items.iter().filter(|item| {
            !cleanup_excluded(item.input(), item.input().check.policy())
                && matches!(
                    item.classification,
                    Classification::Priced { .. } | Classification::NotAssessed(_)
                )
        })
    }

    /// Only authentic priced components are published as savings.
    pub fn publication(&self) -> impl Iterator<Item = &LambdaResult> {
        self.items
            .iter()
            .filter(|item| matches!(item.classification, Classification::Priced { .. }))
    }
}

#[cfg(not(inventory_verus))]
fn unused_dimension(value: Option<i128>) -> i128 {
    match value {
        Some(value) => value,
        None => 0,
    }
}

#[cfg(not(inventory_verus))]
fn complete_evidence(
    check: CheckId,
    observation: &LambdaObservation,
) -> Result<LambdaEvidence, NotAssessedReason> {
    let (allocated, measured) = match check {
        CheckId::LowMeasuredMemory => (
            observation.allocated_memory_mb,
            observation.measured_memory_mb,
        ),
        CheckId::OverallocatedEphemeralStorage => (
            observation.allocated_storage_mb,
            observation.measured_storage_mb,
        ),
    };
    let allocated = allocated.ok_or(NotAssessedReason::MissingEvidence)?;
    let measured = measured.ok_or(NotAssessedReason::MissingEvidence)?;
    let billed_gb_seconds = observation
        .billed_gb_seconds
        .ok_or(NotAssessedReason::MissingEvidence)?;
    let observation_seconds = observation
        .observation_seconds
        .ok_or(NotAssessedReason::MissingObservation)?;
    // The classifier reads only the selected dimensions. Neutral values for
    // the other ID's dimensions keep the two checks independent; the raw
    // observation returned to consumers still records their actual absence.
    Ok(LambdaEvidence {
        allocated_memory_mb: match check {
            CheckId::LowMeasuredMemory => allocated,
            CheckId::OverallocatedEphemeralStorage => {
                unused_dimension(observation.allocated_memory_mb)
            }
        },
        measured_memory_mb: match check {
            CheckId::LowMeasuredMemory => measured,
            CheckId::OverallocatedEphemeralStorage => {
                unused_dimension(observation.measured_memory_mb)
            }
        },
        allocated_storage_mb: match check {
            CheckId::LowMeasuredMemory => unused_dimension(observation.allocated_storage_mb),
            CheckId::OverallocatedEphemeralStorage => allocated,
        },
        measured_storage_mb: match check {
            CheckId::LowMeasuredMemory => unused_dimension(observation.measured_storage_mb),
            CheckId::OverallocatedEphemeralStorage => measured,
        },
        billed_gb_seconds,
        observation_seconds,
    })
}

#[cfg(not(inventory_verus))]
fn classify_input(input: &LambdaInput) -> Classification {
    let policy = input.check.policy();
    if input.subject.is_empty() {
        return Classification::NotAssessed(NotAssessedReason::MissingSubject);
    }
    if input.kind != policy.eligible_kind {
        return Classification::NotEligible;
    }
    if policy.threshold_usd_micros < 0
        || policy.lookback_seconds <= 0
        || policy.retention_seconds < 0
    {
        return Classification::NotAssessed(NotAssessedReason::InvalidPolicy);
    }
    // Known cleanup exclusions win over missing or malformed pricing evidence.
    // In particular, a protected function must never become a recommendation
    // merely because its rate is unresolved.
    if input.protected {
        return Classification::NotEligible;
    }
    let Some(deployed_age_seconds) = input.deployed_age_seconds else {
        return Classification::NotAssessed(NotAssessedReason::MissingDeployedAge);
    };
    if deployed_age_seconds < 0 {
        return Classification::NotAssessed(NotAssessedReason::InvalidQuantity);
    }
    if cleanup_excluded(input, policy) {
        return Classification::NotEligible;
    }
    let evidence = match complete_evidence(input.check, &input.evidence) {
        Ok(evidence) => evidence,
        Err(reason) => return Classification::NotAssessed(reason),
    };
    if input.dependency_scope.is_none() {
        return Classification::NotAssessed(NotAssessedReason::MissingDependencyScope);
    }
    if input.dependency_scope != Some(policy.required_dependency_scope) {
        return Classification::NotAssessed(NotAssessedReason::DependencyScopeMismatch);
    }
    if evidence.observation_seconds <= 0 {
        return Classification::NotAssessed(NotAssessedReason::MissingObservation);
    }
    if evidence.observation_seconds < policy.lookback_seconds {
        return Classification::NotAssessed(NotAssessedReason::IncompleteLookback);
    }
    classify(
        input.check,
        evidence,
        input.rates,
        policy.threshold_usd_micros,
    )
}

#[cfg(not(inventory_verus))]
fn same_relevant_input(left: &LambdaInput, right: &LambdaInput) -> bool {
    let dimensions_match = match left.check {
        CheckId::LowMeasuredMemory => {
            left.evidence.allocated_memory_mb == right.evidence.allocated_memory_mb
                && left.evidence.measured_memory_mb == right.evidence.measured_memory_mb
        }
        CheckId::OverallocatedEphemeralStorage => {
            left.evidence.allocated_storage_mb == right.evidence.allocated_storage_mb
                && left.evidence.measured_storage_mb == right.evidence.measured_storage_mb
        }
    };
    dimensions_match
        && left.evidence.billed_gb_seconds == right.evidence.billed_gb_seconds
        && left.evidence.observation_seconds == right.evidence.observation_seconds
        && left.rates == right.rates
        && left.dependency_scope == right.dependency_scope
        && left.kind == right.kind
        && left.deployed_age_seconds == right.deployed_age_seconds
        && left.protected == right.protected
}

#[cfg(not(inventory_verus))]
fn merge_not_assessed(slot: &mut Option<NotAssessedReason>, reason: NotAssessedReason) {
    match *slot {
        None => *slot = Some(reason),
        Some(existing) if existing != reason => {
            *slot = Some(NotAssessedReason::ConflictingEvidence);
        }
        Some(_) => {}
    }
}

/// Assess deployed Lambda rows against the static policy table. Exact relevant
/// repeats are idempotent. Conflicting repeats become not-assessed; any active
/// counterexample or cleanup exclusion wins over an earlier priced row.
#[cfg(not(inventory_verus))]
pub fn assess_lambda<I>(inputs: I) -> LambdaAssessment
where
    I: IntoIterator<Item = LambdaInput>,
{
    let mut items: Vec<LambdaResult> = Vec::new();
    for input in inputs {
        let classification = classify_input(&input);
        if let Some(existing) = items
            .iter_mut()
            .find(|item| item.input.subject == input.subject && item.input.check == input.check)
        {
            if !same_relevant_input(&existing.input, &input) {
                existing.conflict = true;
            }
            if classification == Classification::NotEligible {
                existing.blocked = true;
            }
            if let Classification::NotAssessed(reason) = classification {
                merge_not_assessed(&mut existing.not_assessed, reason);
            }
            // Keep the latest observation visible while the merged outcome
            // remains fail-closed; an adverse repeat must not leave the first
            // successful evidence looking like the final accepted input.
            existing.input = input;
            continue;
        }
        let blocked = classification == Classification::NotEligible;
        let not_assessed = match classification {
            Classification::NotAssessed(reason) => Some(reason),
            _ => None,
        };
        items.push(LambdaResult {
            input,
            classification,
            conflict: false,
            blocked,
            not_assessed,
        });
    }
    for item in &mut items {
        if item.blocked {
            item.classification = Classification::NotEligible;
        } else if let Some(reason) = item.not_assessed {
            item.classification = Classification::NotAssessed(reason);
        } else if item.conflict {
            item.classification =
                Classification::NotAssessed(NotAssessedReason::ConflictingEvidence);
        }
    }
    LambdaAssessment { items }
}

#[cfg(test)]
mod tests {
    include!("wlambda03/tests.rs");
}
