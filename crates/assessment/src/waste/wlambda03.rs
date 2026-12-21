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
use crate::evidence::fact::{EvidenceReference, StableId};
#[cfg(not(inventory_verus))]
use crate::evidence::view::{AssessmentView, FindingView, SectionView};
#[cfg(not(inventory_verus))]
use crate::prices::{
    p01::Currency,
    p02::{PriceIndex, PriceInstant},
    rate::{RateQuery, resolve_rate},
};
#[cfg(not(inventory_verus))]
use crate::report::csv::savings::{
    BillingPeriod, SavingsInputError, SavingsProjectionError, SavingsRecommendationInput,
    encode_savings_csv,
};
#[cfg(not(inventory_verus))]
use inventory_core::inventory::{Region, ResourceKey};
#[cfg(inventory_verus)]
use vstd::prelude::*;

#[path = "wlambda03/flux_core.rs"]
mod flux_core;

#[cfg(inventory_verus)]
pub(super) use flux_core::{checked_scaled_numerator_spec, checked_waste_numerator_spec};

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
    verified_check: Option<CheckId>,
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
    /// Proof abstraction only: models a validated quote bound to `check`.
    pub(super) fn modeled_verified_quote_for(check: CheckId, rate: i128) -> Self {
        Self {
            verified_check: Some(check),
            verified_usd_scaled_units_per_gb_second: Some(rate),
        }
    }

    /// Proof abstraction only: an unscoped quote cannot authorize either check.
    pub fn modeled_verified_quote(rate: i128) -> Self {
        Self {
            verified_check: None,
            verified_usd_scaled_units_per_gb_second: Some(rate),
        }
    }

    pub fn unpriced() -> Self {
        Self {
            verified_check: None,
            verified_usd_scaled_units_per_gb_second: None,
        }
    }

    fn rate_for(&self, check: CheckId) -> Option<i128> {
        if self.verified_check == Some(check) {
            self.verified_usd_scaled_units_per_gb_second
        } else {
            None
        }
    }
}
#[cfg(inventory_verus)]
verus! {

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
        let rate = if rates.verified_check == Some(check) {
            rates.verified_usd_scaled_units_per_gb_second
        } else {
            None
        };
        match rate {
            None => Classification::NotAssessed(NotAssessedReason::MissingRate),
            Some(rate) if rate <= 0 => Classification::NotAssessed(NotAssessedReason::MissingRate),
            Some(_) if measured == allocated => Classification::NotEligible,
            Some(rate) => match flux_core::measured_delta_spec(
                e.billed_gb_seconds,
                allocated,
                measured,
                rate,
            ) {
                None => Classification::NotAssessed(NotAssessedReason::ArithmeticOverflow),
                Some(savings) if savings > 0 && savings >= threshold =>
                    Classification::Priced { monthly_savings: savings },
                Some(savings) => Classification::BelowThreshold { monthly_cost: savings },
            },
        }
    }
}

} // verus!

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
    if !flux_core::threshold_is_admissible(threshold) {
        return Classification::NotAssessed(NotAssessedReason::InvalidThreshold);
    }
    let quantities_admissible = match check {
        CheckId::LowMeasuredMemory => {
            flux_core::low_memory_quantities_admissible(allocated, measured, e.billed_gb_seconds)
        }
        CheckId::OverallocatedEphemeralStorage => {
            flux_core::ephemeral_storage_quantities_admissible(
                allocated,
                measured,
                e.billed_gb_seconds,
            )
        }
    };
    if !quantities_admissible {
        return Classification::NotAssessed(NotAssessedReason::InvalidQuantity);
    }
    if !flux_core::observation_is_admissible(e.observation_seconds) {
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
    let savings = match check {
        CheckId::LowMeasuredMemory => {
            flux_core::low_memory_delta(allocated, measured, e.billed_gb_seconds, rate)
        }
        CheckId::OverallocatedEphemeralStorage => {
            flux_core::ephemeral_storage_delta(allocated, measured, e.billed_gb_seconds, rate)
        }
    };
    let Some(savings) = savings else {
        return Classification::NotAssessed(NotAssessedReason::ArithmeticOverflow);
    };
    let passes_threshold = match check {
        CheckId::LowMeasuredMemory => flux_core::low_memory_threshold_passes(savings, threshold),
        CheckId::OverallocatedEphemeralStorage => {
            flux_core::storage_threshold_passes(savings, threshold)
        }
    };
    if passes_threshold {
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

/// Consume a batch of deployed Lambda observations through the same validated
/// assessment boundary used to build recommendations and savings publication.
/// Missing dependency scope, incomplete lookback, protection and retention are
/// applied before any priced result can be published.
#[cfg(not(inventory_verus))]
pub fn select_priced<I>(inputs: I) -> LambdaAssessment
where
    I: IntoIterator<Item = LambdaInput>,
{
    assess_lambda(inputs)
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
const LOW_MEASURED_MEMORY_POLICY: LambdaPolicy = LambdaPolicy {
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
};

#[cfg(not(inventory_verus))]
const OVERALLOCATED_EPHEMERAL_STORAGE_POLICY: LambdaPolicy = LambdaPolicy {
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
};

#[cfg(not(inventory_verus))]
pub const LAMBDA_POLICIES: [LambdaPolicy; 2] = [
    LOW_MEASURED_MEMORY_POLICY,
    OVERALLOCATED_EPHEMERAL_STORAGE_POLICY,
];

#[cfg(not(inventory_verus))]
impl CheckId {
    /// Return the single authoritative policy row for this check.
    pub const fn policy(&self) -> &'static LambdaPolicy {
        match self {
            CheckId::LowMeasuredMemory => &LOW_MEASURED_MEMORY_POLICY,
            CheckId::OverallocatedEphemeralStorage => &OVERALLOCATED_EPHEMERAL_STORAGE_POLICY,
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

/// Full resource and exact evidence identity bound to one assessment row.
/// The complete resource key prevents identical subject strings in distinct
/// account, region, or resource-kind scopes from being conflated.
#[cfg(not(inventory_verus))]
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct LambdaBinding {
    pub resource: ResourceKey,
    pub source: String,
    pub stable_id: StableId,
    pub evidence_reference: EvidenceReference,
    pub period: u64,
}

#[cfg(not(inventory_verus))]
impl LambdaBinding {
    fn matches_identity(&self, finding: &FindingView<'_>) -> bool {
        &self.resource == finding.resource()
            && self.resource.id.as_str().as_bytes() == finding.finding().subject_key()
            && self.source.as_bytes() == finding.finding().evidence_source()
            && self.stable_id == finding.stable_id()
    }

    fn matches_observation(&self, finding: &FindingView<'_>) -> bool {
        self.evidence_reference == finding.finding().selected_provenance().evidence_reference()
            && self.period == finding.finding().period()
    }
}

/// One deployed Lambda subject/check row consumed by [`assess_lambda`].
#[cfg(not(inventory_verus))]
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct LambdaInput {
    pub subject: String,
    /// Exact finding identity required before this outcome can reach a report.
    pub binding: Option<LambdaBinding>,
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
    let allocated_present = allocated.is_some();
    let measured_present = measured.is_some();
    let billed_present = observation.billed_gb_seconds.is_some();
    let required_evidence_present = match check {
        CheckId::LowMeasuredMemory => flux_core::memory_required_evidence_present(
            allocated_present,
            measured_present,
            billed_present,
        ),
        CheckId::OverallocatedEphemeralStorage => flux_core::storage_required_evidence_present(
            allocated_present,
            measured_present,
            billed_present,
        ),
    };
    if !required_evidence_present {
        return Err(NotAssessedReason::MissingEvidence);
    }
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
fn same_assessment_subject(left: &LambdaInput, right: &LambdaInput) -> bool {
    if left.subject != right.subject || left.check != right.check {
        return false;
    }
    match (&left.binding, &right.binding) {
        (Some(left), Some(right)) => left.resource == right.resource,
        _ => true,
    }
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
        && left.binding == right.binding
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

/// Assess deployed Lambda rows against the static policy table. A bound subject
/// is keyed by its full resource identity and check; an unbound repeat cannot
/// establish a separate resource scope. Exact relevant repeats are idempotent.
/// Conflicting repeats become not-assessed; any active counterexample or cleanup
/// exclusion wins over an earlier priced row.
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
            .find(|item| same_assessment_subject(&item.input, &input))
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

#[cfg(not(inventory_verus))]
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SavingsRecommendation<'view> {
    check: CheckId,
    finding: FindingView<'view>,
    outcome: Classification,
}

#[cfg(not(inventory_verus))]
impl SavingsRecommendation<'_> {
    /// Resource identifier from the current bound finding.
    pub fn subject_id(&self) -> &str {
        self.finding.resource().id.as_str()
    }

    /// Stable check registration identifier carried by the finding.
    pub fn check_id(&self) -> &'static str {
        self.check.as_str()
    }

    /// Evidence reference from the finding's selected provenance.
    pub fn evidence_reference(&self) -> EvidenceReference {
        self.finding
            .finding()
            .selected_provenance()
            .evidence_reference()
    }

    /// Period of the finding's exact observation.
    pub fn evidence_period(&self) -> u64 {
        self.finding.finding().period()
    }

    /// Stable rule identifier bound to this recommendation.
    pub fn rule_id(&self) -> &[u8] {
        self.finding.finding().rule_id()
    }

    /// Positive monthly savings, only for a priced result.
    pub fn priced_monthly_savings_micros(&self) -> Option<i128> {
        match self.outcome {
            Classification::Priced { monthly_savings } if monthly_savings > 0 => {
                Some(monthly_savings)
            }
            _ => None,
        }
    }
}

#[cfg(not(inventory_verus))]
fn is_historical(view: &AssessmentView<'_>, finding: &FindingView<'_>) -> bool {
    view.historical_sections()
        .iter()
        .flat_map(|section| section.findings().iter())
        .any(|historical| historical.finding() == finding.finding())
}

#[cfg(not(inventory_verus))]
fn result_identity_matches(result: &LambdaResult, finding: &FindingView<'_>) -> bool {
    let Some(binding) = result.input().binding.as_ref() else {
        return false;
    };
    binding.resource.id.as_str() == result.input().subject.as_str()
        && finding.finding().rule_id() == result.input().check.as_str().as_bytes()
        && binding.matches_identity(finding)
}

#[cfg(not(inventory_verus))]
fn result_evidence_matches(result: &LambdaResult, finding: &FindingView<'_>) -> bool {
    result_identity_matches(result, finding)
        && result
            .input()
            .binding
            .as_ref()
            .is_some_and(|binding| binding.matches_observation(finding))
}

#[cfg(not(inventory_verus))]
fn source_link_matches(
    section: &SectionView<'_>,
    finding: &FindingView<'_>,
    source: &[u8],
) -> bool {
    section
        .source_links()
        .iter()
        .any(|link| link.resource() == finding.resource() && link.evidence_source() == source)
}

#[cfg(not(inventory_verus))]
fn finding_for_result<'view>(
    view: &AssessmentView<'view>,
    result: &LambdaResult,
) -> Option<FindingView<'view>> {
    let binding = result.input().binding.as_ref()?;
    let mut matches = view.sections().iter().flat_map(|section| {
        section.findings().iter().copied().filter(move |finding| {
            result_identity_matches(result, finding)
                && source_link_matches(section, finding, binding.source.as_bytes())
                && !is_historical(view, finding)
        })
    });
    let finding = matches.next()?;
    if matches.next().is_some() || !result_evidence_matches(result, &finding) {
        return None;
    }
    Some(finding)
}

/// Join outcomes to their exact current-view finding. Unbound results, stale
/// findings, and ambiguous matches are omitted rather than guessed.
#[cfg(not(inventory_verus))]
pub fn recommendations<'view>(
    view: &'view AssessmentView<'view>,
    assessment: &LambdaAssessment,
) -> Vec<SavingsRecommendation<'view>> {
    assessment
        .items()
        .iter()
        .filter(|result| {
            matches!(
                result.classification(),
                Classification::Priced { .. } | Classification::NotAssessed(_)
            )
        })
        .filter(|result| !cleanup_excluded(result.input(), result.input().check.policy()))
        .filter_map(|result| {
            Some(SavingsRecommendation {
                check: result.input().check,
                finding: finding_for_result(view, result)?,
                outcome: result.classification(),
            })
        })
        .collect()
}

#[cfg(not(inventory_verus))]
pub fn priced_amount_text(recommendation: &SavingsRecommendation<'_>) -> Option<String> {
    recommendation
        .priced_monthly_savings_micros()
        .map(format_priced_amount)
}

#[cfg(not(inventory_verus))]
fn format_priced_amount(micros: i128) -> String {
    let whole = micros / 1_000_000;
    let fraction = micros % 1_000_000;
    if fraction == 0 {
        format!("{whole}.00")
    } else {
        format!("{whole}.{:06}", fraction)
    }
}

#[cfg(not(inventory_verus))]
#[derive(Debug, thiserror::Error)]
pub enum LambdaReportError {
    #[error("Lambda savings input could not be validated: {0}")]
    Input(#[from] SavingsInputError),
    #[error("Lambda savings report could not be encoded: {0}")]
    Projection(#[from] SavingsProjectionError),
    #[error("unable to allocate Lambda savings report inputs")]
    Allocation,
    #[error("Lambda savings report exceeds the supported recommendation limit")]
    TooManyRecommendations,
}

#[cfg(not(inventory_verus))]
fn require_usd_currency(currency: &str) -> Result<(), SavingsInputError> {
    if currency == "USD" {
        Ok(())
    } else {
        Err(SavingsInputError::InvalidCurrency)
    }
}

fn outcome_amount_text(outcome: Classification) -> Result<Option<String>, SavingsInputError> {
    match outcome {
        Classification::Priced { monthly_savings } if monthly_savings <= 0 => {
            Err(SavingsInputError::InvalidAmount)
        }
        Classification::Priced { monthly_savings } => {
            Ok(Some(format_priced_amount(monthly_savings)))
        }
        Classification::NotAssessed(_) | Classification::BelowThreshold { .. } => Ok(None),
        Classification::NotEligible => Ok(None),
    }
}

/// Construct an existing report savings input only when the recommendation,
/// current finding, assessment result, and positive priced amount all agree.
#[cfg(not(inventory_verus))]
pub fn savings_input<'view, 'data>(
    view: &AssessmentView<'data>,
    assessment: &LambdaAssessment,
    recommendation: &SavingsRecommendation<'data>,
    amount: Option<&'view str>,
    currency: &'view str,
    billing_period: BillingPeriod,
) -> Result<Option<SavingsRecommendationInput<'view>>, SavingsInputError>
where
    'data: 'view,
{
    require_usd_currency(currency)?;
    if matches!(recommendation.outcome, Classification::Priced { monthly_savings } if monthly_savings <= 0)
    {
        return Err(SavingsInputError::InvalidAmount);
    }
    let bound_section = view.sections().iter().find(|section| {
        section
            .findings()
            .iter()
            .any(|finding| finding == &recommendation.finding)
    });
    let Some(bound_section) = bound_section else {
        return Ok(None);
    };
    if is_historical(view, &recommendation.finding)
        || !source_link_matches(
            bound_section,
            &recommendation.finding,
            recommendation.finding.finding().evidence_source(),
        )
    {
        return Ok(None);
    }
    let mut matching_results = assessment.items().iter().filter(|result| {
        result.input().check == recommendation.check
            && result_evidence_matches(result, &recommendation.finding)
            && result.input().binding.as_ref().is_some_and(|binding| {
                source_link_matches(
                    bound_section,
                    &recommendation.finding,
                    binding.source.as_bytes(),
                )
            })
    });
    let result = matching_results
        .next()
        .ok_or(SavingsInputError::InvalidAmount)?;
    if matching_results.next().is_some() {
        return Err(SavingsInputError::InvalidAmount);
    }
    let expected_finding =
        finding_for_result(view, result).ok_or(SavingsInputError::InvalidAmount)?;
    if recommendation.finding != expected_finding
        || recommendation.outcome != result.classification()
    {
        return Err(SavingsInputError::InvalidAmount);
    }
    let expected_amount = outcome_amount_text(recommendation.outcome)?;
    if amount != expected_amount.as_deref() {
        return Err(SavingsInputError::InvalidAmount);
    }
    if expected_amount.is_none() || !matches!(recommendation.outcome, Classification::Priced { .. })
    {
        return Ok(None);
    }
    SavingsRecommendationInput::new(expected_finding, amount, currency, billing_period).map(Some)
}

/// Build the existing savings CSV from finding-bound, authentic Lambda results.
/// No finding or savings claim is synthesized when the assessment has no
/// matching current observation; report-projection failures are preserved.
#[cfg(not(inventory_verus))]
pub fn savings_csv(
    view: &AssessmentView<'_>,
    safe_report: &crate::report::redaction::ShareSafeReport<'_>,
    assessment: &LambdaAssessment,
    currency: &str,
    billing_period: BillingPeriod,
) -> Result<String, LambdaReportError> {
    require_usd_currency(currency).map_err(LambdaReportError::Input)?;
    let recommendations = recommendations(view, assessment);
    if recommendations.len() > crate::report::csv::savings::MAX_SAVINGS_RECOMMENDATIONS {
        return Err(LambdaReportError::TooManyRecommendations);
    }
    let mut amounts = Vec::new();
    amounts
        .try_reserve_exact(recommendations.len())
        .map_err(|_| LambdaReportError::Allocation)?;
    for recommendation in &recommendations {
        amounts.push(priced_amount_text(recommendation));
    }
    let mut inputs = Vec::new();
    inputs
        .try_reserve_exact(recommendations.len())
        .map_err(|_| LambdaReportError::Allocation)?;
    for (recommendation, amount) in recommendations.iter().zip(&amounts) {
        if let Some(input) = savings_input(
            view,
            assessment,
            recommendation,
            amount.as_deref(),
            currency,
            billing_period,
        )? {
            inputs.push(input);
        }
    }
    encode_savings_csv(view, safe_report, &inputs).map_err(Into::into)
}

#[cfg(test)]
mod tests {
    include!("wlambda03/tests.rs");
}
