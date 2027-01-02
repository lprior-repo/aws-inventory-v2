use inventory_core::inventory::{AccountId, Region, ResourceKey};
use thiserror::Error;

use crate::evidence::fact::{
    AmountBasis, CoverageClass, DedupOutcome, Eligibility, Envelope, EvidenceContext,
    EvidenceReference, FactError, Finding, FindingLog, MAX_SCOPE_ID_BYTES, ReasonCode,
};

use super::core::{Classification, NotAssessedReason, Observation, Price, classify};

#[derive(Clone, Copy, Debug)]
pub struct ScopedObservation<'a> {
    pub resource: &'a ResourceKey,
    pub observation: Observation<&'a inventory_core::inventory::ResourceId>,
    pub evidence_reference: EvidenceReference,
    pub observed_at_ms: u64,
}

#[derive(Debug, Error)]
pub enum BalancingLogError {
    #[error("resource belongs to a different account than this finding log")]
    MixedAccount,
    #[error("resource belongs to a different region than this finding log")]
    MixedRegion,
    #[error("observation subject does not equal its resource identity")]
    SubjectMismatch,
    #[error("observation region does not equal its resource region")]
    ObservationRegionMismatch,
    #[error("resource kind does not match the check policy")]
    ResourceKindMismatch,
    #[error("policy lookback does not fit the finding period field")]
    PeriodOutOfRange,
    #[error("account and region do not fit the evidence scope field")]
    ScopeTooLong,
    #[error(transparent)]
    Fact(#[from] FactError),
}

pub struct BalancingLog {
    account: AccountId,
    region: Region,
    findings: FindingLog,
}

impl BalancingLog {
    #[must_use]
    pub fn new(account: AccountId, region: Region) -> Self {
        Self {
            account,
            region,
            findings: FindingLog::new(),
        }
    }

    #[must_use]
    pub fn account(&self) -> &AccountId {
        &self.account
    }

    #[must_use]
    pub fn region(&self) -> &Region {
        &self.region
    }

    #[must_use]
    pub fn entries(&self) -> &[Finding] {
        self.findings.entries()
    }

    #[must_use]
    pub fn len(&self) -> usize {
        self.findings.len()
    }

    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.findings.is_empty()
    }

    pub fn record(
        &mut self,
        input: ScopedObservation<'_>,
        price: Option<Price<&inventory_core::inventory::ResourceId>>,
    ) -> Result<Option<DedupOutcome>, BalancingLogError> {
        if input.resource.account != self.account {
            return Err(BalancingLogError::MixedAccount);
        }
        if input.resource.region != self.region {
            return Err(BalancingLogError::MixedRegion);
        }
        if input.observation.subject != &input.resource.id {
            return Err(BalancingLogError::SubjectMismatch);
        }
        if input.observation.region.as_str() != input.resource.region.as_str() {
            return Err(BalancingLogError::ObservationRegionMismatch);
        }
        let expected_kind = match input.observation.id {
            super::core::CheckId::UnreferencedSharedListener => {
                "AWS::ElasticLoadBalancingV2::Listener"
            }
            super::core::CheckId::DuplicateOverlappingLoadBalancer => {
                "AWS::ElasticLoadBalancingV2::LoadBalancer"
            }
        };
        if input.resource.kind.as_str() != expected_kind {
            return Err(BalancingLogError::ResourceKindMismatch);
        }
        let classification = classify(input.observation, price);
        let (coverage, reason, confidence, amount_basis) = match classification {
            Classification::Match(_) => (
                CoverageClass::Fresh,
                ReasonCode::None,
                500,
                AmountBasis::Uncertain { usd_micros: 0 },
            ),
            Classification::Unknown(reason) => fact_coverage(reason),
            Classification::NoMatch => return Ok(None),
        };
        let context = resource_context(&self.account, &self.region)?;
        let envelope = Envelope::new(&crate::evidence::fact::EnvelopeInput {
            context,
            coverage_class: coverage,
            reason_code: reason,
            observed_at_ms: input.observed_at_ms,
            confidence_permille: confidence,
            amount_basis,
        })?;
        let evidence_source = match input.observation.id {
            super::core::CheckId::UnreferencedSharedListener => {
                b"aws.elbv2.listener-rule-references".as_slice()
            }
            super::core::CheckId::DuplicateOverlappingLoadBalancer => {
                b"aws.elbv2.load-balancer-footprint".as_slice()
            }
        };
        let period = u64::try_from(input.observation.id.core().lookback_ms)
            .map_err(|_| BalancingLogError::PeriodOutOfRange)?;
        let finding = Finding::new(&crate::evidence::fact::FindingInput {
            rule_id: input.observation.id.as_str().as_bytes(),
            rule_version: b"1",
            subject_key: input.resource.id.as_str().as_bytes(),
            evidence_source,
            evidence_reference: input.evidence_reference,
            period,
            envelope,
        })?;
        Ok(Some(self.findings.record(&finding)?))
    }
}

fn resource_context(
    account: &AccountId,
    region: &Region,
) -> Result<EvidenceContext, BalancingLogError> {
    let inner_account = account.as_str().as_bytes();
    let inner_region = region.as_str().as_bytes();
    let prefix = b"aws/";
    let length = prefix
        .len()
        .checked_add(inner_account.len())
        .and_then(|length| length.checked_add(1))
        .and_then(|length| length.checked_add(inner_region.len()))
        .filter(|length| *length <= MAX_SCOPE_ID_BYTES)
        .ok_or(BalancingLogError::ScopeTooLong)?;
    let mut bytes = [0; MAX_SCOPE_ID_BYTES];
    let prefix_end = prefix.len();
    bytes
        .get_mut(..prefix_end)
        .ok_or(BalancingLogError::ScopeTooLong)?
        .copy_from_slice(prefix);
    let account_end = prefix_end
        .checked_add(inner_account.len())
        .ok_or(BalancingLogError::ScopeTooLong)?;
    bytes
        .get_mut(prefix_end..account_end)
        .ok_or(BalancingLogError::ScopeTooLong)?
        .copy_from_slice(inner_account);
    let separator_end = account_end
        .checked_add(1)
        .ok_or(BalancingLogError::ScopeTooLong)?;
    bytes
        .get_mut(account_end..separator_end)
        .ok_or(BalancingLogError::ScopeTooLong)?
        .copy_from_slice(b"/");
    let scope_end = separator_end
        .checked_add(inner_region.len())
        .ok_or(BalancingLogError::ScopeTooLong)?;
    bytes
        .get_mut(separator_end..scope_end)
        .ok_or(BalancingLogError::ScopeTooLong)?
        .copy_from_slice(inner_region);
    Ok(EvidenceContext::known(
        Eligibility::Eligible,
        bytes.get(..length).ok_or(BalancingLogError::ScopeTooLong)?,
    )?)
}

fn fact_coverage(reason: NotAssessedReason) -> (CoverageClass, ReasonCode, u16, AmountBasis) {
    match reason {
        NotAssessedReason::MissingInterval
        | NotAssessedReason::IncompleteInterval
        | NotAssessedReason::InsufficientLookback
        | NotAssessedReason::IncompleteScope
        | NotAssessedReason::IncompleteReferenceClosure
        | NotAssessedReason::MissingOwnerVerification
        | NotAssessedReason::MissingPairConfiguration
        | NotAssessedReason::MissingPairOwnership => (
            CoverageClass::Partial,
            ReasonCode::PartialCoverage,
            500,
            AmountBasis::Uncertain { usd_micros: 0 },
        ),
        NotAssessedReason::InvalidInterval
        | NotAssessedReason::InvalidSignal
        | NotAssessedReason::ConflictingEvidence => (
            CoverageClass::Unreadable,
            ReasonCode::SourceUnreadable,
            500,
            AmountBasis::Uncertain { usd_micros: 0 },
        ),
        NotAssessedReason::MissingSource
        | NotAssessedReason::MissingDependencySource
        | NotAssessedReason::MissingProvenance
        | NotAssessedReason::MissingSignal
        | NotAssessedReason::MissingQuantity => (
            CoverageClass::NoCoverage,
            ReasonCode::FieldAbsent,
            0,
            AmountBasis::Absent,
        ),
    }
}
