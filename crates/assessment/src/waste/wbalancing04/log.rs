use crate::evidence::fact::{
    AmountBasis, CoverageClass, DedupOutcome, Eligibility, EvidenceContext, EvidenceReference,
    FactError, Finding, FindingLog, ObservationInput, ReasonCode,
};
use inventory_core::inventory::{AccountId, Region, ResourceKey};

use super::{CheckId, Decision, Observation, assess};

const RULE_VERSION: &[u8] = b"1";
const CONFIDENCE_PERMILLE: u16 = 1000;

#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
pub enum LogError {
    #[error("observation belongs to a different account")]
    MixedAccount,
    #[error("observation belongs to a different region")]
    MixedRegion,
    #[error("resource identity does not match the observation subject")]
    ResourceMismatch,
    #[error("finding interval is invalid")]
    InvalidInterval,
    #[error("a matching assessment did not include its finding")]
    MissingFinding,
    #[error(transparent)]
    Finding(#[from] FactError),
}

pub struct BalancingLog {
    account: AccountId,
    region: Region,
    findings: FindingLog,
}

impl BalancingLog {
    pub fn new(account: AccountId, region: Region) -> Self {
        Self {
            account,
            region,
            findings: FindingLog::new(),
        }
    }

    pub fn record(
        &mut self,
        resource: &ResourceKey,
        observation: &Observation,
        evidence_reference: EvidenceReference,
    ) -> Result<Option<DedupOutcome>, LogError> {
        if resource.account != self.account {
            return Err(LogError::MixedAccount);
        }
        if resource.region != self.region {
            return Err(LogError::MixedRegion);
        }
        if observation
            .subject
            .as_deref()
            .is_some_and(|subject| subject != resource.id.as_str())
        {
            return Err(LogError::ResourceMismatch);
        }
        let assessment = assess(observation);
        if !matches!(assessment.decision, Decision::Match) {
            return Ok(None);
        }
        let Some(item) = assessment.item else {
            return Err(LogError::MissingFinding);
        };
        if item.subject != resource.id.as_str() {
            return Err(LogError::ResourceMismatch);
        }
        let period = u64::try_from(item.interval.end_ms).map_err(|_| LogError::InvalidInterval)?;
        let observed_at_ms = period;
        let context = EvidenceContext::known(Eligibility::Eligible, resource.digest().as_bytes())?;
        self.findings
            .record_observation(ObservationInput {
                rule_id: item.id.as_bytes(),
                rule_version: RULE_VERSION,
                subject_key: resource.id.as_str().as_bytes(),
                evidence_source: evidence_source(item.check),
                evidence_reference,
                period,
                context,
                coverage_class: CoverageClass::Fresh,
                reason_code: ReasonCode::None,
                observed_at_ms,
                confidence_permille: CONFIDENCE_PERMILLE,
                amount_basis: AmountBasis::Uncertain { usd_micros: 0 },
            })
            .map(Some)
            .map_err(LogError::from)
    }

    pub fn findings(&self) -> &[Finding] {
        self.findings.entries()
    }

    pub fn len(&self) -> usize {
        self.findings.len()
    }

    pub fn is_empty(&self) -> bool {
        self.findings.is_empty()
    }

    pub const fn account(&self) -> &AccountId {
        &self.account
    }

    pub const fn region(&self) -> &Region {
        &self.region
    }
}

fn evidence_source(check: CheckId) -> &'static [u8] {
    match check {
        CheckId::OrphanedClassicLb => b"classic-elb-and-dns",
        CheckId::NonprodOffHoursLb => b"load-balancer-and-schedule",
    }
}
