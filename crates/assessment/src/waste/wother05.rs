#[cfg(inventory_verus)]
use vstd::prelude::*;

#[path = "wother05/flux_core.rs"]
mod flux_core;

#[cfg(not(inventory_verus))]
use crate::evidence::view::{AssessmentView, FindingView};
#[cfg(not(inventory_verus))]
use crate::prices::p01::{Currency, PriceDate, Unit};
#[cfg(not(inventory_verus))]
use crate::prices::p02::PriceIndex;
#[cfg(not(inventory_verus))]
use crate::prices::rate::{RateQuery, resolve_rate};
#[cfg(not(inventory_verus))]
use crate::report::csv::savings::{
    BillingPeriod, SavingsInputError, SavingsProjectionError, SavingsRecommendationInput,
    encode_savings_csv,
};
#[cfg(not(inventory_verus))]
use crate::report::redaction::ShareSafeReport;
#[cfg(not(inventory_verus))]
use crate::waste::decimal::{Style, write_micros};
#[cfg(not(inventory_verus))]
use inventory_core::inventory::Region;

#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[cfg_attr(not(inventory_verus), derive(Hash))]
pub enum CheckId {
    UnusedDmsInstance,
    StaleCodepipeline,
}

#[cfg(not(inventory_verus))]
impl CheckId {
    pub const ALL: [Self; 2] = [Self::UnusedDmsInstance, Self::StaleCodepipeline];

    #[must_use]
    pub const fn as_str(&self) -> &'static str {
        match self {
            Self::UnusedDmsInstance => "other.unused_dms_instance",
            Self::StaleCodepipeline => "other.stale_codepipeline",
        }
    }
}

#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ResourceKind {
    DmsReplicationInstance,
    CodepipelinePipeline,
}

#[cfg(not(inventory_verus))]
impl ResourceKind {
    #[must_use]
    pub const fn as_str(&self) -> &'static str {
        match self {
            Self::DmsReplicationInstance => "AWS::DMS::ReplicationInstance",
            Self::CodepipelinePipeline => "AWS::CodePipeline::Pipeline",
        }
    }
}

#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Protection {
    None,
    RetentionHold,
    LegalHold,
    TaggedKeep,
}

impl Protection {
    #[must_use]
    pub const fn blocks(self) -> bool {
        !matches!(self, Self::None)
    }
}

#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct OtherEvidence {
    pub resource_kind: ResourceKind,
    pub dependents: Option<i128>,
    pub executions_in_lookback: Option<i128>,
    pub last_activity_days_ago: Option<i128>,
    pub billed_quantity: i128,
    pub protection: Protection,
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg(inventory_verus)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct UnitRate {
    pub check: CheckId,
    pub per_unit: Option<i128>,
    pub quote_valid: bool,
}

#[cfg(not(inventory_verus))]
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct UnitRate {
    check: CheckId,
    per_unit: Option<i128>,
    authority: Option<PriceAuthority>,
}

#[cfg(not(inventory_verus))]
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PriceAuthority {
    pub check: CheckId,
    pub sku_sha256: [u8; 32],
    pub dimension_sha256: [u8; 32],
    pub region: Region,
    pub currency: Currency,
    pub unit: Unit,
    pub service: &'static str,
    pub term_type: &'static str,
    pub tier: u64,
    pub query_date: PriceDate,
    pub rate_date: PriceDate,
    pub source_date: PriceDate,
    pub source_sha256: [u8; 32],
}

#[cfg(test)]
impl UnitRate {
    pub(super) const fn test_rate(check: CheckId, per_unit: Option<i128>) -> Self {
        Self {
            check,
            per_unit,
            #[cfg(inventory_verus)]
            quote_valid: true,
            #[cfg(not(inventory_verus))]
            authority: None,
        }
    }
}

#[cfg(not(inventory_verus))]
impl UnitRate {
    #[must_use]
    pub const fn unresolved(check: CheckId) -> Self {
        Self {
            check,
            per_unit: None,
            #[cfg(inventory_verus)]
            quote_valid: false,
            #[cfg(not(inventory_verus))]
            authority: None,
        }
    }

    #[must_use]
    pub fn authority(&self) -> Option<&PriceAuthority> {
        self.authority.as_ref()
    }

    #[must_use]
    pub fn per_unit(&self) -> Option<i128> {
        self.per_unit
    }
}

#[cfg(not(inventory_verus))]
#[derive(Clone, Copy, Debug, PartialEq, Eq, thiserror::Error)]
pub enum PriceQuoteError {
    #[error("the check has no supported AWS price-index unit")]
    UnsupportedCheck,
    #[error("price query dimensions must bind exactly to the check service and region")]
    ScopeMismatch,
    #[error("no unique effective indexed offer supports the requested quote")]
    Unresolved,
    #[error("the indexed quote is not USD or does not have the eligible billing unit")]
    UnitOrCurrencyMismatch,
    #[error("the indexed price cannot be represented exactly in USD micros")]
    InexactUsdMicros,
    #[error("the indexed quote is not representable as a scalar rate")]
    UnsupportedRate,
}

#[cfg(inventory_verus)]
verus! {
    pub open spec fn usd_micros_from_scaled_spec(amount: i128) -> Option<i128> {
        let scaled = amount as int;
        let micros = scaled / 10_000;
        if scaled >= 0 && scaled % 10_000 == 0
            && 0 <= micros && micros <= i128::MAX as int
        {
            Some(micros as i128)
        } else {
            None
        }
    }
}

#[cfg_attr(
    inventory_verus,
    verifier::when_used_as_spec(usd_micros_from_scaled_spec)
)]
#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures result == usd_micros_from_scaled_spec(amount),))]
pub(crate) fn usd_micros_from_scaled(amount: i128) -> Option<i128> {
    flux_core::unit_rate_micros(amount)
}

#[cfg(not(inventory_verus))]
pub fn resolve_unit_rate(
    check: CheckId,
    index: &PriceIndex,
    query: RateQuery<'_>,
) -> Result<UnitRate, PriceQuoteError> {
    if !flux_core::supports_unit_rate(core_check(check)) {
        return Err(PriceQuoteError::UnsupportedCheck);
    }
    let (service, unit) = match check {
        CheckId::UnusedDmsInstance => ("AWSDatabaseMigrationService", Unit::Hours),
        CheckId::StaleCodepipeline => return Err(PriceQuoteError::UnsupportedCheck),
    };
    let has_once = |key: &str, value: &str| {
        let mut matches = query.dimensions.iter().filter(|(name, _)| *name == key);
        matches.next().is_some_and(|(_, actual)| *actual == value) && matches.next().is_none()
    };
    if query.region != index.region()
        || query.term_type != "OnDemand"
        || query.tier != 0
        || query.currency != Currency::USD
        || !has_once("regionCode", query.region.as_str())
        || !has_once("servicecode", service)
    {
        return Err(PriceQuoteError::ScopeMismatch);
    }
    let resolved = resolve_rate(index, query).map_err(|_error| PriceQuoteError::Unresolved)?;
    let rate = resolved
        .rate()
        .as_rate()
        .ok_or(PriceQuoteError::UnsupportedRate)?;
    if rate.unit() != unit || rate.amount().currency() != Currency::USD {
        return Err(PriceQuoteError::UnitOrCurrencyMismatch);
    }
    let per_unit = usd_micros_from_scaled(rate.amount().scaled_units())
        .ok_or(PriceQuoteError::InexactUsdMicros)?;
    use sha2::{Digest as _, Sha256};
    let sku_sha256: [u8; 32] = Sha256::digest(resolved.offer().sku().as_bytes()).into();
    let dimension_sha256: [u8; 32] =
        Sha256::digest(resolved.rate().dimension_code().as_bytes()).into();
    Ok(UnitRate {
        check,
        per_unit: Some(per_unit),
        #[cfg(inventory_verus)]
        quote_valid: true,
        #[cfg(not(inventory_verus))]
        authority: Some(PriceAuthority {
            check,
            sku_sha256,
            dimension_sha256,
            region: index.region().clone(),
            currency: Currency::USD,
            unit,
            service,
            term_type: "OnDemand",
            tier: query.tier,
            query_date: query.at.date(),
            rate_date: rate.rate_date(),
            source_date: index.source_date(),
            source_sha256: *index.source_sha256(),
        }),
    })
}

#[cfg(not(inventory_verus))]
#[derive(Clone, Copy, Debug)]
pub struct QuotedAssessmentInput<'a> {
    pub subject: &'a str,
    pub check: CheckId,
    pub evidence: OtherEvidence,
    pub query: RateQuery<'a>,
}

#[cfg(not(inventory_verus))]
pub fn evaluate_quoted<'a>(
    inputs: &[QuotedAssessmentInput<'a>],
    index: &PriceIndex,
) -> Result<OtherReport<'a>, OtherError> {
    if inputs.len() > MAX_ITEMS {
        return Err(OtherError::TooManyItems { max: MAX_ITEMS });
    }
    let mut resolved = Vec::new();
    resolved
        .try_reserve_exact(inputs.len())
        .map_err(|_| OtherError::Allocation)?;
    for input in inputs.iter().copied() {
        let rate = resolve_quoted_rate(input, index);
        resolved.push(AssessmentInput {
            subject: input.subject,
            check: input.check,
            evidence: input.evidence,
            rate,
        });
    }
    evaluate(&resolved)
}

#[cfg(not(inventory_verus))]
fn resolve_quoted_rate<'a>(input: QuotedAssessmentInput<'a>, index: &PriceIndex) -> UnitRate {
    if !quote_region_matches_subject(input.check, input.subject, input.query.region) {
        return UnitRate::unresolved(input.check);
    }
    match resolve_unit_rate(input.check, index, input.query) {
        Ok(rate) => rate,
        Err(_) => UnitRate::unresolved(input.check),
    }
}

#[cfg(not(inventory_verus))]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct CheckDefinition {
    pub id: CheckId,
    pub kind: ResourceKind,
    pub source: &'static str,
    pub unit: &'static str,
    pub signal: &'static str,
    pub threshold: i128,
    pub lookback_days: i128,
    pub exclusions: &'static str,
    pub remediation: &'static str,
}

#[cfg(not(inventory_verus))]
pub const CHECKS: [CheckDefinition; 2] = [DMS_CHECK, PIPELINE_CHECK];

#[cfg(not(inventory_verus))]
const DMS_CHECK: CheckDefinition = CheckDefinition {
    id: CheckId::UnusedDmsInstance,
    kind: ResourceKind::DmsReplicationInstance,
    source: "AWS::DMS::ReplicationInstance",
    unit: "instance-hours/month",
    signal: "zero dependent replication tasks and no task activity inside the lookback",
    threshold: threshold_value(CheckId::UnusedDmsInstance),
    lookback_days: lookback_value(CheckId::UnusedDmsInstance),
    exclusions: "dependent tasks present; activity inside the lookback; protection or retention set",
    remediation: "delete the replication instance after confirming no task depends on it",
};

#[cfg(not(inventory_verus))]
const PIPELINE_CHECK: CheckDefinition = CheckDefinition {
    id: CheckId::StaleCodepipeline,
    kind: ResourceKind::CodepipelinePipeline,
    source: "AWS::CodePipeline::Pipeline",
    unit: "pipeline-months/month",
    signal: "zero executions and no execution activity inside the lookback",
    threshold: threshold_value(CheckId::StaleCodepipeline),
    lookback_days: lookback_value(CheckId::StaleCodepipeline),
    exclusions: "executions inside the lookback; activity inside the lookback; protection or retention set",
    remediation: "delete the pipeline after confirming its source and deploy stages are unused",
};

#[cfg(not(inventory_verus))]
#[must_use]
pub const fn definition(check: CheckId) -> &'static CheckDefinition {
    match check {
        CheckId::UnusedDmsInstance => &DMS_CHECK,
        CheckId::StaleCodepipeline => &PIPELINE_CHECK,
    }
}

#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum NotAssessedReason {
    InvalidQuantity,
    InvalidRate,
    InvalidPolicy,
    MissingObservation,
    MissingDependencyScope,
    MissingRate,
    ArithmeticOverflow,
}

#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Classification {
    Priced { monthly_savings: i128 },
    BelowThreshold { monthly_cost: i128 },
    Blocked(Protection),
    NotAssessed(NotAssessedReason),
    NotEligible,
}

#[cfg(not(inventory_verus))]
impl Classification {
    #[must_use]
    pub const fn is_priced(&self) -> bool {
        matches!(self, Self::Priced { .. })
    }

    #[must_use]
    pub const fn monthly_savings(&self) -> i128 {
        match self {
            Self::Priced { monthly_savings } => *monthly_savings,
            Self::BelowThreshold { .. }
            | Self::Blocked(_)
            | Self::NotAssessed(_)
            | Self::NotEligible => 0,
        }
    }

    #[must_use]
    pub const fn is_blocked(&self) -> bool {
        matches!(self, Self::Blocked(_))
    }
}

#[cfg(inventory_verus)]
macro_rules! classify_core_expr {
    ($check:ident, $ev:ident, $rate:ident) => {{
        let expected_kind = match $check {
            CheckId::UnusedDmsInstance => ResourceKind::DmsReplicationInstance,
            CheckId::StaleCodepipeline => ResourceKind::CodepipelinePipeline,
        };
        let kind_mismatch = match ($ev.resource_kind, expected_kind) {
            (ResourceKind::DmsReplicationInstance, ResourceKind::DmsReplicationInstance) => false,
            (ResourceKind::CodepipelinePipeline, ResourceKind::CodepipelinePipeline) => false,
            _ => true,
        };
        if kind_mismatch {
            Classification::NotEligible
        } else {
            let threshold = match $check {
                CheckId::UnusedDmsInstance => 100i128,
                CheckId::StaleCodepipeline => 100i128,
            };
            let lookback = match $check {
                CheckId::UnusedDmsInstance => 30i128,
                CheckId::StaleCodepipeline => 90i128,
            };
            if threshold <= 0 || lookback <= 0 {
                Classification::NotAssessed(NotAssessedReason::InvalidPolicy)
            } else {
                let protected = match $ev.protection {
                    Protection::None => false,
                    _ => true,
                };
                if protected {
                    Classification::Blocked($ev.protection)
                } else {
                let scope_value = match $check {
                    CheckId::UnusedDmsInstance => $ev.dependents,
                    CheckId::StaleCodepipeline => $ev.executions_in_lookback,
                };
                let scope_missing = match scope_value {
                    None => true,
                    Some(_) => false,
                };
                if scope_missing {
                    Classification::NotAssessed(match $check {
                        CheckId::UnusedDmsInstance => NotAssessedReason::MissingDependencyScope,
                        CheckId::StaleCodepipeline => NotAssessedReason::MissingObservation,
                    })
                } else {
                    let scope = match scope_value {
                        Some(value) => value,
                        None => 0,
                    };
                    if scope < 0 {
                        Classification::NotAssessed(NotAssessedReason::InvalidQuantity)
                    } else if scope != 0 {
                        Classification::NotEligible
                    } else {
                        match $ev.last_activity_days_ago {
                            None => {
                                Classification::NotAssessed(NotAssessedReason::MissingObservation)
                            }
                            Some(days) => {
                                if days < 0 {
                                    Classification::NotAssessed(NotAssessedReason::InvalidQuantity)
                                } else if days <= lookback {
                                    Classification::NotEligible
                                } else if $ev.billed_quantity < 0 {
                                    Classification::NotAssessed(NotAssessedReason::InvalidQuantity)
                                } else {
                                    let rate_missing = match ($rate.check, $check) {
                                        (
                                            CheckId::UnusedDmsInstance,
                                            CheckId::UnusedDmsInstance,
                                        ) => false,
                                        (
                                            CheckId::StaleCodepipeline,
                                            CheckId::StaleCodepipeline,
                                        ) => false,
                                        _ => true,
                                    } || !$rate.quote_valid;
                                    if rate_missing {
                                        Classification::NotAssessed(NotAssessedReason::MissingRate)
                                    } else {
                                        match $rate.per_unit {
                                            None => Classification::NotAssessed(
                                                NotAssessedReason::MissingRate,
                                            ),
                                            Some(unit_rate) => {
                                                if unit_rate < 0 {
                                                    Classification::NotAssessed(
                                                        NotAssessedReason::InvalidRate,
                                                    )
                                                } else {
                                                    match $ev.billed_quantity.checked_mul(unit_rate)
                                                    {
                                                        None => Classification::NotAssessed(
                                                            NotAssessedReason::ArithmeticOverflow,
                                                        ),
                                                        Some(monthly_cost) => {
                                                            if monthly_cost > 0
                                                                && monthly_cost >= threshold
                                                            {
                                                                Classification::Priced {
                                                                    monthly_savings: monthly_cost,
                                                                }
                                                            } else {
                                                                Classification::BelowThreshold {
                                                                    monthly_cost,
                                                                }
                                                            }
                                                        }
                                                    }
                                                }
                                            }
                                        }
                                    }
                                }
                            }
                        }
                    }
                }
            }
        }
            }
    }};
}

#[cfg(inventory_verus)]
verus! {
    pub open spec fn priced_spec(cost: i128, threshold: i128) -> Classification {
        if cost > 0 && cost >= threshold {
            Classification::Priced { monthly_savings: cost }
        } else {
            Classification::BelowThreshold { monthly_cost: cost }
        }
    }

    pub open spec fn classify_spec(check: CheckId, ev: OtherEvidence, rate: UnitRate) -> Classification {
        classify_core_expr!(check, ev, rate)
    }

    pub open spec fn either_side(cost: i128, threshold: i128) -> bool {
        match priced_spec(cost, threshold) {
            Classification::Priced { monthly_savings } => monthly_savings == cost && cost > 0 && cost >= threshold,
            Classification::BelowThreshold { monthly_cost } => monthly_cost == cost && (cost <= 0 || cost < threshold),
            _ => false,
        }
    }
}

macro_rules! classify_core_flux {
    ($check:ident, $ev:ident, $rate:ident) => {{
        if $ev.resource_kind != check_kind($check) {
            return Classification::NotEligible;
        }
        let threshold = threshold_value($check);
        let lookback = lookback_value($check);
        if !flux_core::policy_positive(threshold, lookback) {
            return Classification::NotAssessed(NotAssessedReason::InvalidPolicy);
        }
        if flux_core::protection_blocks(core_protection($ev.protection)) {
            return Classification::Blocked($ev.protection);
        }
        if !flux_core::scope_present(
            core_check($check),
            $ev.dependents.is_some(),
            $ev.executions_in_lookback.is_some(),
        ) {
            return Classification::NotAssessed(scope_reason($check));
        }
        let scope = flux_core::scope_count(
            core_check($check),
            $ev.dependents.unwrap_or_default(),
            $ev.executions_in_lookback.unwrap_or_default(),
        );
        if flux_core::quantity_negative(scope) {
            return Classification::NotAssessed(NotAssessedReason::InvalidQuantity);
        }
        if flux_core::scope_nonzero(scope) {
            return Classification::NotEligible;
        }
        let days = match $ev.last_activity_days_ago {
            Some(days) => days,
            None => return Classification::NotAssessed(NotAssessedReason::MissingObservation),
        };
        if flux_core::quantity_negative(days) {
            return Classification::NotAssessed(NotAssessedReason::InvalidQuantity);
        }
        if !flux_core::activity_stale($ev.last_activity_days_ago.is_some(), days, lookback) {
            return Classification::NotEligible;
        }
        if flux_core::quantity_negative($ev.billed_quantity) {
            return Classification::NotAssessed(NotAssessedReason::InvalidQuantity);
        }
        if !flux_core::rate_matches(core_check($check), core_check($rate.check)) {
            return Classification::NotAssessed(NotAssessedReason::MissingRate);
        }
        #[cfg(inventory_verus)]
        if !$rate.quote_valid {
            return Classification::NotAssessed(NotAssessedReason::MissingRate);
        }
        #[cfg(all(not(inventory_verus), not(test)))]
        if $rate.authority.is_none() {
            return Classification::NotAssessed(NotAssessedReason::MissingRate);
        }
        let unit_rate = match $rate.per_unit {
            Some(value) => value,
            None => return Classification::NotAssessed(NotAssessedReason::MissingRate),
        };
        if flux_core::rate_negative(unit_rate) {
            return Classification::NotAssessed(NotAssessedReason::InvalidRate);
        }
        let monthly_cost = match flux_core::monthly_cost($ev.billed_quantity, unit_rate) {
            Some(cost) => cost,
            None => return Classification::NotAssessed(NotAssessedReason::ArithmeticOverflow),
        };
        priced(monthly_cost, threshold)
    }};
}

#[cfg(inventory_verus)]
#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures result == classify_spec(check, ev, rate),))]
pub fn classify(check: CheckId, ev: OtherEvidence, rate: UnitRate) -> Classification {
    classify_core_expr!(check, ev, rate)
}

#[cfg(not(inventory_verus))]
#[must_use]
pub fn classify(check: CheckId, ev: OtherEvidence, rate: UnitRate) -> Classification {
    classify_core_flux!(check, ev, rate)
}

#[cfg(not(inventory_verus))]
#[must_use]
pub const fn check_kind(check: CheckId) -> ResourceKind {
    match check {
        CheckId::UnusedDmsInstance => ResourceKind::DmsReplicationInstance,
        CheckId::StaleCodepipeline => ResourceKind::CodepipelinePipeline,
    }
}

#[cfg(not(inventory_verus))]
#[must_use]
pub const fn threshold_value(check: CheckId) -> i128 {
    match check {
        CheckId::UnusedDmsInstance => 100i128,
        CheckId::StaleCodepipeline => 100i128,
    }
}

#[cfg(not(inventory_verus))]
#[must_use]
pub const fn lookback_value(check: CheckId) -> i128 {
    match check {
        CheckId::UnusedDmsInstance => 30i128,
        CheckId::StaleCodepipeline => 90i128,
    }
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures result == match check {
    CheckId::UnusedDmsInstance => ev.dependents,
    CheckId::StaleCodepipeline => ev.executions_in_lookback,
},))]
#[must_use]
pub const fn scope_value(check: CheckId, ev: OtherEvidence) -> Option<i128> {
    match check {
        CheckId::UnusedDmsInstance => ev.dependents,
        CheckId::StaleCodepipeline => ev.executions_in_lookback,
    }
}

#[cfg(not(inventory_verus))]
#[must_use]
pub const fn core_protection(protection: Protection) -> flux_core::Protection {
    match protection {
        Protection::None => flux_core::Protection::None,
        Protection::RetentionHold => flux_core::Protection::RetentionHold,
        Protection::LegalHold => flux_core::Protection::LegalHold,
        Protection::TaggedKeep => flux_core::Protection::TaggedKeep,
    }
}

#[cfg(not(inventory_verus))]
#[must_use]
pub const fn core_check(check: CheckId) -> flux_core::CheckId {
    match check {
        CheckId::UnusedDmsInstance => flux_core::CheckId::UnusedDmsInstance,
        CheckId::StaleCodepipeline => flux_core::CheckId::StaleCodepipeline,
    }
}

#[cfg(not(inventory_verus))]
#[must_use]
pub const fn scope_reason(check: CheckId) -> NotAssessedReason {
    match check {
        CheckId::UnusedDmsInstance => NotAssessedReason::MissingDependencyScope,
        CheckId::StaleCodepipeline => NotAssessedReason::MissingObservation,
    }
}

#[cfg(not(inventory_verus))]
#[must_use]
pub const fn priced(monthly_cost: i128, threshold: i128) -> Classification {
    if super::micros::meets_threshold(monthly_cost, threshold) {
        Classification::Priced {
            monthly_savings: monthly_cost,
        }
    } else {
        Classification::BelowThreshold { monthly_cost }
    }
}

pub const MAX_SUBJECT_BYTES: usize = 512;
pub const MAX_ITEMS: usize = 4096;

#[cfg(not(inventory_verus))]
#[derive(Clone, Copy, Debug, PartialEq, Eq, thiserror::Error)]
pub enum OtherError {
    #[error("subject identity is empty")]
    EmptySubject,
    #[error("subject identity has {len} bytes, max {max}")]
    SubjectTooLong { len: usize, max: usize },
    #[error("other assessment input count exceeds {max}")]
    TooManyItems { max: usize },
    #[error("other assessment allocation failed")]
    Allocation,
    #[error("duplicate evidence for one subject and check ID disagrees with the first observation")]
    ConflictingDuplicate,
    #[error("total priced savings overflowed i128")]
    SavingsOverflow,
    #[error("other assessment item was not found")]
    AssessmentNotFound,
    #[error("other savings amount could not be formatted")]
    AmountFormat,
}

#[cfg(not(inventory_verus))]
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct AssessmentInput<'a> {
    pub subject: &'a str,
    pub check: CheckId,
    pub evidence: OtherEvidence,
    pub rate: UnitRate,
}

#[cfg(not(inventory_verus))]
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct AssessmentItem<'a> {
    subject: &'a str,
    check: CheckId,
    evidence: OtherEvidence,
    rate: UnitRate,
    classification: Classification,
}

#[cfg(not(inventory_verus))]
impl<'a> AssessmentItem<'a> {
    read_fields! {
        const_value subject: &'a str;
        const_value check: CheckId;
        const_value evidence: OtherEvidence;
        borrow rate: &UnitRate;
        const_value classification: Classification;
    }

    fn same_observation(&self, other: &Self) -> bool {
        self.subject == other.subject
            && self.check == other.check
            && self.evidence == other.evidence
            && self.rate == other.rate
    }
}

#[cfg(not(inventory_verus))]
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct OtherSavingsAmount {
    usd_micros: i128,
    text: String,
}

#[cfg(not(inventory_verus))]
impl OtherSavingsAmount {
    fn new(usd_micros: i128) -> Result<Self, OtherError> {
        let mut text = String::new();
        text.try_reserve_exact(64)
            .map_err(|_| OtherError::Allocation)?;
        write_micros(&mut text, usd_micros, Style::Fixed).map_err(|_| OtherError::AmountFormat)?;
        Ok(Self { usd_micros, text })
    }

    #[must_use]
    pub const fn usd_micros(&self) -> i128 {
        self.usd_micros
    }

    #[must_use]
    pub fn as_str(&self) -> &str {
        &self.text
    }
}

#[cfg(not(inventory_verus))]
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct OtherReport<'a> {
    items: Vec<AssessmentItem<'a>>,
}

#[cfg(not(inventory_verus))]
impl<'a> OtherReport<'a> {
    #[must_use]
    pub fn items(&self) -> &[AssessmentItem<'a>] {
        &self.items
    }

    #[must_use]
    pub fn item_for(&self, check: CheckId, subject: &str) -> Option<&AssessmentItem<'a>> {
        self.items
            .iter()
            .find(|item| item.check == check && item.subject == subject)
    }

    pub fn savings_amount(
        &self,
        check: CheckId,
        subject: &str,
    ) -> Result<Option<OtherSavingsAmount>, OtherError> {
        let item = self
            .item_for(check, subject)
            .ok_or(OtherError::AssessmentNotFound)?;
        match item.classification() {
            Classification::Priced { monthly_savings } => {
                OtherSavingsAmount::new(monthly_savings).map(Some)
            }
            Classification::BelowThreshold { .. }
            | Classification::Blocked(_)
            | Classification::NotAssessed(_)
            | Classification::NotEligible => Ok(None),
        }
    }

    pub fn savings_total(&self) -> Result<i128, OtherError> {
        self.items.iter().try_fold(0_i128, |total, item| {
            total
                .checked_add(item.classification.monthly_savings())
                .ok_or(OtherError::SavingsOverflow)
        })
    }

    #[must_use]
    pub fn unpriced_count(&self) -> usize {
        self.items
            .iter()
            .filter(|item| !item.classification.is_priced())
            .count()
    }
}

#[cfg(not(inventory_verus))]
#[derive(Debug, PartialEq, Eq, thiserror::Error)]
pub enum OtherProjectionError {
    #[error("other assessment failed: {0}")]
    Assessment(#[from] OtherError),
    #[error("other savings recommendation is invalid: {0}")]
    SavingsInput(#[from] SavingsInputError),
    #[error("other savings projection failed: {0}")]
    Projection(#[from] SavingsProjectionError),
    #[error("other assessment has no exactly matching view finding")]
    FindingNotFound,
    #[error("other assessment has ambiguous matching view findings")]
    AmbiguousFinding,
    #[error("other finding resource identity is invalid or differs from its ARN subject")]
    ResourceIdentityMismatch,
}

#[cfg(not(inventory_verus))]
fn finding_resource_identity_matches(finding: &FindingView<'_>, subject: &str) -> bool {
    let Some(arn) = subject.strip_prefix("arn:") else {
        return true;
    };
    let mut fields = arn.splitn(5, ':');
    let Some(partition) = fields.next() else {
        return false;
    };
    let Some(service) = fields.next() else {
        return false;
    };
    let Some(region) = fields.next() else {
        return false;
    };
    let Some(account) = fields.next() else {
        return false;
    };
    let Some(resource) = fields.next() else {
        return false;
    };
    if partition.is_empty()
        || service.is_empty()
        || region.is_empty()
        || account.is_empty()
        || resource.is_empty()
    {
        return false;
    }
    let key = finding.resource();
    let expected_service = match key.kind.as_str() {
        "AWS::DMS::ReplicationInstance" => "dms",
        "AWS::CodePipeline::Pipeline" => "codepipeline",
        _ => return false,
    };
    service == expected_service
        && key.account.as_str() == account
        && key.region.as_str() == region
        && key.id.as_str() == subject
}

#[cfg(not(inventory_verus))]
fn finding_matches(
    finding: &FindingView<'_>,
    check: CheckId,
    subject: &str,
) -> Result<bool, OtherProjectionError> {
    let fact = finding.finding();
    if fact.rule_id() != check.as_str().as_bytes()
        || fact.subject_key() != subject.as_bytes()
        || fact.evidence_source() != definition(check).source.as_bytes()
        || finding.resource().kind.as_str() != definition(check).kind.as_str()
    {
        return Ok(false);
    }
    if !finding_resource_identity_matches(finding, subject) {
        return Err(OtherProjectionError::ResourceIdentityMismatch);
    }
    Ok(true)
}

#[cfg(not(inventory_verus))]
pub fn encode_other_savings_csv<'data>(
    report: &OtherReport<'_>,
    check: CheckId,
    subject: &str,
    view: &AssessmentView<'data>,
    safe_report: &ShareSafeReport<'_>,
) -> Result<String, OtherProjectionError> {
    let candidates = view.findings().chain(
        view.historical_sections()
            .iter()
            .flat_map(|section| section.findings().iter().copied()),
    );
    let mut matched = None;
    for finding in candidates {
        if finding_matches(&finding, check, subject)? {
            if matched.is_some() {
                return Err(OtherProjectionError::AmbiguousFinding);
            }
            matched = Some(finding);
        }
    }
    let finding = matched.ok_or(OtherProjectionError::FindingNotFound)?;
    let amount = report.savings_amount(check, subject)?;
    let recommendation = SavingsRecommendationInput::new(
        finding,
        amount.as_ref().map(|item_amount| item_amount.as_str()),
        "USD",
        BillingPeriod::Monthly,
    )?;
    encode_savings_csv(view, safe_report, &[recommendation]).map_err(OtherProjectionError::from)
}

#[cfg(not(inventory_verus))]
fn quote_region_matches_subject(check: CheckId, subject: &str, region: &Region) -> bool {
    let mut fields = subject.splitn(6, ':');
    if fields.next() != Some("arn") {
        return false;
    }
    let (Some(partition), Some(service), Some(subject_region), Some(account), Some(resource)) = (
        fields.next(),
        fields.next(),
        fields.next(),
        fields.next(),
        fields.next(),
    ) else {
        return false;
    };
    let expected_service = match check {
        CheckId::UnusedDmsInstance => "dms",
        CheckId::StaleCodepipeline => "codepipeline",
    };
    let index = resource.rfind(':').or_else(|| resource.rfind('/'));
    !partition.is_empty()
        && service == expected_service
        && subject_region == region.as_str()
        && !account.is_empty()
        && resource
            .len()
            .checked_sub(1)
            .is_some_and(|last_index| index.is_some_and(|position| position < last_index))
}

#[cfg(not(inventory_verus))]
pub fn evaluate<'a>(inputs: &[AssessmentInput<'a>]) -> Result<OtherReport<'a>, OtherError> {
    if inputs.len() > MAX_ITEMS {
        return Err(OtherError::TooManyItems { max: MAX_ITEMS });
    }
    let mut items: Vec<AssessmentItem<'a>> = Vec::new();
    items
        .try_reserve_exact(inputs.len())
        .map_err(|_| OtherError::Allocation)?;
    for input in inputs {
        validate_subject(input.subject)?;
        let item = AssessmentItem {
            subject: input.subject,
            check: input.check,
            evidence: input.evidence,
            rate: input.rate.clone(),
            classification: classify(input.check, input.evidence, input.rate.clone()),
        };
        match items
            .iter()
            .find(|existing| existing.check == item.check && existing.subject == item.subject)
        {
            Some(existing) if existing.same_observation(&item) => {}
            Some(_) => return Err(OtherError::ConflictingDuplicate),
            None => items.push(item),
        }
    }
    Ok(OtherReport { items })
}

#[cfg(not(inventory_verus))]
fn validate_subject(subject: &str) -> Result<(), OtherError> {
    if subject.is_empty() {
        return Err(OtherError::EmptySubject);
    }
    if subject.len() > MAX_SUBJECT_BYTES {
        return Err(OtherError::SubjectTooLong {
            len: subject.len(),
            max: MAX_SUBJECT_BYTES,
        });
    }
    Ok(())
}

#[cfg(test)]
#[path = "wother05/tests.rs"]
mod tests;
