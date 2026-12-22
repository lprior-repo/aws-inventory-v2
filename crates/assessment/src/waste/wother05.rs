#[cfg(inventory_verus)]
use vstd::prelude::*;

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
use inventory_core::inventory::Region;

#[cfg(not(inventory_verus))]
#[path = "wother05/flux_core.rs"]
pub mod flux_core;
#[cfg(inventory_verus)]
use crate::flux_core;
pub use flux_core::{CheckId, NotAssessedReason, Protection, ResourceKind};

#[cfg(not(inventory_verus))]
impl CheckId {
    pub const ALL: [Self; 2] = [Self::UnusedDmsInstance, Self::StaleCodepipeline];

    pub const fn as_str(&self) -> &'static str {
        match self {
            Self::UnusedDmsInstance => "other.unused_dms_instance",
            Self::StaleCodepipeline => "other.stale_codepipeline",
        }
    }
}

#[cfg(not(inventory_verus))]
impl ResourceKind {
    pub const fn as_str(&self) -> &'static str {
        match self {
            Self::DmsReplicationInstance => "AWS::DMS::ReplicationInstance",
            Self::CodepipelinePipeline => "AWS::CodePipeline::Pipeline",
        }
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
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct UnitRate {
    #[cfg(inventory_verus)]
    pub check: CheckId,
    #[cfg(not(inventory_verus))]
    pub(super) check: CheckId,
    #[cfg(inventory_verus)]
    pub per_unit: Option<i128>,
    #[cfg(not(inventory_verus))]
    pub(super) per_unit: Option<i128>,
    #[cfg(inventory_verus)]
    pub quote_valid: bool,
    #[cfg(not(inventory_verus))]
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
    pub rate_date: PriceDate,
    pub source_date: PriceDate,
    pub source_sha256: [u8; 32],
}

#[cfg(inventory_verus)]
verus! {
    pub open spec fn check_kind_spec(check: CheckId) -> ResourceKind {
        match check {
            CheckId::UnusedDmsInstance => ResourceKind::DmsReplicationInstance,
            CheckId::StaleCodepipeline => ResourceKind::CodepipelinePipeline,
        }
    }

    pub open spec fn lookback_value_spec(check: CheckId) -> int {
        match check {
            CheckId::UnusedDmsInstance => 30,
            CheckId::StaleCodepipeline => 90,
        }
    }

    pub open spec fn threshold_value_spec(check: CheckId) -> int {
        match check {
            CheckId::UnusedDmsInstance => 1000,
            CheckId::StaleCodepipeline => 100,
        }
    }

    pub open spec fn scope_value_spec(check: CheckId, ev: OtherEvidence) -> Option<i128> {
        match check {
            CheckId::UnusedDmsInstance => ev.dependents,
            CheckId::StaleCodepipeline => ev.executions_in_lookback,
        }
    }

    pub open spec fn scope_reason_spec(check: CheckId) -> NotAssessedReason {
        match check {
            CheckId::UnusedDmsInstance => NotAssessedReason::MissingDependencyScope,
            CheckId::StaleCodepipeline => NotAssessedReason::MissingObservation,
        }
    }

    pub open spec fn supports_unit_rate_spec(check: CheckId) -> bool {
        check == CheckId::UnusedDmsInstance
    }

    pub open spec fn unresolved_rate_spec(check: CheckId, rate: UnitRate) -> bool {
        (check == CheckId::UnusedDmsInstance || check == CheckId::StaleCodepipeline)
            && rate.check == check
        && rate.per_unit.is_none()
        && !rate.quote_valid
    }
}

#[cfg(inventory_verus)]
verus! {
    impl UnitRate {
        pub fn verifier_unresolved(check: CheckId) -> (result: Self)
            ensures
                unresolved_rate_spec(check, result),
                check == CheckId::UnusedDmsInstance || check == CheckId::StaleCodepipeline,
                result.check == check,
                result.per_unit.is_none(),
                !result.quote_valid,
        {
            Self {
                check,
                per_unit: None,
                quote_valid: false,
            }
        }
    }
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

    pub fn authority(&self) -> Option<&PriceAuthority> {
        self.authority.as_ref()
    }

    pub const fn per_unit(&self) -> Option<i128> {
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

#[cfg(not(inventory_verus))]
pub fn resolve_unit_rate(
    check: CheckId,
    index: &PriceIndex,
    query: RateQuery<'_>,
) -> Result<UnitRate, PriceQuoteError> {
    if !flux_core::supports_unit_rate(check) {
        return Err(PriceQuoteError::UnsupportedCheck);
    }
    let service = "AWSDatabaseMigrationService";
    let unit = Unit::Hours;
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
    let scaled_amount = rate.amount().scaled_units();
    let Some(per_unit) = flux_core::unit_rate_micros(scaled_amount) else {
        return Err(PriceQuoteError::InexactUsdMicros);
    };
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
) -> Result<OtherReport<'a>, OtherQuoteEvaluationError> {
    if inputs.len() > MAX_ITEMS {
        return Err(OtherError::TooManyItems { max: MAX_ITEMS }.into());
    }
    let mut resolved = Vec::new();
    resolved
        .try_reserve_exact(inputs.len())
        .map_err(|_| OtherError::Allocation)?;
    for input in inputs {
        let subject_region_matches =
            arn_region(input.subject).is_some_and(|region| region == input.query.region.as_str());
        let rate = if subject_region_matches {
            match resolve_unit_rate(input.check, index, input.query) {
                Ok(rate) => rate,
                Err(
                    PriceQuoteError::UnsupportedCheck
                    | PriceQuoteError::ScopeMismatch
                    | PriceQuoteError::Unresolved
                    | PriceQuoteError::UnitOrCurrencyMismatch
                    | PriceQuoteError::InexactUsdMicros
                    | PriceQuoteError::UnsupportedRate,
                ) => UnitRate::unresolved(input.check),
            }
        } else {
            UnitRate::unresolved(input.check)
        };
        resolved.push(AssessmentInput {
            subject: input.subject,
            check: input.check,
            evidence: input.evidence,
            rate,
        });
    }
    evaluate(&resolved).map_err(OtherQuoteEvaluationError::from)
}

#[cfg(not(inventory_verus))]
#[derive(Debug, PartialEq, Eq, thiserror::Error)]
pub enum OtherQuoteEvaluationError {
    #[error("other assessment failed: {0}")]
    Assessment(#[from] OtherError),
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
pub const fn definition(check: CheckId) -> &'static CheckDefinition {
    match check {
        CheckId::UnusedDmsInstance => &DMS_CHECK,
        CheckId::StaleCodepipeline => &PIPELINE_CHECK,
    }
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
    pub const fn is_priced(&self) -> bool {
        matches!(self, Self::Priced { .. })
    }

    pub const fn monthly_savings(&self) -> i128 {
        match self {
            Self::Priced { monthly_savings } => *monthly_savings,
            _ => 0,
        }
    }

    pub const fn is_blocked(&self) -> bool {
        matches!(self, Self::Blocked(_))
    }
}

macro_rules! classify_core {
    ($check:expr, $ev:ident, $rate:ident) => {{
        let threshold = threshold_value($check);
        let lookback = lookback_value($check);
        if threshold <= 0 || lookback <= 0 {
            return Classification::NotAssessed(NotAssessedReason::InvalidPolicy);
        }
        match $ev.protection {
            Protection::None => {}
            protection => return Classification::Blocked(protection),
        }
        match ($check, $ev.dependents, $ev.executions_in_lookback) {
            (CheckId::UnusedDmsInstance, Some(i128::MIN..0), _) => {
                return Classification::NotAssessed(NotAssessedReason::InvalidQuantity);
            }
            (CheckId::UnusedDmsInstance, Some(0), _) => {}
            (CheckId::UnusedDmsInstance, Some(1..=i128::MAX), _) => {
                return Classification::NotEligible;
            }
            (CheckId::UnusedDmsInstance, None, _) => {
                return Classification::NotAssessed(NotAssessedReason::MissingDependencyScope);
            }
            (CheckId::StaleCodepipeline, _, Some(i128::MIN..0)) => {
                return Classification::NotAssessed(NotAssessedReason::InvalidQuantity);
            }
            (CheckId::StaleCodepipeline, _, Some(0)) => {}
            (CheckId::StaleCodepipeline, _, Some(1..=i128::MAX)) => {
                return Classification::NotEligible;
            }
            (CheckId::StaleCodepipeline, _, None) => {
                return Classification::NotAssessed(NotAssessedReason::MissingObservation);
            }
        }
        match $ev.last_activity_days_ago {
            Some(i128::MIN..0) => {
                return Classification::NotAssessed(NotAssessedReason::InvalidQuantity);
            }
            Some(0..=i128::MAX) => {}
            None => return Classification::NotAssessed(NotAssessedReason::MissingObservation),
        }
        if let Some(days) = $ev.last_activity_days_ago {
            if days <= lookback {
                return Classification::NotEligible;
            }
        }
        if $ev.billed_quantity < 0 {
            return Classification::NotAssessed(NotAssessedReason::InvalidQuantity);
        }
        match ($check, $rate.check) {
            (CheckId::UnusedDmsInstance, CheckId::UnusedDmsInstance) => {}
            _ => return Classification::NotAssessed(NotAssessedReason::MissingRate),
        }
        #[cfg(inventory_verus)]
        match $rate.quote_valid {
            true => {}
            false => return Classification::NotAssessed(NotAssessedReason::MissingRate),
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
        let Some(monthly_cost) = flux_core::monthly_cost($ev.billed_quantity, unit_rate) else {
            return Classification::NotAssessed(NotAssessedReason::ArithmeticOverflow);
        };
        priced(monthly_cost, threshold)
    }};
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    check == CheckId::UnusedDmsInstance
        && ev.resource_kind != ResourceKind::DmsReplicationInstance
        ==> result == Classification::NotEligible,
    check == CheckId::StaleCodepipeline
        && ev.resource_kind != ResourceKind::CodepipelinePipeline
        ==> result == Classification::NotEligible,
    check == CheckId::UnusedDmsInstance
        && ev.resource_kind == ResourceKind::DmsReplicationInstance
        && ev.protection != Protection::None
        ==> result == Classification::Blocked(ev.protection),
    check == CheckId::StaleCodepipeline
        && ev.resource_kind == ResourceKind::CodepipelinePipeline
        && ev.protection != Protection::None
        ==> result == Classification::Blocked(ev.protection),
    check == CheckId::UnusedDmsInstance
        && ev.resource_kind == ResourceKind::DmsReplicationInstance
        && ev.dependents == Some(0)
        && ev.last_activity_days_ago == Some(30)
        && ev.protection == Protection::None
        ==> result == Classification::NotEligible,
    check == CheckId::UnusedDmsInstance
        && ev.resource_kind == ResourceKind::DmsReplicationInstance
        && ev.dependents.is_none()
        && ev.last_activity_days_ago.is_some()
        && ev.billed_quantity >= 0
        && ev.protection == Protection::None
        ==> result == Classification::NotAssessed(NotAssessedReason::MissingDependencyScope),
    check == CheckId::UnusedDmsInstance
        && ev.resource_kind == ResourceKind::DmsReplicationInstance
        && ev.dependents == Some(0)
        && ev.executions_in_lookback.is_none()
        && ev.last_activity_days_ago.is_none()
        && ev.billed_quantity >= 0
        && ev.protection == Protection::None
        ==> result == Classification::NotAssessed(NotAssessedReason::MissingObservation),
    check == CheckId::UnusedDmsInstance
        && ev.resource_kind == ResourceKind::DmsReplicationInstance
        && ev.dependents == Some(1)
        && ev.executions_in_lookback.is_none()
        && ev.billed_quantity >= 0
        && ev.protection == Protection::None
        ==> result == Classification::NotEligible,
    check == CheckId::UnusedDmsInstance
        && ev.resource_kind == ResourceKind::DmsReplicationInstance
        && ev.dependents == Some(0)
        && ev.last_activity_days_ago == Some(31)
        && ev.billed_quantity == 24
        && ev.protection == Protection::None
        && threshold_value_spec(check) == 1000
        && lookback_value_spec(check) == 30
        && rate.check == CheckId::UnusedDmsInstance
        && rate.quote_valid
        && rate.per_unit == Some(100)
        ==> result == (Classification::Priced { monthly_savings: 2400 }),
    check == CheckId::UnusedDmsInstance
        && ev.resource_kind == ResourceKind::DmsReplicationInstance
        && ev.dependents == Some(0)
        && ev.last_activity_days_ago == Some(31)
        && ev.billed_quantity >= 0
        && ev.protection == Protection::None
        && rate.check == CheckId::UnusedDmsInstance
        && !rate.quote_valid
        && rate.per_unit.is_none()
        ==> result == Classification::NotAssessed(NotAssessedReason::MissingRate),
    check == CheckId::UnusedDmsInstance
        && ev.resource_kind == ResourceKind::DmsReplicationInstance
        && ev.dependents == Some(0)
        && ev.last_activity_days_ago == Some(31)
        && ev.billed_quantity == 24
        && ev.protection == Protection::None
        && rate.check == CheckId::UnusedDmsInstance
        && rate.quote_valid
        && rate.per_unit == Some(100)
        ==> result == (Classification::Priced { monthly_savings: 2400 }),
    check == CheckId::StaleCodepipeline
        && ev.resource_kind == ResourceKind::CodepipelinePipeline
        && ev.executions_in_lookback == Some(1)
        && threshold_value_spec(check) == 100
        && lookback_value_spec(check) == 90
        && ev.protection == Protection::None
        ==> result == Classification::NotEligible,
    check == CheckId::StaleCodepipeline
        && ev.resource_kind == ResourceKind::CodepipelinePipeline
        && ev.executions_in_lookback == Some(0)
        && ev.dependents.is_none()
        && ev.last_activity_days_ago == Some(400)
        && ev.billed_quantity >= 0
        && ev.protection == Protection::None
        && rate.check == CheckId::StaleCodepipeline
        && rate.per_unit.is_none()
        && !rate.quote_valid
        ==> result == Classification::NotAssessed(NotAssessedReason::MissingRate),
    check == CheckId::StaleCodepipeline
        && ev.resource_kind == ResourceKind::CodepipelinePipeline
        && ev.executions_in_lookback.is_none()
        && ev.dependents.is_none()
        && ev.billed_quantity >= 0
        && ev.protection == Protection::None
        ==> result == Classification::NotAssessed(NotAssessedReason::MissingObservation),
    check == CheckId::StaleCodepipeline
        && ev.resource_kind == ResourceKind::CodepipelinePipeline
        && ev.executions_in_lookback == Some(1)
        && ev.dependents.is_none()
        && ev.last_activity_days_ago == Some(400)
        && ev.billed_quantity >= 0
        && ev.protection == Protection::None
        ==> result == Classification::NotEligible,
))]
pub fn classify(check: CheckId, ev: OtherEvidence, rate: UnitRate) -> Classification {
    #[cfg(inventory_verus)]
    proof! {
        reveal(check_kind_spec);
        reveal(lookback_value_spec);
        reveal(scope_reason_spec);
        reveal(scope_value_spec);
        reveal(supports_unit_rate_spec);
        reveal(threshold_value_spec);
        reveal(unresolved_rate_spec);
    }
    match (check, ev.resource_kind) {
        (CheckId::UnusedDmsInstance, ResourceKind::DmsReplicationInstance) => {
            classify_core!(CheckId::UnusedDmsInstance, ev, rate)
        }
        (CheckId::UnusedDmsInstance, ResourceKind::CodepipelinePipeline) => {
            Classification::NotEligible
        }
        (CheckId::StaleCodepipeline, ResourceKind::CodepipelinePipeline) => {
            classify_core!(CheckId::StaleCodepipeline, ev, rate)
        }
        (CheckId::StaleCodepipeline, ResourceKind::DmsReplicationInstance) => {
            Classification::NotEligible
        }
    }
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures result == check_kind_spec(check), check == CheckId::UnusedDmsInstance ==> result == ResourceKind::DmsReplicationInstance, check == CheckId::StaleCodepipeline ==> result == ResourceKind::CodepipelinePipeline))]
#[cfg_attr(flux, flux::sig(fn(check: CheckId[@kind, @threshold, @lookback]) -> ResourceKind[if kind == 0 { 0 } else { 1 }]))]
pub const fn check_kind(check: CheckId) -> ResourceKind {
    flux_core::check_kind(check)
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    (result as int) == threshold_value_spec(check),
    check == CheckId::UnusedDmsInstance ==> result == 1000,
    check == CheckId::StaleCodepipeline ==> result == 100,
))]
#[cfg_attr(flux, flux::sig(fn(check: CheckId[@kind, @threshold, @lookback]) -> i128[threshold]))]
pub const fn threshold_value(check: CheckId) -> i128 {
    flux_core::threshold_value(check)
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures (result as int) == lookback_value_spec(check), check == CheckId::UnusedDmsInstance ==> result == 30, check == CheckId::StaleCodepipeline ==> result == 90))]
#[cfg_attr(flux, flux::sig(fn(check: CheckId[@kind, @threshold, @lookback]) -> i128[lookback]))]
pub const fn lookback_value(check: CheckId) -> i128 {
    flux_core::lookback_value(check)
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures result == match check {
    CheckId::UnusedDmsInstance => ev.dependents,
    CheckId::StaleCodepipeline => ev.executions_in_lookback,
}, result == scope_value_spec(check, ev)))]
pub const fn scope_value(check: CheckId, ev: OtherEvidence) -> Option<i128> {
    match check {
        CheckId::UnusedDmsInstance => ev.dependents,
        CheckId::StaleCodepipeline => ev.executions_in_lookback,
    }
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures result == scope_reason_spec(check), check == CheckId::UnusedDmsInstance ==> result == NotAssessedReason::MissingDependencyScope, check == CheckId::StaleCodepipeline ==> result == NotAssessedReason::MissingObservation))]
pub const fn scope_reason(check: CheckId) -> NotAssessedReason {
    flux_core::scope_reason(check)
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    (monthly_cost > 0 && monthly_cost >= threshold)
        ==> result == (Classification::Priced { monthly_savings: monthly_cost }),
    !(monthly_cost > 0 && monthly_cost >= threshold)
        ==> result == (Classification::BelowThreshold { monthly_cost }),
))]
pub const fn priced(monthly_cost: i128, threshold: i128) -> Classification {
    if flux_core::is_priced(monthly_cost, threshold) {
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
    pub const fn subject(&self) -> &'a str {
        self.subject
    }

    pub const fn check(&self) -> CheckId {
        self.check
    }

    pub const fn evidence(&self) -> OtherEvidence {
        self.evidence
    }

    pub fn rate(&self) -> &UnitRate {
        &self.rate
    }

    pub const fn classification(&self) -> Classification {
        self.classification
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
        use std::fmt::Write as _;

        let mut text = String::new();
        text.try_reserve_exact(64)
            .map_err(|_| OtherError::Allocation)?;
        write!(
            text,
            "{}.{:06}",
            usd_micros / 1_000_000,
            usd_micros % 1_000_000
        )
        .map_err(|_| OtherError::AmountFormat)?;
        Ok(Self { usd_micros, text })
    }

    pub const fn usd_micros(&self) -> i128 {
        self.usd_micros
    }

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
    pub fn items(&self) -> &[AssessmentItem<'a>] {
        &self.items
    }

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
            _ => Ok(None),
        }
    }

    pub fn savings_total(&self) -> Result<i128, OtherError> {
        self.items.iter().try_fold(0_i128, |total, item| {
            total
                .checked_add(item.classification.monthly_savings())
                .ok_or(OtherError::SavingsOverflow)
        })
    }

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
    #[error("quoted other assessment failed: {0}")]
    QuotedAssessment(#[from] OtherQuoteEvaluationError),
    #[error("other savings recommendation is invalid: {0}")]
    SavingsInput(#[from] SavingsInputError),
    #[error("other savings projection failed: {0}")]
    Projection(#[from] SavingsProjectionError),
    #[error("other assessment has no exactly matching view finding")]
    FindingNotFound,
    #[error("other assessment has ambiguous matching view findings")]
    AmbiguousFinding,
    #[error("other finding resource identity is invalid or differs from its subject identity")]
    ResourceIdentityMismatch,
}

#[cfg(not(inventory_verus))]
fn arn_region(subject: &str) -> Option<&str> {
    let arn = subject.strip_prefix("arn:")?;
    let mut fields = arn.splitn(5, ':');
    let _partition = fields.next()?;
    let _service = fields.next()?;
    let region = fields.next()?;
    let _account = fields.next()?;
    let _resource = fields.next()?;
    (!region.is_empty()).then_some(region)
}

#[cfg(not(inventory_verus))]
fn arn_parts(subject: &str) -> Option<(&str, &str, &str, &str, &str)> {
    let arn = subject.strip_prefix("arn:")?;
    let mut fields = arn.splitn(5, ':');
    let partition = fields.next()?;
    let service = fields.next()?;
    let region = fields.next()?;
    let account = fields.next()?;
    let resource = fields.next()?;
    if partition.is_empty()
        || service.is_empty()
        || region.is_empty()
        || account.is_empty()
        || resource.is_empty()
    {
        return None;
    }
    Some((partition, service, region, account, resource))
}

#[cfg(not(inventory_verus))]
fn canonical_subject(subject: &str) -> &str {
    match arn_parts(subject) {
        Some((_, _, _, _, resource)) => resource,
        None => subject,
    }
}

#[cfg(not(inventory_verus))]
fn finding_resource_identity_matches(finding: &FindingView<'_>, subject: &str) -> bool {
    let key = finding.resource();
    let Some((_, service, region, account, resource)) = arn_parts(subject) else {
        return false;
    };
    let expected_service = match key.kind.as_str() {
        "AWS::DMS::ReplicationInstance" => "dms",
        "AWS::CodePipeline::Pipeline" => "codepipeline",
        _ => return false,
    };
    service == expected_service
        && key.account.as_str() == account
        && key.region.as_str() == region
        && key.id.as_str() == resource
}

#[cfg(not(inventory_verus))]
enum FindingMatch {
    Match,
    OtherResource,
    Unrelated,
}

#[cfg(not(inventory_verus))]
fn finding_matches(
    finding: &FindingView<'_>,
    check: CheckId,
    subject: &str,
) -> Result<FindingMatch, OtherProjectionError> {
    let fact = finding.finding();
    if fact.rule_id() != check.as_str().as_bytes()
        || fact.evidence_source() != definition(check).source.as_bytes()
        || finding.resource().kind.as_str() != definition(check).kind.as_str()
    {
        return Ok(FindingMatch::Unrelated);
    }
    if fact.subject_key() != canonical_subject(subject).as_bytes() {
        return Ok(FindingMatch::OtherResource);
    }
    if !finding_resource_identity_matches(finding, subject) {
        return Err(OtherProjectionError::ResourceIdentityMismatch);
    }
    Ok(FindingMatch::Match)
}

#[cfg(not(inventory_verus))]
pub fn evaluate_and_encode_other_savings_csv<'data>(
    inputs: &[QuotedAssessmentInput<'_>],
    index: &PriceIndex,
    check: CheckId,
    subject: &str,
    view: &AssessmentView<'data>,
    safe_report: &ShareSafeReport<'_>,
) -> Result<String, OtherProjectionError> {
    let report = evaluate_quoted(inputs, index)?;
    encode_other_savings_csv(&report, check, subject, view, safe_report)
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
    let mut other_resource = false;
    for finding in candidates {
        match finding_matches(&finding, check, subject)? {
            FindingMatch::Match => {
                if matched.is_some() {
                    return Err(OtherProjectionError::AmbiguousFinding);
                }
                matched = Some(finding);
            }
            FindingMatch::OtherResource => other_resource = true,
            FindingMatch::Unrelated => {}
        }
    }
    let Some(finding) = matched else {
        return Err(if other_resource {
            OtherProjectionError::ResourceIdentityMismatch
        } else {
            OtherProjectionError::FindingNotFound
        });
    };
    if report
        .item_for(check, subject)
        .and_then(|item| item.rate().authority())
        .is_some_and(|authority| authority.region != finding.resource().region)
    {
        return Err(OtherProjectionError::ResourceIdentityMismatch);
    }
    let amount = report.savings_amount(check, subject)?;
    let recommendation = SavingsRecommendationInput::new(
        finding,
        amount.as_ref().map(|amount| amount.as_str()),
        "USD",
        BillingPeriod::Monthly,
    )?;
    encode_savings_csv(view, safe_report, &[recommendation]).map_err(OtherProjectionError::from)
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
