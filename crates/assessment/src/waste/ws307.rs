use crate::evidence::fact::{
    AmountBasis, CoverageClass, DedupOutcome, Eligibility, EvidenceContext, EvidenceReference,
    FactError, FindingLog, ObservationInput, ReasonCode,
};
use inventory_core::inventory::ResourceKey;

mod consumer;
mod flux_core;
pub use consumer::{
    AnalyticsExportEvidence, Assessment as DecisionAssessment, EconomicEffect, Evidence,
    InventoryDestinationEvidence, NoEconomicClaimReason, RetentionStatus, assess,
};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CheckId {
    EmptyInventoryDestination,
    UnconsumedAnalyticsExports,
}

impl CheckId {
    pub const ALL: [Self; 2] = [
        Self::EmptyInventoryDestination,
        Self::UnconsumedAnalyticsExports,
    ];

    pub const fn as_str(self) -> &'static str {
        match self {
            Self::EmptyInventoryDestination => "s3.empty_inventory_destination",
            Self::UnconsumedAnalyticsExports => "s3.unconsumed_analytics_exports",
        }
    }

    const fn evidence_source(self) -> &'static [u8] {
        match self {
            Self::EmptyInventoryDestination => b"s3:GetBucketInventoryConfiguration/ListObjectsV2",
            Self::UnconsumedAnalyticsExports => b"s3:inventory_manifests/CloudTrail_S3_data_events",
        }
    }

    const fn policy(self) -> &'static Policy {
        match self {
            Self::EmptyInventoryDestination => &POLICIES[0],
            Self::UnconsumedAnalyticsExports => &POLICIES[1],
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Classification {
    Finding,
    NoFinding(NoFindingReason),
    NotAssessed(NotAssessedReason),
    NotEligible,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum NoFindingReason {
    PredicateFalse,
    ActiveCounterexample,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum NotAssessedReason {
    IncompleteListing,
    MissingDestination,
    MissingObjectCount,
    MissingInventoryConfig,
    IncompleteConfigurationHistory,
    MissingReportDestinationStatus,
    IncompleteRegisteredConsumerScope,
    MissingRegisteredConsumerCount,
    IncompleteObservation,
    MissingExportManifest,
    MissingExportCount,
    MissingConsumerReads,
    MissingAccessLogs,
    MissingRetentionStatus,
    InvalidLookback,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct RecordedAssessment {
    pub check: CheckId,
    pub classification: Classification,
    pub economic_effect: EconomicEffect,
    pub finding: Option<DedupOutcome>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Policy {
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

pub const POLICIES: [Policy; 2] = [
    Policy {
        check: CheckId::EmptyInventoryDestination,
        eligible_kind: "AWS::S3::Bucket",
        aws_source: "Required source semantics: GetBucketInventoryConfiguration history and complete ListObjectsV2 bucket/prefix listing; the current sweep does not collect this history",
        units: "object count, configuration state and complete 90-day observation; no billing units",
        evidenced_signal: "zero objects in the inventory destination and no active inventory configuration or report destination for 90 complete days",
        threshold: "object count = 0, configuration history complete, no active configuration or report destination, and inactive retention over exactly 90 complete days",
        lookback: "exactly 90 days with a complete bucket/prefix listing",
        exclusions: "active configuration or objects are counterexamples; incomplete listing or window is not assessed; active retention is excluded",
        remediation: "owner verifies the producer and inventory configuration before any cleanup review; current sweep results remain NotAssessed until these sources exist",
    },
    Policy {
        check: CheckId::UnconsumedAnalyticsExports,
        eligible_kind: "AWS::S3::Bucket",
        aws_source: "Required source semantics: inventory manifests, complete CloudTrail S3 data-event access logs, and registered-consumer inventory; the current sweep does not collect these sources",
        units: "generated export count, consumer reads and complete 90-day observation; no billing units",
        evidenced_signal: "exports were generated but complete 90-day access logs and consumer inventory show no registered consumers or reads",
        threshold: "generated exports > 0, consumer inventory complete, registered consumers = 0, and reads = 0 over exactly 90 complete days",
        lookback: "exactly 90 days with complete access logs and export/consumer observations",
        exclusions: "a consumer read, no generated exports, active retention, incomplete access logs or missing consumer evidence",
        remediation: "owner validates all readers and the export manifest before lifecycle review; current sweep results remain NotAssessed until these sources exist",
    },
];

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Observation<'a> {
    pub resource: &'a ResourceKey,
    pub check: CheckId,
    pub evidence: Evidence<'a>,
    pub evidence_reference: EvidenceReference,
    pub period: u64,
    pub observed_at_ms: u64,
}

pub fn assess_observation(
    log: &mut FindingLog,
    observation: Observation<'_>,
) -> Result<RecordedAssessment, FactError> {
    if observation.resource.kind.as_str() != observation.check.policy().eligible_kind {
        return Ok(RecordedAssessment {
            check: observation.check,
            classification: Classification::NotEligible,
            economic_effect: EconomicEffect::NoEconomicClaim(
                NoEconomicClaimReason::NoVerifiedOpportunity,
            ),
            finding: None,
        });
    }
    let result = match observation.evidence {
        Evidence::AnalyticsExport(_)
            if observation.check != CheckId::UnconsumedAnalyticsExports =>
        {
            DecisionAssessment {
                classification: Classification::NotEligible,
                economic_effect: EconomicEffect::NoEconomicClaim(
                    NoEconomicClaimReason::NoVerifiedOpportunity,
                ),
            }
        }
        Evidence::InventoryDestination(_)
            if observation.check != CheckId::EmptyInventoryDestination =>
        {
            DecisionAssessment {
                classification: Classification::NotEligible,
                economic_effect: EconomicEffect::NoEconomicClaim(
                    NoEconomicClaimReason::NoVerifiedOpportunity,
                ),
            }
        }
        Evidence::InventoryDestination(evidence)
            if observation.check == CheckId::EmptyInventoryDestination
                && evidence.subject != Some(observation.resource.id.as_str().as_bytes()) =>
        {
            DecisionAssessment {
                classification: Classification::NotAssessed(NotAssessedReason::MissingDestination),
                economic_effect: EconomicEffect::NoEconomicClaim(
                    NoEconomicClaimReason::NoVerifiedOpportunity,
                ),
            }
        }
        Evidence::AnalyticsExport(evidence)
            if observation.check == CheckId::UnconsumedAnalyticsExports
                && evidence.subject != Some(observation.resource.id.as_str().as_bytes()) =>
        {
            DecisionAssessment {
                classification: Classification::NotAssessed(
                    NotAssessedReason::MissingExportManifest,
                ),
                economic_effect: EconomicEffect::NoEconomicClaim(
                    NoEconomicClaimReason::NoVerifiedOpportunity,
                ),
            }
        }
        evidence => assess(observation.check, evidence, observation.observed_at_ms),
    };
    let (coverage_class, reason_code, amount_basis) = match result.classification {
        Classification::Finding | Classification::NoFinding(_) => (
            CoverageClass::Fresh,
            ReasonCode::None,
            AmountBasis::Uncertain { usd_micros: 0 },
        ),
        Classification::NotAssessed(_) => (
            CoverageClass::NoCoverage,
            ReasonCode::FieldAbsent,
            AmountBasis::Absent,
        ),
        Classification::NotEligible => {
            return Ok(RecordedAssessment {
                check: observation.check,
                classification: Classification::NotEligible,
                economic_effect: result.economic_effect,
                finding: None,
            });
        }
    };
    let subject_key = observation.resource.id.as_str().as_bytes();
    let account = observation.resource.account.as_str().as_bytes();
    let region = observation.resource.region.as_str().as_bytes();
    let scope_len = 5_usize
        .checked_add(account.len())
        .and_then(|len| len.checked_add(region.len()))
        .ok_or(FactError::AllocationFailed)?;
    let mut scope = Vec::new();
    scope
        .try_reserve_exact(scope_len)
        .map_err(|_| FactError::AllocationFailed)?;
    scope.extend_from_slice(b"aws/");
    scope.extend_from_slice(account);
    scope.push(b'/');
    scope.extend_from_slice(region);
    let finding = log.record_observation(ObservationInput {
        rule_id: observation.check.as_str().as_bytes(),
        rule_version: b"1",
        subject_key,
        evidence_source: observation.check.evidence_source(),
        evidence_reference: observation.evidence_reference,
        period: observation.period,
        context: EvidenceContext::known(Eligibility::Eligible, &scope)?,
        coverage_class,
        reason_code,
        observed_at_ms: observation.observed_at_ms,
        confidence_permille: 1000,
        amount_basis,
    })?;
    Ok(RecordedAssessment {
        check: observation.check,
        classification: result.classification,
        economic_effect: result.economic_effect,
        finding: Some(finding),
    })
}
