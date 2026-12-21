//! ws301 — S3 waste checks: `abandoned multipart bytes` and
//! `incomplete multipart policy gap`.
//!
//! Pure, deterministic, table-driven; no I/O. Pricing is joined only on proven
//! quantities: the regional AWS Price List is resolved at the supplied instant
//! for the supplied S3 SKU, dimensions, term and currency, then its dated
//! per-GiB-month standard-storage rate is multiplied by the incomplete bytes
//! (truncated down to whole GiB, so savings are never overstated). Missing required
//! evidence yields [`Classification::NotAssessed`] — never a zero, a negative,
//! or a fabricated savings claim.
//!
//! Each check ID is isolated:
//!
//! - [`CheckId::AbandonedMultipartBytes`] is the priced check: it only matches
//!   evidence that actually has incomplete multipart upload bytes older than
//!   the lookback, and emits only its own priced component (or an explicit
//!   unpriced reason).
//! - [`CheckId::IncompleteMultipartPolicyGap`] is a hygiene flag: a missing
//!   `AbortIncompleteMultipartUpload` lifecycle rule. It carries **no billing
//!   claim** — its [`Classification::PolicyGap`] outcome has no savings amount
//!   at all.
//! Price-index provenance is retained with every priced finding: source digest,
//! publication and source dates, exact SKU/dimension, term/applicability,
//! region, currency, effective rate date and tier.
//!
//! Protection / retention on a bucket never changes the computed bytes or
//! savings; it only controls cleanup guidance via [`cleanup_guidance`]. Unknown
//! protection yields [`CleanupGuidance::Unknown`], which never authorizes
//! guidance. The public [`assess_all`] intake preserves exact subject, evidence
//! and current-period identity, deduplicates only identical records, and
//! rejects conflicts without partial publication. [`assess_report`] projects
//! those outcomes to resource-keyed consumer findings, retaining price
//! provenance only for authorized savings and representing confirmed hygiene
//! gaps with an explicit non-billing treatment.
#![cfg_attr(inventory_verus, feature(proc_macro_hygiene))]

#[cfg(inventory_verus)]
use vstd::prelude::*;

#[cfg(not(inventory_verus))]
use crate::evidence::fact::EvidenceReference;
#[cfg(not(inventory_verus))]
use crate::prices::{
    p01::{Currency, DecimalScaled, Unit, UsageQuantity},
    p02::{PriceIndex, PriceInstant},
    quote::{
        ItemPricingError, ItemRateError, ItemRateQuery, RateCandidate, UnpricedReason,
        price_item_quantity,
    },
};
#[cfg(not(inventory_verus))]
use inventory_core::inventory::ResourceKey;
use inventory_fleet_core::Partition;

#[cfg(not(inventory_verus))]
#[path = "ws301/flux_core.rs"]
mod flux_core;
#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CheckId {
    AbandonedMultipartBytes,
    IncompleteMultipartPolicyGap,
}

#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct MultipartEvidence {
    pub incomplete_part_bytes: i128,
    pub oldest_part_age_days: Option<i128>,
    /// S3 ListMultipartUploads storage-class evidence; only standard storage is
    /// priced by this policy slice. None means the request did not prove class.
    pub standard_storage: Option<bool>,
    pub has_abort_rule: Option<bool>,
    /// True when bucket protection or retention prohibits cleanup.
    pub protection: Option<bool>,
}

#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct MultipartRates {
    // Native callers cannot synthesize a rate. Only the price-index resolver
    // below can create a priced value; Verus sees the abstract scalar model.
    #[cfg(inventory_verus)]
    pub standard_per_gib_month: Option<i128>,
    #[cfg(not(inventory_verus))]
    standard_per_gib_month: Option<i128>,
}

#[cfg(not(inventory_verus))]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct S3PriceContext<'a> {
    pub index: &'a PriceIndex,
    pub region: &'a inventory_core::inventory::Region,
    pub sku: &'a str,
    pub dimension_code: &'a str,
    /// Exact product dimensions selected from AWS Price List evidence.
    pub dimensions: &'a [(&'a str, &'a str)],
    pub term_attributes: &'a [(&'a str, &'a str)],
    pub applicable_to: &'a [&'a str],
    pub term_type: &'a str,
    pub currency: Currency,
    pub tier: u64,
    pub at: PriceInstant,
}

#[cfg(not(inventory_verus))]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ResolvedS3Price<'a> {
    pub source: &'a PriceIndex,
    pub source_date: crate::prices::p01::PriceDate,
    pub source_sha256: &'a [u8; 32],
    pub publication_timestamp: &'a str,
    pub sku: &'a str,
    pub dimension_code: &'a str,
    pub dimensions: &'a [(&'a str, &'a str)],
    pub region: &'a inventory_core::inventory::Region,
    pub term_attributes: &'a [(&'a str, &'a str)],
    pub applicable_to: &'a [&'a str],
    pub term_type: &'a str,
    pub tier: u64,
    pub currency: Currency,
    pub rate_date: crate::prices::p01::PriceDate,
    pub monthly_rate_scaled: i128,
    pub authorization: ResolvedRateFacts,
}

#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum NotAssessedReason {
    InvalidQuantity,
    InvalidRate,
    MissingRate,
    MissingAgeEvidence,
    MissingStorageClass,
    MissingPolicyEvidence,
    ArithmeticOverflow,
    MissingPriceIndex,
    InvalidPriceContext,
    UnpricedSku,
    UnpricedDimension,
    UnpricedTerm,
    UnpricedCurrency,
    UnpricedEffectiveDate,
    UnpricedTier,
    AmbiguousPrice,
    IncompatiblePriceUnit,
    UnsupportedStorageClass,
    PriceCalculation,
    UnsupportedRate,
    MissingPriceContext,
    PriceUnavailable,
}

#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Classification {
    Priced { monthly_savings: i128 },
    BelowThreshold { delta: i128 },
    PolicyGap,
    NotAssessed(NotAssessedReason),
    NotEligible,
}

#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CleanupGuidance {
    Allowed,
    Blocked,
    Unknown,
}

#[cfg(not(inventory_verus))]
pub use self::flux_core::BYTES_PER_GIB;
#[cfg(inventory_verus)]
pub const BYTES_PER_GIB: i128 = 1_073_741_824;

/// Final contract checks for a quote selected from the regional AWS S3 offer.
/// Native resolution supplies facts derived from the PriceIndex and selected
/// quote; the pure gate is shared with the Verus specification.
#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ResolvedRateFacts {
    pub aws_partition: bool,
    pub matching_region: bool,
    pub source_not_future: bool,
    pub exact_sku: bool,
    pub exact_dimension: bool,
    pub standard_storage: bool,
    pub exact_term: bool,
    pub usd_currency: bool,
    pub effective_at_observation: bool,
    pub gb_month_unit: bool,
    pub base_tier: bool,
}

#[cfg(inventory_verus)]
verus! {

pub open spec fn resolved_rate_admitted_spec(facts: ResolvedRateFacts) -> bool {
    facts.aws_partition && facts.matching_region && facts.source_not_future && facts.exact_sku
        && facts.exact_dimension && facts.standard_storage && facts.exact_term && facts.usd_currency
        && facts.effective_at_observation && facts.gb_month_unit && facts.base_tier
}

} // verus!
#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(admitted => ensures
    admitted == resolved_rate_admitted_spec(facts),
))]
pub fn resolved_rate_admitted(facts: ResolvedRateFacts) -> bool {
    facts.aws_partition
        && facts.matching_region
        && facts.source_not_future
        && facts.exact_sku
        && facts.exact_dimension
        && facts.standard_storage
        && facts.exact_term
        && facts.usd_currency
        && facts.effective_at_observation
        && facts.gb_month_unit
        && facts.base_tier
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(rate => ensures
    rate == if resolved_rate_admitted_spec(facts) { Some(monthly_rate_scaled) } else { None },
))]
pub fn authorized_monthly_rate(
    facts: ResolvedRateFacts,
    monthly_rate_scaled: i128,
) -> Option<i128> {
    if resolved_rate_admitted(facts) {
        Some(monthly_rate_scaled)
    } else {
        None
    }
}

#[cfg(all(not(inventory_verus), any(test, kani)))]
impl MultipartRates {
    pub(crate) const fn test_rate(rate: i128) -> Self {
        Self {
            standard_per_gib_month: Some(rate),
        }
    }
}

#[cfg(not(inventory_verus))]
impl MultipartRates {
    const fn unpriced() -> Self {
        Self {
            standard_per_gib_month: None,
        }
    }

    fn from_resolved(price: ResolvedS3Price<'_>) -> Self {
        Self {
            standard_per_gib_month: authorized_monthly_rate(
                price.authorization,
                price.monthly_rate_scaled,
            ),
        }
    }
}

#[cfg(not(inventory_verus))]
impl CheckId {
    pub const fn as_str(&self) -> &'static str {
        match self {
            CheckId::AbandonedMultipartBytes => "ws301.abandoned_multipart_bytes",
            CheckId::IncompleteMultipartPolicyGap => "ws301.incomplete_multipart_policy_gap",
        }
    }

    pub fn policy(&self) -> &'static PolicySpec {
        let [abandoned, policy_gap] = &POLICY_TABLE;
        match self {
            CheckId::AbandonedMultipartBytes => abandoned,
            CheckId::IncompleteMultipartPolicyGap => policy_gap,
        }
    }
}

/// Consumer-visible policy metadata. The intake iterates this table so each
/// observation is assessed and projected through exactly the same policy slice.
#[cfg(not(inventory_verus))]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct PolicySpec {
    pub check_id: CheckId,
    pub eligible_kind: &'static str,
    pub aws_source: &'static str,
    pub units: &'static str,
    pub evidenced_signal: &'static str,
    pub threshold: &'static str,
    pub lookback: &'static str,
    pub exclusions: &'static str,
    pub remediation: &'static str,
}

#[cfg(not(inventory_verus))]
pub static POLICY_TABLE: [PolicySpec; 2] = [
    PolicySpec {
        check_id: CheckId::AbandonedMultipartBytes,
        eligible_kind: "AWS::S3::Bucket",
        aws_source: "S3 ListMultipartUploads (bytes, age, storage class), ListParts, and regional AWS Price List offer",
        units: "incomplete bytes; whole GiB-month; USD scaled by 10^10 per month",
        evidenced_signal: "positive incomplete_part_bytes, Standard storage class, and oldest_part_age_days at or beyond lookback",
        threshold: "price only when monthly delta is positive and >= configured threshold (10^-10 USD)",
        lookback: "oldest_part_age_days >= configured lookback_days",
        exclusions: "zero bytes or younger parts are not eligible; missing evidence is not assessed",
        remediation: "review then abort abandoned parts; add an AbortIncompleteMultipartUpload rule",
    },
    PolicySpec {
        check_id: CheckId::IncompleteMultipartPolicyGap,
        eligible_kind: "AWS::S3::Bucket",
        aws_source: "S3 GetBucketLifecycleConfiguration",
        units: "has_abort_rule Boolean; hygiene only, with no billing units",
        evidenced_signal: "has_abort_rule == Some(false)",
        threshold: "not applicable; never produces a priced component",
        lookback: "not applicable",
        exclusions: "an observed abort rule is not eligible; unknown policy evidence is not assessed",
        remediation: "add AbortIncompleteMultipartUpload after protection and retention review",
    },
];

#[cfg(inventory_verus)]
verus! {

pub open spec fn quantities_valid_spec(ev: MultipartEvidence) -> bool {
    ev.incomplete_part_bytes >= 0 && match ev.oldest_part_age_days {
        Some(age) => age >= 0,
        None => true,
    }
}

pub open spec fn rates_valid_spec(rates: MultipartRates) -> bool {
    match rates.standard_per_gib_month {
        Some(rate) => rate >= 0,
        None => true,
    }
}

pub open spec fn size_gib_spec(bytes: int) -> int {
    bytes / BYTES_PER_GIB as int
}

/// The mathematical product is returned only when checked i128 multiplication
/// can represent it; overflow is an explicit assessment outcome.
pub open spec fn abandoned_delta_spec(bytes: i128, rate: i128) -> Result<i128, NotAssessedReason> {
    let delta = size_gib_spec(bytes as int) * (rate as int);
    if i128::MIN as int <= delta && delta <= i128::MAX as int {
        Ok(delta as i128)
    } else {
        Err(NotAssessedReason::ArithmeticOverflow)
    }
}

pub open spec fn threshold_classification_spec(delta: i128, threshold: i128) -> Classification {
    if delta > 0 && delta >= threshold {
        Classification::Priced { monthly_savings: delta }
    } else {
        Classification::BelowThreshold { delta }
    }
}

pub open spec fn classify_policy_gap_spec(ev: MultipartEvidence) -> Classification {
    match ev.has_abort_rule {
        None => Classification::NotAssessed(NotAssessedReason::MissingPolicyEvidence),
        Some(true) => Classification::NotEligible,
        Some(false) => Classification::PolicyGap,
    }
}

pub open spec fn rate_absence_reason_spec(price_context_present: bool) -> NotAssessedReason {
    if price_context_present {
        NotAssessedReason::MissingRate
    } else {
        NotAssessedReason::MissingPriceContext
    }
}

pub open spec fn classify_abandoned_spec(
    ev: MultipartEvidence,
    rates: MultipartRates,
    lookback_days: i128,
    threshold: i128,
) -> Classification {
    if !quantities_valid_spec(ev) {
        Classification::NotAssessed(NotAssessedReason::InvalidQuantity)
    } else if ev.incomplete_part_bytes == 0 {
        Classification::NotEligible
    } else if ev.standard_storage == None {
        Classification::NotAssessed(NotAssessedReason::MissingStorageClass)
    } else if ev.standard_storage == Some(false) {
        Classification::NotEligible
    } else if !rates_valid_spec(rates) {
        Classification::NotAssessed(NotAssessedReason::InvalidRate)
    } else {
        match ev.oldest_part_age_days {
            None => Classification::NotAssessed(NotAssessedReason::MissingAgeEvidence),
            Some(age) => {
                if age < lookback_days {
                    Classification::NotEligible
                } else {
                    match rates.standard_per_gib_month {
                        None => Classification::NotAssessed(NotAssessedReason::MissingRate),
                        Some(rate) => match abandoned_delta_spec(ev.incomplete_part_bytes, rate) {
                            Ok(delta) => threshold_classification_spec(delta, threshold),
                            Err(reason) => Classification::NotAssessed(reason),
                        },
                    }
                }
            },
        }
    }
}

pub open spec fn classify_spec(
    check: CheckId,
    ev: MultipartEvidence,
    rates: MultipartRates,
    lookback_days: i128,
    threshold: i128,
) -> Classification {
    match check {
        CheckId::AbandonedMultipartBytes => {
            classify_abandoned_spec(ev, rates, lookback_days, threshold)
        },
        CheckId::IncompleteMultipartPolicyGap => classify_policy_gap_spec(ev),
    }
}

pub open spec fn cleanup_guidance_spec(protection: Option<bool>) -> CleanupGuidance {
    match protection {
        Some(false) => CleanupGuidance::Allowed,
        Some(true) => CleanupGuidance::Blocked,
        None => CleanupGuidance::Unknown,
    }
}

pub open spec fn either_side(delta: i128, threshold: i128) -> bool {
    match threshold_classification_spec(delta, threshold) {
        Classification::Priced { monthly_savings } => {
            monthly_savings == delta && delta > 0 && delta >= threshold
        },
        Classification::BelowThreshold { delta: d } => {
            d == delta && (delta <= 0 || delta < threshold)
        },
        _ => false,
    }
}

} // verus!
#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    result == if quantities_valid_spec(ev) {
        Ok(())
    } else {
        Err(NotAssessedReason::InvalidQuantity)
    },
))]
fn validate_quantities(ev: MultipartEvidence) -> Result<(), NotAssessedReason> {
    if ev.incomplete_part_bytes < 0 || ev.oldest_part_age_days.is_some_and(|age| age < 0) {
        return Err(NotAssessedReason::InvalidQuantity);
    }
    Ok(())
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    result == if rates_valid_spec(rates) {
        Ok(())
    } else {
        Err(NotAssessedReason::InvalidRate)
    },
))]
fn validate_rates(rates: MultipartRates) -> Result<(), NotAssessedReason> {
    if rates.standard_per_gib_month.is_some_and(|rate| rate < 0) {
        return Err(NotAssessedReason::InvalidRate);
    }
    Ok(())
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => requires
    bytes >= 0,
    ensures result as int == size_gib_spec(bytes as int),
))]
fn size_gib(bytes: i128) -> i128 {
    #[cfg(inventory_verus)]
    {
        bytes / BYTES_PER_GIB
    }
    #[cfg(not(inventory_verus))]
    {
        flux_core::size_gib(bytes)
    }
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => requires
    bytes >= 0,
    ensures result == abandoned_delta_spec(bytes, rate),
))]
fn abandoned_delta(bytes: i128, rate: i128) -> Result<i128, NotAssessedReason> {
    #[cfg(inventory_verus)]
    {
        size_gib(bytes)
            .checked_mul(rate)
            .ok_or(NotAssessedReason::ArithmeticOverflow)
    }
    #[cfg(not(inventory_verus))]
    {
        flux_core::monthly_delta(bytes, rate).ok_or(NotAssessedReason::ArithmeticOverflow)
    }
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    result == threshold_classification_spec(delta, threshold),
))]
pub fn threshold_classification(delta: i128, threshold: i128) -> Classification {
    #[cfg(inventory_verus)]
    let threshold_met = delta > 0 && delta >= threshold;
    #[cfg(not(inventory_verus))]
    let threshold_met = flux_core::threshold_met(delta, threshold);
    if threshold_met {
        Classification::Priced {
            monthly_savings: delta,
        }
    } else {
        Classification::BelowThreshold { delta }
    }
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    result == classify_policy_gap_spec(ev),
))]
fn classify_policy_gap(ev: MultipartEvidence) -> Classification {
    #[cfg(inventory_verus)]
    {
        match ev.has_abort_rule {
            None => Classification::NotAssessed(NotAssessedReason::MissingPolicyEvidence),
            Some(true) => Classification::NotEligible,
            Some(false) => Classification::PolicyGap,
        }
    }
    #[cfg(not(inventory_verus))]
    {
        match flux_core::policy_gap_outcome(match ev.has_abort_rule {
            None => 0,
            Some(true) => 1,
            Some(false) => 2,
        }) {
            1 => Classification::NotAssessed(NotAssessedReason::MissingPolicyEvidence),
            0 => Classification::NotEligible,
            2 => Classification::PolicyGap,
            _ => Classification::NotAssessed(NotAssessedReason::MissingPolicyEvidence),
        }
    }
}

#[cfg(inventory_verus)]
verus! {

pub open spec fn storage_valid_spec(ev: MultipartEvidence) -> bool {
    ev.standard_storage == Some(true)
}

} // verus!
#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    result == classify_abandoned_spec(ev, rates, lookback_days, threshold),
))]
fn classify_abandoned_multipart_bytes(
    ev: MultipartEvidence,
    rates: MultipartRates,
    lookback_days: i128,
    threshold: i128,
) -> Classification {
    #[cfg(inventory_verus)]
    {
        if let Err(reason) = validate_quantities(ev) {
            return Classification::NotAssessed(reason);
        }
        if ev.incomplete_part_bytes == 0 {
            return Classification::NotEligible;
        }
        match ev.standard_storage {
            None => return Classification::NotAssessed(NotAssessedReason::MissingStorageClass),
            Some(false) => return Classification::NotEligible,
            Some(true) => {}
        }
        if let Err(reason) = validate_rates(rates) {
            return Classification::NotAssessed(reason);
        }
        let age = match ev.oldest_part_age_days {
            Some(age) => age,
            None => return Classification::NotAssessed(NotAssessedReason::MissingAgeEvidence),
        };
        if age < lookback_days {
            return Classification::NotEligible;
        }
        let rate = match rates.standard_per_gib_month {
            Some(rate) => rate,
            None => return Classification::NotAssessed(NotAssessedReason::MissingRate),
        };
        return match abandoned_delta(ev.incomplete_part_bytes, rate) {
            Ok(delta) => threshold_classification(delta, threshold),
            Err(reason) => Classification::NotAssessed(reason),
        };
    }
    #[cfg(not(inventory_verus))]
    let bytes = ev.incomplete_part_bytes;
    #[cfg(not(inventory_verus))]
    let storage = match ev.standard_storage {
        None => 0,
        Some(false) => 1,
        Some(true) => 2,
    };
    #[cfg(not(inventory_verus))]
    let age = ev.oldest_part_age_days.unwrap_or(0);
    #[cfg(not(inventory_verus))]
    let rate = rates.standard_per_gib_month.unwrap_or(0);
    #[cfg(not(inventory_verus))]
    match flux_core::abandoned_gate(
        bytes,
        storage,
        ev.oldest_part_age_days.is_some(),
        age,
        lookback_days,
        rates.standard_per_gib_month.is_some(),
        rate,
    ) {
        #[cfg(not(inventory_verus))]
        1 => {
            return Classification::NotAssessed(match validate_quantities(ev) {
                Err(reason) => reason,
                Ok(()) => NotAssessedReason::InvalidQuantity,
            });
        }
        #[cfg(not(inventory_verus))]
        2 | 4 | 7 => return Classification::NotEligible,
        #[cfg(not(inventory_verus))]
        3 => return Classification::NotAssessed(NotAssessedReason::MissingStorageClass),
        #[cfg(not(inventory_verus))]
        5 => {
            return Classification::NotAssessed(match validate_rates(rates) {
                Err(reason) => reason,
                Ok(()) => NotAssessedReason::InvalidRate,
            });
        }
        #[cfg(not(inventory_verus))]
        6 => return Classification::NotAssessed(NotAssessedReason::MissingAgeEvidence),
        #[cfg(not(inventory_verus))]
        8 => return Classification::NotAssessed(NotAssessedReason::MissingRate),
        #[cfg(not(inventory_verus))]
        0 => {}
        #[cfg(not(inventory_verus))]
        _ => return Classification::NotAssessed(NotAssessedReason::InvalidQuantity),
    }
    #[cfg(not(inventory_verus))]
    let rate = rates.standard_per_gib_month.unwrap_or(0);
    #[cfg(not(inventory_verus))]
    match abandoned_delta(bytes, rate) {
        Ok(delta) => threshold_classification(delta, threshold),
        Err(reason) => Classification::NotAssessed(reason),
    }
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    result == classify_spec(check, ev, rates, lookback_days, threshold),
))]
pub fn classify(
    check: CheckId,
    ev: MultipartEvidence,
    rates: MultipartRates,
    lookback_days: i128,
    threshold: i128,
) -> Classification {
    match check {
        CheckId::AbandonedMultipartBytes => {
            classify_abandoned_multipart_bytes(ev, rates, lookback_days, threshold)
        }
        CheckId::IncompleteMultipartPolicyGap => classify_policy_gap(ev),
    }
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    result == cleanup_guidance_spec(protection),
))]
pub fn cleanup_guidance(protection: Option<bool>) -> CleanupGuidance {
    match protection {
        Some(false) => CleanupGuidance::Allowed,
        Some(true) => CleanupGuidance::Blocked,
        None => CleanupGuidance::Unknown,
    }
}

/// One exact, current observation presented to the public policy intake.
#[cfg(not(inventory_verus))]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct PolicyInput<'a> {
    /// Typed resource key; identity never relies on the display subject alone.
    pub resource: &'a ResourceKey,
    /// ResourceKey omits partition, so callers provide this scope explicitly.
    pub partition: Partition,
    pub subject: &'a str,
    pub evidence: &'a str,
    pub evidence_reference: EvidenceReference,
    pub observed_at_ms: u64,
    pub period: &'a str,
    pub observation: MultipartEvidence,
    pub price: Option<S3PriceContext<'a>>,
}

/// Typed policy output for the shared FindingLog/ViewBuilder owner. The shared
/// view files remain outside this module; this is their production-linked input.
#[cfg(not(inventory_verus))]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct PolicyOutput<'a> {
    pub check_id: CheckId,
    pub resource: &'a ResourceKey,
    pub partition: Partition,
    pub subject: &'a str,
    pub evidence: &'a str,
    pub evidence_reference: EvidenceReference,
    pub observed_at_ms: u64,
    pub period: &'a str,
    pub period_key: u64,
    pub classification: Classification,
    pub cleanup_guidance: CleanupGuidance,
    pub observation: MultipartEvidence,
    /// Exact regional price-index evidence is attached only to priced ID 1.
    /// The policy-gap ID never exposes billing evidence.
    pub price: Option<ResolvedS3Price<'a>>,
}

/// Why a finding has no billing claim; confirmed hygiene is distinct from
/// missing evidence and a priced result.
#[cfg(not(inventory_verus))]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum NoBillingReason {
    PolicyGapHygiene,
    Unassessed(NotAssessedReason),
}

/// Billing treatment is the single authoritative report outcome; monthly
/// savings always carry their resolved quote, while every other state carries
/// an explicit no-billing reason.
#[cfg(not(inventory_verus))]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BillingTreatment<'a> {
    MonthlySavings {
        amount: i128,
        price: ResolvedS3Price<'a>,
    },
    NoBilling(NoBillingReason),
}

/// Public report finding retaining same-scope resource and source evidence.
/// `MonthlySavings` is the sole billing-bearing variant; a confirmed policy
/// gap carries `PolicyGapHygiene` and cannot be serialized as zero savings.
#[cfg(not(inventory_verus))]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ReportFinding<'a> {
    pub check_id: CheckId,
    pub resource: &'a ResourceKey,
    pub partition: Partition,
    pub evidence: &'a str,
    pub evidence_reference: EvidenceReference,
    pub observed_at_ms: u64,
    pub period: &'a str,
    pub period_key: u64,
    pub billing: BillingTreatment<'a>,
    pub cleanup_guidance: CleanupGuidance,
    pub observation: MultipartEvidence,
}

#[cfg(not(inventory_verus))]
fn report_finding<'a>(output: PolicyOutput<'a>) -> Result<ReportFinding<'a>, IntakeError> {
    let billing = match output.classification {
        Classification::Priced { monthly_savings } => {
            let price = output.price.ok_or(IntakeError::MissingPriceForSavings)?;
            BillingTreatment::MonthlySavings {
                amount: monthly_savings,
                price,
            }
        }
        Classification::PolicyGap if output.price.is_none() => {
            BillingTreatment::NoBilling(NoBillingReason::PolicyGapHygiene)
        }
        Classification::NotAssessed(reason) if output.price.is_none() => {
            BillingTreatment::NoBilling(NoBillingReason::Unassessed(reason))
        }
        _ => return Err(IntakeError::UnexpectedPrice),
    };
    Ok(ReportFinding {
        check_id: output.check_id,
        resource: output.resource,
        partition: output.partition,
        evidence: output.evidence,
        evidence_reference: output.evidence_reference,
        observed_at_ms: output.observed_at_ms,
        period: output.period,
        period_key: output.period_key,
        billing,
        cleanup_guidance: output.cleanup_guidance,
        observation: output.observation,
    })
}

#[cfg(not(inventory_verus))]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum IntakeError {
    MissingIdentity,
    StalePeriod,
    ConflictingRecords,
    MissingPriceForSavings,
    UnexpectedPrice,
    Allocation,
}

#[cfg(not(inventory_verus))]
fn policy_output<'a>(
    input: PolicyInput<'a>,
    spec: &'static PolicySpec,
    classification: Classification,
    cleanup_guidance: CleanupGuidance,
    price: Option<ResolvedS3Price<'a>>,
    period_key: u64,
) -> PolicyOutput<'a> {
    PolicyOutput {
        check_id: spec.check_id,
        resource: input.resource,
        partition: input.partition,
        subject: input.subject,
        evidence: input.evidence,
        evidence_reference: input.evidence_reference,
        observed_at_ms: input.observed_at_ms,
        period: input.period,
        period_key,
        classification,
        cleanup_guidance,
        observation: input.observation,
        price,
    }
}

/// Map price-context availability to the explicit unpriced outcome. Shared
/// pure decision used at production intake and by the Verus model.
#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(reason => ensures
    reason == rate_absence_reason_spec(price_context_present),
))]
pub fn price_absence_reason(price_context_present: bool) -> NotAssessedReason {
    if price_context_present {
        NotAssessedReason::MissingRate
    } else {
        NotAssessedReason::MissingPriceContext
    }
}

fn period_key(period: &str) -> Option<u64> {
    let bytes: &[u8; 7] = period.as_bytes().try_into().ok()?;
    let [year_0, year_1, year_2, year_3, b'-', month_0, month_1] = *bytes else {
        return None;
    };
    if ![year_0, year_1, year_2, year_3, month_0, month_1]
        .iter()
        .all(u8::is_ascii_digit)
    {
        return None;
    }
    let year = [year_0, year_1, year_2, year_3]
        .into_iter()
        .try_fold(0u64, |value, digit| {
            value.checked_mul(10)?.checked_add(u64::from(digit - b'0'))
        })?;
    let month = u64::from(month_0 - b'0') * 10 + u64::from(month_1 - b'0');
    (year > 0 && (1..=12).contains(&month)).then(|| year * 100 + month)
}

fn month_start_ms(period_key: u64) -> Option<u64> {
    let year = i64::try_from(period_key / 100).ok()?;
    let month = i64::try_from(period_key % 100).ok()?;
    if year <= 0 || !(1..=12).contains(&month) {
        return None;
    }
    let prior_year = year.checked_sub(1)?;
    let leap_year = year % 4 == 0 && (year % 100 != 0 || year % 400 == 0);
    let month_days = [0i64, 31, 59, 90, 120, 151, 181, 212, 243, 273, 304, 334];
    let days_before_month = *month_days.get(usize::try_from(month - 1).ok()?)?;
    let leap_adjustment = if leap_year && month > 2 { 1 } else { 0 };
    let days_since_epoch = prior_year
        .checked_mul(365)?
        .checked_add(prior_year / 4)?
        .checked_sub(prior_year / 100)?
        .checked_add(prior_year / 400)?
        .checked_add(days_before_month)?
        .checked_add(leap_adjustment)?
        .checked_sub(719_162)?;
    u64::try_from(days_since_epoch.checked_mul(86_400_000)?).ok()
}

fn period_bounds_ms(period_key: u64) -> Option<(u64, u64)> {
    let month = period_key % 100;
    let next_period_key = if month == 12 {
        (period_key / 100)
            .checked_add(1)?
            .checked_mul(100)?
            .checked_add(1)?
    } else {
        period_key.checked_add(1)?
    };
    Some((
        month_start_ms(period_key)?,
        month_start_ms(next_period_key)?,
    ))
}

fn validate_input(input: &PolicyInput<'_>, current_period: &str) -> Result<u64, IntakeError> {
    if input.subject.is_empty()
        || input.evidence.is_empty()
        || input.resource.kind.as_str() != "AWS::S3::Bucket"
        || input.resource.account.as_str().is_empty()
        || input.resource.region.as_str().is_empty()
        || input.resource.id.as_str() != input.subject
        || !input
            .partition
            .accepts_region(input.resource.region.as_str())
        || input.evidence_reference.as_bytes() == &[0; 32]
        || input.observed_at_ms == 0
    {
        return Err(IntakeError::MissingIdentity);
    }
    let period_key = period_key(input.period).ok_or(IntakeError::MissingIdentity)?;
    let current_period_key = period_key(current_period).ok_or(IntakeError::MissingIdentity)?;
    if period_key != current_period_key {
        return Err(IntakeError::StalePeriod);
    }
    let (period_start_ms, next_period_start_ms) =
        period_bounds_ms(period_key).ok_or(IntakeError::MissingIdentity)?;
    if !(period_start_ms..next_period_start_ms).contains(&input.observed_at_ms) {
        return Err(IntakeError::StalePeriod);
    }
    Ok(period_key)
}

/// Assess both IDs for one exact current-period observation. This retains the
/// original per-check API; [`assess_all`] is the finding-publication boundary.
#[cfg(not(inventory_verus))]
pub fn assess<'a>(
    input: PolicyInput<'a>,
    current_period: &str,
    lookback_days: i128,
    threshold: i128,
) -> Result<[PolicyOutput<'a>; 2], IntakeError> {
    let period_key = validate_input(&input, current_period)?;
    let [abandoned, policy_gap] = &POLICY_TABLE;
    let guidance = cleanup_guidance(input.observation.protection);
    let resolution = input.price.map(|context| {
        if context.index.partition() != input.partition || context.region != &input.resource.region
        {
            Err(NotAssessedReason::InvalidPriceContext)
        } else {
            resolve_s3_price(context, current_period)
        }
    });
    let (rates, resolved_price, price_error) = match resolution {
        None => (
            MultipartRates::unpriced(),
            None,
            Some(price_absence_reason(false)),
        ),
        Some(Ok(price)) => (MultipartRates::from_resolved(price), Some(price), None),
        Some(Err(reason)) => (MultipartRates::unpriced(), None, Some(reason)),
    };
    let mut abandoned_result = classify(
        abandoned.check_id,
        input.observation,
        rates,
        lookback_days,
        threshold,
    );
    if matches!(
        abandoned_result,
        Classification::NotAssessed(NotAssessedReason::MissingRate)
    ) {
        abandoned_result =
            Classification::NotAssessed(price_error.unwrap_or(price_absence_reason(true)));
    }
    let price = if matches!(abandoned_result, Classification::Priced { .. }) {
        resolved_price
    } else {
        None
    };
    Ok([
        policy_output(
            input,
            abandoned,
            abandoned_result,
            guidance,
            price,
            period_key,
        ),
        policy_output(
            input,
            policy_gap,
            classify(
                policy_gap.check_id,
                input.observation,
                MultipartRates::unpriced(),
                lookback_days,
                threshold,
            ),
            guidance,
            None,
            period_key,
        ),
    ])
}

#[cfg(not(inventory_verus))]
fn inspect_price_contract(
    offer: &crate::prices::p02::SkuOffer,
    context: S3PriceContext<'_>,
    at: PriceInstant,
) -> Result<(bool, bool, bool), NotAssessedReason> {
    let mut matching_contract = false;
    let mut matching_date_and_unit = false;
    let mut matching_currency = false;
    let mut matching_other_unit = false;
    for (position, rate) in offer.rates().iter().enumerate() {
        if rate.dimension_code() != context.dimension_code || rate.term_type() != context.term_type
        {
            continue;
        }
        let metadata = offer
            .rate_metadata(position)
            .ok_or(NotAssessedReason::InvalidPriceContext)?;
        let term_matches = metadata.term_attributes().len() == context.term_attributes.len()
            && metadata.term_attributes().iter().all(|(key, value)| {
                context
                    .term_attributes
                    .iter()
                    .filter(|(expected_key, _)| *expected_key == key)
                    .count()
                    == 1
                    && context
                        .term_attributes
                        .contains(&(key.as_str(), value.as_str()))
            })
            && context
                .term_attributes
                .iter()
                .all(|(expected_key, expected_value)| {
                    metadata
                        .term_attributes()
                        .iter()
                        .filter(|(key, value)| key == expected_key && value == expected_value)
                        .count()
                        == 1
                });
        let applicability_matches = metadata.applies_to().len() == context.applicable_to.len()
            && metadata.applies_to().iter().all(|value| {
                context
                    .applicable_to
                    .iter()
                    .filter(|expected| *expected == value)
                    .count()
                    == 1
            })
            && context.applicable_to.iter().all(|expected| {
                metadata
                    .applies_to()
                    .iter()
                    .filter(|value| *value == expected)
                    .count()
                    == 1
            });
        if !term_matches || !applicability_matches {
            continue;
        }
        matching_contract = true;
        if rate.effective_interval().contains_instant(at) {
            let is_requested_currency = rate.amount().currency() == context.currency;
            if !is_requested_currency {
                continue;
            }
            matching_currency = true;
            match rate.as_rate() {
                Some(rate) if rate.unit() == Unit::GBMonth => {
                    matching_date_and_unit = true;
                }
                Some(_) => matching_other_unit = true,
                None => return Err(NotAssessedReason::UnsupportedStorageClass),
            }
        }
    }
    if !matching_date_and_unit && matching_other_unit {
        return Err(NotAssessedReason::IncompatiblePriceUnit);
    }
    Ok((matching_contract, matching_date_and_unit, matching_currency))
}
#[cfg(not(inventory_verus))]
fn valid_s3_price_dimensions(region: &str, dimensions: &[(&str, &str)]) -> bool {
    let region_count = dimensions
        .iter()
        .filter(|(key, _)| *key == "regionCode")
        .count();
    let service_count = dimensions
        .iter()
        .filter(|(key, _)| *key == "servicecode")
        .count();
    let has_expected_region = dimensions
        .iter()
        .any(|(key, value)| *key == "regionCode" && *value == region);
    let has_s3_service = dimensions
        .iter()
        .any(|(key, value)| *key == "servicecode" && *value == "AmazonS3");
    region_count == 1 && service_count == 1 && has_expected_region && has_s3_service
}

#[cfg(not(inventory_verus))]
fn price_in_period(at: PriceInstant, period: &str) -> bool {
    let bytes: &[u8; 7] = match period.as_bytes().try_into() {
        Ok(bytes) => bytes,
        Err(_) => return false,
    };
    let [year_0, year_1, year_2, year_3, b'-', month_0, month_1] = *bytes else {
        return false;
    };
    if ![year_0, year_1, year_2, year_3, month_0, month_1]
        .iter()
        .all(u8::is_ascii_digit)
    {
        return false;
    }
    let year = u16::from(year_0 - b'0') * 1_000
        + u16::from(year_1 - b'0') * 100
        + u16::from(year_2 - b'0') * 10
        + u16::from(year_3 - b'0');
    let month = (month_0 - b'0') * 10 + (month_1 - b'0');
    let date = at.date();
    month >= 1 && month <= 12 && date.year() == year && date.month() == month
}

#[cfg(not(inventory_verus))]
fn resolve_s3_price(
    context: S3PriceContext<'_>,
    current_period: &str,
) -> Result<ResolvedS3Price<'_>, NotAssessedReason> {
    if context.index.partition() != Partition::Aws
        || context.index.region() != context.region
        || context.index.source_date().parts() > context.at.date().parts()
        || context.at.second_of_day() >= 86_400
        || context.region.as_str().is_empty()
        || context.sku.is_empty()
        || context.dimension_code.is_empty()
        || context.term_type.is_empty()
        || context.dimensions.is_empty()
        || context
            .dimensions
            .iter()
            .any(|(key, value)| key.is_empty() || value.is_empty())
        || context
            .dimensions
            .iter()
            .enumerate()
            .any(|(position, (key, _))| {
                context.dimensions[..position]
                    .iter()
                    .any(|(prior, _)| prior == key)
            })
        || context
            .term_attributes
            .iter()
            .any(|(key, value)| key.is_empty() || value.is_empty())
        || context
            .term_attributes
            .iter()
            .enumerate()
            .any(|(position, (key, _))| {
                context.term_attributes[..position]
                    .iter()
                    .any(|(prior, _)| prior == key)
            })
        || context.applicable_to.iter().any(|value| value.is_empty())
        || context
            .applicable_to
            .iter()
            .enumerate()
            .any(|(position, value)| context.applicable_to[..position].contains(value))
    {
        return Err(NotAssessedReason::InvalidPriceContext);
    }
    if !valid_s3_price_dimensions(context.region.as_str(), context.dimensions) {
        return Err(NotAssessedReason::InvalidPriceContext);
    }
    if context.index.sku(context.sku, context.dimensions).is_none() {
        return Err(
            if context
                .index
                .products()
                .iter()
                .any(|offer| offer.sku() == context.sku)
            {
                NotAssessedReason::UnpricedDimension
            } else {
                NotAssessedReason::UnpricedSku
            },
        );
    }
    if context.currency != Currency::USD {
        return Err(NotAssessedReason::UnpricedCurrency);
    }
    let at = context.at;
    let matching_offer = context
        .index
        .sku(context.sku, context.dimensions)
        .ok_or(NotAssessedReason::UnpricedDimension)?;
    if matching_offer.sku() != context.sku
        || matching_offer.dimensions().iter().any(|(key, value)| {
            !context
                .dimensions
                .iter()
                .any(|(expected_key, expected_value)| {
                    expected_key == key && expected_value == value
                })
        })
        || matching_offer.dimensions().len() != context.dimensions.len()
    {
        return Err(NotAssessedReason::InvalidPriceContext);
    }
    if matching_offer.product_family() != Some("Storage")
        || !matching_offer
            .dimensions()
            .iter()
            .any(|(key, value)| key == "storageClass" && value == "General Purpose")
    {
        return Err(NotAssessedReason::UnsupportedStorageClass);
    }
    if context.tier != 0 {
        return Err(NotAssessedReason::UnpricedTier);
    }
    let (has_contract, has_covered_rate, has_usd_rate) =
        inspect_price_contract(matching_offer, context, at)?;
    if !has_contract {
        return Err(NotAssessedReason::UnpricedTerm);
    }
    if !has_usd_rate {
        return Err(NotAssessedReason::UnpricedCurrency);
    }
    if !has_covered_rate {
        return Err(NotAssessedReason::UnpricedEffectiveDate);
    }
    let candidate = [RateCandidate {
        sku: context.sku,
        dimension_code: context.dimension_code,
    }];
    let query = ItemRateQuery {
        partition: Partition::Aws,
        region: context.region,
        service_code: "AmazonS3",
        dimensions: context.dimensions,
        candidates: &candidate,
        term_attributes: context.term_attributes,
        applicable_to: context.applicable_to,
        term_type: context.term_type,
        currency: crate::prices::Currency::USD,
        at,
        tier: context.tier,
    };
    let quantity = UsageQuantity::new(Unit::GBMonth, DecimalScaled::from_scaled(10_000_000_000))
        .map_err(|_| NotAssessedReason::PriceCalculation)?;
    let quote =
        price_item_quantity(context.index, query, quantity).map_err(|error| match error {
            ItemPricingError::Selection(ItemRateError::Unpriced(UnpricedReason::SkuAbsent)) => {
                NotAssessedReason::UnpricedSku
            }
            ItemPricingError::Selection(ItemRateError::Unpriced(
                UnpricedReason::UnknownDimension | UnpricedReason::UnmatchedDimensions,
            )) => NotAssessedReason::UnpricedDimension,
            ItemPricingError::Selection(ItemRateError::Unpriced(UnpricedReason::TermAbsent)) => {
                NotAssessedReason::UnpricedTerm
            }
            ItemPricingError::Selection(ItemRateError::Unpriced(
                UnpricedReason::CurrencyAbsent,
            )) => NotAssessedReason::UnpricedCurrency,
            ItemPricingError::Selection(ItemRateError::Unpriced(
                UnpricedReason::EffectiveDateAbsent,
            )) => NotAssessedReason::UnpricedEffectiveDate,
            ItemPricingError::Selection(ItemRateError::Unpriced(UnpricedReason::TierAbsent)) => {
                NotAssessedReason::UnpricedTier
            }
            ItemPricingError::Selection(ItemRateError::Unpriced(
                UnpricedReason::AmbiguousSku
                | UnpricedReason::AmbiguousDimension
                | UnpricedReason::AmbiguousRate,
            )) => NotAssessedReason::AmbiguousPrice,
            ItemPricingError::Selection(ItemRateError::PartitionMismatch) => {
                NotAssessedReason::InvalidPriceContext
            }
            ItemPricingError::Selection(ItemRateError::RegionAbsent) => {
                NotAssessedReason::InvalidPriceContext
            }
            ItemPricingError::Selection(ItemRateError::TooManyCandidates) => {
                NotAssessedReason::InvalidPriceContext
            }
            ItemPricingError::Selection(ItemRateError::UnitMismatch) => {
                NotAssessedReason::IncompatiblePriceUnit
            }
            ItemPricingError::Selection(_) => NotAssessedReason::InvalidPriceContext,
            ItemPricingError::ProgressiveTierTotalRequired => NotAssessedReason::UnpricedTier,
            ItemPricingError::UnsupportedRate => NotAssessedReason::UnsupportedRate,
            ItemPricingError::Tiered(_) | ItemPricingError::Calculation(_) => {
                NotAssessedReason::PriceCalculation
            }
        })?;
    let selected = quote.selected();
    let selected_rate = selected.rate();
    if selected.candidate().sku != context.sku
        || selected.candidate().dimension_code != context.dimension_code
        || selected.offer().product_family() != Some("Storage")
        || selected.offer().dimensions().iter().any(|(key, value)| {
            !context
                .dimensions
                .iter()
                .any(|(expected_key, expected_value)| {
                    expected_key == key && expected_value == value
                })
        })
        || selected.offer().dimensions().len() != context.dimensions.len()
        || quote.priced().amount().currency() != context.currency
    {
        return Err(NotAssessedReason::InvalidPriceContext);
    }
    if selected_rate.amount().currency() != context.currency {
        return Err(NotAssessedReason::InvalidPriceContext);
    }
    if !selected_rate.effective_interval().contains_instant(at) {
        return Err(NotAssessedReason::UnpricedEffectiveDate);
    }
    if selected_rate.unit() != "GB-Mo" {
        return Err(NotAssessedReason::IncompatiblePriceUnit);
    }
    if !price_in_period(context.at, current_period) {
        return Err(NotAssessedReason::InvalidPriceContext);
    }
    let rate_facts = ResolvedRateFacts {
        aws_partition: context.index.partition() == Partition::Aws,
        matching_region: context.index.region() == context.region,
        source_not_future: context.index.source_date().parts() <= at.date().parts(),
        exact_sku: selected.candidate().sku == context.sku,
        exact_dimension: selected.candidate().dimension_code == context.dimension_code,
        standard_storage: selected.offer().product_family() == Some("Storage")
            && selected
                .offer()
                .dimensions()
                .iter()
                .any(|(key, value)| key == "storageClass" && value == "General Purpose"),
        exact_term: selected.rate().dimension_code() == context.dimension_code
            && selected.rate().term_type() == context.term_type,
        usd_currency: quote.priced().amount().currency() == Currency::USD
            && selected_rate.amount().currency() == Currency::USD,
        effective_at_observation: selected_rate.effective_interval().contains_instant(at),
        gb_month_unit: selected_rate.unit() == "GB-Mo",
        base_tier: context.tier == 0,
    };
    if !resolved_rate_admitted(rate_facts) {
        return Err(NotAssessedReason::InvalidPriceContext);
    }
    Ok(ResolvedS3Price {
        source: quote.source(),
        source_date: context.index.source_date(),
        source_sha256: context.index.source_sha256(),
        publication_timestamp: context.index.publication_timestamp(),
        sku: selected.candidate().sku,
        dimension_code: selected.candidate().dimension_code,
        dimensions: context.dimensions,
        region: context.region,
        term_attributes: context.term_attributes,
        applicable_to: context.applicable_to,
        term_type: context.term_type,
        tier: context.tier,
        currency: quote.priced().amount().currency(),
        rate_date: quote.priced().rate_date(),
        monthly_rate_scaled: quote.priced().amount().scaled_units(),
        authorization: rate_facts,
    })
}

#[cfg(not(inventory_verus))]
fn publishable(classification: Classification) -> bool {
    matches!(
        classification,
        Classification::Priced { .. } | Classification::PolicyGap | Classification::NotAssessed(_)
    )
}

#[cfg(not(inventory_verus))]
fn push_output<'a>(
    outputs: &mut Vec<PolicyOutput<'a>>,
    output: PolicyOutput<'a>,
) -> Result<(), IntakeError> {
    if let Some(existing) = outputs.iter().find(|existing| {
        existing.resource == output.resource
            && existing.partition == output.partition
            && existing.check_id == output.check_id
            && existing.period_key == output.period_key
    }) {
        if existing == &output {
            return Ok(());
        }
        return Err(IntakeError::ConflictingRecords);
    }
    outputs.push(output);
    Ok(())
}

/// Public consumer intake driven by [`POLICY_TABLE`]. Only matches and explicit
/// not-assessed outcomes are published; ineligible and below-threshold records
/// are not findings. Exact duplicates collapse to one output per subject and
/// ID. Any conflict or stale record rejects the whole batch without partial
/// publication.
#[cfg(not(inventory_verus))]
pub fn assess_all<'a>(
    inputs: &[PolicyInput<'a>],
    current_period: &str,
    lookback_days: i128,
    threshold: i128,
) -> Result<Vec<PolicyOutput<'a>>, IntakeError> {
    let capacity = inputs
        .len()
        .checked_mul(POLICY_TABLE.len())
        .ok_or(IntakeError::Allocation)?;
    let mut outputs = Vec::new();
    outputs
        .try_reserve_exact(capacity)
        .map_err(|_| IntakeError::Allocation)?;
    for input in inputs {
        for output in assess(*input, current_period, lookback_days, threshold)? {
            push_output(&mut outputs, output)?;
        }
    }
    outputs.retain(|output| publishable(output.classification));
    Ok(outputs)
}

/// Build consumer report findings through the complete public assessment path.
/// Confirmed policy gaps retain evidence with an explicit hygiene-only billing
/// treatment; ineligible records are never reported.
#[cfg(not(inventory_verus))]
pub fn assess_report<'a>(
    inputs: &[PolicyInput<'a>],
    current_period: &str,
    lookback_days: i128,
    threshold: i128,
) -> Result<Vec<ReportFinding<'a>>, IntakeError> {
    let capacity = inputs
        .len()
        .checked_mul(POLICY_TABLE.len())
        .ok_or(IntakeError::Allocation)?;
    let mut findings = Vec::new();
    findings
        .try_reserve_exact(capacity)
        .map_err(|_| IntakeError::Allocation)?;
    for input in inputs {
        for output in assess(*input, current_period, lookback_days, threshold)? {
            if publishable(output.classification) {
                push_report_finding(&mut findings, report_finding(output)?)?;
            }
        }
    }
    Ok(findings)
}

#[cfg(test)]
mod tests {
    use super::*;

    const THRESHOLD: i128 = 100;
    const LOOKBACK_DAYS: i128 = 30;
    const GIB: i128 = BYTES_PER_GIB;
    const S3_STANDARD_OFFER: &[u8] = br#"{"formatVersion":"v1.0","publicationDate":"2026-12-15T23:10:41Z","products":{"S3STANDARD":{"sku":"S3STANDARD","productFamily":"Storage","attributes":{"servicecode":"AmazonS3","regionCode":"us-east-1","storageClass":"General Purpose"}}},"terms":{"OnDemand":{"S3STANDARD":{"S3STANDARDTERM":{"offerTermCode":"S3STANDARDTERM","sku":"S3STANDARD","effectiveDate":"2026-12-01T00:00:00Z","priceDimensions":{"S3STANDARDTERM.MONTH":{"rateCode":"S3STANDARDTERM.MONTH","description":"Standard storage","unit":"GB-Mo","beginRange":"0","endRange":"Inf","appliesTo":[],"pricePerUnit":{"USD":"0.023"}}}}}}}}"#;

    fn test_price_context<'a>(
        index: &'a crate::prices::p02::PriceIndex,
        region: &'a inventory_core::inventory::Region,
    ) -> S3PriceContext<'a> {
        S3PriceContext {
            index,
            region,
            sku: "S3STANDARD",
            dimension_code: "S3STANDARDTERM.MONTH",
            dimensions: &[
                ("regionCode", "us-east-1"),
                ("servicecode", "AmazonS3"),
                ("storageClass", "General Purpose"),
            ],
            term_attributes: &[],
            applicable_to: &[],
            term_type: "OnDemand",
            currency: Currency::USD,
            tier: 0,
            at: PriceInstant::parse("2026-12-20T00:00:00Z").unwrap(),
        }
    }

    fn ev(
        bytes: i128,
        age: Option<i128>,
        abort_rule: Option<bool>,
        protection: Option<bool>,
    ) -> MultipartEvidence {
        MultipartEvidence {
            incomplete_part_bytes: bytes,
            oldest_part_age_days: age,
            standard_storage: Some(true),
            has_abort_rule: abort_rule,
            protection,
        }
    }

    fn bucket() -> &'static ResourceKey {
        static RESOURCE: std::sync::LazyLock<ResourceKey> =
            std::sync::LazyLock::new(|| ResourceKey {
                account: inventory_core::inventory::AccountId::parse("123456789012").unwrap(),
                region: inventory_core::inventory::Region::parse("us-east-1").unwrap(),
                kind: inventory_core::inventory::Kind::parse("AWS::S3::Bucket").unwrap(),
                id: inventory_core::inventory::ResourceId::parse("bucket-1").unwrap(),
            });
        &RESOURCE
    }

    #[test]
    fn priced_fixture_resolves_published_index_and_preserves_provenance() {
        let region = inventory_core::inventory::Region::parse("us-east-1").unwrap();
        let index = crate::prices::p02::ingest_offer_file(
            Partition::Aws,
            region.clone(),
            S3_STANDARD_OFFER,
        )
        .unwrap();
        let input = PolicyInput {
            resource: bucket(),
            partition: Partition::Aws,
            subject: "bucket-1",
            evidence: "evidence-a",
            evidence_reference: EvidenceReference::from_bytes([1; 32]),
            observed_at_ms: 1_797_724_800_000,
            period: "2026-12",
            observation: abandoned_ev(),
            price: Some(test_price_context(&index, &region)),
        };
        let outputs = assess(input, "2026-12", LOOKBACK_DAYS, 100).unwrap();
        assert_eq!(
            outputs[0].classification,
            Classification::Priced {
                monthly_savings: 11_500_000_000
            }
        );
        let price = outputs[0].price.unwrap();
        assert_eq!(price.monthly_rate_scaled, 230_000_000);
        assert_eq!(price.currency, Currency::USD);
        assert_eq!(
            price.source_date,
            crate::prices::p01::PriceDate::new(2026, 12, 15).unwrap()
        );
        assert_eq!(
            price.rate_date,
            crate::prices::p01::PriceDate::new(2026, 12, 1).unwrap()
        );
        assert_eq!(outputs[1].classification, Classification::PolicyGap);
        assert_eq!(outputs[1].price, None);
    }

    #[test]
    fn price_resolution_rejects_wrong_unit_and_missing_effective_rate() {
        let region = inventory_core::inventory::Region::parse("us-east-1").unwrap();
        let mut wrong_unit = S3_STANDARD_OFFER.to_vec();
        let from = b"GB-Mo";
        let position = wrong_unit
            .windows(from.len())
            .position(|window| window == from)
            .unwrap();
        wrong_unit.splice(position..position + from.len(), b"Bytes".iter().copied());
        let wrong_index =
            crate::prices::p02::ingest_offer_file(Partition::Aws, region.clone(), &wrong_unit)
                .unwrap();
        let input = PolicyInput {
            resource: bucket(),
            partition: Partition::Aws,
            subject: "bucket-1",
            evidence: "evidence-a",
            evidence_reference: EvidenceReference::from_bytes([1; 32]),
            observed_at_ms: 1_797_724_800_000,
            period: "2026-12",
            observation: abandoned_ev(),
            price: Some(test_price_context(&wrong_index, &region)),
        };
        let output = assess(input, "2026-12", LOOKBACK_DAYS, THRESHOLD).unwrap();
        assert_eq!(
            output[0].classification,
            Classification::NotAssessed(NotAssessedReason::IncompatiblePriceUnit)
        );
        assert_eq!(output[0].price, None);

        let expired = br#"{"formatVersion":"v1.0","publicationDate":"2026-12-15T23:10:41Z","products":{"S3STANDARD":{"sku":"S3STANDARD","productFamily":"Storage","attributes":{"servicecode":"AmazonS3","regionCode":"us-east-1","storageClass":"General Purpose"}}},"terms":{"OnDemand":{"S3STANDARD":{"S3STANDARDTERM":{"offerTermCode":"S3STANDARDTERM","sku":"S3STANDARD","effectiveDate":"2026-12-01T00:00:00Z","priceDimensions":{"S3STANDARDTERM.MONTH":{"rateCode":"S3STANDARDTERM.MONTH","description":"Standard storage","unit":"GB-Mo","beginRange":"0","endRange":"Inf","appliesTo":[],"pricePerUnit":{"USD":"0.023"}}}}}}}}"#;
        let expired_index =
            crate::prices::p02::ingest_offer_file(Partition::Aws, region.clone(), expired).unwrap();
        let mut context = test_price_context(&expired_index, &region);
        context.at = PriceInstant::parse("2027-01-01T00:00:00Z").unwrap();
        let input = PolicyInput {
            resource: bucket(),
            partition: Partition::Aws,
            subject: "bucket-1",
            evidence: "evidence-a",
            evidence_reference: EvidenceReference::from_bytes([1; 32]),
            observed_at_ms: 1_797_724_800_000,
            period: "2026-12",
            observation: abandoned_ev(),
            price: Some(context),
        };
        let output = assess(input, "2026-12", LOOKBACK_DAYS, THRESHOLD).unwrap();
        assert_eq!(
            output[0].classification,
            Classification::NotAssessed(NotAssessedReason::UnpricedEffectiveDate)
        );
        assert_eq!(output[0].price, None);
    }

    #[test]
    fn price_instant_must_match_current_period_label() {
        let region = inventory_core::inventory::Region::parse("us-east-1").unwrap();
        let january_offer = br#"{"formatVersion":"v1.0","publicationDate":"2027-01-15T23:10:41Z","products":{"S3STANDARD":{"sku":"S3STANDARD","productFamily":"Storage","attributes":{"servicecode":"AmazonS3","regionCode":"us-east-1","storageClass":"General Purpose"}}},"terms":{"OnDemand":{"S3STANDARD":{"S3STANDARDTERM":{"offerTermCode":"S3STANDARDTERM","sku":"S3STANDARD","effectiveDate":"2027-01-01T00:00:00Z","priceDimensions":{"S3STANDARDTERM.MONTH":{"rateCode":"S3STANDARDTERM.MONTH","description":"Standard storage","unit":"GB-Mo","beginRange":"0","endRange":"Inf","appliesTo":[],"pricePerUnit":{"USD":"0.023"}}}}}}}}"#;
        let index =
            crate::prices::p02::ingest_offer_file(Partition::Aws, region.clone(), january_offer)
                .unwrap();
        let input = PolicyInput {
            resource: bucket(),
            partition: Partition::Aws,
            subject: "bucket-1",
            evidence: "evidence-a",
            evidence_reference: EvidenceReference::from_bytes([1; 32]),
            observed_at_ms: 1_797_724_800_000,
            period: "2026-12",
            observation: abandoned_ev(),
            price: Some(S3PriceContext {
                index: &index,
                region: &region,
                sku: "S3STANDARD",
                dimension_code: "S3STANDARDTERM.MONTH",
                dimensions: &[
                    ("regionCode", "us-east-1"),
                    ("servicecode", "AmazonS3"),
                    ("storageClass", "General Purpose"),
                ],
                term_attributes: &[],
                applicable_to: &[],
                term_type: "OnDemand",
                currency: Currency::USD,
                tier: 0,
                at: crate::prices::p02::PriceInstant::parse("2027-01-20T00:00:00Z").unwrap(),
            }),
        };
        let outputs = assess_all(&[input], "2026-12", LOOKBACK_DAYS, THRESHOLD).unwrap();
        assert_eq!(outputs.len(), 1);
        assert_eq!(
            outputs[0].classification,
            Classification::NotAssessed(NotAssessedReason::InvalidPriceContext)
        );
        assert_eq!(outputs[0].price, None);
    }
    #[test]
    fn price_dimensions_require_one_exact_s3_service_and_region() {
        let good = [("regionCode", "us-east-1"), ("servicecode", "AmazonS3")];
        let duplicate_region = [
            ("regionCode", "us-east-1"),
            ("regionCode", "us-east-1"),
            ("servicecode", "AmazonS3"),
        ];
        let duplicate_service = [
            ("regionCode", "us-east-1"),
            ("servicecode", "AmazonS3"),
            ("servicecode", "AmazonS3"),
        ];
        let wrong_service = [("regionCode", "us-east-1"), ("servicecode", "AmazonEC2")];
        let wrong_region = [("regionCode", "us-west-2"), ("servicecode", "AmazonS3")];
        assert!(valid_s3_price_dimensions("us-east-1", &good));
        assert!(!valid_s3_price_dimensions("us-east-1", &duplicate_region));
        assert!(!valid_s3_price_dimensions("us-east-1", &duplicate_service));
        assert!(!valid_s3_price_dimensions("us-east-1", &wrong_service));
        assert!(!valid_s3_price_dimensions("us-east-1", &wrong_region));
    }

    #[test]
    fn missing_storage_class_is_not_assessed_not_assumed_standard() {
        let bucket = MultipartEvidence {
            standard_storage: None,
            ..abandoned_ev()
        };
        assert_eq!(
            classify(
                CheckId::AbandonedMultipartBytes,
                bucket,
                MultipartRates::test_rate(23),
                LOOKBACK_DAYS,
                THRESHOLD,
            ),
            Classification::NotAssessed(NotAssessedReason::MissingStorageClass),
        );
    }

    #[test]
    fn non_standard_storage_class_is_not_priced() {
        let bucket = MultipartEvidence {
            standard_storage: Some(false),
            ..abandoned_ev()
        };
        assert_eq!(
            classify(
                CheckId::AbandonedMultipartBytes,
                bucket,
                MultipartRates::test_rate(23),
                LOOKBACK_DAYS,
                THRESHOLD,
            ),
            Classification::NotEligible,
        );
    }

    /// Abandoned multipart bytes: 5 GiB of parts @23/GiB-mo => delta 115 >= 100.
    fn abandoned_ev() -> MultipartEvidence {
        ev(5 * GIB, Some(45), Some(false), None)
    }

    // ---- abandoned multipart bytes: happy path ----

    #[test]
    fn abandoned_bytes_priced_when_delta_meets_threshold() {
        let c = classify(
            CheckId::AbandonedMultipartBytes,
            abandoned_ev(),
            MultipartRates::test_rate(23),
            LOOKBACK_DAYS,
            THRESHOLD,
        );
        assert_eq!(
            c,
            Classification::Priced {
                monthly_savings: 115
            }
        );
    }

    #[test]
    fn abandoned_bytes_partial_gib_truncates_down() {
        // 5 GiB + 1 byte => still 5 whole GiB => 115, never 116.
        let bytes = 5 * GIB + 1;
        let c = classify(
            CheckId::AbandonedMultipartBytes,
            ev(bytes, Some(45), Some(false), None),
            MultipartRates::test_rate(23),
            LOOKBACK_DAYS,
            THRESHOLD,
        );
        assert_eq!(
            c,
            Classification::Priced {
                monthly_savings: 115
            }
        );
    }

    #[test]
    fn abandoned_bytes_under_one_gib_is_below_threshold_not_zero_claim() {
        let c = classify(
            CheckId::AbandonedMultipartBytes,
            ev(GIB - 1, Some(45), Some(false), None),
            MultipartRates::test_rate(23),
            LOOKBACK_DAYS,
            THRESHOLD,
        );
        assert_eq!(c, Classification::BelowThreshold { delta: 0 });
    }

    // ---- lookback exclusions: exact boundary either side ----

    #[test]
    fn age_exactly_at_lookback_is_abandoned() {
        let c = classify(
            CheckId::AbandonedMultipartBytes,
            ev(5 * GIB, Some(LOOKBACK_DAYS), Some(false), None),
            MultipartRates::test_rate(23),
            LOOKBACK_DAYS,
            THRESHOLD,
        );
        assert_eq!(
            c,
            Classification::Priced {
                monthly_savings: 115
            }
        );
    }

    #[test]
    fn age_one_below_lookback_is_not_eligible_not_zero() {
        let c = classify(
            CheckId::AbandonedMultipartBytes,
            ev(5 * GIB, Some(LOOKBACK_DAYS - 1), Some(false), None),
            MultipartRates::test_rate(23),
            LOOKBACK_DAYS,
            THRESHOLD,
        );
        assert_eq!(c, Classification::NotEligible);
    }

    // ---- threshold exactness on both sides ----

    #[test]
    fn threshold_exact_equality_flags() {
        // 2 GiB @23 = 46... use 5 GiB @23 = 115; set threshold to the delta.
        let c = classify(
            CheckId::AbandonedMultipartBytes,
            abandoned_ev(),
            MultipartRates::test_rate(23),
            LOOKBACK_DAYS,
            115,
        );
        assert_eq!(
            c,
            Classification::Priced {
                monthly_savings: 115
            }
        );
    }

    #[test]
    fn threshold_one_below_delta_does_not_flag() {
        let c = classify(
            CheckId::AbandonedMultipartBytes,
            abandoned_ev(),
            MultipartRates::test_rate(23),
            LOOKBACK_DAYS,
            116,
        );
        assert_eq!(c, Classification::BelowThreshold { delta: 115 });
    }

    // ---- eligibility isolation: only its own ID matches ----

    #[test]
    fn zero_bytes_is_not_eligible_for_priced_check() {
        let c = classify(
            CheckId::AbandonedMultipartBytes,
            ev(0, Some(45), Some(false), None),
            MultipartRates::test_rate(23),
            LOOKBACK_DAYS,
            THRESHOLD,
        );
        assert_eq!(c, Classification::NotEligible);
    }

    #[test]
    fn policy_gap_check_ignores_byte_quantities() {
        // The policy-gap check never prices bytes: same evidence, gap only.
        let c = classify(
            CheckId::IncompleteMultipartPolicyGap,
            abandoned_ev(),
            MultipartRates::test_rate(23),
            LOOKBACK_DAYS,
            THRESHOLD,
        );
        assert_eq!(c, Classification::PolicyGap);
    }

    // ---- policy gap: hygiene flag, no billing claim ----

    #[test]
    fn missing_abort_rule_is_policy_gap_without_savings() {
        let c = classify(
            CheckId::IncompleteMultipartPolicyGap,
            ev(0, None, Some(false), None),
            MultipartRates::test_rate(23),
            LOOKBACK_DAYS,
            THRESHOLD,
        );
        assert_eq!(c, Classification::PolicyGap);
    }

    #[test]
    fn present_abort_rule_is_not_eligible() {
        let c = classify(
            CheckId::IncompleteMultipartPolicyGap,
            ev(5 * GIB, Some(45), Some(true), None),
            MultipartRates::test_rate(23),
            LOOKBACK_DAYS,
            THRESHOLD,
        );
        assert_eq!(c, Classification::NotEligible);
    }

    #[test]
    fn unknown_abort_rule_is_not_assessed_no_gap_claim() {
        let c = classify(
            CheckId::IncompleteMultipartPolicyGap,
            ev(5 * GIB, Some(45), None, None),
            MultipartRates::test_rate(23),
            LOOKBACK_DAYS,
            THRESHOLD,
        );
        assert_eq!(
            c,
            Classification::NotAssessed(NotAssessedReason::MissingPolicyEvidence)
        );
    }

    // ---- adverse: remove a required field => unknown, no savings ----

    #[test]
    fn unknown_age_is_not_assessed_not_zero() {
        let c = classify(
            CheckId::AbandonedMultipartBytes,
            ev(5 * GIB, None, Some(false), None),
            MultipartRates::test_rate(23),
            LOOKBACK_DAYS,
            THRESHOLD,
        );
        assert_eq!(
            c,
            Classification::NotAssessed(NotAssessedReason::MissingAgeEvidence)
        );
    }

    #[test]
    fn unresolved_rate_is_not_assessed_with_explicit_unpriced_reason() {
        let rates = MultipartRates {
            standard_per_gib_month: None,
        };
        let c = classify(
            CheckId::AbandonedMultipartBytes,
            abandoned_ev(),
            rates,
            LOOKBACK_DAYS,
            THRESHOLD,
        );
        assert_eq!(
            c,
            Classification::NotAssessed(NotAssessedReason::MissingRate)
        );
    }

    #[test]
    fn negative_bytes_is_invalid_quantity() {
        let c = classify(
            CheckId::AbandonedMultipartBytes,
            ev(-1, Some(45), Some(false), None),
            MultipartRates::test_rate(23),
            LOOKBACK_DAYS,
            THRESHOLD,
        );
        assert_eq!(
            c,
            Classification::NotAssessed(NotAssessedReason::InvalidQuantity)
        );
    }

    #[test]
    fn negative_age_is_invalid_quantity() {
        let c = classify(
            CheckId::AbandonedMultipartBytes,
            ev(5 * GIB, Some(-1), Some(false), None),
            MultipartRates::test_rate(23),
            LOOKBACK_DAYS,
            THRESHOLD,
        );
        assert_eq!(
            c,
            Classification::NotAssessed(NotAssessedReason::InvalidQuantity)
        );
    }

    #[test]
    fn negative_rate_is_invalid_rate_not_savings() {
        let rates = MultipartRates {
            standard_per_gib_month: Some(-23),
        };
        let c = classify(
            CheckId::AbandonedMultipartBytes,
            abandoned_ev(),
            rates,
            LOOKBACK_DAYS,
            THRESHOLD,
        );
        assert_eq!(
            c,
            Classification::NotAssessed(NotAssessedReason::InvalidRate)
        );
    }

    #[test]
    fn checked_multiply_overflow_is_not_assessed() {
        let rates = MultipartRates {
            standard_per_gib_month: Some(i128::MAX),
        };
        let c = classify(
            CheckId::AbandonedMultipartBytes,
            abandoned_ev(),
            rates,
            LOOKBACK_DAYS,
            THRESHOLD,
        );
        assert_eq!(
            c,
            Classification::NotAssessed(NotAssessedReason::ArithmeticOverflow)
        );
    }

    #[test]
    fn non_positive_threshold_never_prices_zero_or_loss() {
        let c = classify(
            CheckId::AbandonedMultipartBytes,
            ev(GIB - 1, Some(45), Some(false), None),
            MultipartRates::test_rate(23),
            LOOKBACK_DAYS,
            0,
        );
        assert_eq!(c, Classification::BelowThreshold { delta: 0 });
    }

    // ---- protection / retention blocks cleanup guidance ----

    #[test]
    fn protection_blocks_guidance_but_not_the_priced_delta() {
        let bucket = MultipartEvidence {
            protection: Some(true),
            ..abandoned_ev()
        };
        let c = classify(
            CheckId::AbandonedMultipartBytes,
            bucket,
            MultipartRates::test_rate(23),
            LOOKBACK_DAYS,
            THRESHOLD,
        );
        assert_eq!(
            c,
            Classification::Priced {
                monthly_savings: 115
            }
        );
        assert_eq!(
            cleanup_guidance(bucket.protection),
            CleanupGuidance::Blocked
        );
    }

    #[test]
    fn only_proven_absence_allows_guidance() {
        assert_eq!(cleanup_guidance(Some(false)), CleanupGuidance::Allowed);
        assert_eq!(cleanup_guidance(Some(true)), CleanupGuidance::Blocked);
        assert_eq!(cleanup_guidance(None), CleanupGuidance::Unknown);
    }

    #[test]
    fn protection_never_changes_the_policy_gap_flag() {
        let c = classify(
            CheckId::IncompleteMultipartPolicyGap,
            ev(0, None, Some(false), Some(true)),
            MultipartRates::test_rate(23),
            LOOKBACK_DAYS,
            THRESHOLD,
        );
        assert_eq!(c, Classification::PolicyGap);
    }
}

#[cfg(kani)]
mod kani_proofs;
