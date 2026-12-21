//! ws306 — S3 waste checks: duplicate replica tier premium and temporary export expiry.
//!
//! Pure, deterministic, table-driven; no I/O. Replica pricing is not currently
//! available through the production boundary: this module has no S3 offer/SKU
//! mapping or scoped AWS price resolver. The former bare integer rates were
//! caller assertions, not evidence, so public callers can now supply only
//! [`TierRates::unavailable`]. Replica findings remain not-assessed until an
//! actual scoped pricing adapter is available. A hygiene flag never produces
//! a billing claim. Unknown retention is never recast as expired.
//!
//! Each check ID is isolated: an object only ever matches the check whose
//! signal it actually carries (a replica tier or a temporary export), and only
//! its own evidence and priced component are emitted.

#[cfg(not(inventory_verus))]
use crate::evidence::{
    fact::{AmountBasis, StableId},
    view::{AssessmentView, FindingView},
};
#[cfg(not(inventory_verus))]
use crate::report::csv::savings::{
    BillingPeriod, SavingsInputError, SavingsProjectionError, SavingsRecommendationInput,
    encode_savings_csv,
};
#[cfg(not(inventory_verus))]
use crate::report::redaction::ShareSafeReport;
#[cfg(not(inventory_verus))]
use inventory_core::inventory::ResourceKey;

#[cfg(inventory_verus)]
use vstd::prelude::*;

// The pure core is shared by cargo and Verus.  The executable functions have
// matching specifications and `when_used_as_spec` links, so proof witnesses
// exercise the deployed classifier rather than a Verus-only mirror.
#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CheckId {
    /// S3 replica stored on a more expensive tier than its source.
    DuplicateReplicaTierPremium,
    /// S3 temporary export past its proven retention TTL.
    TemporaryExportExpiry,
}

#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ObjectSignal {
    /// Cross-region or same-region replica of another object.
    Replica,
    /// Temporary export artifact with a retention window.
    TemporaryExport,
}

#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum StorageTier {
    Standard,
    InfrequentAccess,
}

#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct S3ObjectEvidence {
    pub signal: ObjectSignal,
    /// Age of the object in milliseconds, as observed at the current period.
    pub age_ms: i128,
    /// Replica-premium observation interval in milliseconds when proven; `None` when not observed.
    /// Temporary export expiry does not consume this replica-only field.
    pub observation_interval_ms: Option<i128>,
    /// Retention TTL in milliseconds when proven; `None` when not observed.
    pub retention_ttl_ms: Option<i128>,
    /// Storage tier of the replica when proven; `None` when not observed.
    pub replica_tier: Option<StorageTier>,
    /// Source storage tier when proven; `None` when not observed.
    pub source_tier: Option<StorageTier>,
    /// Tiered size in GiB when proven; `None` when not observed.
    pub tiered_gib: Option<i128>,
}

#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct TierRates {
    standard_per_gib_month: Option<i128>,
    infrequent_access_per_gib_month: Option<i128>,
}

impl TierRates {
    /// No production S3 pricing adapter currently resolves storage-class rates.
    /// This value therefore makes replica pricing explicitly unavailable.
    pub const fn unavailable() -> Self {
        Self {
            standard_per_gib_month: None,
            infrequent_access_per_gib_month: None,
        }
    }
}

#[cfg(inventory_verus)]
impl TierRates {
    /// Verifier-only values exercise checked arithmetic, not production pricing.
    pub const fn proof_fixture(standard: i128, infrequent_access: i128) -> Self {
        Self {
            standard_per_gib_month: Some(standard),
            infrequent_access_per_gib_month: Some(infrequent_access),
        }
    }
}

#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum NotAssessedReason {
    /// Age, TTL or tiered size is negative, or a replica interval is non-positive.
    InvalidQuantity,
    /// A resolved per-unit rate is negative.
    InvalidRate,
    /// The observation interval was not proven for the replica premium check.
    MissingObservationInterval,
    /// The replica tier was not proven for the premium check.
    MissingReplicaTier,
    /// The source tier was not proven for the premium check.
    MissingSourceTier,
    /// The retention TTL was not proven for the expiry check.
    MissingRetentionTtl,
    /// The tiered GiB quantity was not proven.
    MissingTieredQuantity,
    /// A required per-unit rate was not resolved.
    MissingTierRate,
    /// A required multiply/add/subtract would overflow i128.
    ArithmeticOverflow,
}

#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Classification {
    /// Priced monthly premium of the duplicate replica tier.
    Priced { monthly_premium: i128 },
    /// Premium computed but strictly below the flag threshold.
    BelowThreshold { premium: i128 },
    /// Expiry requires cleanup review but has no proven billing effect.
    HygieneFlag,
    /// Evidence insufficient — no savings claim is made.
    NotAssessed(NotAssessedReason),
    /// Object signal does not match this check's source signal.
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

    pub open spec fn opt_positive(value: Option<i128>) -> bool {
        match value {
            Some(v) => v > 0,
            None => true,
        }
    }

    /// Replica freshness is policy-specific; export expiry never calls this gate.
    pub open spec fn replica_interval_valid_spec(ev: S3ObjectEvidence) -> bool {
        opt_positive(ev.observation_interval_ms)
    }

    pub open spec fn quantities_valid(ev: S3ObjectEvidence) -> bool {
        ev.age_ms >= 0
            && opt_nonneg(ev.retention_ttl_ms)
            && opt_nonneg(ev.tiered_gib)
    }

    pub open spec fn validate_quantities_spec(
        ev: S3ObjectEvidence,
    ) -> Result<(), NotAssessedReason> {
        if quantities_valid(ev) {
            Ok(())
        } else {
            Err(NotAssessedReason::InvalidQuantity)
        }
    }

    pub open spec fn tier_rate_spec(rates: TierRates, tier: StorageTier) -> Option<i128> {
        match tier {
            StorageTier::Standard => rates.standard_per_gib_month,
            StorageTier::InfrequentAccess => rates.infrequent_access_per_gib_month,
        }
    }

    pub open spec fn threshold_classification_spec(
        premium: i128,
        threshold: i128,
    ) -> Classification {
        if premium > 0 && premium >= threshold {
            Classification::Priced { monthly_premium: premium }
        } else {
            Classification::BelowThreshold { premium }
        }
    }

    pub open spec fn i128_min() -> int {
        i128::MIN as int
    }

    pub open spec fn i128_max() -> int {
        i128::MAX as int
    }

    pub open spec fn fits_i128(value: int) -> bool {
        i128_min() <= value && value <= i128_max()
    }

    /// Spec arithmetic uses unbounded integers and explicitly checks every
    /// intermediate result, exactly like the executable checked operations.
    pub open spec fn replica_premium_spec(
        gib: i128,
        replica_rate: i128,
        source_rate: i128,
    ) -> Result<i128, NotAssessedReason> {
        let replica_cost = gib as int * replica_rate as int;
        let source_cost = gib as int * source_rate as int;
        if fits_i128(replica_cost)
            && fits_i128(source_cost)
            && fits_i128(replica_cost - source_cost)
        {
            Ok((replica_cost - source_cost) as i128)
        } else {
            Err(NotAssessedReason::ArithmeticOverflow)
        }
    }

    pub open spec fn classify_replica_premium_spec(
        ev: S3ObjectEvidence,
        rates: TierRates,
        threshold: i128,
    ) -> Classification {
        if ev.signal != ObjectSignal::Replica {
            Classification::NotEligible
        } else if !replica_interval_valid_spec(ev) {
            Classification::NotAssessed(NotAssessedReason::InvalidQuantity)
        } else {
            match validate_quantities_spec(ev) {
                Err(reason) => Classification::NotAssessed(reason),
                Ok(()) => match (
                    ev.observation_interval_ms,
                    ev.replica_tier,
                    ev.source_tier,
                    ev.tiered_gib,
                ) {
                    (None, _, _, _) => {
                        Classification::NotAssessed(NotAssessedReason::MissingObservationInterval)
                    }
                    (Some(_), None, _, _) => {
                        Classification::NotAssessed(NotAssessedReason::MissingReplicaTier)
                    }
                    (Some(_), Some(_), None, _) => {
                        Classification::NotAssessed(NotAssessedReason::MissingSourceTier)
                    }
                    (Some(_), Some(_), Some(_), None) => {
                        Classification::NotAssessed(NotAssessedReason::MissingTieredQuantity)
                    }
                    (Some(_), Some(replica), Some(source), Some(gib)) => {
                        match (tier_rate_spec(rates, replica), tier_rate_spec(rates, source)) {
                            (None, _) | (_, None) => {
                                Classification::NotAssessed(NotAssessedReason::MissingTierRate)
                            }
                            (Some(replica_rate), Some(source_rate)) => {
                                if replica_rate < 0 || source_rate < 0 {
                                    Classification::NotAssessed(NotAssessedReason::InvalidRate)
                                } else {
                                    match replica_premium_spec(gib, replica_rate, source_rate) {
                                        Ok(premium) => {
                                            threshold_classification_spec(premium, threshold)
                                        }
                                        Err(reason) => Classification::NotAssessed(reason),
                                    }
                                }
                            }
                        }
                    }
                },
            }
        }
    }

    pub open spec fn classify_export_expiry_spec(ev: S3ObjectEvidence) -> Classification {
        if ev.signal != ObjectSignal::TemporaryExport {
            Classification::NotEligible
        } else {
            match validate_quantities_spec(ev) {
                Err(reason) => Classification::NotAssessed(reason),
                Ok(()) => match ev.retention_ttl_ms {
                    None => Classification::NotAssessed(NotAssessedReason::MissingRetentionTtl),
                    Some(ttl) => {
                        if ev.age_ms > ttl {
                            Classification::HygieneFlag
                        } else {
                            Classification::BelowThreshold { premium: 0 }
                        }
                    }
                },
            }
        }
    }

    pub open spec fn classify_spec(
        check: CheckId,
        ev: S3ObjectEvidence,
        rates: TierRates,
        threshold: i128,
    ) -> Classification {
        match check {
            CheckId::DuplicateReplicaTierPremium => {
                classify_replica_premium_spec(ev, rates, threshold)
            }
            CheckId::TemporaryExportExpiry => classify_export_expiry_spec(ev),
        }
    }

    /// Expiry is a hygiene flag and never carries a billing amount.
    pub open spec fn expiry_never_prices(ev: S3ObjectEvidence, rates: TierRates) -> bool {
        match classify_spec(CheckId::TemporaryExportExpiry, ev, rates, 0) {
            Classification::HygieneFlag => true,
            Classification::BelowThreshold { premium } => premium == 0,
            _ => true,
        }
    }

    /// The either-side invariant for every executable i128 premium/threshold pair.
    pub open spec fn either_side(premium: i128, threshold: i128) -> bool {
        match threshold_classification_spec(premium, threshold) {
            Classification::Priced { monthly_premium } => {
                monthly_premium == premium && premium > 0 && premium >= threshold
            }
            Classification::BelowThreshold { premium: p } => {
                p == premium && (premium <= 0 || premium < threshold)
            }
            _ => false,
        }
    }
}

#[cfg(not(inventory_verus))]
impl CheckId {
    /// Stable registration key; never renumbered.
    pub const fn as_str(self) -> &'static str {
        match self {
            CheckId::DuplicateReplicaTierPremium => "ws306.duplicate_replica_tier_premium",
            CheckId::TemporaryExportExpiry => "ws306.temporary_export_expiry",
        }
    }

    /// Distinct evidence rule ID per check, so a finding produced for one
    /// check can never be consumed as the other check for the same resource.
    pub const fn rule_id(self) -> &'static [u8] {
        match self {
            CheckId::DuplicateReplicaTierPremium => b"aws.s3.ws306.duplicate_replica_tier_premium",
            CheckId::TemporaryExportExpiry => b"aws.s3.ws306.temporary_export_expiry",
        }
    }
}

/// Machine-readable policy scope for one stable ws306 check ID.
#[cfg(not(inventory_verus))]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct PolicyDefinition {
    pub check: CheckId,
    pub eligible_kind: &'static str,
    pub aws_source: &'static str,
    pub units: &'static str,
    pub evidenced_signal: &'static str,
    pub threshold: &'static str,
    pub lookback: &'static str,
    pub exclusions: &'static str,
    pub remediation: &'static str,
}

/// S3 policy slice. Prices are not inferred from metadata; replica rows remain
/// not-assessed until a scoped AWS price quote is available.
#[cfg(not(inventory_verus))]
pub const POLICIES: [PolicyDefinition; 2] = [
    PolicyDefinition {
        check: CheckId::DuplicateReplicaTierPremium,
        eligible_kind: "AWS::S3::Object",
        aws_source: "S3 Inventory object size/storage class + replication configuration; scoped AWS offer required for price",
        units: "GiB and USD per GiB-month",
        evidenced_signal: "Replica object on a different storage class from its source, with positive observation interval",
        threshold: "monthly replica-tier premium >= configured USD threshold; missing scoped offer => not-assessed",
        lookback: "current report period; evidence age is measured from its observation timestamp",
        exclusions: "temporary exports; missing source/replica tier, quantity, observation interval, or scoped rate",
        remediation: "verify replication need and compare source/replica classes using a scoped current offer before changing storage",
    },
    PolicyDefinition {
        check: CheckId::TemporaryExportExpiry,
        eligible_kind: "AWS::S3::Object",
        aws_source: "S3 Inventory object age + explicit export retention TTL",
        units: "milliseconds for age and TTL; no billing units",
        evidenced_signal: "Temporary export object age strictly exceeds its proven retention TTL",
        threshold: "age > TTL; equality remains retained",
        lookback: "current report period; compare age and TTL from the same observation",
        exclusions: "replica objects; absent or invalid TTL; no billing or savings claim",
        remediation: "review retention, holds, and legal/protection requirements before cleanup",
    },
];

/// Window this slice prices: the monthly cost premium of the replica tier over
/// the source tier. Deterministic, bounded, no wall clock — age is evidence.
#[cfg(not(inventory_verus))]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Thresholds {
    pub monthly_premium_threshold: i128,
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(
    inventory_verus,
    verifier::when_used_as_spec(replica_interval_valid_spec)
)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    result == replica_interval_valid_spec(ev),
))]
fn replica_interval_valid(ev: S3ObjectEvidence) -> bool {
    match ev.observation_interval_ms {
        Some(interval) => interval > 0,
        None => true,
    }
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verifier::when_used_as_spec(validate_quantities_spec))]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    result == validate_quantities_spec(ev),
))]
fn validate_quantities(ev: S3ObjectEvidence) -> Result<(), NotAssessedReason> {
    let invalid_ttl = match ev.retention_ttl_ms {
        Some(ttl) => ttl < 0,
        None => false,
    };
    let invalid_gib = match ev.tiered_gib {
        Some(gib) => gib < 0,
        None => false,
    };
    if ev.age_ms < 0 || invalid_ttl || invalid_gib {
        Err(NotAssessedReason::InvalidQuantity)
    } else {
        Ok(())
    }
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verifier::when_used_as_spec(tier_rate_spec))]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    result == tier_rate_spec(rates, tier),
))]
fn tier_rate(rates: TierRates, tier: StorageTier) -> Option<i128> {
    match tier {
        StorageTier::Standard => rates.standard_per_gib_month,
        StorageTier::InfrequentAccess => rates.infrequent_access_per_gib_month,
    }
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(
    inventory_verus,
    verifier::when_used_as_spec(threshold_classification_spec)
)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    result == threshold_classification_spec(premium, threshold),
))]
pub fn threshold_classification(premium: i128, threshold: i128) -> Classification {
    if premium > 0 && premium >= threshold {
        Classification::Priced {
            monthly_premium: premium,
        }
    } else {
        Classification::BelowThreshold { premium }
    }
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verifier::when_used_as_spec(replica_premium_spec))]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    result == replica_premium_spec(gib, replica_rate, source_rate),
))]
fn replica_premium(
    gib: i128,
    replica_rate: i128,
    source_rate: i128,
) -> Result<i128, NotAssessedReason> {
    match gib.checked_mul(replica_rate) {
        None => Err(NotAssessedReason::ArithmeticOverflow),
        Some(replica_cost) => match gib.checked_mul(source_rate) {
            None => Err(NotAssessedReason::ArithmeticOverflow),
            Some(source_cost) => match replica_cost.checked_sub(source_cost) {
                Some(premium) => Ok(premium),
                None => Err(NotAssessedReason::ArithmeticOverflow),
            },
        },
    }
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(
    inventory_verus,
    verifier::when_used_as_spec(classify_replica_premium_spec)
)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    result == classify_replica_premium_spec(ev, rates, threshold),
))]
fn classify_replica_premium(
    ev: S3ObjectEvidence,
    rates: TierRates,
    threshold: i128,
) -> Classification {
    if ev.signal != ObjectSignal::Replica {
        Classification::NotEligible
    } else if !replica_interval_valid(ev) {
        Classification::NotAssessed(NotAssessedReason::InvalidQuantity)
    } else {
        match validate_quantities(ev) {
            Err(reason) => Classification::NotAssessed(reason),
            Ok(()) => match (
                ev.observation_interval_ms,
                ev.replica_tier,
                ev.source_tier,
                ev.tiered_gib,
            ) {
                (None, _, _, _) => {
                    Classification::NotAssessed(NotAssessedReason::MissingObservationInterval)
                }
                (Some(_), None, _, _) => {
                    Classification::NotAssessed(NotAssessedReason::MissingReplicaTier)
                }
                (Some(_), Some(_), None, _) => {
                    Classification::NotAssessed(NotAssessedReason::MissingSourceTier)
                }
                (Some(_), Some(_), Some(_), None) => {
                    Classification::NotAssessed(NotAssessedReason::MissingTieredQuantity)
                }
                (Some(_), Some(replica), Some(source), Some(gib)) => {
                    match (tier_rate(rates, replica), tier_rate(rates, source)) {
                        (None, _) | (_, None) => {
                            Classification::NotAssessed(NotAssessedReason::MissingTierRate)
                        }
                        (Some(replica_rate), Some(source_rate)) => {
                            if replica_rate < 0 || source_rate < 0 {
                                Classification::NotAssessed(NotAssessedReason::InvalidRate)
                            } else {
                                match replica_premium(gib, replica_rate, source_rate) {
                                    Ok(premium) => threshold_classification(premium, threshold),
                                    Err(reason) => Classification::NotAssessed(reason),
                                }
                            }
                        }
                    }
                }
            },
        }
    }
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(
    inventory_verus,
    verifier::when_used_as_spec(classify_export_expiry_spec)
)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    result == classify_export_expiry_spec(ev),
))]
fn classify_export_expiry(ev: S3ObjectEvidence) -> Classification {
    if ev.signal != ObjectSignal::TemporaryExport {
        Classification::NotEligible
    } else {
        match validate_quantities(ev) {
            Err(reason) => Classification::NotAssessed(reason),
            Ok(()) => match ev.retention_ttl_ms {
                None => Classification::NotAssessed(NotAssessedReason::MissingRetentionTtl),
                Some(ttl) => {
                    if ev.age_ms > ttl {
                        Classification::HygieneFlag
                    } else {
                        Classification::BelowThreshold { premium: 0 }
                    }
                }
            },
        }
    }
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verifier::when_used_as_spec(classify_spec))]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    result == classify_spec(check, ev, rates, threshold),
))]
pub fn classify(
    check: CheckId,
    ev: S3ObjectEvidence,
    rates: TierRates,
    threshold: i128,
) -> Classification {
    match check {
        CheckId::DuplicateReplicaTierPremium => classify_replica_premium(ev, rates, threshold),
        CheckId::TemporaryExportExpiry => classify_export_expiry(ev),
    }
}

#[cfg(not(inventory_verus))]
mod consumer;
#[cfg(not(inventory_verus))]
pub use consumer::{ObjectAssessment, S3ObjectObservation, assess_object, record_finding};

/// Converts the classifier's whole-USD monthly premium to report USD micros,
/// binds one current finding, then uses the shared CSV projection unchanged.
#[cfg(not(inventory_verus))]
pub fn encode_savings_csv_for_check<'view, 'data>(
    view: &'view AssessmentView<'data>,
    safe_report: &ShareSafeReport<'data>,
    binding: SavingsBinding<'_>,
    check: CheckId,
    evidence: S3ObjectEvidence,
    rates: TierRates,
    threshold: i128,
    billing_period: BillingPeriod,
) -> Result<String, Ws306ProjectionError>
where
    'view: 'data,
{
    let mut matched: Option<FindingView<'data>> = None;
    for candidate in view.findings() {
        let finding = candidate.finding();
        if candidate.resource() == binding.resource
            && finding.period() == binding.report_period
            && finding.evidence_source() == binding.source
            && finding.stable_id() == binding.finding_id
            // Rule ID and subject are bound separately: the rule identifies
            // this exact check, the subject is the resource ID the view's
            // coverage binding matches (evidence/view.rs requires
            // subject_key == resource id). A finding produced for the other
            // check on the same resource is rejected here, never projected.
            && finding.rule_id() == check.rule_id()
            && finding.subject_key() == binding.resource.id.as_str().as_bytes()
        {
            if let Some(previous) = matched {
                if previous.finding() != candidate.finding()
                    || previous.resource() != candidate.resource()
                {
                    return Err(Ws306ProjectionError::AmbiguousFinding);
                }
                continue;
            }
            matched = Some(candidate);
        }
    }
    let finding = matched.ok_or(Ws306ProjectionError::UnboundFinding)?;
    let classification = classify(check, evidence, rates, threshold);
    let amount_micros = recommendation_usd_micros(classification, finding.amount_basis())?;
    let amount_text = amount_micros.map(format_usd_micros);
    let recommendation =
        SavingsRecommendationInput::new(finding, amount_text.as_deref(), "USD", billing_period)?;
    Ok(encode_savings_csv(view, safe_report, &[recommendation])?)
}

#[cfg(not(inventory_verus))]
#[derive(Clone, Copy)]
pub struct SavingsBinding<'a> {
    pub resource: &'a ResourceKey,
    pub report_period: u64,
    pub source: &'a [u8],
    pub finding_id: StableId,
}

#[cfg(not(inventory_verus))]
fn recommendation_usd_micros(
    classification: Classification,
    basis: AmountBasis,
) -> Result<Option<u64>, Ws306ProjectionError> {
    match classification {
        Classification::Priced { monthly_premium } if monthly_premium > 0 => match basis {
            AmountBasis::Gross { usd_micros } => {
                let expected = u64::try_from(monthly_premium)
                    .ok()
                    .and_then(|dollars| dollars.checked_mul(1_000_000))
                    .ok_or(Ws306ProjectionError::InvalidPriceBasis)?;
                if expected == usd_micros {
                    Ok(Some(usd_micros))
                } else {
                    Err(Ws306ProjectionError::InvalidPriceBasis)
                }
            }
            AmountBasis::Absent => Ok(None),
            _ => Err(Ws306ProjectionError::InvalidPriceBasis),
        },
        // The expiry check is a hygiene flag: it flags cleanup guidance but
        // never carries a billing claim, whatever the finding's basis is.
        Classification::HygieneFlag => Ok(None),
        Classification::Priced { .. } => Err(Ws306ProjectionError::InvalidPriceBasis),
        Classification::BelowThreshold { .. }
        | Classification::NotAssessed(_)
        | Classification::NotEligible => match basis {
            AmountBasis::Absent
            | AmountBasis::KnownZero
            | AmountBasis::Gross { .. }
            | AmountBasis::Incremental { .. }
            | AmountBasis::Uncertain { .. } => Ok(None),
        },
    }
}

#[cfg(not(inventory_verus))]
fn format_usd_micros(value: u64) -> String {
    let dollars = value / 1_000_000;
    let micros = value % 1_000_000;
    format!("{dollars}.{micros:06}")
}

#[cfg(not(inventory_verus))]
#[derive(Debug, thiserror::Error)]
pub enum Ws306ProjectionError {
    #[error("ws306 has no unique current finding bound to the resource, period and source")]
    UnboundFinding,
    #[error("ws306 has multiple findings bound to the same resource, period and source")]
    AmbiguousFinding,
    #[error("ws306 priced amount does not exactly match its gross USD evidence basis")]
    InvalidPriceBasis,
    #[error(transparent)]
    Input(#[from] SavingsInputError),
    #[error(transparent)]
    Projection(#[from] SavingsProjectionError),
}

#[cfg(kani)]
mod kani_proofs;

#[cfg(test)]
mod tests {
    use super::*;

    const THRESHOLD: i128 = 100;

    fn replica(gib: Option<i128>) -> S3ObjectEvidence {
        S3ObjectEvidence {
            signal: ObjectSignal::Replica,
            age_ms: 1_000,
            observation_interval_ms: Some(1_000),
            retention_ttl_ms: None,
            replica_tier: Some(StorageTier::Standard),
            source_tier: Some(StorageTier::InfrequentAccess),
            tiered_gib: gib,
        }
    }

    fn export(age_ms: i128, ttl: Option<i128>) -> S3ObjectEvidence {
        S3ObjectEvidence {
            signal: ObjectSignal::TemporaryExport,
            age_ms,
            observation_interval_ms: None,
            retention_ttl_ms: ttl,
            replica_tier: None,
            source_tier: None,
            tiered_gib: None,
        }
    }

    fn rates() -> TierRates {
        TierRates::unavailable()
    }

    // ---- duplicate replica tier premium happy path ----

    #[test]
    fn replica_premium_without_scoped_quote_is_not_assessed() {
        // Complete replica evidence is not a quote for either storage class.
        let c = classify(
            CheckId::DuplicateReplicaTierPremium,
            replica(Some(100)),
            rates(),
            THRESHOLD,
        );
        assert_eq!(
            c,
            Classification::NotAssessed(NotAssessedReason::MissingTierRate)
        );
    }

    // ---- threshold exactness on both sides ----

    #[test]
    fn missing_price_is_not_assessed_even_at_threshold() {
        let c = classify(
            CheckId::DuplicateReplicaTierPremium,
            replica(Some(100)),
            rates(),
            1100,
        );
        assert_eq!(
            c,
            Classification::NotAssessed(NotAssessedReason::MissingTierRate)
        );
    }

    #[test]
    fn threshold_cannot_classify_without_a_quote() {
        let c = classify(
            CheckId::DuplicateReplicaTierPremium,
            replica(Some(100)),
            rates(),
            1101,
        );
        assert_eq!(
            c,
            Classification::NotAssessed(NotAssessedReason::MissingTierRate)
        );
    }

    // ---- eligibility isolation ----

    #[test]
    fn export_is_not_eligible_for_replica_check() {
        let c = classify(
            CheckId::DuplicateReplicaTierPremium,
            export(10_000, Some(5_000)),
            rates(),
            THRESHOLD,
        );
        assert_eq!(c, Classification::NotEligible);
    }

    #[test]
    fn replica_is_not_eligible_for_expiry_check() {
        let c = classify(
            CheckId::TemporaryExportExpiry,
            replica(Some(100)),
            rates(),
            THRESHOLD,
        );
        assert_eq!(c, Classification::NotEligible);
    }

    // ---- temporary export expiry ----

    #[test]
    fn expired_export_flags_without_a_priced_amount() {
        let c = classify(
            CheckId::TemporaryExportExpiry,
            export(10_000, Some(5_000)),
            rates(),
            THRESHOLD,
        );
        assert_eq!(c, Classification::HygieneFlag);
    }

    #[test]
    fn unexpired_export_stays_below_threshold() {
        let c = classify(
            CheckId::TemporaryExportExpiry,
            export(1_000, Some(5_000)),
            rates(),
            THRESHOLD,
        );
        assert_eq!(c, Classification::BelowThreshold { premium: 0 });
    }

    #[test]
    fn missing_ttl_is_never_treated_as_expired() {
        let c = classify(
            CheckId::TemporaryExportExpiry,
            export(10_000, None),
            rates(),
            THRESHOLD,
        );
        assert_eq!(
            c,
            Classification::NotAssessed(NotAssessedReason::MissingRetentionTtl)
        );
    }

    // ---- not-assessed gating (adverse cases) ----

    #[test]
    fn missing_replica_tier_is_not_assessed() {
        let ev = S3ObjectEvidence {
            replica_tier: None,
            ..replica(Some(100))
        };
        let c = classify(CheckId::DuplicateReplicaTierPremium, ev, rates(), THRESHOLD);
        assert_eq!(
            c,
            Classification::NotAssessed(NotAssessedReason::MissingReplicaTier)
        );
    }

    #[test]
    fn missing_source_tier_is_not_assessed() {
        let ev = S3ObjectEvidence {
            source_tier: None,
            ..replica(Some(100))
        };
        let c = classify(CheckId::DuplicateReplicaTierPremium, ev, rates(), THRESHOLD);
        assert_eq!(
            c,
            Classification::NotAssessed(NotAssessedReason::MissingSourceTier)
        );
    }

    #[test]
    fn missing_tiered_quantity_is_not_assessed() {
        let c = classify(
            CheckId::DuplicateReplicaTierPremium,
            replica(None),
            rates(),
            THRESHOLD,
        );
        assert_eq!(
            c,
            Classification::NotAssessed(NotAssessedReason::MissingTieredQuantity)
        );
    }

    #[test]
    fn observation_interval_rejects_missing_zero_and_invalid_then_recovers() {
        let missing = S3ObjectEvidence {
            observation_interval_ms: None,
            ..replica(Some(100))
        };
        assert_eq!(
            classify(
                CheckId::DuplicateReplicaTierPremium,
                missing,
                rates(),
                THRESHOLD
            ),
            Classification::NotAssessed(NotAssessedReason::MissingObservationInterval)
        );
        let zero = S3ObjectEvidence {
            observation_interval_ms: Some(0),
            ..replica(Some(100))
        };
        assert_eq!(
            classify(
                CheckId::DuplicateReplicaTierPremium,
                zero,
                rates(),
                THRESHOLD
            ),
            Classification::NotAssessed(NotAssessedReason::InvalidQuantity)
        );
        let invalid = S3ObjectEvidence {
            observation_interval_ms: Some(-1),
            ..replica(Some(100))
        };
        assert_eq!(
            classify(
                CheckId::DuplicateReplicaTierPremium,
                invalid,
                rates(),
                THRESHOLD
            ),
            Classification::NotAssessed(NotAssessedReason::InvalidQuantity)
        );
        for ev in [missing, zero, invalid] {
            let recovered = S3ObjectEvidence {
                observation_interval_ms: Some(1_000),
                ..ev
            };
            assert_eq!(
                classify(
                    CheckId::DuplicateReplicaTierPremium,
                    recovered,
                    rates(),
                    THRESHOLD
                ),
                Classification::NotAssessed(NotAssessedReason::MissingTierRate)
            );
        }
    }

    #[test]
    fn unresolved_tier_rate_is_not_assessed() {
        let r = TierRates::unavailable();
        let c = classify(
            CheckId::DuplicateReplicaTierPremium,
            replica(Some(100)),
            r,
            THRESHOLD,
        );
        assert_eq!(
            c,
            Classification::NotAssessed(NotAssessedReason::MissingTierRate)
        );
    }

    #[test]
    fn negative_quantity_is_not_assessed() {
        let ev = S3ObjectEvidence {
            tiered_gib: Some(-5),
            ..replica(Some(-5))
        };
        let c = classify(CheckId::DuplicateReplicaTierPremium, ev, rates(), THRESHOLD);
        assert_eq!(
            c,
            Classification::NotAssessed(NotAssessedReason::InvalidQuantity)
        );
    }

    #[test]
    fn unavailable_price_cannot_become_a_negative_or_guessed_rate() {
        let c = classify(
            CheckId::DuplicateReplicaTierPremium,
            replica(Some(100)),
            TierRates::unavailable(),
            THRESHOLD,
        );
        assert_eq!(
            c,
            Classification::NotAssessed(NotAssessedReason::MissingTierRate)
        );
    }

    // ---- no double counting: one signal yields one classification ----

    #[test]
    fn each_check_is_independent_and_single() {
        let ev = replica(Some(100));
        let a = classify(CheckId::DuplicateReplicaTierPremium, ev, rates(), THRESHOLD);
        let b = classify(CheckId::TemporaryExportExpiry, ev, rates(), THRESHOLD);
        // Replica pricing remains unknown without a scoped S3 quote.
        assert_eq!(
            a,
            Classification::NotAssessed(NotAssessedReason::MissingTierRate)
        );
        assert_eq!(b, Classification::NotEligible);
    }

    #[test]
    fn policy_table_covers_both_stable_s3_checks_without_pricing_hygiene() {
        assert_eq!(POLICIES.len(), 2);
        assert_eq!(POLICIES[0].check, CheckId::DuplicateReplicaTierPremium);
        assert_eq!(POLICIES[0].eligible_kind, "AWS::S3::Object");
        assert!(POLICIES[0].aws_source.contains("S3 Inventory"));
        assert!(POLICIES[0].units.contains("GiB"));
        assert!(POLICIES[0].threshold.contains("not-assessed"));
        assert!(POLICIES[0].lookback.contains("current report period"));
        assert!(POLICIES[0].remediation.contains("scoped current offer"));

        assert_eq!(POLICIES[1].check, CheckId::TemporaryExportExpiry);
        assert_eq!(POLICIES[1].eligible_kind, "AWS::S3::Object");
        assert!(POLICIES[1].aws_source.contains("retention TTL"));
        assert!(POLICIES[1].units.contains("no billing"));
        assert!(POLICIES[1].threshold.contains("age > TTL"));
        assert!(POLICIES[1].exclusions.contains("no billing"));
        assert!(POLICIES[1].remediation.contains("holds"));
    }

    #[test]
    fn check_id_strings_are_stable() {
        assert_eq!(
            CheckId::DuplicateReplicaTierPremium.as_str(),
            "ws306.duplicate_replica_tier_premium"
        );
        assert_eq!(
            CheckId::TemporaryExportExpiry.as_str(),
            "ws306.temporary_export_expiry"
        );
        assert_eq!(
            CheckId::DuplicateReplicaTierPremium.rule_id(),
            b"aws.s3.ws306.duplicate_replica_tier_premium"
        );
        assert_eq!(
            CheckId::TemporaryExportExpiry.rule_id(),
            b"aws.s3.ws306.temporary_export_expiry"
        );
        assert_ne!(
            CheckId::DuplicateReplicaTierPremium.rule_id(),
            CheckId::TemporaryExportExpiry.rule_id()
        );
    }

    #[test]
    fn same_tier_without_a_scoped_quote_is_not_assessed() {
        let ev = S3ObjectEvidence {
            replica_tier: Some(StorageTier::InfrequentAccess),
            source_tier: Some(StorageTier::InfrequentAccess),
            ..replica(Some(100))
        };
        let c = classify(CheckId::DuplicateReplicaTierPremium, ev, rates(), THRESHOLD);
        assert_eq!(
            c,
            Classification::NotAssessed(NotAssessedReason::MissingTierRate)
        );
    }
}
