use super::{Assessment, CheckId, Classification, ExclusionReason, NotAssessedReason};
use crate::evidence::fact::{
    AmountBasis, CoverageClass, Finding, ReasonCode, ResourceScope, StableId,
};
use crate::evidence::view::SectionStatus;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ConsumerDisposition {
    OwnerReview,
    NoFinding,
    NotAssessed(NotAssessedReason),
    Excluded(ExclusionReason),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum EconomicEffect {
    NoEconomicClaimHygieneOnly,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ConsumerItem {
    pub section_status: SectionStatus,
    pub check_id: CheckId,
    pub subject_key: String,
    pub finding_id: Option<StableId>,
    pub disposition: ConsumerDisposition,
    pub economic_effect: EconomicEffect,
    pub remediation: &'static str,
}

#[derive(Debug, thiserror::Error)]
pub enum ConsumerError {
    #[error("consumer allocation failed")]
    Allocation,
    #[error("assessment finding does not match its stack observation")]
    InvalidFinding,
}

#[derive(Debug, PartialEq, Eq)]
pub struct ConsumerReport {
    items: Vec<ConsumerItem>,
}

impl ConsumerReport {
    #[must_use]
    pub fn items(&self) -> &[ConsumerItem] {
        &self.items
    }
}

fn scope_matches(scope: &ResourceScope, account: &[u8], region: &[u8]) -> bool {
    let ResourceScope::Known(known_scope) = scope else {
        return false;
    };
    let bytes = known_scope.as_bytes();
    bytes
        .strip_prefix(account)
        .and_then(|rest| rest.strip_prefix(b"/"))
        == Some(region)
}

pub fn consume(assessment: &Assessment) -> Result<ConsumerReport, ConsumerError> {
    let mut items = crate::try_vec_exact(assessment.items().len(), ConsumerError::Allocation)?;
    for item in assessment.items() {
        let finding = match item.finding_id {
            Some(id) => Some(
                assessment
                    .findings()
                    .entries()
                    .iter()
                    .find(|finding: &&Finding| finding.stable_id() == id)
                    .ok_or(ConsumerError::InvalidFinding)?,
            ),
            None => None,
        };
        match (item.classification, finding) {
            (Classification::Finding, Some(present_finding))
                if present_finding.rule_id()
                    == CheckId::ExpiredPreviewEnvironment.as_str().as_bytes()
                    && present_finding.rule_version() == b"1"
                    && present_finding.subject_key() == item.resource.id.as_str().as_bytes()
                    && present_finding.period() == item.period
                    && present_finding.selected_provenance().evidence_reference()
                        == item.evidence_reference
                    && present_finding.selected_provenance().source()
                        == b"cloudformation:DescribeStacks/ListStackResources"
                    && present_finding.envelope().coverage_class() == CoverageClass::Fresh
                    && present_finding.envelope().reason_code() == ReasonCode::None
                    && present_finding.envelope().amount_basis()
                        == (AmountBasis::Uncertain { usd_micros: 0 })
                    && scope_matches(
                        &present_finding.selected_context().scope(),
                        item.resource.account.as_str().as_bytes(),
                        item.resource.region.as_str().as_bytes(),
                    ) => {}
            (Classification::Finding, _) => return Err(ConsumerError::InvalidFinding),
            (_, None) => {}
            (_, Some(_)) => return Err(ConsumerError::InvalidFinding),
        }
        let disposition = match item.classification {
            Classification::Finding => ConsumerDisposition::OwnerReview,
            Classification::NoFinding(_) => ConsumerDisposition::NoFinding,
            Classification::NotAssessed(reason) => ConsumerDisposition::NotAssessed(reason),
            Classification::Excluded(reason) => ConsumerDisposition::Excluded(reason),
        };
        let section_status = match disposition {
            ConsumerDisposition::OwnerReview | ConsumerDisposition::NotAssessed(_) => {
                SectionStatus::Partial
            }
            ConsumerDisposition::NoFinding | ConsumerDisposition::Excluded(_) => {
                SectionStatus::Unknown
            }
        };
        items.push(ConsumerItem {
            check_id: CheckId::ExpiredPreviewEnvironment,
            subject_key: item.resource.id.as_str().to_owned(),
            finding_id: item.finding_id,
            section_status,
            disposition,
            economic_effect: EconomicEffect::NoEconomicClaimHygieneOnly,
            remediation: "notify the stack owner for review; do not cascade-delete resources",
        });
    }
    Ok(ConsumerReport { items })
}
