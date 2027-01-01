use crate::evidence::fact::{
    AmountBasis, CoverageClass, DedupOutcome, Eligibility, EvidenceContext, EvidenceReference,
    FactError, FindingLog, ObservationInput, ReasonCode,
};
use inventory_core::inventory::ResourceKey;

mod consumer;
mod flux_core;
pub use consumer::{
    Assessment as DecisionAssessment, ConsumerClosure, DuplicateReplicaEvidence, EconomicEffect,
    Evidence, ObjectVersionIdentity, RetentionStatus, TemporaryExportEvidence, assess,
};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CheckId {
    DuplicateReplicaTierPremium,
    TemporaryExportExpiry,
}

impl CheckId {
    pub const ALL: [Self; 2] = [
        Self::DuplicateReplicaTierPremium,
        Self::TemporaryExportExpiry,
    ];

    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::DuplicateReplicaTierPremium => "s3.duplicate_replica_tier_premium",
            Self::TemporaryExportExpiry => "s3.temporary_export_expiry",
        }
    }

    const fn evidence_source(self) -> &'static [u8] {
        match self {
            Self::DuplicateReplicaTierPremium => {
                b"s3:GetBucketReplication/ListObjectVersions+account_ownership_map"
            }
            Self::TemporaryExportExpiry => b"s3:object_metadata/owner_expiry_tags/access_logs",
        }
    }

    const fn policy(self) -> &'static Policy {
        match self {
            Self::DuplicateReplicaTierPremium => &POLICIES[0],
            Self::TemporaryExportExpiry => &POLICIES[1],
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Classification {
    Finding,
    NoFinding,
    NotAssessed(NotAssessedReason),
    NotEligible,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum NotAssessedReason {
    IncompleteEvidence,
    MissingReplicaIdentity,
    MissingOwnerConfirmation,
    MissingExportPrefix,
    MissingRecoveryDomain,
    MissingDuplicateQuantity,
    MissingExportExpiry,
    MissingConsumerClosure,
    MissingRetentionStatus,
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
        check: CheckId::DuplicateReplicaTierPremium,
        eligible_kind: "AWS::S3::Object",
        aws_source: "s3:GetBucketReplication/ListObjectVersions plus account ownership map",
        units: "unique duplicate bytes and GB-month",
        evidenced_signal: "same object/version replicated twice to the same recovery domain; owner verifies pair and redundant copy has positive duplicate GB-month",
        threshold: "duplicate GB-month > 0",
        lookback: "complete current S3 inventory and replication-identity observation",
        exclusions: "required distinct DR region; missing replica identity, owner confirmation, recovery domain or complete evidence",
        remediation: "owner reviews duplicate pair and replication intent; attribute one copy once",
    },
    Policy {
        check: CheckId::TemporaryExportExpiry,
        eligible_kind: "AWS::S3::ObjectPrefix",
        aws_source: "S3 object metadata, owner expiry tags and access logs",
        units: "expiry days, prefix bytes and reads per period; no billing amount",
        evidenced_signal: "owner-confirmed export expires at least 31 days ago with complete consumer closure and no consumers",
        threshold: "now - expires_at >= 31 days",
        lookback: "complete current owner, expiry and consumer-reference observation",
        exclusions: "active consumer, active retention, missing ownership or incomplete consumer closure",
        remediation: "owner confirms prefix ownership and reviews lifecycle recommendation",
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

fn assess_evidence(observation: &Observation<'_>) -> DecisionAssessment {
    if observation.resource.kind.as_str() != observation.check.policy().eligible_kind {
        return DecisionAssessment {
            classification: Classification::NotEligible,
            economic_effect: EconomicEffect::Unpriced,
        };
    }
    match observation.evidence {
        Evidence::TemporaryExport(_) if observation.check != CheckId::TemporaryExportExpiry => {
            DecisionAssessment {
                classification: Classification::NotEligible,
                economic_effect: EconomicEffect::Unpriced,
            }
        }
        Evidence::DuplicateReplica(_)
            if observation.check != CheckId::DuplicateReplicaTierPremium =>
        {
            DecisionAssessment {
                classification: Classification::NotEligible,
                economic_effect: EconomicEffect::Unpriced,
            }
        }
        Evidence::TemporaryExport(evidence)
            if observation.check == CheckId::TemporaryExportExpiry
                && evidence.prefix != Some(observation.resource.id.as_str().as_bytes()) =>
        {
            DecisionAssessment {
                classification: Classification::NotAssessed(NotAssessedReason::MissingExportPrefix),
                economic_effect: EconomicEffect::HygieneOnly,
            }
        }
        Evidence::DuplicateReplica(_) | Evidence::TemporaryExport(_) => assess(
            observation.check,
            observation.evidence,
            observation.observed_at_ms,
        ),
    }
}

pub fn assess_observation(
    log: &mut FindingLog,
    observation: Observation<'_>,
) -> Result<RecordedAssessment, FactError> {
    let result = assess_evidence(&observation);
    let (coverage_class, reason_code, amount_basis) = match result.classification {
        Classification::Finding | Classification::NoFinding => (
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
    let mut scope = Vec::new();
    let scope_len = observation
        .resource
        .account
        .as_str()
        .len()
        .checked_add(4)
        .ok_or(FactError::AllocationFailed)?;
    scope
        .try_reserve_exact(scope_len)
        .map_err(|_| FactError::AllocationFailed)?;
    scope.extend_from_slice(b"aws/");
    scope.extend_from_slice(observation.resource.account.as_str().as_bytes());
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
