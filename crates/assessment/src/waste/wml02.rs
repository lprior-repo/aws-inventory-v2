//! wml02 — ML waste checks: unused provisioned Bedrock throughput and inactive
//! SageMaker notebook. Pure, deterministic, table-driven; no I/O.
//!
//! Each check ID is isolated: a resource only ever matches the check whose
//! deployed kind it actually is, and only its own evidence and priced component
//! are emitted. The priced component is the proven committed spend over the
//! lookback (from the bill itself), so no billing claim is made from a hygiene
//! flag and no rate is invented: pricing joins only on proven quantities.
//! That lookback quantity is not independently monthly; CSV monthly projection
//! requires separate monthly evidence; without authoritative lookback usage,
//! the consumer may display only a nonbilling unknown-coverage row.
//! Missing required evidence yields [`Classification::NotAssessed`], never a
//! zero, a negative, or a savings claim. Observed activity is a counterexample:
//! the active resource matches no waste check.

#[cfg(inventory_verus)]
use vstd::prelude::*;

#[cfg(not(inventory_verus))]
pub mod consumer;

#[cfg(inventory_verus)]
#[path = "wml02/consumer.rs"]
pub mod consumer;

#[cfg(flux)]
extern crate flux_core;

#[path = "wml02/flux_core.rs"]
mod flux_core;

// =====================================================================
// Verus specifications for the shared executable WML02 types below. The
// specifications reduce concrete equality in specs/verus/proofAiwml02.rs.
// =====================================================================
#[cfg(inventory_verus)]
verus! {

pub open spec fn opt_nonneg_spec(value: Option<i128>) -> bool {
    match value {
        Some(v) => v >= 0,
        None => true,
    }
}

/// Every proven quantity must be non-negative; absent means unknown, not zero.
pub open spec fn quantities_valid_spec(e: MlEvidence) -> bool {
    opt_nonneg_spec(e.committed_spend_usd_micros)
        && opt_nonneg_spec(e.observed_usage_events)
        && opt_nonneg_spec(e.lookback_hours)
        && match e.lookback_hours {
            Some(hours) => hours > 0,
            None => true,
        }
}

pub open spec fn check_kind_spec(check: CheckId) -> MlKind {
    match check {
        CheckId::UnusedProvisionedBedrockThroughput => {
            MlKind::BedrockProvisionedThroughput
        }
        CheckId::InactiveNotebook => MlKind::SageMakerNotebook,
    }
}

/// Explicit pair matching avoids relying on derived `PartialEq` in Verus.
pub open spec fn kind_matches_spec(check: CheckId, kind: MlKind) -> bool {
    match (check, kind) {
        (CheckId::UnusedProvisionedBedrockThroughput, MlKind::BedrockProvisionedThroughput) => true,
        (CheckId::InactiveNotebook, MlKind::SageMakerNotebook) => true,
        _ => false,
    }
}

/// The single threshold decision: a strictly positive delta at or above the
/// threshold flags; anything else does not, so a non-positive threshold can
/// never turn a zero or a loss into a savings claim.
pub open spec fn threshold_classification_spec(
    delta: i128,
    threshold: i128,
) -> Classification {
    if delta > 0 && delta >= threshold {
        Classification::Priced { monthly_savings: delta }
    } else {
        Classification::BelowThreshold { delta }
    }
}

/// The unused-throughput / inactive-notebook delta is exactly the proven
/// committed spend over the lookback — a proven quantity, never a rate guess.
pub open spec fn unused_delta_spec(e: MlEvidence) -> i128 {
    match e.committed_spend_usd_micros {
        Some(spend) => spend,
        None => 0,
    }
}

/// One (check, resource) classification. Eligibility gate, deployed identity,
/// committed spend, lookback, retention, quantity validity, then the usage
/// observation: unobserved is not-assessed, observed activity is not eligible
/// (an active counterexample never matches a waste check), and only a proven
/// zero-usage resource reaches the threshold comparison.
pub open spec fn classify_spec(
    check: CheckId,
    e: MlEvidence,
    threshold: i128,
) -> Classification {
    if !kind_matches_spec(check, e.kind) {
        Classification::NotEligible
    } else if e.deployed_resource_digest.is_none() {
        Classification::NotAssessed(NotAssessedReason::MissingDeployedIdentity)
    } else if !quantities_valid_spec(e) {
        Classification::NotAssessed(NotAssessedReason::InvalidQuantity)
    } else if e.retention_guard {
        Classification::NotAssessed(NotAssessedReason::RetentionProtected)
    } else if e.committed_spend_usd_micros.is_none() {
        Classification::NotAssessed(NotAssessedReason::MissingCommittedSpend)
    } else if e.lookback_hours.is_none() {
        Classification::NotAssessed(NotAssessedReason::MissingLookback)
    } else {
        match e.observed_usage_events {
            None => Classification::NotAssessed(NotAssessedReason::MissingUsageObservation),
            Some(usage) => {
                if usage > 0 {
                    Classification::NotEligible
                } else {
                    threshold_classification_spec(unused_delta_spec(e), threshold)
                }
            }
        }
    }
}

/// The either-side invariant holds for every delta/threshold pair.
pub open spec fn either_side_spec(delta: i128, threshold: i128) -> bool {
    match threshold_classification_spec(delta, threshold) {
        Classification::Priced { monthly_savings } => {
            monthly_savings == delta && delta > 0 && delta >= threshold
        }
        Classification::BelowThreshold { delta: d } => {
            d == delta && (delta <= 0 || delta < threshold)
        }
        _ => false,
    }
}

} // verus!

// =====================================================================
// Shared executable definitions. Verus verifies these same functions through
// verus_spec postconditions; native builds execute the identical bodies.
// =====================================================================

/// Stable check IDs — one per ML waste slice. Never renumbered.
#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CheckId {
    /// A provisioned Bedrock throughput commitment with no proven usage over
    /// the lookback.
    UnusedProvisionedBedrockThroughput,
    /// A SageMaker notebook instance with no proven usage over the lookback.
    InactiveNotebook,
}

#[cfg(not(inventory_verus))]
impl CheckId {
    /// Stable registration key; never renumbered.
    pub const fn as_str(&self) -> &'static str {
        match self {
            CheckId::UnusedProvisionedBedrockThroughput => {
                "wml02.unused_provisioned_bedrock_throughput"
            }
            CheckId::InactiveNotebook => "wml02.inactive_sagemaker_notebook",
        }
    }

    pub const fn finding_rule_id(&self) -> &'static [u8] {
        match self {
            CheckId::UnusedProvisionedBedrockThroughput => {
                b"wml02.unused_provisioned_bedrock_throughput"
            }
            CheckId::InactiveNotebook => b"wml02.inactive_sagemaker_notebook",
        }
    }
}

/// Deployed ML kinds this slice distinguishes.
#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MlKind {
    BedrockProvisionedThroughput,
    SageMakerNotebook,
    Other,
}

/// Proven per-resource evidence. Absent means unknown, never zero.
#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct MlEvidence {
    pub kind: MlKind,
    /// Digest of the deployed resource the evidence is bound to.
    pub deployed_resource_digest: Option<[u8; 32]>,
    /// Proven committed spend in USD micros over the lookback, from the bill.
    /// For Bedrock this is the `ProvisionedModelUnits` commitment line; for the
    /// notebook the billed instance spend. A hygiene flag alone never produces
    /// this value and a resolved amount is a proven quantity, not a rate join.
    pub committed_spend_usd_micros: Option<i128>,
    /// Proven usage observations over the lookback; `None` when not observed.
    pub observed_usage_events: Option<i128>,
    pub lookback_hours: Option<i128>,
    /// A protection or retention policy blocks cleanup guidance for this
    /// resource regardless of usage.
    pub retention_guard: bool,
}

/// Why a check could not be assessed; always maps to "no savings claim".
#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum NotAssessedReason {
    /// A proven quantity is negative.
    InvalidQuantity,
    /// No proven committed spend over the lookback.
    MissingCommittedSpend,
    /// Usage was not observed over the lookback — unknown, not zero.
    MissingUsageObservation,
    /// No observation interval.
    MissingLookback,
    /// No deployed resource identity.
    MissingDeployedIdentity,
    /// A protection or retention policy blocks cleanup guidance.
    RetentionProtected,
    /// Conflicting observations were supplied for the same deployed identity.
    ConflictingEvidence,
}

/// The outcome for one (check, resource) pair.
#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Classification {
    /// Priced savings equal to proven committed spend over the lookback.
    /// Monthly CSV presentation requires independent monthly evidence.
    Priced { monthly_savings: i128 },
    /// Delta computed but strictly below the flag threshold.
    BelowThreshold { delta: i128 },
    /// Evidence insufficient or guidance blocked — no savings claim is made.
    NotAssessed(NotAssessedReason),
    /// Kind does not match this check, or the resource is demonstrably active.
    NotEligible,
}

/// The single threshold decision: a strictly positive delta at or above the
/// threshold flags; anything else (below threshold, zero or negative) does
/// not, so a non-positive threshold can never turn a zero or a loss into a
/// savings claim.
#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    result == threshold_classification_spec(delta, threshold),
))]
#[cfg_attr(flux, flux::sig(fn(delta: i128, threshold: i128) -> Classification))]
pub fn threshold_classification(delta: i128, threshold: i128) -> Classification {
    if flux_core::threshold_eligible(delta, threshold) {
        Classification::Priced {
            monthly_savings: delta,
        }
    } else {
        Classification::BelowThreshold { delta }
    }
}

/// Every proven quantity must be non-negative; absent means unknown, not zero.
#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    result == !quantities_valid_spec(e),
))]
fn quantities_are_invalid(e: MlEvidence) -> bool {
    matches!(e.committed_spend_usd_micros, Some(v) if v < 0)
        || matches!(e.observed_usage_events, Some(v) if v < 0)
        || matches!(e.lookback_hours, Some(v) if v <= 0)
}

/// The unused-throughput / inactive-notebook delta is exactly the proven
/// committed spend over the lookback.
#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    result == unused_delta_spec(e),
))]
fn unused_delta(e: MlEvidence) -> i128 {
    match e.committed_spend_usd_micros {
        Some(spend) => spend,
        None => 0,
    }
}

/// Native kind gate with an explicit correspondence to the specification's
/// single check-to-kind mapping, so every early exit has the same predicate.
#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    result == kind_matches_spec(check, e.kind),
))]
#[cfg_attr(flux, flux::sig(fn(check: CheckId, e: MlEvidence) -> bool[
    (check == CheckId::UnusedProvisionedBedrockThroughput && e.kind == MlKind::BedrockProvisionedThroughput)
        || (check == CheckId::InactiveNotebook && e.kind == MlKind::SageMakerNotebook)
]))]
fn kind_matches(check: CheckId, e: MlEvidence) -> bool {
    match (check, e.kind) {
        (CheckId::UnusedProvisionedBedrockThroughput, MlKind::BedrockProvisionedThroughput) => {
            flux_core::kind_eligible(1, 1)
        }
        (CheckId::InactiveNotebook, MlKind::SageMakerNotebook) => flux_core::kind_eligible(2, 2),
        _ => false,
    }
}

/// Classify one resource against one check. Returns `NotEligible` when the
/// kind does not match the check or the resource is demonstrably active,
/// `NotAssessed` when required evidence is missing or guidance is blocked,
/// otherwise the threshold comparison decides `Priced` vs `BelowThreshold`.
#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    result == classify_spec(check, e, threshold),
))]
pub fn classify(check: CheckId, e: MlEvidence, threshold: i128) -> Classification {
    if !kind_matches(check, e) {
        return Classification::NotEligible;
    }
    if e.deployed_resource_digest.is_none() {
        return Classification::NotAssessed(NotAssessedReason::MissingDeployedIdentity);
    }
    if quantities_are_invalid(e) {
        return Classification::NotAssessed(NotAssessedReason::InvalidQuantity);
    }
    if e.retention_guard {
        return Classification::NotAssessed(NotAssessedReason::RetentionProtected);
    }
    if e.committed_spend_usd_micros.is_none() {
        return Classification::NotAssessed(NotAssessedReason::MissingCommittedSpend);
    }
    if e.lookback_hours.is_none() {
        return Classification::NotAssessed(NotAssessedReason::MissingLookback);
    }
    match e.observed_usage_events {
        None => Classification::NotAssessed(NotAssessedReason::MissingUsageObservation),
        Some(usage) if usage > 0 => Classification::NotEligible,
        Some(_) => {
            let (spend_known, spend) = match e.committed_spend_usd_micros {
                Some(spend) => (true, spend),
                None => (false, 0),
            };
            let (usage_known, usage) = match e.observed_usage_events {
                Some(usage) => (true, usage),
                None => (false, 0),
            };
            let (hours_known, hours) = match e.lookback_hours {
                Some(hours) => (true, hours),
                None => (false, 0),
            };
            let identity_present = e.deployed_resource_digest.is_some();
            let kind = match e.kind {
                MlKind::BedrockProvisionedThroughput => 1,
                MlKind::SageMakerNotebook => 2,
                MlKind::Other => 0,
            };
            let check = match check {
                CheckId::UnusedProvisionedBedrockThroughput => 1,
                CheckId::InactiveNotebook => 2,
            };
            if flux_core::eligible_for_savings(
                check,
                kind,
                identity_present,
                e.retention_guard,
                spend_known,
                spend,
                usage_known,
                usage,
                hours_known,
                hours,
                threshold,
            ) {
                Classification::Priced {
                    monthly_savings: spend,
                }
            } else {
                Classification::BelowThreshold {
                    delta: unused_delta(e),
                }
            }
        }
    }
}

/// The one emitted item per (check, subject): only its own ID, evidence and
/// priced component or explicit unpriced reason. Exact duplicates collapse;
/// conflicting observations for one deployed identity fail closed regardless
/// of input order, including reuse under different check IDs. Distinct
/// deployed identities remain isolated.
#[cfg(not(inventory_verus))]
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct MlAssessment {
    items: Vec<(CheckId, Classification)>,
    publication: Vec<(CheckId, i128)>,
}

#[cfg(not(inventory_verus))]
impl MlAssessment {
    pub fn items(&self) -> &[(CheckId, Classification)] {
        &self.items
    }

    /// Only the priced, positive outcomes from this assessment are publishable.
    pub fn publication(&self) -> &[(CheckId, i128)] {
        &self.publication
    }
}

#[cfg(not(inventory_verus))]
pub fn assess_batch(rows: &[(CheckId, MlEvidence)], threshold: i128) -> MlAssessment {
    // A digest is a deployed-resource identity, not a check-scoped identity.
    // Detect every conflicting use before classifying so neither input order
    // nor a second check ID can publish one resource twice.
    let mut conflicted: Vec<[u8; 32]> = Vec::new();
    for (index, (check, evidence)) in rows.iter().enumerate() {
        let Some(digest) = evidence.deployed_resource_digest else {
            continue;
        };
        let conflict = rows.iter().take(index).any(|(prior_check, prior)| {
            prior.deployed_resource_digest == Some(digest)
                && (*prior_check != *check || *prior != *evidence)
        });
        if conflict && !conflicted.contains(&digest) {
            conflicted.push(digest);
        }
    }

    let mut out: Vec<(CheckId, Classification)> = Vec::new();
    let mut seen: Vec<(CheckId, [u8; 32])> = Vec::new();
    for (check, evidence) in rows {
        let Some(digest) = evidence.deployed_resource_digest else {
            out.push((*check, classify(*check, *evidence, threshold)));
            continue;
        };
        let binding = (*check, digest);
        if seen.contains(&binding) {
            continue;
        }
        seen.push(binding);
        let classification = if conflicted.contains(&digest) {
            Classification::NotAssessed(NotAssessedReason::ConflictingEvidence)
        } else {
            classify(*check, *evidence, threshold)
        };
        out.push((*check, classification));
    }
    let publication = out
        .iter()
        .filter_map(|(check, classification)| match classification {
            Classification::Priced { monthly_savings } if *monthly_savings > 0 => {
                Some((*check, *monthly_savings))
            }
            _ => None,
        })
        .collect();
    MlAssessment {
        items: out,
        publication,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const THRESHOLD: i128 = 100;

    fn bedrock(spend: i128, usage: Option<i128>) -> MlEvidence {
        MlEvidence {
            kind: MlKind::BedrockProvisionedThroughput,
            deployed_resource_digest: Some([7; 32]),
            committed_spend_usd_micros: Some(spend),
            observed_usage_events: usage,
            lookback_hours: Some(744),
            retention_guard: false,
        }
    }

    fn notebook(spend: i128, usage: Option<i128>) -> MlEvidence {
        MlEvidence {
            kind: MlKind::SageMakerNotebook,
            deployed_resource_digest: Some([8; 32]),
            ..bedrock(spend, usage)
        }
    }

    // ---- happy paths, one ID per slice ----

    #[test]
    fn unused_provisioned_throughput_is_priced_at_proven_spend() {
        let c = classify(
            CheckId::UnusedProvisionedBedrockThroughput,
            bedrock(50_000_000, Some(0)),
            THRESHOLD,
        );
        assert_eq!(
            c,
            Classification::Priced {
                monthly_savings: 50_000_000
            }
        );
    }

    #[test]
    fn inactive_notebook_is_priced_at_proven_spend() {
        let c = classify(
            CheckId::InactiveNotebook,
            notebook(12_340_000, Some(0)),
            THRESHOLD,
        );
        assert_eq!(
            c,
            Classification::Priced {
                monthly_savings: 12_340_000
            }
        );
    }

    // ---- eligibility isolation: each ID matches only its own kind ----

    #[test]
    fn notebook_is_not_eligible_for_bedrock_check() {
        assert_eq!(
            classify(
                CheckId::UnusedProvisionedBedrockThroughput,
                notebook(50_000_000, Some(0)),
                THRESHOLD
            ),
            Classification::NotEligible
        );
    }

    #[test]
    fn bedrock_is_not_eligible_for_notebook_check() {
        assert_eq!(
            classify(
                CheckId::InactiveNotebook,
                bedrock(50_000_000, Some(0)),
                THRESHOLD
            ),
            Classification::NotEligible
        );
    }

    #[test]
    fn other_kind_is_not_eligible_for_both_checks() {
        let other = MlEvidence {
            kind: MlKind::Other,
            ..bedrock(50_000_000, Some(0))
        };
        assert_eq!(
            classify(
                CheckId::UnusedProvisionedBedrockThroughput,
                other,
                THRESHOLD
            ),
            Classification::NotEligible
        );
        assert_eq!(
            classify(CheckId::InactiveNotebook, other, THRESHOLD),
            Classification::NotEligible
        );
    }

    // ---- threshold exactness on both sides ----

    #[test]
    fn threshold_exact_equality_flags() {
        assert_eq!(
            classify(CheckId::InactiveNotebook, notebook(100, Some(0)), THRESHOLD),
            Classification::Priced {
                monthly_savings: 100
            }
        );
    }

    #[test]
    fn bedrock_threshold_equality_and_adjacent_values_keep_exact_check_id() {
        let check = CheckId::UnusedProvisionedBedrockThroughput;
        for (spend, expected, published) in [
            (99, Classification::BelowThreshold { delta: 99 }, None),
            (
                100,
                Classification::Priced {
                    monthly_savings: 100,
                },
                Some(100),
            ),
            (
                101,
                Classification::Priced {
                    monthly_savings: 101,
                },
                Some(101),
            ),
        ] {
            let evidence = bedrock(spend, Some(0));
            assert_eq!(classify(check, evidence, THRESHOLD), expected);

            let assessment = assess_batch(&[(check, evidence)], THRESHOLD);
            assert_eq!(assessment.items(), &[(check, expected)]);
            let expected_publication = published.map(|amount| (check, amount));
            assert_eq!(assessment.publication(), expected_publication.as_slice());
        }
    }

    #[test]
    fn threshold_one_below_does_not_flag() {
        assert_eq!(
            classify(CheckId::InactiveNotebook, notebook(99, Some(0)), THRESHOLD),
            Classification::BelowThreshold { delta: 99 }
        );
    }

    #[test]
    fn threshold_one_above_flags() {
        assert_eq!(
            classify(CheckId::InactiveNotebook, notebook(101, Some(0)), THRESHOLD),
            Classification::Priced {
                monthly_savings: 101
            }
        );
    }

    #[test]
    fn zero_delta_below_positive_threshold() {
        assert_eq!(
            classify(CheckId::InactiveNotebook, notebook(0, Some(0)), THRESHOLD),
            Classification::BelowThreshold { delta: 0 }
        );
    }

    #[test]
    fn non_positive_threshold_never_prices_zero() {
        assert_eq!(
            classify(CheckId::InactiveNotebook, notebook(0, Some(0)), 0),
            Classification::BelowThreshold { delta: 0 }
        );
        assert_eq!(
            classify(CheckId::InactiveNotebook, notebook(-5, Some(0)), -1000),
            Classification::NotAssessed(NotAssessedReason::InvalidQuantity)
        );
    }

    // ---- active counterexample: usage observed means no match ----

    #[test]
    fn observed_usage_is_not_eligible_not_priced() {
        assert_eq!(
            classify(
                CheckId::UnusedProvisionedBedrockThroughput,
                bedrock(50_000_000, Some(1)),
                THRESHOLD
            ),
            Classification::NotEligible
        );
        assert_eq!(
            classify(
                CheckId::InactiveNotebook,
                notebook(12_340_000, Some(42)),
                THRESHOLD
            ),
            Classification::NotEligible
        );
    }

    // ---- adverse: missing evidence is unknown, never zero or savings ----

    #[test]
    fn unobserved_usage_is_missing_usage_observation() {
        assert_eq!(
            classify(
                CheckId::UnusedProvisionedBedrockThroughput,
                bedrock(50_000_000, None),
                THRESHOLD
            ),
            Classification::NotAssessed(NotAssessedReason::MissingUsageObservation)
        );
    }

    #[test]
    fn missing_committed_spend_is_not_assessed() {
        let no_spend = MlEvidence {
            committed_spend_usd_micros: None,
            ..bedrock(50_000_000, Some(0))
        };
        assert_eq!(
            classify(
                CheckId::UnusedProvisionedBedrockThroughput,
                no_spend,
                THRESHOLD
            ),
            Classification::NotAssessed(NotAssessedReason::MissingCommittedSpend)
        );
    }

    #[test]
    fn missing_lookback_is_not_assessed() {
        let no_lookback = MlEvidence {
            lookback_hours: None,
            ..bedrock(50_000_000, Some(0))
        };
        assert_eq!(
            classify(
                CheckId::UnusedProvisionedBedrockThroughput,
                no_lookback,
                THRESHOLD
            ),
            Classification::NotAssessed(NotAssessedReason::MissingLookback)
        );
        let notebook_no_lookback = MlEvidence {
            lookback_hours: None,
            ..notebook(12_340_000, Some(0))
        };
        assert_eq!(
            classify(CheckId::InactiveNotebook, notebook_no_lookback, THRESHOLD),
            Classification::NotAssessed(NotAssessedReason::MissingLookback)
        );
    }

    #[test]
    fn zero_lookback_is_invalid_through_the_external_assessment_boundary() {
        for (check, evidence) in [
            (
                CheckId::UnusedProvisionedBedrockThroughput,
                MlEvidence {
                    lookback_hours: Some(0),
                    ..bedrock(50_000_000, Some(0))
                },
            ),
            (
                CheckId::InactiveNotebook,
                MlEvidence {
                    lookback_hours: Some(0),
                    ..notebook(12_340_000, Some(0))
                },
            ),
        ] {
            let assessment = assess_batch(&[(check, evidence)], THRESHOLD);
            assert_eq!(
                assessment.items(),
                &[(
                    check,
                    Classification::NotAssessed(NotAssessedReason::InvalidQuantity),
                )],
                "a zero-hour window must not establish inactivity for {check:?}",
            );
            assert!(assessment.publication().is_empty());
        }
    }

    #[test]
    fn zero_lookback_is_invalid_not_a_vacuous_zero_usage_window() {
        let zero_lookback = MlEvidence {
            lookback_hours: Some(0),
            ..bedrock(50_000_000, Some(0))
        };
        assert_eq!(
            classify(
                CheckId::UnusedProvisionedBedrockThroughput,
                zero_lookback,
                THRESHOLD
            ),
            Classification::NotAssessed(NotAssessedReason::InvalidQuantity)
        );
    }

    #[test]
    fn missing_deployed_identity_is_not_assessed() {
        let no_identity = MlEvidence {
            deployed_resource_digest: None,
            ..bedrock(50_000_000, Some(0))
        };
        assert_eq!(
            classify(
                CheckId::UnusedProvisionedBedrockThroughput,
                no_identity,
                THRESHOLD
            ),
            Classification::NotAssessed(NotAssessedReason::MissingDeployedIdentity)
        );
    }

    #[test]
    fn negative_quantity_is_invalid_never_savings() {
        let negative = MlEvidence {
            committed_spend_usd_micros: Some(-1),
            ..bedrock(50_000_000, Some(0))
        };
        assert_eq!(
            classify(
                CheckId::UnusedProvisionedBedrockThroughput,
                negative,
                THRESHOLD
            ),
            Classification::NotAssessed(NotAssessedReason::InvalidQuantity)
        );
        let negative_usage = MlEvidence {
            observed_usage_events: Some(-1),
            ..notebook(12_340_000, Some(0))
        };
        assert_eq!(
            classify(CheckId::InactiveNotebook, negative_usage, THRESHOLD),
            Classification::NotAssessed(NotAssessedReason::InvalidQuantity)
        );
    }

    // ---- boundary: retention / protection blocks cleanup guidance ----

    #[test]
    fn retention_guard_blocks_guidance_with_no_savings() {
        let guarded = MlEvidence {
            retention_guard: true,
            ..bedrock(50_000_000, Some(0))
        };
        assert_eq!(
            classify(
                CheckId::UnusedProvisionedBedrockThroughput,
                guarded,
                THRESHOLD
            ),
            Classification::NotAssessed(NotAssessedReason::RetentionProtected)
        );
        let guarded_notebook = MlEvidence {
            retention_guard: true,
            ..notebook(12_340_000, Some(0))
        };
        assert_eq!(
            classify(CheckId::InactiveNotebook, guarded_notebook, THRESHOLD),
            Classification::NotAssessed(NotAssessedReason::RetentionProtected)
        );
    }

    // ---- batch: duplicates collapse, distinct IDs stay isolated ----

    #[test]
    fn duplicate_evidence_yields_one_item_per_subject_and_id() {
        let notebook_evidence = notebook(12_340_000, Some(0));
        let bedrock_evidence = bedrock(50_000_000, Some(0));
        let rows = [
            (CheckId::InactiveNotebook, notebook_evidence),
            (CheckId::InactiveNotebook, notebook_evidence),
            (
                CheckId::UnusedProvisionedBedrockThroughput,
                bedrock_evidence,
            ),
            (
                CheckId::UnusedProvisionedBedrockThroughput,
                bedrock_evidence,
            ),
        ];
        let out = assess_batch(&rows, THRESHOLD);
        assert_eq!(out.items().len(), 2);
        assert_eq!(
            out.items().first().copied(),
            Some((
                CheckId::InactiveNotebook,
                Classification::Priced {
                    monthly_savings: 12_340_000
                }
            ))
        );
        assert_eq!(
            out.items().get(1).copied(),
            Some((
                CheckId::UnusedProvisionedBedrockThroughput,
                Classification::Priced {
                    monthly_savings: 50_000_000
                }
            ))
        );
        assert_eq!(
            out.publication(),
            &[
                (CheckId::InactiveNotebook, 12_340_000),
                (CheckId::UnusedProvisionedBedrockThroughput, 50_000_000),
            ]
        );
    }

    #[test]
    fn distinct_check_ids_stay_isolated_in_batch() {
        let rows = [
            (
                CheckId::UnusedProvisionedBedrockThroughput,
                bedrock(50_000_000, Some(0)),
            ),
            (CheckId::InactiveNotebook, notebook(12_340_000, Some(0))),
        ];
        let out = assess_batch(&rows, THRESHOLD);
        assert_eq!(out.items().len(), 2);
        assert_eq!(
            out.items().first().copied(),
            Some((
                CheckId::UnusedProvisionedBedrockThroughput,
                Classification::Priced {
                    monthly_savings: 50_000_000
                }
            ))
        );
        assert_eq!(
            out.items().get(1).copied(),
            Some((
                CheckId::InactiveNotebook,
                Classification::Priced {
                    monthly_savings: 12_340_000
                }
            ))
        );
    }

    #[test]
    fn cross_check_deployed_digest_conflict_is_fail_closed_in_both_orders() {
        let notebook = notebook(12_340_000, Some(0));
        let bedrock = MlEvidence {
            kind: MlKind::BedrockProvisionedThroughput,
            ..notebook
        };
        let rows_a = [
            (CheckId::UnusedProvisionedBedrockThroughput, bedrock),
            (CheckId::InactiveNotebook, notebook),
        ];
        let rows_b = [
            (CheckId::InactiveNotebook, notebook),
            (CheckId::UnusedProvisionedBedrockThroughput, bedrock),
        ];
        for rows in [&rows_a, &rows_b] {
            let out = assess_batch(rows, THRESHOLD);
            assert_eq!(out.items().len(), 2);
            assert!(out.items().iter().all(|(_, classification)| {
                *classification
                    == Classification::NotAssessed(NotAssessedReason::ConflictingEvidence)
            }));
            assert!(out.publication().is_empty());
        }
    }

    #[test]
    fn missing_identity_rows_are_not_deduped_into_unknown() {
        // A row without a deployed identity cannot be bound to a subject: it is
        // emitted as its own unpriced item, not silently dropped.
        let no_identity = MlEvidence {
            deployed_resource_digest: None,
            ..notebook(50_000_000, Some(0))
        };
        let rows = [(CheckId::InactiveNotebook, no_identity); 2];
        let out = assess_batch(&rows, THRESHOLD);
        assert_eq!(out.items().len(), 2);
        assert_eq!(
            out.items().first().map(|item| item.1),
            Some(Classification::NotAssessed(
                NotAssessedReason::MissingDeployedIdentity
            ))
        );
    }

    #[test]
    fn conflicting_duplicate_is_fail_closed_in_both_input_orders() {
        let complete = notebook(12_340_000, Some(0));
        let incomplete = MlEvidence {
            observed_usage_events: None,
            ..complete
        };
        let rows_a = [
            (CheckId::InactiveNotebook, complete),
            (CheckId::InactiveNotebook, incomplete),
        ];
        let rows_b = [
            (CheckId::InactiveNotebook, incomplete),
            (CheckId::InactiveNotebook, complete),
        ];
        for rows in [&rows_a, &rows_b] {
            let out = assess_batch(rows, THRESHOLD);
            assert_eq!(
                out.items(),
                &[(
                    CheckId::InactiveNotebook,
                    Classification::NotAssessed(NotAssessedReason::ConflictingEvidence),
                )]
            );
            assert!(out.publication().is_empty());
        }
    }

    #[test]
    fn later_adverse_assessment_cannot_reuse_prior_published_success() {
        let success = assess_batch(
            &[(CheckId::InactiveNotebook, notebook(12_340_000, Some(0)))],
            THRESHOLD,
        );
        assert_eq!(
            success.publication(),
            &[(CheckId::InactiveNotebook, 12_340_000)]
        );
        let adverse = assess_batch(
            &[(CheckId::InactiveNotebook, notebook(12_340_000, None))],
            THRESHOLD,
        );
        assert_eq!(
            adverse.items(),
            &[(
                CheckId::InactiveNotebook,
                Classification::NotAssessed(NotAssessedReason::MissingUsageObservation),
            )]
        );
        assert!(adverse.publication().is_empty());
    }

    // ---- stable registration keys ----

    #[test]
    fn check_id_strings_are_stable() {
        assert_eq!(
            CheckId::UnusedProvisionedBedrockThroughput.as_str(),
            "wml02.unused_provisioned_bedrock_throughput"
        );
        assert_eq!(
            CheckId::InactiveNotebook.as_str(),
            "wml02.inactive_sagemaker_notebook"
        );
        assert_eq!(
            CheckId::UnusedProvisionedBedrockThroughput.finding_rule_id(),
            b"wml02.unused_provisioned_bedrock_throughput"
        );
        assert_eq!(
            CheckId::InactiveNotebook.finding_rule_id(),
            b"wml02.inactive_sagemaker_notebook"
        );
    }
}
