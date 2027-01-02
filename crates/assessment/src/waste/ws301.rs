#![cfg_attr(inventory_verus, feature(proc_macro_hygiene))]

use super::micros::meets_threshold;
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
#[cfg(not(inventory_verus))]
use inventory_fleet_core::Partition;

#[path = "ws301/flux_core.rs"]
pub mod flux_core;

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
    pub age_qualified_bytes: Option<AgeQualifiedBytes>,
    pub standard_storage: Option<bool>,
    pub has_abort_rule: Option<bool>,
    pub protection: Option<bool>,
    pub incomplete_upload_count: Option<i128>,
    pub oldest_incomplete_upload_age_days: Option<i128>,
}

#[cfg(not(inventory_verus))]
pub const POLICY_GAP_MIN_UPLOAD_AGE_DAYS: i128 = 7;
#[cfg(inventory_verus)]
verus! {
pub const POLICY_GAP_MIN_UPLOAD_AGE_DAYS: i128 = 7;
}

#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct AgeQualifiedBytes {
    #[cfg(inventory_verus)]
    pub bytes: i128,
    #[cfg(not(inventory_verus))]
    bytes: i128,
    #[cfg(inventory_verus)]
    pub aggregate_bytes: i128,
    #[cfg(not(inventory_verus))]
    aggregate_bytes: i128,
    #[cfg(inventory_verus)]
    pub lookback_days: i128,
    #[cfg(not(inventory_verus))]
    lookback_days: i128,
}

#[cfg(not(inventory_verus))]
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct MultipartUploadEvidence {
    pub upload_id: String,
    pub incomplete_part_bytes: i128,
    pub age_days: i128,
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    result.is_some() == (incomplete_part_bytes >= 0 && age_days >= 0 && aggregate_bytes == incomplete_part_bytes && lookback_days >= 0),
    result.is_some() ==> result.unwrap().bytes == if age_days >= lookback_days { incomplete_part_bytes } else { 0 },
    result.is_some() ==> result.unwrap().aggregate_bytes == aggregate_bytes,
    result.is_some() ==> result.unwrap().lookback_days == lookback_days,
))]
#[must_use]
pub const fn age_qualified_from_single_upload(
    incomplete_part_bytes: i128,
    age_days: i128,
    aggregate_bytes: i128,
    lookback_days: i128,
) -> Option<AgeQualifiedBytes> {
    if incomplete_part_bytes < 0
        || age_days < 0
        || aggregate_bytes != incomplete_part_bytes
        || lookback_days < 0
    {
        return None;
    }
    Some(AgeQualifiedBytes {
        bytes: if age_days >= lookback_days {
            incomplete_part_bytes
        } else {
            0
        },
        aggregate_bytes,
        lookback_days,
    })
}

impl AgeQualifiedBytes {
    #[cfg(not(inventory_verus))]
    #[must_use]
    pub const fn bytes(self) -> i128 {
        self.bytes
    }

    #[cfg(not(inventory_verus))]
    #[must_use]
    pub const fn lookback_days(self) -> i128 {
        self.lookback_days
    }

    #[cfg(not(inventory_verus))]
    #[must_use]
    pub const fn aggregate_bytes(self) -> i128 {
        self.aggregate_bytes
    }

    #[cfg(not(inventory_verus))]
    pub fn from_uploads(
        uploads: &[MultipartUploadEvidence],
        aggregate_bytes: i128,
        lookback_days: i128,
    ) -> Result<Option<Self>, NotAssessedReason> {
        if aggregate_bytes < 0 || lookback_days < 0 {
            return Err(NotAssessedReason::InvalidQuantity);
        }
        if uploads.iter().enumerate().any(|(index, upload)| {
            upload.upload_id.is_empty()
                || uploads
                    .iter()
                    .take(index)
                    .any(|previous| previous.upload_id == upload.upload_id)
        }) {
            return Ok(None);
        }
        let (observed_bytes, qualified_bytes) = uploads
            .iter()
            .try_fold((0i128, 0i128), |(observed, qualified), upload| {
                let item = age_qualified_from_single_upload(
                    upload.incomplete_part_bytes,
                    upload.age_days,
                    upload.incomplete_part_bytes,
                    lookback_days,
                )?;
                let resolved_observed = observed.checked_add(upload.incomplete_part_bytes)?;
                let resolved_qualified = qualified.checked_add(item.bytes)?;
                Some((resolved_observed, resolved_qualified))
            })
            .ok_or(NotAssessedReason::InvalidQuantity)?;
        if observed_bytes != aggregate_bytes {
            return Ok(None);
        }
        Ok(Some(Self {
            bytes: qualified_bytes,
            aggregate_bytes,
            lookback_days,
        }))
    }
}

#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct MultipartRates {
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
verus! {
pub const BYTES_PER_GIB: i128 = 1_073_741_824;
}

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

}
#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(admitted => ensures
    admitted == resolved_rate_admitted_spec(facts),
))]
#[must_use]
pub const fn resolved_rate_admitted(facts: ResolvedRateFacts) -> bool {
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
#[must_use]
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

    fn from_resolved(price: &ResolvedS3Price<'_>) -> Self {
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
    #[must_use]
    pub const fn as_str(&self) -> &'static str {
        match self {
            CheckId::AbandonedMultipartBytes => "ws301.abandoned_multipart_bytes",
            CheckId::IncompleteMultipartPolicyGap => "ws301.incomplete_multipart_policy_gap",
        }
    }

    #[must_use]
    pub fn policy(&self) -> &'static PolicySpec {
        let [abandoned, policy_gap] = &POLICY_TABLE;
        match self {
            CheckId::AbandonedMultipartBytes => abandoned,
            CheckId::IncompleteMultipartPolicyGap => policy_gap,
        }
    }
}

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
        aws_source: "offline per-upload multipart evidence and regional AWS Price List offer",
        units: "incomplete bytes; whole GiB-month; USD scaled by 10^10 per month",
        evidenced_signal: "positive age-qualified incomplete bytes in Standard storage class",
        threshold: "price only when monthly delta is positive and >= configured threshold (10^-10 USD)",
        lookback: "sum only uploads with age_days >= configured lookback_days; missing per-upload evidence is not assessed",
        exclusions: "zero qualified bytes are not eligible; mixed-age aggregate without per-upload amounts is not assessed",
        remediation: "review then abort abandoned parts; add an AbortIncompleteMultipartUpload rule",
    },
    PolicySpec {
        check_id: CheckId::IncompleteMultipartPolicyGap,
        eligible_kind: "AWS::S3::Bucket",
        aws_source: "offline lifecycle-policy observation; no live S3 producer",
        units: "has_abort_rule Boolean; hygiene only, with no billing units",
        evidenced_signal: "has_abort_rule == Some(false) and an incomplete upload older than 7 days",
        threshold: "not applicable; never produces a priced component",
        lookback: "oldest incomplete upload age_days > 7 (exactly 7 is not older); no incomplete upload is not eligible",
        exclusions: "an observed abort rule is not eligible; unknown lifecycle evidence or missing or truncated upload-age evidence is not assessed",
        remediation: "add AbortIncompleteMultipartUpload after protection and retention review",
    },
];

#[cfg(inventory_verus)]
verus! {

pub open spec fn quantities_valid_spec(ev: MultipartEvidence) -> bool {
    ev.incomplete_part_bytes >= 0 && match ev.age_qualified_bytes {
        Some(qualified) => qualified.bytes >= 0 && qualified.bytes <= ev.incomplete_part_bytes && qualified.aggregate_bytes == ev.incomplete_part_bytes && qualified.lookback_days >= 0,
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
        Some(false) => match ev.incomplete_upload_count {
            None => Classification::NotAssessed(NotAssessedReason::MissingAgeEvidence),
            Some(count) => if count < 0 {
                Classification::NotAssessed(NotAssessedReason::InvalidQuantity)
            } else if count == 0 {
                Classification::NotEligible
            } else {
                match ev.oldest_incomplete_upload_age_days {
                    None => Classification::NotAssessed(NotAssessedReason::MissingAgeEvidence),
                    Some(age) => if age < 0 {
                        Classification::NotAssessed(NotAssessedReason::InvalidQuantity)
                    } else if age > POLICY_GAP_MIN_UPLOAD_AGE_DAYS {
                        Classification::PolicyGap
                    } else {
                        Classification::NotEligible
                    },
                }
            },
        },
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
    abandoned_gate_classification_spec(
        abandoned_gate_inputs_spec(ev, rates, lookback_days),
        ev,
        rates,
        threshold,
    )
}

pub open spec fn abandoned_gate_inputs_spec(
    ev: MultipartEvidence,
    rates: MultipartRates,
    lookback_days: i128,
) -> u8 {
    if !quantities_valid_spec(ev) {
        1
    } else {
        let storage = match ev.standard_storage {
            None => 0,
            Some(false) => 1,
            Some(true) => 2,
        };
        match ev.age_qualified_bytes {
            Some(qualified) if qualified.lookback_days == lookback_days => {
                flux_core::abandoned_gate_spec(
                    qualified.bytes,
                    storage,
                    true,
                    qualified.lookback_days,
                    lookback_days,
                    rates.standard_per_gib_month.is_some(),
                    rates.standard_per_gib_month.unwrap_or(0),
                )
            }
            Some(_) | None => flux_core::abandoned_gate_spec(
                ev.incomplete_part_bytes,
                storage,
                false,
                lookback_days,
                lookback_days,
                rates.standard_per_gib_month.is_some(),
                rates.standard_per_gib_month.unwrap_or(0),
            ),
        }
    }
}

pub open spec fn abandoned_gate_classification_spec(
    gate: u8,
    ev: MultipartEvidence,
    rates: MultipartRates,
    threshold: i128,
) -> Classification {
    match gate {
        1 => Classification::NotAssessed(NotAssessedReason::InvalidQuantity),
        2 | 4 => Classification::NotEligible,
        3 => Classification::NotAssessed(NotAssessedReason::MissingStorageClass),
        7 => Classification::NotAssessed(NotAssessedReason::MissingAgeEvidence),
        5 => Classification::NotAssessed(NotAssessedReason::InvalidRate),
        6 => Classification::NotAssessed(NotAssessedReason::MissingAgeEvidence),
        8 => Classification::NotAssessed(NotAssessedReason::MissingRate),
        0 => {
            if !quantities_valid_spec(ev) {
                Classification::NotAssessed(NotAssessedReason::InvalidQuantity)
            } else if !rates_valid_spec(rates) {
                Classification::NotAssessed(NotAssessedReason::InvalidRate)
            } else {
                match rates.standard_per_gib_month {
                    None => Classification::NotAssessed(NotAssessedReason::MissingRate),
                    Some(rate) => match ev.age_qualified_bytes {
                        Some(qualified) => match abandoned_delta_spec(qualified.bytes, rate) {
                            Ok(delta) => threshold_classification_spec(delta, threshold),
                            Err(reason) => Classification::NotAssessed(reason),
                        },
                        None => Classification::NotAssessed(NotAssessedReason::MissingAgeEvidence),
                    },
                }
            }
        },
        _ => Classification::NotAssessed(NotAssessedReason::InvalidQuantity),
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

}
#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    result == if quantities_valid_spec(ev) {
        Ok(())
    } else {
        Err(NotAssessedReason::InvalidQuantity)
    },
))]
const fn validate_quantities(ev: MultipartEvidence) -> Result<(), NotAssessedReason> {
    if ev.incomplete_part_bytes < 0
        || matches!(ev.age_qualified_bytes, Some(qualified) if qualified.bytes < 0 || qualified.bytes > ev.incomplete_part_bytes || qualified.aggregate_bytes != ev.incomplete_part_bytes || qualified.lookback_days < 0)
    {
        return Err(NotAssessedReason::InvalidQuantity);
    }
    Ok(())
}
#[cfg(inventory_verus)]
#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => requires
    bytes >= 0,
    ensures result as int == size_gib_spec(bytes as int),
))]
fn size_gib(bytes: i128) -> i128 {
    bytes / BYTES_PER_GIB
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
#[must_use]
pub const fn threshold_classification(delta: i128, threshold: i128) -> Classification {
    let threshold_met = meets_threshold(delta, threshold);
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
            Some(false) => match ev.incomplete_upload_count {
                None => Classification::NotAssessed(NotAssessedReason::MissingAgeEvidence),
                Some(count) => {
                    if count < 0 {
                        Classification::NotAssessed(NotAssessedReason::InvalidQuantity)
                    } else if count == 0 {
                        Classification::NotEligible
                    } else {
                        match ev.oldest_incomplete_upload_age_days {
                            None => {
                                Classification::NotAssessed(NotAssessedReason::MissingAgeEvidence)
                            }
                            Some(age) => {
                                if age < 0 {
                                    Classification::NotAssessed(NotAssessedReason::InvalidQuantity)
                                } else if age > POLICY_GAP_MIN_UPLOAD_AGE_DAYS {
                                    Classification::PolicyGap
                                } else {
                                    Classification::NotEligible
                                }
                            }
                        }
                    }
                }
            },
        }
    }
    #[cfg(not(inventory_verus))]
    {
        let observation = match ev.has_abort_rule {
            None => 0,
            Some(true) => 1,
            Some(false) => match (
                ev.incomplete_upload_count,
                ev.oldest_incomplete_upload_age_days,
            ) {
                (Some(count), _) if count < 0 => 6,
                (Some(0), _) => 3,
                (None, _) | (Some(_), None) => 2,
                (Some(_), Some(age)) if age < 0 => 6,
                (Some(_), Some(age)) if age > POLICY_GAP_MIN_UPLOAD_AGE_DAYS => 5,
                (Some(_), Some(_)) => 4,
            },
        };
        match flux_core::policy_gap_outcome(observation) {
            0 => Classification::NotEligible,
            1 => Classification::NotAssessed(NotAssessedReason::MissingPolicyEvidence),
            2 => Classification::PolicyGap,
            3 => Classification::NotAssessed(NotAssessedReason::MissingAgeEvidence),
            _ => Classification::NotAssessed(NotAssessedReason::InvalidQuantity),
        }
    }
}

#[cfg(inventory_verus)]
verus! {

pub open spec fn storage_valid_spec(ev: MultipartEvidence) -> bool {
    ev.standard_storage == Some(true)
}

}
#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    result == classify_abandoned_spec(ev, rates, lookback_days, threshold),
))]
fn classify_abandoned_gate(
    ev: MultipartEvidence,
    rates: MultipartRates,
    lookback_days: i128,
    threshold: i128,
) -> Classification {
    if let Err(reason) = validate_quantities(ev) {
        return Classification::NotAssessed(reason);
    }
    let storage = match ev.standard_storage {
        None => 0,
        Some(false) => 1,
        Some(true) => 2,
    };
    let (age_evidence_matches, gate_bytes, age) = match ev.age_qualified_bytes {
        Some(qualified) if qualified.lookback_days == lookback_days => {
            (true, qualified.bytes, qualified.lookback_days)
        }
        Some(_) | None => (false, ev.incomplete_part_bytes, lookback_days),
    };
    let rate = rates.standard_per_gib_month.unwrap_or(0);
    let gate = flux_core::abandoned_gate(
        gate_bytes,
        storage,
        age_evidence_matches,
        age,
        lookback_days,
        rates.standard_per_gib_month.is_some(),
        rate,
    );
    match gate {
        1 => Classification::NotAssessed(NotAssessedReason::InvalidQuantity),
        2 | 4 => Classification::NotEligible,
        6 | 7 => Classification::NotAssessed(NotAssessedReason::MissingAgeEvidence),
        3 => Classification::NotAssessed(NotAssessedReason::MissingStorageClass),
        5 => Classification::NotAssessed(NotAssessedReason::InvalidRate),
        8 => Classification::NotAssessed(NotAssessedReason::MissingRate),
        0 => match (ev.age_qualified_bytes, rates.standard_per_gib_month) {
            (Some(qualified), Some(present_rate)) if qualified.lookback_days == lookback_days => {
                match abandoned_delta(qualified.bytes, present_rate) {
                    Ok(delta) => threshold_classification(delta, threshold),
                    Err(reason) => Classification::NotAssessed(reason),
                }
            }
            (_, None) => Classification::NotAssessed(NotAssessedReason::MissingRate),
            (Some(_), Some(_)) => Classification::NotAssessed(NotAssessedReason::InvalidRate),
            (None, Some(_)) => Classification::NotAssessed(NotAssessedReason::MissingAgeEvidence),
        },
        _ => Classification::NotAssessed(NotAssessedReason::InvalidQuantity),
    }
}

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
    classify_abandoned_gate(ev, rates, lookback_days, threshold)
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    result == classify_spec(check, ev, rates, lookback_days, threshold),
))]
#[must_use]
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
#[must_use]
pub const fn cleanup_guidance(protection: Option<bool>) -> CleanupGuidance {
    match protection {
        Some(false) => CleanupGuidance::Allowed,
        Some(true) => CleanupGuidance::Blocked,
        None => CleanupGuidance::Unknown,
    }
}

#[cfg(not(inventory_verus))]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct PolicyInput<'a> {
    pub resource: &'a ResourceKey,
    pub partition: Partition,
    pub subject: &'a str,
    pub evidence: &'a str,
    pub evidence_reference: EvidenceReference,
    pub observed_at_ms: u64,
    pub period: &'a str,
    pub observation: MultipartEvidence,
    pub price: Option<S3PriceContext<'a>>,
}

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
    pub price: Option<ResolvedS3Price<'a>>,
}

#[cfg(not(inventory_verus))]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum NoBillingReason {
    PolicyGapHygiene,
    Unassessed(NotAssessedReason),
}

#[cfg(not(inventory_verus))]
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum BillingTreatment<'a> {
    MonthlySavings {
        amount: i128,
        price: Box<ResolvedS3Price<'a>>,
    },
    NoBilling(NoBillingReason),
}

#[cfg(not(inventory_verus))]
#[derive(Clone, Debug, PartialEq, Eq)]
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
fn report_finding<'a>(output: &PolicyOutput<'a>) -> Result<ReportFinding<'a>, IntakeError> {
    let billing = match output.classification {
        Classification::Priced { monthly_savings } => {
            let price = output.price.ok_or(IntakeError::MissingPriceForSavings)?;
            BillingTreatment::MonthlySavings {
                amount: monthly_savings,
                price: Box::new(price),
            }
        }
        Classification::PolicyGap if output.price.is_none() => {
            BillingTreatment::NoBilling(NoBillingReason::PolicyGapHygiene)
        }
        Classification::NotAssessed(reason) if output.price.is_none() => {
            BillingTreatment::NoBilling(NoBillingReason::Unassessed(reason))
        }
        Classification::BelowThreshold { .. }
        | Classification::PolicyGap
        | Classification::NotAssessed(_)
        | Classification::NotEligible => return Err(IntakeError::UnexpectedPrice),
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
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Outcome<'a> {
    classification: Classification,
    cleanup_guidance: CleanupGuidance,
    price: Option<ResolvedS3Price<'a>>,
    period_key: u64,
}

#[cfg(not(inventory_verus))]
const fn policy_output<'a>(
    input: &PolicyInput<'a>,
    spec: &'static PolicySpec,
    outcome: &Outcome<'a>,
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
        period_key: outcome.period_key,
        classification: outcome.classification,
        cleanup_guidance: outcome.cleanup_guidance,
        observation: input.observation,
        price: outcome.price,
    }
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(reason => ensures
    reason == rate_absence_reason_spec(price_context_present),
))]
#[must_use]
pub const fn price_absence_reason(price_context_present: bool) -> NotAssessedReason {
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
            value
                .checked_mul(10)?
                .checked_add(u64::from(digit.checked_sub(b'0')?))
        })?;
    let month = u64::from(month_0.checked_sub(b'0')?)
        .checked_mul(10)?
        .checked_add(u64::from(month_1.checked_sub(b'0')?))?;
    if year == 0 || !(1..=12).contains(&month) {
        return None;
    }
    year.checked_mul(100)?.checked_add(month)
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
    let days_before_month = *month_days.get(usize::try_from(month.checked_sub(1)?).ok()?)?;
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

#[cfg(not(inventory_verus))]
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
    let observed_period_key = period_key(input.period).ok_or(IntakeError::MissingIdentity)?;
    let current_period_key = period_key(current_period).ok_or(IntakeError::MissingIdentity)?;
    if observed_period_key != current_period_key {
        return Err(IntakeError::StalePeriod);
    }
    let (period_start_ms, next_period_start_ms) =
        period_bounds_ms(observed_period_key).ok_or(IntakeError::MissingIdentity)?;
    if !(period_start_ms..next_period_start_ms).contains(&input.observed_at_ms) {
        return Err(IntakeError::StalePeriod);
    }
    Ok(observed_period_key)
}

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
        Some(Ok(price)) => (MultipartRates::from_resolved(&price), Some(price), None),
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
            Classification::NotAssessed(price_error.unwrap_or_else(|| price_absence_reason(true)));
    }
    let price = if matches!(abandoned_result, Classification::Priced { .. }) {
        resolved_price
    } else {
        None
    };
    Ok([
        policy_output(
            &input,
            abandoned,
            &Outcome {
                classification: abandoned_result,
                cleanup_guidance: guidance,
                price,
                period_key,
            },
        ),
        policy_output(
            &input,
            policy_gap,
            &Outcome {
                classification: classify(
                    policy_gap.check_id,
                    input.observation,
                    MultipartRates::unpriced(),
                    lookback_days,
                    threshold,
                ),
                cleanup_guidance: guidance,
                price: None,
                period_key,
            },
        ),
    ])
}

#[cfg(not(inventory_verus))]
fn inspect_price_contract(
    offer: &crate::prices::p02::SkuOffer,
    context: &S3PriceContext<'_>,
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
        if rate.amount().currency() != context.currency {
            continue;
        }
        matching_currency = true;
        if rate.effective_interval().contains_instant(at) {
            match rate.as_rate() {
                Some(present_rate) if present_rate.unit() == Unit::GBMonth => {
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
    let Some(year) = [year_0, year_1, year_2, year_3]
        .into_iter()
        .try_fold(0u16, |value, digit| {
            value
                .checked_mul(10)?
                .checked_add(u16::from(digit.checked_sub(b'0')?))
        })
    else {
        return false;
    };
    let Some(month) = month_0
        .checked_sub(b'0')
        .and_then(|tens| tens.checked_mul(10))
        .and_then(|tens| {
            month_1
                .checked_sub(b'0')
                .and_then(|ones| tens.checked_add(ones))
        })
    else {
        return false;
    };
    let date = at.date();
    (1..=12).contains(&month) && date.year() == year && date.month() == month
}

#[cfg(not(inventory_verus))]
fn validate_s3_price_context(context: &S3PriceContext<'_>) -> Result<(), NotAssessedReason> {
    let source_date = context.index.source_date();
    let requested_date = context.at.date();
    if context.index.partition() != Partition::Aws
        || context.index.region() != context.region
        || (source_date.year(), source_date.month(), source_date.day())
            > (
                requested_date.year(),
                requested_date.month(),
                requested_date.day(),
            )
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
                context
                    .dimensions
                    .get(..position)
                    .is_some_and(|prior_dimensions| {
                        prior_dimensions.iter().any(|(prior, _)| prior == key)
                    })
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
                context
                    .term_attributes
                    .get(..position)
                    .is_some_and(|prior_attributes| {
                        prior_attributes.iter().any(|(prior, _)| prior == key)
                    })
            })
        || context.applicable_to.iter().any(|value| value.is_empty())
        || context
            .applicable_to
            .iter()
            .enumerate()
            .any(|(position, value)| {
                context
                    .applicable_to
                    .get(..position)
                    .is_some_and(|prior_values| prior_values.contains(value))
            })
    {
        return Err(NotAssessedReason::InvalidPriceContext);
    }
    if !valid_s3_price_dimensions(context.region.as_str(), context.dimensions) {
        return Err(NotAssessedReason::InvalidPriceContext);
    }
    Ok(())
}

#[cfg(not(inventory_verus))]
fn validate_s3_offer(context: &S3PriceContext<'_>) -> Result<(), NotAssessedReason> {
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
    Ok(())
}

#[cfg(not(inventory_verus))]
fn s3_pricing_failure(error: ItemPricingError) -> NotAssessedReason {
    match error {
        ItemPricingError::Selection(ItemRateError::Unpriced(UnpricedReason::SkuAbsent)) => {
            NotAssessedReason::UnpricedSku
        }
        ItemPricingError::Selection(ItemRateError::Unpriced(
            UnpricedReason::UnknownDimension | UnpricedReason::UnmatchedDimensions,
        )) => NotAssessedReason::UnpricedDimension,
        ItemPricingError::Selection(ItemRateError::Unpriced(UnpricedReason::TermAbsent)) => {
            NotAssessedReason::UnpricedTerm
        }
        ItemPricingError::Selection(ItemRateError::Unpriced(UnpricedReason::CurrencyAbsent)) => {
            NotAssessedReason::UnpricedCurrency
        }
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
        ItemPricingError::Selection(
            ItemRateError::PartitionMismatch
            | ItemRateError::RegionAbsent
            | ItemRateError::TooManyCandidates,
        ) => NotAssessedReason::InvalidPriceContext,
        ItemPricingError::Selection(ItemRateError::UnitMismatch) => {
            NotAssessedReason::IncompatiblePriceUnit
        }
        ItemPricingError::Selection(_) => NotAssessedReason::InvalidPriceContext,
        ItemPricingError::ProgressiveTierTotalRequired => NotAssessedReason::UnpricedTier,
        ItemPricingError::UnsupportedRate => NotAssessedReason::UnsupportedRate,
        ItemPricingError::Tiered(_) | ItemPricingError::Calculation(_) => {
            NotAssessedReason::PriceCalculation
        }
    }
}

#[cfg(not(inventory_verus))]
fn validate_s3_selection(
    context: &S3PriceContext<'_>,
    current_period: &str,
    quote: &crate::prices::quote::PricedItemRate<'_, '_>,
) -> Result<(), NotAssessedReason> {
    let at = context.at;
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
    Ok(())
}

#[cfg(not(inventory_verus))]
fn s3_rate_facts(
    context: &S3PriceContext<'_>,
    quote: &crate::prices::quote::PricedItemRate<'_, '_>,
) -> ResolvedRateFacts {
    let at = context.at;
    let selected = quote.selected();
    let selected_rate = selected.rate();
    ResolvedRateFacts {
        aws_partition: context.index.partition() == Partition::Aws,
        matching_region: context.index.region() == context.region,
        source_not_future: (
            context.index.source_date().year(),
            context.index.source_date().month(),
            context.index.source_date().day(),
        ) <= (at.date().year(), at.date().month(), at.date().day()),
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
    }
}

#[cfg(not(inventory_verus))]
fn resolve_s3_price<'a>(
    context: S3PriceContext<'a>,
    current_period: &str,
) -> Result<ResolvedS3Price<'a>, NotAssessedReason> {
    validate_s3_price_context(&context)?;
    validate_s3_offer(&context)?;
    let at = context.at;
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
        currency: Currency::USD,
        at,
        tier: context.tier,
    };
    let quantity = UsageQuantity::new(Unit::GBMonth, DecimalScaled::from_scaled(10_000_000_000))
        .map_err(|_| NotAssessedReason::PriceCalculation)?;
    let quote = price_item_quantity(context.index, query, quantity).map_err(s3_pricing_failure)?;
    validate_s3_selection(&context, current_period, &quote)?;
    let rate_facts = s3_rate_facts(&context, &quote);
    if !resolved_rate_admitted(rate_facts) {
        return Err(NotAssessedReason::InvalidPriceContext);
    }
    Ok(ResolvedS3Price {
        source: quote.source(),
        source_date: context.index.source_date(),
        source_sha256: context.index.source_sha256(),
        publication_timestamp: context.index.publication_timestamp(),
        sku: context.sku,
        dimension_code: context.dimension_code,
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
fn push_report_finding<'a>(
    findings: &mut Vec<ReportFinding<'a>>,
    finding: &ReportFinding<'a>,
) -> Result<(), IntakeError> {
    if let Some(existing) = findings.iter().find(|existing| {
        existing.resource == finding.resource
            && existing.partition == finding.partition
            && existing.check_id == finding.check_id
            && existing.period_key == finding.period_key
    }) {
        if existing == finding {
            return Ok(());
        }
        return Err(IntakeError::ConflictingRecords);
    }
    findings.push(finding.clone());
    Ok(())
}

#[cfg(not(inventory_verus))]
const fn publishable(classification: Classification) -> bool {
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
                let finding = report_finding(&output)?;
                push_report_finding(&mut findings, &finding)?;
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
    const S3_STANDARD_OFFER: &[u8] = br#"{"formatVersion":"v1.0","publicationDate":"2026-12-15T23:10:41Z","products":{"S3STANDARD":{"sku":"S3STANDARD","productFamily":"Storage","attributes":{"servicecode":"AmazonS3","regionCode":"us-east-1","storageClass":"General Purpose"}}},"terms":{"OnDemand":{"S3STANDARD":{"S3STANDARD.MONTHLY":{"offerTermCode":"MONTHLY","sku":"S3STANDARD","effectiveDate":"2026-12-01T00:00:00Z","termAttributes":{},"priceDimensions":{"S3STANDARD.MONTHLY.MONTH":{"rateCode":"S3STANDARD.MONTHLY.MONTH","description":"Standard storage","unit":"GB-Mo","beginRange":"0","endRange":"Inf","appliesTo":[],"pricePerUnit":{"USD":"0.023"}}}}}}}}"#;

    #[test]
    fn whole_gib_policy_drops_fractional_units_before_applying_monthly_rate() {
        assert_eq!(flux_core::monthly_delta(GIB - 1, 100), Some(0));
        assert_eq!(flux_core::monthly_delta(GIB + GIB / 2, 100), Some(100));
        assert_eq!(flux_core::monthly_delta(GIB, i128::MAX), Some(i128::MAX));
        assert_eq!(flux_core::monthly_delta(2 * GIB, i128::MAX), None);
    }

    fn test_price_context<'a>(
        index: &'a crate::prices::p02::PriceIndex,
        region: &'a inventory_core::inventory::Region,
    ) -> S3PriceContext<'a> {
        S3PriceContext {
            index,
            region,
            sku: "S3STANDARD",
            dimension_code: "S3STANDARD.MONTHLY.MONTH",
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
        let uploads = age.map(|age_days| MultipartUploadEvidence {
            upload_id: String::from("fixture-upload"),
            incomplete_part_bytes: bytes,
            age_days,
        });
        let age_qualified_bytes = uploads.clone().and_then(|upload| {
            AgeQualifiedBytes::from_uploads(&[upload], bytes, LOOKBACK_DAYS)
                .ok()
                .flatten()
        });
        MultipartEvidence {
            incomplete_part_bytes: bytes,
            age_qualified_bytes,
            standard_storage: Some(true),
            has_abort_rule: abort_rule,
            protection,
            incomplete_upload_count: uploads.as_ref().map(|_| 1),
            oldest_incomplete_upload_age_days: age,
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
                monthly_savings: 1_150_000_000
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

        let expired = br#"{"formatVersion":"v1.0","publicationDate":"2026-12-01T23:10:41Z","products":{"S3STANDARD":{"sku":"S3STANDARD","productFamily":"Storage","attributes":{"servicecode":"AmazonS3","regionCode":"us-east-1","storageClass":"General Purpose"}}},"terms":{"OnDemand":{"S3STANDARD":{"S3STANDARD.MONTHLY":{"offerTermCode":"MONTHLY","sku":"S3STANDARD","effectiveDate":"2026-12-15T00:00:00Z","termAttributes":{},"priceDimensions":{"S3STANDARD.MONTHLY.MONTH":{"rateCode":"S3STANDARD.MONTHLY.MONTH","description":"Standard storage","unit":"GB-Mo","beginRange":"0","endRange":"Inf","appliesTo":[],"pricePerUnit":{"USD":"0.023"}}}}}}}}"#;
        let expired_index =
            crate::prices::p02::ingest_offer_file(Partition::Aws, region.clone(), expired).unwrap();
        let mut context = test_price_context(&expired_index, &region);
        context.at = PriceInstant::parse("2026-12-10T00:00:00Z").unwrap();
        let next_input = PolicyInput {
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
        let next_output = assess(next_input, "2026-12", LOOKBACK_DAYS, THRESHOLD).unwrap();
        assert_eq!(
            next_output[0].classification,
            Classification::NotAssessed(NotAssessedReason::UnpricedEffectiveDate)
        );
        assert_eq!(next_output[0].price, None);
    }

    #[test]
    fn price_instant_must_match_current_period_label() {
        let region = inventory_core::inventory::Region::parse("us-east-1").unwrap();
        let january_offer = br#"{"formatVersion":"v1.0","publicationDate":"2027-01-15T23:10:41Z","products":{"S3STANDARD":{"sku":"S3STANDARD","productFamily":"Storage","attributes":{"servicecode":"AmazonS3","regionCode":"us-east-1","storageClass":"General Purpose"}}},"terms":{"OnDemand":{"S3STANDARD":{"S3STANDARD.MONTHLY":{"offerTermCode":"MONTHLY","sku":"S3STANDARD","effectiveDate":"2027-01-01T00:00:00Z","termAttributes":{},"priceDimensions":{"S3STANDARD.MONTHLY.MONTH":{"rateCode":"S3STANDARD.MONTHLY.MONTH","description":"Standard storage","unit":"GB-Mo","beginRange":"0","endRange":"Inf","appliesTo":[],"pricePerUnit":{"USD":"0.023"}}}}}}}}"#;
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
                dimension_code: "S3STANDARD.MONTHLY.MONTH",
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
        assert_eq!(outputs.len(), 2);
        assert_eq!(outputs[0].check_id, CheckId::AbandonedMultipartBytes);
        assert_eq!(
            outputs[0].classification,
            Classification::NotAssessed(NotAssessedReason::InvalidPriceContext)
        );
        assert_eq!(outputs[0].price, None);
        assert_eq!(outputs[1].check_id, CheckId::IncompleteMultipartPolicyGap);
        assert_eq!(outputs[1].classification, Classification::PolicyGap);
        assert_eq!(outputs[1].price, None);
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

    fn abandoned_ev() -> MultipartEvidence {
        ev(5 * GIB, Some(45), Some(false), None)
    }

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

    #[test]
    fn threshold_exact_equality_flags() {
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
        let c = classify(
            CheckId::IncompleteMultipartPolicyGap,
            abandoned_ev(),
            MultipartRates::test_rate(23),
            LOOKBACK_DAYS,
            THRESHOLD,
        );
        assert_eq!(c, Classification::PolicyGap);
    }

    fn policy_gap_with(
        upload_count: Option<i128>,
        oldest_age: Option<i128>,
        abort_rule: Option<bool>,
    ) -> Classification {
        let evidence = MultipartEvidence {
            incomplete_upload_count: upload_count,
            oldest_incomplete_upload_age_days: oldest_age,
            ..ev(0, None, abort_rule, None)
        };
        classify(
            CheckId::IncompleteMultipartPolicyGap,
            evidence,
            MultipartRates::test_rate(23),
            LOOKBACK_DAYS,
            THRESHOLD,
        )
    }

    #[test]
    fn upload_older_than_seven_days_without_abort_rule_is_policy_gap() {
        assert_eq!(
            policy_gap_with(Some(1), Some(8), Some(false)),
            Classification::PolicyGap
        );
    }

    #[test]
    fn upload_exactly_seven_days_old_is_not_a_policy_gap() {
        assert_eq!(
            policy_gap_with(Some(1), Some(7), Some(false)),
            Classification::NotEligible
        );
    }

    #[test]
    fn no_incomplete_upload_is_not_a_policy_gap() {
        assert_eq!(
            policy_gap_with(Some(0), None, Some(false)),
            Classification::NotEligible
        );
    }

    #[test]
    fn invalid_upload_count_takes_precedence_over_missing_age() {
        assert_eq!(
            policy_gap_with(Some(-1), None, Some(false)),
            Classification::NotAssessed(NotAssessedReason::InvalidQuantity)
        );
    }

    #[test]
    fn missing_upload_age_evidence_is_not_assessed() {
        assert_eq!(
            policy_gap_with(None, None, Some(false)),
            Classification::NotAssessed(NotAssessedReason::MissingAgeEvidence)
        );
        assert_eq!(
            policy_gap_with(Some(1), None, Some(false)),
            Classification::NotAssessed(NotAssessedReason::MissingAgeEvidence)
        );
    }

    #[test]
    fn missing_lifecycle_configuration_is_not_assessed_even_with_old_upload() {
        assert_eq!(
            policy_gap_with(Some(1), Some(8), None),
            Classification::NotAssessed(NotAssessedReason::MissingPolicyEvidence)
        );
    }

    #[test]
    fn abort_rule_present_is_not_eligible_even_with_old_upload() {
        assert_eq!(
            policy_gap_with(Some(1), Some(8), Some(true)),
            Classification::NotEligible
        );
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
        let result = AgeQualifiedBytes::from_uploads(
            &[MultipartUploadEvidence {
                upload_id: String::from("negative-age"),
                incomplete_part_bytes: 5 * GIB,
                age_days: -1,
            }],
            5 * GIB,
            LOOKBACK_DAYS,
        );
        assert_eq!(result, Err(NotAssessedReason::InvalidQuantity));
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
            ev(5 * GIB, Some(8), Some(false), Some(true)),
            MultipartRates::test_rate(23),
            LOOKBACK_DAYS,
            THRESHOLD,
        );
        assert_eq!(c, Classification::PolicyGap);
    }
}
