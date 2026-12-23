//! wother05 — Other waste checks: unused DMS replication instance and stale
//! CodePipeline pipeline.
//!
//! Pure, deterministic, table-driven; no I/O. Policy is a static table keyed by
//! a stable check ID: eligible kind, AWS source and units, evidenced signal,
//! threshold, lookback, exclusions and remediation. Pricing is joined only on
//! proven quantities. Production rates resolve from indexed AWS offers, binding
//! the service, region, unit, currency and source/effective dates; unsupported
//! checks have no price claim. Missing required evidence yields
//! [`Classification::NotAssessed`], never a zero, a negative, or a savings
//! claim. A hygiene flag alone never produces a billing claim, and protection
//! or retention suppresses cleanup guidance entirely.
//!
//! Each check ID is isolated: a subject only ever matches the check whose kind
//! it is, and only that ID's evidence, priced component or explicit unpriced
//! reason is emitted. Quote-backed pricing also requires the query's region to
//! match the resource ARN, in addition to the indexed offer's exact scope.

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
use inventory_core::inventory::Region;

/// Stable check IDs — one per Other waste signal; never renumbered.
#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[cfg_attr(not(inventory_verus), derive(Hash))]
pub enum CheckId {
    /// DMS replication instance with no dependent replication tasks and no task
    /// activity inside the lookback.
    UnusedDmsInstance,
    /// CodePipeline pipeline with no execution inside the lookback.
    StaleCodepipeline,
}

#[cfg(not(inventory_verus))]
impl CheckId {
    /// Both IDs, in stable registration order.
    pub const ALL: [Self; 2] = [Self::UnusedDmsInstance, Self::StaleCodepipeline];

    /// Stable registration key; never renumbered.
    pub const fn as_str(&self) -> &'static str {
        match self {
            Self::UnusedDmsInstance => "other.unused_dms_instance",
            Self::StaleCodepipeline => "other.stale_codepipeline",
        }
    }
}

/// AWS resource kinds this slice distinguishes.
#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ResourceKind {
    DmsReplicationInstance,
    CodepipelinePipeline,
}

#[cfg(not(inventory_verus))]
impl ResourceKind {
    /// AWS CloudFormation-style kind string used as the evidence source.
    pub const fn as_str(&self) -> &'static str {
        match self {
            Self::DmsReplicationInstance => "AWS::DMS::ReplicationInstance",
            Self::CodepipelinePipeline => "AWS::CodePipeline::Pipeline",
        }
    }
}

/// Why cleanup guidance is withheld even when the signal matches.
#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Protection {
    None,
    /// Backup retention or a snapshot policy pins the resource.
    RetentionHold,
    /// Legal or compliance hold pins the resource.
    LegalHold,
    /// Owner-applied do-not-delete tag.
    TaggedKeep,
}

impl Protection {
    /// True when the protection blocks remediation guidance.
    pub const fn blocks(self) -> bool {
        !matches!(self, Self::None)
    }
}

/// Proven per-subject evidence. Absent means unknown, never zero.
#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct OtherEvidence {
    pub resource_kind: ResourceKind,
    /// DMS: proven replication tasks depending on the instance. `None` when the
    /// dependency scope was not observed.
    pub dependents: Option<i128>,
    /// CodePipeline: proven pipeline executions started inside the lookback.
    /// `None` when the execution history interval was not observed.
    pub executions_in_lookback: Option<i128>,
    /// Whole days since the last proven activity; `None` when the observation
    /// interval is unavailable.
    pub last_activity_days_ago: Option<i128>,
    /// Proven billed quantity in the check's units, scaled 1:1: monthly
    /// instance-hours for DMS, pipeline-months for CodePipeline. Production
    /// CodePipeline pricing remains unavailable without a matching indexed unit.
    pub billed_quantity: i128,
    /// Protection/retention state that withholds cleanup guidance.
    pub protection: Protection,
}

/// A quote-backed per-unit USD-micro rate. Production values are constructed
/// only from a unique, effective indexed AWS offer with matching region,
/// currency and unit. Arbitrary rates exist only in isolated unit tests and
/// Verus' abstract classifier model.
#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, derive(Copy))]
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct UnitRate {
    /// The check this rate was resolved for; another check's rate never joins.
    check: CheckId,
    /// Cost in USD micros per billed unit; `None` when no quote can justify it.
    per_unit: Option<i128>,
    #[cfg(inventory_verus)]
    quote_valid: bool,
    #[cfg(not(inventory_verus))]
    authority: Option<PriceAuthority>,
}

/// Proven identity and scope of the indexed offer behind a production rate.
#[cfg(not(inventory_verus))]
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PriceAuthority {
    pub check: CheckId,
    /// SHA-256 of the exact indexed SKU; bounded and stable without borrowing
    /// an index-owned string past its lifetime.
    pub sku_sha256: [u8; 32],
    /// SHA-256 of the exact indexed price dimension code.
    pub dimension_sha256: [u8; 32],
    pub region: Region,
    pub currency: Currency,
    pub unit: Unit,
    /// Service code authenticated by the exact indexed product lookup.
    pub service: &'static str,
    /// Pricing term accepted for this leaf's recurring hourly rate.
    pub term_type: &'static str,
    /// Tier index selected by the query.
    pub tier: u64,
    /// Valuation date supplied by the production query.
    pub query_date: PriceDate,
    /// Effective start date of the selected rate in the indexed offer.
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

#[cfg(inventory_verus)]
impl UnitRate {
    /// Abstract quote witness available only to the Verus proof crate.
    pub const fn verus_witness(check: CheckId, per_unit: i128) -> Self {
        Self {
            check,
            per_unit: Some(per_unit),
            quote_valid: true,
        }
    }
}

#[cfg(not(inventory_verus))]
impl UnitRate {
    /// No published price evidence is available for this check.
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

    /// The exact indexed offer evidence authorizing this resolved rate.
    pub fn authority(&self) -> Option<&PriceAuthority> {
        self.authority.as_ref()
    }

    /// Cost in USD micros per billed unit, if a supported exact quote exists.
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
        if amount >= 0 && amount % 10_000 == 0 {
            Some(amount / 10_000i128)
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

/// Resolve a DMS hourly USD rate only from a unique indexed AWS offer.
/// Pipeline-month pricing is not represented by the supported indexed units,
/// so this resolver deliberately refuses it instead of inventing a charge.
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

/// One assessment request with an exact indexed-price query. The caller supplies
/// no rate amount: production derives the rate from the shared AWS price index.
#[cfg(not(inventory_verus))]
#[derive(Clone, Copy, Debug)]
pub struct QuotedAssessmentInput<'a> {
    pub subject: &'a str,
    pub check: CheckId,
    pub evidence: OtherEvidence,
    pub query: RateQuery<'a>,
}

/// Assess using only rates resolved from the indexed AWS offers. A missing,
/// ambiguous, out-of-scope or unsupported offer becomes `MissingRate`; invalid
/// assessment identities and bounded-resource failures remain errors.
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
        let rate = if quote_region_matches_subject(input.check, input.subject, input.query.region) {
            match resolve_unit_rate(input.check, index, input.query) {
                Ok(rate) => rate,
                Err(_) => UnitRate::unresolved(input.check),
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
    evaluate(&resolved)
}

/// One row of the table-driven Other policy slice.
#[cfg(not(inventory_verus))]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct CheckDefinition {
    /// Stable check ID.
    pub id: CheckId,
    /// Eligible resource kind.
    pub kind: ResourceKind,
    /// AWS source the evidence comes from.
    pub source: &'static str,
    /// Billing unit used by the priced component.
    pub unit: &'static str,
    /// Evidenced signal that makes the subject eligible.
    pub signal: &'static str,
    /// Monthly savings in USD micros at or above which the finding is priced.
    pub threshold: i128,
    /// Lookback window, in whole days, for the activity signal.
    pub lookback_days: i128,
    /// Exclusions: evidence states that do not flag.
    pub exclusions: &'static str,
    /// Remediation guidance for a flagged subject.
    pub remediation: &'static str,
}

/// The Other policy table. Order matches [`CheckId::ALL`].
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

/// The policy row for one check ID.
#[cfg(not(inventory_verus))]
pub const fn definition(check: CheckId) -> &'static CheckDefinition {
    match check {
        CheckId::UnusedDmsInstance => &DMS_CHECK,
        CheckId::StaleCodepipeline => &PIPELINE_CHECK,
    }
}

/// Why a check could not be assessed; always maps to "no savings claim".
#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum NotAssessedReason {
    /// A proven count, day interval or billed quantity is negative.
    InvalidQuantity,
    /// The resolved per-unit rate is negative.
    InvalidRate,
    /// The policy row's threshold or lookback is not positive.
    InvalidPolicy,
    /// The activity observation interval, or a required execution history, is
    /// unavailable.
    MissingObservation,
    /// The dependency scope (DMS replication tasks) was not observed.
    MissingDependencyScope,
    /// The per-unit rate was not resolved for this check ID.
    MissingRate,
    /// A required multiply or total would overflow i128.
    ArithmeticOverflow,
}

/// The outcome for one (check, subject) pair.
#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Classification {
    /// Priced monthly recovery in USD micros from the check's remediation.
    Priced { monthly_savings: i128 },
    /// Monthly cost in USD micros computed but strictly below the threshold.
    BelowThreshold { monthly_cost: i128 },
    /// The signal matched but protection/retention withholds cleanup guidance.
    Blocked(Protection),
    /// Evidence insufficient — no savings claim is made.
    NotAssessed(NotAssessedReason),
    /// The subject is not this check's kind or does not exhibit its signal.
    NotEligible,
}

#[cfg(not(inventory_verus))]
impl Classification {
    /// True only for a priced monthly savings claim.
    pub const fn is_priced(&self) -> bool {
        matches!(self, Self::Priced { .. })
    }

    /// The priced monthly savings in USD micros, or zero when not priced.
    pub const fn monthly_savings(&self) -> i128 {
        match self {
            Self::Priced { monthly_savings } => *monthly_savings,
            _ => 0,
        }
    }

    /// True when cleanup guidance is withheld by protection or retention.
    pub const fn is_blocked(&self) -> bool {
        matches!(self, Self::Blocked(_))
    }
}

#[cfg(inventory_verus)]
verus! {
    pub open spec fn resource_kind_of(check: CheckId) -> ResourceKind {
        match check {
            CheckId::UnusedDmsInstance => ResourceKind::DmsReplicationInstance,
            CheckId::StaleCodepipeline => ResourceKind::CodepipelinePipeline,
        }
    }

    pub open spec fn threshold_of(check: CheckId) -> i128 {
        match check {
            CheckId::UnusedDmsInstance => 100,
            CheckId::StaleCodepipeline => 100,
        }
    }

    pub open spec fn lookback_of(check: CheckId) -> i128 {
        match check {
            CheckId::UnusedDmsInstance => 30,
            CheckId::StaleCodepipeline => 90,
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

    pub open spec fn priced_spec(cost: i128, threshold: i128) -> Classification {
        if cost > 0 && cost >= threshold {
            Classification::Priced { monthly_savings: cost }
        } else {
            Classification::BelowThreshold { monthly_cost: cost }
        }
    }

    pub open spec fn classify_spec(check: CheckId, ev: OtherEvidence, rate: UnitRate) -> Classification {
        if ev.resource_kind != resource_kind_of(check) {
            Classification::NotEligible
        } else if threshold_of(check) <= 0 || lookback_of(check) <= 0 {
            Classification::NotAssessed(NotAssessedReason::InvalidPolicy)
        } else if ev.protection != Protection::None {
            Classification::Blocked(ev.protection)
        } else {
            match scope_value_spec(check, ev) {
                None => Classification::NotAssessed(scope_reason_spec(check)),
                Some(scope) => if scope < 0 {
                    Classification::NotAssessed(NotAssessedReason::InvalidQuantity)
                } else if scope != 0 {
                    Classification::NotEligible
                } else {
                    match ev.last_activity_days_ago {
                        None => Classification::NotAssessed(NotAssessedReason::MissingObservation),
                        Some(days) => if days < 0 {
                            Classification::NotAssessed(NotAssessedReason::InvalidQuantity)
                        } else if days <= lookback_of(check) {
                            Classification::NotEligible
                        } else if ev.billed_quantity < 0 {
                            Classification::NotAssessed(NotAssessedReason::InvalidQuantity)
                        } else if rate.check != check || !rate.quote_valid {
                            Classification::NotAssessed(NotAssessedReason::MissingRate)
                        } else {
                            match rate.per_unit {
                                None => Classification::NotAssessed(NotAssessedReason::MissingRate),
                                Some(unit_rate) => if unit_rate < 0 {
                                    Classification::NotAssessed(NotAssessedReason::InvalidRate)
                                } else {
                                    let product = ev.billed_quantity as int * unit_rate as int;
                                    if product > i128::MAX as int {
                                        Classification::NotAssessed(NotAssessedReason::ArithmeticOverflow)
                                    } else {
                                        priced_spec(product as i128, threshold_of(check))
                                    }
                                }
                            }
                        }
                    }
                }
            }
        }
    }

    pub open spec fn either_side(cost: i128, threshold: i128) -> bool {
        match priced_spec(cost, threshold) {
            Classification::Priced { monthly_savings } => monthly_savings == cost && cost > 0 && cost >= threshold,
            Classification::BelowThreshold { monthly_cost } => monthly_cost == cost && (cost <= 0 || cost < threshold),
            _ => false,
        }
    }
}

macro_rules! classify_core {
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
        let scope_present = flux_core::scope_present(
            core_check($check),
            $ev.dependents.is_some(),
            $ev.executions_in_lookback.is_some(),
        );
        if !scope_present {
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

/// Classify one subject against one check. Returns `NotEligible` when the kind
/// or the check's signal does not match, `Blocked` when protection withholds
/// guidance, `NotAssessed` when required evidence is missing, otherwise the
/// threshold comparison decides `Priced` vs `BelowThreshold`.
#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures result == classify_spec(check, ev, rate),))]
pub fn classify(check: CheckId, ev: OtherEvidence, rate: UnitRate) -> Classification {
    classify_core!(check, ev, rate)
}

/// The eligible resource kind for each stable check ID.
#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures result == resource_kind_of(check),))]
pub const fn check_kind(check: CheckId) -> ResourceKind {
    match flux_core::check_kind(core_check(check)) {
        flux_core::ResourceKind::DmsReplicationInstance => ResourceKind::DmsReplicationInstance,
        flux_core::ResourceKind::CodepipelinePipeline => ResourceKind::CodepipelinePipeline,
    }
}

/// Monthly savings threshold in USD micros for each stable check ID.
#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures result == threshold_of(check),))]
pub const fn threshold_value(check: CheckId) -> i128 {
    flux_core::threshold_value(core_check(check))
}

/// Activity lookback for each stable check ID.
#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures result == lookback_of(check),))]
pub const fn lookback_value(check: CheckId) -> i128 {
    flux_core::lookback_value(core_check(check))
}

/// The dependency-scope field for this check. `None` means the scope was not
/// observed.
#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures result == scope_value_spec(check, ev),))]
pub const fn scope_value(check: CheckId, ev: OtherEvidence) -> Option<i128> {
    let present = flux_core::scope_present(
        core_check(check),
        ev.dependents.is_some(),
        ev.executions_in_lookback.is_some(),
    );
    if !present {
        return None;
    }
    Some(flux_core::scope_count(
        core_check(check),
        match ev.dependents {
            Some(value) => value,
            None => 0,
        },
        match ev.executions_in_lookback {
            Some(value) => value,
            None => 0,
        },
    ))
}

const fn core_protection(protection: Protection) -> flux_core::Protection {
    match protection {
        Protection::None => flux_core::Protection::None,
        Protection::RetentionHold => flux_core::Protection::RetentionHold,
        Protection::LegalHold => flux_core::Protection::LegalHold,
        Protection::TaggedKeep => flux_core::Protection::TaggedKeep,
    }
}

const fn core_check(check: CheckId) -> flux_core::CheckId {
    match check {
        CheckId::UnusedDmsInstance => flux_core::CheckId::UnusedDmsInstance,
        CheckId::StaleCodepipeline => flux_core::CheckId::StaleCodepipeline,
    }
}

/// Absent dependency scope is reported against the field that check requires.
#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures result == scope_reason_spec(check),))]
pub const fn scope_reason(check: CheckId) -> NotAssessedReason {
    match flux_core::scope_reason(core_check(check)) {
        flux_core::NotAssessedReason::InvalidQuantity => NotAssessedReason::InvalidQuantity,
        flux_core::NotAssessedReason::InvalidRate => NotAssessedReason::InvalidRate,
        flux_core::NotAssessedReason::InvalidPolicy => NotAssessedReason::InvalidPolicy,
        flux_core::NotAssessedReason::MissingObservation => NotAssessedReason::MissingObservation,
        flux_core::NotAssessedReason::MissingDependencyScope => {
            NotAssessedReason::MissingDependencyScope
        }
        flux_core::NotAssessedReason::MissingRate => NotAssessedReason::MissingRate,
        flux_core::NotAssessedReason::ArithmeticOverflow => NotAssessedReason::ArithmeticOverflow,
    }
}

/// The single threshold decision: a strictly positive monthly cost at or above
/// the threshold flags; anything else (below threshold, zero or negative) does
/// not, so a non-positive threshold can never turn a zero cost into a claim.
#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures result == priced_spec(monthly_cost, threshold),))]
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

/// One published assessment item: only this ID, its evidence, and its priced
/// component or explicit unpriced reason.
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

/// A priced USD amount derived from an [`OtherReport`], ready for the existing
/// savings recommendation consumer. Unpriced classifications return `None`
/// from [`OtherReport::savings_amount`] instead of manufacturing a zero amount.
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

    /// The exact priced amount in USD micros.
    pub const fn usd_micros(&self) -> i128 {
        self.usd_micros
    }

    /// Decimal USD text with exactly six fractional digits.
    pub fn as_str(&self) -> &str {
        &self.text
    }
}

/// The consumer-facing report: at most one item per (subject, check ID), with
/// totals computed only from priced items. Monetary totals are USD micros.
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

    /// The item for one (subject, check ID) pair, if the report has it.
    pub fn item_for(&self, check: CheckId, subject: &str) -> Option<&AssessmentItem<'a>> {
        self.items
            .iter()
            .find(|item| item.check == check && item.subject == subject)
    }

    /// Price one report item for the existing savings consumer. Only a
    /// `Priced` classification produces an amount; every other outcome is
    /// explicitly unpriced and returns `None`.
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

    /// Sum of priced monthly savings in USD micros. Non-priced items contribute nothing.
    pub fn savings_total(&self) -> Result<i128, OtherError> {
        self.items.iter().try_fold(0_i128, |total, item| {
            total
                .checked_add(item.classification.monthly_savings())
                .ok_or(OtherError::SavingsOverflow)
        })
    }

    /// Number of items that were not priced; never folded into a zero claim.
    pub fn unpriced_count(&self) -> usize {
        self.items
            .iter()
            .filter(|item| !item.classification.is_priced())
            .count()
    }
}

/// Failure to project an Other report through the existing savings consumer.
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

/// Project one Other report item through the real savings CSV consumer. The
/// amount comes only from this report; the view supplies the bound subject,
/// source, evidence reference and period. No partial CSV is returned on error.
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
        amount.as_ref().map(|amount| amount.as_str()),
        "USD",
        BillingPeriod::Monthly,
    )?;
    encode_savings_csv(view, safe_report, &[recommendation]).map_err(OtherProjectionError::from)
}

/// Require the quoted region to match the resource identity as well as the
/// indexed offer. A valid regional tariff for a different region cannot price
/// this subject; malformed or non-ARN subjects have no quote authority.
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

/// Evaluate the Other boundary: validate identities, classify each input, and
/// collapse exact duplicate evidence to one item per (subject, check ID).
/// Conflicting duplicates are rejected rather than silently merged.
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
