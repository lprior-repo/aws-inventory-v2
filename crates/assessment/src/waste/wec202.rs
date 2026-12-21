//! wec202 — EC2 waste checks: `oversized_memory` and `underused_accelerator`.
//!
//! The input contract is one deployed `AWS::EC2::Instance`: EC2 supplies the
//! eligible kind, provisioned memory (GiB), and accelerator count; adapted
//! CloudWatch evidence supplies peak memory (GiB) or peak accelerator use
//! (percent). Current and remediation-target monthly costs are cents.
//!
//! | Check ID | Eligible kind | Evidenced signal | Default threshold | Lookback | Exclusions | Remediation |
//! | --- | --- | --- | --- | --- | --- | --- |
//! | `wec202.oversized_memory` | general-purpose or memory-optimized | peak memory at most 25% of provisioned | at least 1000 cents/month | at least 14 days and caller-required minimum | protection and retention block guidance | price a smaller-memory target |
//! | `wec202.underused_accelerator` | accelerated-computing with at least one accelerator | peak accelerator use at most 10% | at least 1000 cents/month | at least 14 days and caller-required minimum | protection and retention block guidance | price a lower-accelerator target |
//!
//! This module keeps classification deterministic and links the pure classifier
//! directly to the Verus specification used by proof witnesses. Consumer-facing
//! cost assessments resolve current and target amounts from published dated EC2
//! rates through `classify_with_ec2_prices`.
//!
//! Pure, deterministic, table-driven; no I/O. The observed signal comes from
//! metered evidence over a proven lookback window; consumer-facing pricing uses
//! dated, scoped EC2 offer rates for both deployed and remediation target. The
//! core classifier can also accept already-resolved cents for proof/test use;
//! missing required evidence yields [`Classification::NotAssessed`], never a
//! zero, a negative, or a savings claim. A hygiene flag alone never produces a
//! billing claim — the priced component is the computed monthly cost delta
//! itself.
//!
//! Each check ID is isolated: an instance only matches the checks whose
//! eligible kinds it actually uses, and only its own evidence and priced
//! component are emitted. Protection and retention exclusions block cleanup
//! guidance and never yield savings.
//!
//! The savings CSV projection for the consuming boundary lives in
//! [`projection`]; the unit tests live in [`tests`].

#![cfg_attr(inventory_verus, feature(proc_macro_hygiene))]

#[cfg(inventory_verus)]
use vstd::prelude::*;

#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CheckId {
    OversizedMemory,
    UnderusedAccelerator,
}

impl CheckId {
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::OversizedMemory => "wec202.oversized_memory",
            Self::UnderusedAccelerator => "wec202.underused_accelerator",
        }
    }
}

#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum InstanceKind {
    GeneralPurpose,
    MemoryOptimized,
    ComputeOptimized,
    AcceleratedComputing,
}

#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Exclusion {
    Protection,
    Retention,
}

#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ObservationEvidence {
    pub lookback_days: Option<i128>,
    pub required_min_days: i128,
}

#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct InstanceEvidence {
    pub kind: InstanceKind,
    pub provisioned_memory_gib: i128,
    pub observed_peak_memory_gib: Option<i128>,
    pub accelerator_count: i128,
    pub observed_peak_accelerator_pct: Option<i128>,
    pub observation: ObservationEvidence,
    pub monthly_cost_cents: Option<i128>,
    pub target_monthly_cost_cents: Option<i128>,
    /// Digest of the canonical resource identity associated with this evidence.
    #[cfg(not(inventory_verus))]
    pub resource_identity_digest: Option<[u8; 32]>,
    /// Digest of the exact deployed EC2 `InstanceType` canonical fact associated
    /// with these utilization observations; price-backed assessment requires an exact match.
    pub instance_type_digest: Option<[u8; 32]>,
    pub exclusion: Option<Exclusion>,
}

#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Wec202Config {
    pub memory_max_peak_pct: i128,
    pub accelerator_max_peak_pct: i128,
    pub savings_threshold_cents: i128,
}

/// Classification produced while bound to one canonical EC2 resource identity.
/// Its private fields prevent callers from relabeling a price-backed result.
#[cfg(not(inventory_verus))]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct PriceBoundAssessment<'a> {
    identity: crate::snapshot::s03::ResourceIdentity<'a>,
    resource_identity_digest: [u8; 32],
    check: CheckId,
    classification: Classification,
}

#[cfg(not(inventory_verus))]
impl<'a> PriceBoundAssessment<'a> {
    pub const fn check(&self) -> CheckId {
        self.check
    }

    pub const fn classification(&self) -> Classification {
        self.classification
    }

    pub const fn identity(&self) -> &crate::snapshot::s03::ResourceIdentity<'a> {
        &self.identity
    }

    pub const fn resource_identity_digest(&self) -> [u8; 32] {
        self.resource_identity_digest
    }
}

#[cfg(not(inventory_verus))]
pub fn resource_identity_digest(identity: &crate::snapshot::s03::ResourceIdentity<'_>) -> [u8; 32] {
    let mut hasher = blake3::Hasher::new();
    for part in [
        identity.account(),
        identity.region(),
        identity.kind(),
        identity.id(),
    ] {
        let mut encoded_length = [0_u8; 8];
        let source_length = part.len().to_be_bytes();
        for (target, source) in encoded_length
            .iter_mut()
            .rev()
            .zip(source_length.iter().rev())
        {
            *target = *source;
        }
        hasher.update(&encoded_length);
        hasher.update(part.as_bytes());
    }
    *hasher.finalize().as_bytes()
}

/// The target instance type to price. Capacity and accelerator eligibility
/// are derived from the exact canonical EC2 offer selected by the query.
#[cfg(not(inventory_verus))]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Ec2RemediationTarget<'a> {
    pub instance_type: &'a str,
}

impl Wec202Config {
    pub const fn default() -> Self {
        Self {
            memory_max_peak_pct: 25,
            accelerator_max_peak_pct: 10,
            savings_threshold_cents: 1000,
        }
    }
}

#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum NotAssessedReason {
    MissingObservation,
    ShortObservationWindow,
    InvalidQuantity,
    InvalidConfig,
    InvalidCost,
    MissingSourceCost,
    MissingTargetCost,
    InvalidPriceQuote,
    InvalidRemediationTarget,
    ArithmeticOverflow,
}

#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Classification {
    Priced { monthly_savings: i128 },
    BelowThreshold { delta: i128 },
    NotAssessed(NotAssessedReason),
    NotEligible,
    Excluded(Exclusion),
}

#[cfg(inventory_verus)]
verus! {
    pub open spec fn cfg_default() -> Wec202Config {
        Wec202Config { memory_max_peak_pct: 25, accelerator_max_peak_pct: 10,
            savings_threshold_cents: 1000 }
    }

    pub open spec fn observation_bounds_valid_spec(o: ObservationEvidence) -> bool {
        o.required_min_days >= 0 && match o.lookback_days {
            Some(days) => days >= 0,
            None => true,
        }
    }

    pub open spec fn observation_reason_spec(o: ObservationEvidence) -> Option<NotAssessedReason> {
        if o.required_min_days < 0 || matches!(o.lookback_days, Some(days) if days < 0) {
            Some(NotAssessedReason::InvalidQuantity)
        } else {
            match o.lookback_days {
                None => Some(NotAssessedReason::MissingObservation),
                Some(days) if days < 14 || days < o.required_min_days =>
                    Some(NotAssessedReason::ShortObservationWindow),
                Some(_) => None,
            }
        }
    }

    pub open spec fn max_scaled_spec() -> int {
        170141183460469231731687303715884105727int / 100int
    }

    pub open spec fn quantities_reason_spec(inst: InstanceEvidence) -> Option<NotAssessedReason> {
        if inst.provisioned_memory_gib < 0 || inst.accelerator_count < 0 {
            Some(NotAssessedReason::InvalidQuantity)
        } else if inst.provisioned_memory_gib > max_scaled_spec() {
            Some(NotAssessedReason::ArithmeticOverflow)
        } else {
            match inst.observed_peak_memory_gib {
                Some(peak) => {
                    if peak > max_scaled_spec() {
                        Some(NotAssessedReason::ArithmeticOverflow)
                    } else if peak < 0 || peak > inst.provisioned_memory_gib {
                        Some(NotAssessedReason::InvalidQuantity)
                    } else {
                        pct_reason_spec(inst)
                    }
                }
                None => pct_reason_spec(inst),
            }
        }
    }

    pub open spec fn pct_reason_spec(inst: InstanceEvidence) -> Option<NotAssessedReason> {
        match inst.observed_peak_accelerator_pct {
            Some(pct) if pct < 0 || pct > 100 => Some(NotAssessedReason::InvalidQuantity),
            _ => None,
        }
    }

    pub open spec fn cfg_valid_spec(cfg: Wec202Config) -> bool {
        0 <= cfg.memory_max_peak_pct <= 100
            && 0 <= cfg.accelerator_max_peak_pct <= 100
    }

    pub open spec fn memory_signal_ok_spec(inst: InstanceEvidence, cfg: Wec202Config) -> bool {
        match inst.observed_peak_memory_gib {
            Some(peak) => {
                let lhs = peak * 100;
                let rhs = cfg.memory_max_peak_pct * inst.provisioned_memory_gib;
                i128::MIN as int <= lhs && lhs <= i128::MAX as int
                    && i128::MIN as int <= rhs && rhs <= i128::MAX as int
                    && lhs <= rhs
            }
            None => false,
        }
    }

    pub open spec fn accelerator_signal_ok_spec(inst: InstanceEvidence, cfg: Wec202Config) -> bool {
        match inst.observed_peak_accelerator_pct {
            Some(pct) => pct <= cfg.accelerator_max_peak_pct,
            None => false,
        }
    }

    pub open spec fn threshold_classification_spec(delta: i128, threshold: i128) -> Classification {
        if delta > 0 && delta >= threshold {
            Classification::Priced { monthly_savings: delta }
        } else {
            Classification::BelowThreshold { delta }
        }
    }

    pub open spec fn classify_costs_spec(
        source: i128, target: i128, threshold: i128, signal_ok: bool,
    ) -> Classification {
        let delta = source as int - target as int;
        if delta < i128::MIN as int || delta > i128::MAX as int {
            Classification::NotAssessed(NotAssessedReason::ArithmeticOverflow)
        } else if !signal_ok || !(delta > 0 && delta >= threshold as int) {
            Classification::BelowThreshold { delta: delta as i128 }
        } else {
            Classification::Priced { monthly_savings: delta as i128 }
        }
    }

    pub open spec fn eligible_spec(check: CheckId, inst: InstanceEvidence) -> bool {
        match check {
            CheckId::OversizedMemory => inst.kind == InstanceKind::GeneralPurpose
                || inst.kind == InstanceKind::MemoryOptimized,
            CheckId::UnderusedAccelerator => inst.kind == InstanceKind::AcceleratedComputing
                && inst.accelerator_count > 0,
        }
    }

    pub open spec fn classify_after_observation_spec(
        check: CheckId, inst: InstanceEvidence, cfg: Wec202Config,
    ) -> Classification {
        match quantities_reason_spec(inst) {
            Some(reason) => Classification::NotAssessed(reason),
            None => {
                if !cfg_valid_spec(cfg) {
                    Classification::NotAssessed(NotAssessedReason::InvalidConfig)
                } else {
                    match (inst.monthly_cost_cents, inst.target_monthly_cost_cents) {
                        (None, _) => Classification::NotAssessed(NotAssessedReason::MissingSourceCost),
                        (Some(_), None) => Classification::NotAssessed(NotAssessedReason::MissingTargetCost),
                        (Some(source), Some(target)) => {
                            if source < 0 || target < 0 {
                                Classification::NotAssessed(NotAssessedReason::InvalidCost)
                            } else {
                                let signal = match check {
                                    CheckId::OversizedMemory => memory_signal_ok_spec(inst, cfg),
                                    CheckId::UnderusedAccelerator => accelerator_signal_ok_spec(inst, cfg),
                                };
                                classify_costs_spec(
                                    source, target, cfg.savings_threshold_cents, signal,
                                )
                            }
                        }
                    }
                }
            }
        }
    }

    pub open spec fn classify_spec(
        check: CheckId, inst: InstanceEvidence, cfg: Wec202Config,
    ) -> Classification {
        if !eligible_spec(check, inst) {
            Classification::NotEligible
        } else {
            match inst.exclusion {
                Some(exclusion) => Classification::Excluded(exclusion),
                None => match observation_reason_spec(inst.observation) {
                    Some(reason) => Classification::NotAssessed(reason),
                    None => match (check, inst.observed_peak_memory_gib,
                        inst.observed_peak_accelerator_pct) {
                        (CheckId::OversizedMemory, None, _) |
                        (CheckId::UnderusedAccelerator, _, None) =>
                            Classification::NotAssessed(NotAssessedReason::MissingObservation),
                        _ => classify_after_observation_spec(check, inst, cfg),
                    },
                },
            }
        }
    }

    pub proof fn classify_ineligible_spec(
        check: CheckId, inst: InstanceEvidence, cfg: Wec202Config,
    )
        requires !eligible_spec(check, inst),
        ensures classify_spec(check, inst, cfg) == Classification::NotEligible,
    {
        reveal(classify_spec);
        reveal(eligible_spec);
    }

    pub proof fn classify_excluded_spec(
        check: CheckId, inst: InstanceEvidence, cfg: Wec202Config, exclusion: Exclusion,
    )
        requires eligible_spec(check, inst), inst.exclusion == Some(exclusion),
        ensures classify_spec(check, inst, cfg) == Classification::Excluded(exclusion),
    {
        reveal(classify_spec);
        reveal(eligible_spec);
    }

    pub proof fn classify_observation_failure_spec(
        check: CheckId, inst: InstanceEvidence, cfg: Wec202Config, reason: NotAssessedReason,
    )
        requires eligible_spec(check, inst), inst.exclusion.is_none(),
            observation_reason_spec(inst.observation) == Some(reason),
        ensures classify_spec(check, inst, cfg) == Classification::NotAssessed(reason),
    {
        reveal(classify_spec);
        reveal(observation_reason_spec);
        reveal(eligible_spec);
    }
    pub open spec fn either_side_spec(delta: i128, threshold: i128) -> bool {
        match threshold_classification_spec(delta, threshold) {
            Classification::Priced { monthly_savings } =>
                monthly_savings == delta && delta > 0 && delta >= threshold,
            Classification::BelowThreshold { delta: actual } =>
                actual == delta && (delta <= 0 || delta < threshold),
            _ => false,
        }
    }
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures result == eligible_spec(check, inst),))]
fn is_eligible(check: CheckId, inst: InstanceEvidence) -> bool {
    match check {
        CheckId::OversizedMemory => match inst.kind {
            InstanceKind::GeneralPurpose | InstanceKind::MemoryOptimized => {
                #[cfg(inventory_verus)]
                verus_exec_expr! { proof {
                    reveal(eligible_spec);
                    assert(inst.kind == InstanceKind::GeneralPurpose
                        || inst.kind == InstanceKind::MemoryOptimized);
                    assert(eligible_spec(check, inst));
                } };
                true
            }
            InstanceKind::ComputeOptimized | InstanceKind::AcceleratedComputing => {
                #[cfg(inventory_verus)]
                verus_exec_expr! { proof {
                    reveal(eligible_spec);
                    assert(!(inst.kind == InstanceKind::GeneralPurpose
                        || inst.kind == InstanceKind::MemoryOptimized));
                    assert(!eligible_spec(check, inst));
                } };
                false
            }
        },
        CheckId::UnderusedAccelerator => match inst.kind {
            InstanceKind::AcceleratedComputing => {
                if inst.accelerator_count > 0 {
                    #[cfg(inventory_verus)]
                    verus_exec_expr! { proof {
                        reveal(eligible_spec);
                        assert(inst.kind == InstanceKind::AcceleratedComputing
                            && inst.accelerator_count > 0);
                        assert(eligible_spec(check, inst));
                    } };
                    true
                } else {
                    #[cfg(inventory_verus)]
                    verus_exec_expr! { proof {
                        reveal(eligible_spec);
                        assert(inst.kind == InstanceKind::AcceleratedComputing
                            && !(inst.accelerator_count > 0));
                        assert(!eligible_spec(check, inst));
                    } };
                    false
                }
            }
            InstanceKind::GeneralPurpose
            | InstanceKind::MemoryOptimized
            | InstanceKind::ComputeOptimized => {
                #[cfg(inventory_verus)]
                verus_exec_expr! { proof {
                    reveal(eligible_spec);
                    assert(!(inst.kind == InstanceKind::AcceleratedComputing
                        && inst.accelerator_count > 0));
                    assert(!eligible_spec(check, inst));
                } };
                false
            }
        },
    }
}

/// Resolve prices only when utilization evidence is bound to the same canonical
/// EC2 resource identity. The returned private-field wrapper carries that
/// identity through publication so a priced result cannot be relabeled.
#[cfg(not(inventory_verus))]
pub fn classify_with_ec2_prices<'a>(
    identity: crate::snapshot::s03::ResourceIdentity<'a>,
    check: CheckId,
    inst: InstanceEvidence,
    index: &crate::prices::p02::PriceIndex,
    source_query: crate::prices::p04::Ec2Query<'_>,
    target_query: crate::prices::p04::Ec2Query<'_>,
    remediation_target: Ec2RemediationTarget<'_>,
    cfg: Wec202Config,
) -> PriceBoundAssessment<'a> {
    let classification = if inst.resource_identity_digest
        == Some(resource_identity_digest(&identity))
        && identity.kind() == "aws::ec2::instance"
        && identity.region() == source_query.region.as_str()
    {
        classify_with_ec2_prices_inner(
            check,
            inst,
            index,
            source_query,
            target_query,
            remediation_target,
            cfg,
        )
    } else {
        Classification::NotAssessed(NotAssessedReason::InvalidPriceQuote)
    };
    PriceBoundAssessment {
        identity,
        resource_identity_digest: resource_identity_digest(&identity),
        check,
        classification,
    }
}

/// Price-backed classification after canonical identity binding has succeeded.
#[cfg(not(inventory_verus))]
fn classify_with_ec2_prices_inner(
    check: CheckId,
    mut inst: InstanceEvidence,
    index: &crate::prices::p02::PriceIndex,
    mut source_query: crate::prices::p04::Ec2Query<'_>,
    mut target_query: crate::prices::p04::Ec2Query<'_>,
    remediation_target: Ec2RemediationTarget<'_>,
    cfg: Wec202Config,
) -> Classification {
    use crate::prices::{
        p01::{Currency, DecimalScaled, Unit, UsageQuantity},
        p02::{PriceIndex, PriceInstant},
        p04::price_ec2_hours,
    };

    if inst.monthly_cost_cents.is_some()
        || inst.target_monthly_cost_cents.is_some()
        || !matches!(
            PriceInstant::parse(index.publication_timestamp()),
            Ok(published_at) if published_at <= source_query.at
        )
        || source_query.partition != target_query.partition
        || source_query.region != target_query.region
        || source_query.at != target_query.at
        || source_query.currency != Currency::USD
        || target_query.currency != Currency::USD
        || source_query.family != target_query.family
        || source_query.platform != target_query.platform
        || source_query.operating_system != target_query.operating_system
        || source_query.tenancy != target_query.tenancy
        || source_query.license_model != target_query.license_model
        || inst.instance_type_digest.is_none_or(|digest| {
            digest != *blake3::hash(source_query.instance_type.as_bytes()).as_bytes()
        })
        || target_query.instance_type != remediation_target.instance_type
    {
        return Classification::NotAssessed(NotAssessedReason::InvalidPriceQuote);
    }
    let preliminary = classify(
        check,
        InstanceEvidence {
            monthly_cost_cents: None,
            target_monthly_cost_cents: None,
            ..inst
        },
        cfg,
    );
    if preliminary != Classification::NotAssessed(NotAssessedReason::MissingSourceCost) {
        return preliminary;
    }
    let hours = match DecimalScaled::parse("730")
        .and_then(|amount| UsageQuantity::new(Unit::Hours, amount))
    {
        Ok(hours) => hours,
        Err(_) => return Classification::NotAssessed(NotAssessedReason::InvalidPriceQuote),
    };
    source_query.hours = hours;
    target_query.hours = hours;

    let source_quote = match price_ec2_hours(index, source_query) {
        Ok(quote) => quote,
        Err(crate::prices::p04::Ec2PriceError::Unpriced) => {
            return Classification::NotAssessed(NotAssessedReason::MissingSourceCost);
        }
        Err(_) => return Classification::NotAssessed(NotAssessedReason::InvalidPriceQuote),
    };
    let target_quote = match price_ec2_hours(index, target_query) {
        Ok(quote) => quote,
        Err(crate::prices::p04::Ec2PriceError::Unpriced) => {
            let target_type_exists = index.products().iter().any(|offer| {
                offer.dimensions().iter().any(|(key, value)| {
                    key == "instanceType" && value == target_query.instance_type
                })
            });
            return if target_type_exists {
                Classification::NotAssessed(NotAssessedReason::MissingTargetCost)
            } else {
                Classification::NotAssessed(NotAssessedReason::InvalidRemediationTarget)
            };
        }
        Err(_) => return Classification::NotAssessed(NotAssessedReason::InvalidPriceQuote),
    };
    let (source_memory_gib, source_accelerator_count, source_kind) =
        match offer_capacity(source_quote.offer()) {
            Some(capacity) => capacity,
            None => return Classification::NotAssessed(NotAssessedReason::InvalidPriceQuote),
        };
    if source_memory_gib != inst.provisioned_memory_gib
        || source_accelerator_count != inst.accelerator_count
        || source_kind != inst.kind
    {
        return Classification::NotAssessed(NotAssessedReason::InvalidPriceQuote);
    }
    let (target_memory_gib, target_accelerator_count, target_kind) =
        match offer_capacity(target_quote.offer()) {
            Some(capacity) => capacity,
            None => {
                return Classification::NotAssessed(NotAssessedReason::InvalidRemediationTarget);
            }
        };
    let target_is_eligible = match check {
        CheckId::OversizedMemory => {
            matches!(
                inst.kind,
                InstanceKind::GeneralPurpose | InstanceKind::MemoryOptimized
            ) && target_memory_gib > 0
                && target_memory_gib < source_memory_gib
                && matches!(inst.observed_peak_memory_gib, Some(peak)
                    if peak <= target_memory_gib)
                && target_accelerator_count == source_accelerator_count
                && matches!(
                    target_kind,
                    InstanceKind::GeneralPurpose | InstanceKind::MemoryOptimized
                )
        }
        CheckId::UnderusedAccelerator => {
            inst.kind == InstanceKind::AcceleratedComputing
                && target_accelerator_count > 0
                && target_accelerator_count < source_accelerator_count
                && target_memory_gib == source_memory_gib
                && target_kind == InstanceKind::AcceleratedComputing
        }
    };
    let remediated_dimension = match check {
        CheckId::OversizedMemory => "memory",
        CheckId::UnderusedAccelerator => "gpu",
    };
    if !same_product_dimensions_except(
        source_quote.offer(),
        target_quote.offer(),
        remediated_dimension,
    ) {
        return Classification::NotAssessed(NotAssessedReason::InvalidRemediationTarget);
    }
    if !target_is_eligible {
        return Classification::NotAssessed(NotAssessedReason::InvalidRemediationTarget);
    }
    let source_cents = match exact_usd_cents(source_quote.amount()) {
        Some(cents) => cents,
        None => return Classification::NotAssessed(NotAssessedReason::InvalidPriceQuote),
    };
    let target_cents = match exact_usd_cents(target_quote.amount()) {
        Some(cents) => cents,
        None => return Classification::NotAssessed(NotAssessedReason::InvalidPriceQuote),
    };
    inst.monthly_cost_cents = Some(source_cents);
    inst.target_monthly_cost_cents = Some(target_cents);
    classify(check, inst, cfg)
}

#[cfg(not(inventory_verus))]
fn same_product_dimensions_except(
    source: &crate::prices::p02::SkuOffer,
    target: &crate::prices::p02::SkuOffer,
    remediated_dimension: &str,
) -> bool {
    let dimensions_match = |left: &[(String, String)], right: &[(String, String)]| {
        left.iter()
            .filter(|(key, _)| key != "instanceType" && key != remediated_dimension)
            .all(|(key, value)| {
                right
                    .iter()
                    .filter(|(candidate, _)| candidate == key)
                    .map(|(_, candidate)| candidate)
                    .eq([value])
            })
    };
    dimensions_match(source.dimensions(), target.dimensions())
        && dimensions_match(target.dimensions(), source.dimensions())
}

#[cfg(not(inventory_verus))]
fn offer_capacity(offer: &crate::prices::p02::SkuOffer) -> Option<(i128, i128, InstanceKind)> {
    let dimension = |key: &str| {
        let mut values = offer
            .dimensions()
            .iter()
            .filter(|(dimension, _)| dimension == key)
            .map(|(_, value)| value.as_str());
        let value = values.next()?;
        values.next().is_none().then_some(value)
    };
    let memory_gib = dimension("memory")?.strip_suffix(" GiB")?.parse::<i128>()?;
    let accelerator_count = match dimension("gpu")? {
        "N/A" => 0,
        value => value.parse::<i128>().ok()?,
    };
    let kind = match dimension("instanceFamily")? {
        "General purpose" => InstanceKind::GeneralPurpose,
        "Memory optimized" => InstanceKind::MemoryOptimized,
        "GPU instance" => InstanceKind::AcceleratedComputing,
        _ => return None,
    };
    (memory_gib > 0 && accelerator_count >= 0).then_some((memory_gib, accelerator_count, kind))
}

#[cfg(not(inventory_verus))]
fn exact_usd_cents(amount: crate::prices::p01::Money) -> Option<i128> {
    const SCALED_UNITS_PER_CENT: i128 = 100_000_000;
    if amount.currency() != crate::prices::p01::Currency::USD {
        return None;
    }
    let scaled = amount.scaled_units();
    (scaled % SCALED_UNITS_PER_CENT == 0).then_some(scaled / SCALED_UNITS_PER_CENT)
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures result == classify_spec(check, inst, cfg),))]

/// Core deterministic classifier for already-resolved costs. Consumer code
/// that publishes savings must use [`classify_with_ec2_prices`] so amounts are
/// resolved from dated, scoped EC2 rates instead of caller-supplied cents.
pub fn classify(check: CheckId, inst: InstanceEvidence, cfg: Wec202Config) -> Classification {
    let eligible = is_eligible(check, inst);
    if !eligible {
        #[cfg(inventory_verus)]
        verus_exec_expr! { proof {
            assert(!eligible_spec(check, inst));
            classify_ineligible_spec(check, inst, cfg);
        } };
        return Classification::NotEligible;
    }
    if let Some(exclusion) = inst.exclusion {
        #[cfg(inventory_verus)]
        verus_exec_expr! { proof {
            assert(eligible_spec(check, inst));
            classify_excluded_spec(check, inst, cfg, exclusion);
        } };
        return Classification::Excluded(exclusion);
    }
    if let Err(reason) = validate_observation(inst.observation) {
        #[cfg(inventory_verus)]
        verus_exec_expr! { proof {
            assert(eligible_spec(check, inst));
            assert(inst.exclusion.is_none());
            assert(observation_reason_spec(inst.observation) == Some(reason));
            classify_observation_failure_spec(check, inst, cfg, reason);
        } };
        return Classification::NotAssessed(reason);
    }
    let signal_present = match check {
        CheckId::OversizedMemory => inst.observed_peak_memory_gib.is_some(),
        CheckId::UnderusedAccelerator => inst.observed_peak_accelerator_pct.is_some(),
    };
    if !signal_present {
        #[cfg(inventory_verus)]
        verus_exec_expr! { proof {
            assert(classify_spec(check, inst, cfg)
                == Classification::NotAssessed(NotAssessedReason::MissingObservation));
        } };
        return Classification::NotAssessed(NotAssessedReason::MissingObservation);
    }
    if let Err(reason) = validate_quantities(inst) {
        #[cfg(inventory_verus)]
        verus_exec_expr! { proof { assert(classify_spec(check, inst, cfg) == Classification::NotAssessed(reason)); } };
        return Classification::NotAssessed(reason);
    }
    if !cfg_valid(cfg) {
        #[cfg(inventory_verus)]
        verus_exec_expr! { proof {
            assert(classify_spec(check, inst, cfg)
                == Classification::NotAssessed(NotAssessedReason::InvalidConfig));
        } };
        return Classification::NotAssessed(NotAssessedReason::InvalidConfig);
    }
    let source = match inst.monthly_cost_cents {
        Some(value) => value,
        None => {
            #[cfg(inventory_verus)]
            verus_exec_expr! { proof {
                assert(classify_spec(check, inst, cfg)
                    == Classification::NotAssessed(NotAssessedReason::MissingSourceCost));
            } };
            return Classification::NotAssessed(NotAssessedReason::MissingSourceCost);
        }
    };
    let target = match inst.target_monthly_cost_cents {
        Some(value) => value,
        None => {
            #[cfg(inventory_verus)]
            verus_exec_expr! { proof {
                assert(classify_spec(check, inst, cfg)
                    == Classification::NotAssessed(NotAssessedReason::MissingTargetCost));
            } };
            return Classification::NotAssessed(NotAssessedReason::MissingTargetCost);
        }
    };
    if source < 0 || target < 0 {
        #[cfg(inventory_verus)]
        verus_exec_expr! { proof {
            assert(classify_spec(check, inst, cfg)
                == Classification::NotAssessed(NotAssessedReason::InvalidCost));
        } };
        return Classification::NotAssessed(NotAssessedReason::InvalidCost);
    }
    let delta = match source.checked_sub(target) {
        Some(value) => value,
        None => {
            #[cfg(inventory_verus)]
            verus_exec_expr! { proof {
                assert(classify_spec(check, inst, cfg)
                    == Classification::NotAssessed(NotAssessedReason::ArithmeticOverflow));
            } };
            return Classification::NotAssessed(NotAssessedReason::ArithmeticOverflow);
        }
    };
    let signal_ok = match check {
        CheckId::OversizedMemory => memory_signal_ok(inst, cfg),
        CheckId::UnderusedAccelerator => accelerator_signal_ok(inst, cfg),
    };
    if !signal_ok {
        #[cfg(inventory_verus)]
        verus_exec_expr! { proof {
            assert(classify_spec(check, inst, cfg) == Classification::BelowThreshold { delta });
        } };
        return Classification::BelowThreshold { delta };
    }
    let result = threshold_classification(delta, cfg.savings_threshold_cents);
    #[cfg(inventory_verus)]
    verus_exec_expr! { proof { assert(classify_spec(check, inst, cfg) == result); } };
    result
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    (match result { Ok(()) => None, Err(reason) => Some(reason) })
        == observation_reason_spec(obs),
))]
fn validate_observation(obs: ObservationEvidence) -> Result<(), NotAssessedReason> {
    if obs.required_min_days < 0 || matches!(obs.lookback_days, Some(days) if days < 0) {
        return Err(NotAssessedReason::InvalidQuantity);
    }
    match obs.lookback_days {
        None => Err(NotAssessedReason::MissingObservation),
        Some(days) if days < 14 || days < obs.required_min_days => {
            Err(NotAssessedReason::ShortObservationWindow)
        }
        Some(_) => Ok(()),
    }
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    result == match quantities_reason_spec(inst) {
        Some(reason) => Err(reason),
        None => Ok(()),
    },
))]
fn validate_quantities(inst: InstanceEvidence) -> Result<(), NotAssessedReason> {
    if inst.provisioned_memory_gib < 0 || inst.accelerator_count < 0 {
        return Err(NotAssessedReason::InvalidQuantity);
    }
    if inst.provisioned_memory_gib > i128::MAX / 100 {
        return Err(NotAssessedReason::ArithmeticOverflow);
    }
    if let Some(peak) = inst.observed_peak_memory_gib {
        if peak > i128::MAX / 100 {
            return Err(NotAssessedReason::ArithmeticOverflow);
        }
        if peak < 0 || peak > inst.provisioned_memory_gib {
            return Err(NotAssessedReason::InvalidQuantity);
        }
    }
    if matches!(inst.observed_peak_accelerator_pct, Some(pct) if !(0..=100).contains(&pct)) {
        return Err(NotAssessedReason::InvalidQuantity);
    }
    Ok(())
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures result == cfg_valid_spec(cfg),))]
fn cfg_valid(cfg: Wec202Config) -> bool {
    cfg.memory_max_peak_pct >= 0
        && cfg.memory_max_peak_pct <= 100
        && cfg.accelerator_max_peak_pct >= 0
        && cfg.accelerator_max_peak_pct <= 100
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    result.is_some() == (i128::MIN as int <= left as int * right as int
        && left as int * right as int <= i128::MAX as int),
    result.is_some() ==> result.unwrap() as int == left as int * right as int,
))]
fn checked_memory_product(left: i128, right: i128) -> Option<i128> {
    left.checked_mul(right)
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures result == memory_signal_ok_spec(inst, cfg),))]
fn memory_signal_ok(inst: InstanceEvidence, cfg: Wec202Config) -> bool {
    match inst.observed_peak_memory_gib {
        Some(peak) => match (
            checked_memory_product(peak, 100),
            checked_memory_product(cfg.memory_max_peak_pct, inst.provisioned_memory_gib),
        ) {
            (Some(lhs), Some(rhs)) => {
                #[cfg(inventory_verus)]
                verus_exec_expr! { proof {
                    assert(lhs as int == peak as int * 100);
                    assert(rhs as int
                        == cfg.memory_max_peak_pct as int * inst.provisioned_memory_gib as int);
                } };
                lhs <= rhs
            }
            _ => {
                #[cfg(inventory_verus)]
                verus_exec_expr! { proof {
                    assert(!(i128::MIN as int <= peak as int * 100
                        && peak as int * 100 <= i128::MAX as int
                        && i128::MIN as int <= cfg.memory_max_peak_pct as int
                            * inst.provisioned_memory_gib as int
                        && cfg.memory_max_peak_pct as int * inst.provisioned_memory_gib as int
                            <= i128::MAX as int));
                } };
                false
            }
        },
        None => false,
    }
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures result == accelerator_signal_ok_spec(inst, cfg),))]
fn accelerator_signal_ok(inst: InstanceEvidence, cfg: Wec202Config) -> bool {
    match inst.observed_peak_accelerator_pct {
        Some(pct) => pct <= cfg.accelerator_max_peak_pct,
        None => false,
    }
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures result == threshold_classification_spec(delta, threshold),))]
pub fn threshold_classification(delta: i128, threshold: i128) -> Classification {
    if delta > 0 && delta >= threshold {
        Classification::Priced {
            monthly_savings: delta,
        }
    } else {
        Classification::BelowThreshold { delta }
    }
}

// Native-only: the CSV projection, its tests, and the Kani harnesses are
// cargo build/test artifacts, not part of the Verus-verified decision core,
// so the standalone `specs/verus/proofAiweC202.rs` build must not resolve
// them (its E0583 came from `mod projection;` being unresolvable there).
#[cfg(not(inventory_verus))]
mod projection;
#[cfg(not(inventory_verus))]
pub use projection::{Finding, Wec202ProjectionError, encode_savings_csv_for_findings};

#[cfg(all(not(inventory_verus), test))]
mod tests;

#[cfg(all(not(inventory_verus), kani))]
mod kani_proofs;
