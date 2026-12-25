use inventory_core::inventory::ResourceKey;

use super::{AssessmentItem, Classification, Guidance, NoSavingsReason, POLICY};
use crate::evidence::fact::{
    AmountBasis, CoverageClass, Eligibility, Envelope, EvidenceContext, EvidenceReference,
    FactError, Finding, MAX_CONFIDENCE_PERMILLE, ReasonCode,
};
use crate::evidence::status::SectionStatus;
use crate::evidence::view::{
    FindingResourceBinding, ResourceCoverageEvidence, ResourceDenominator, ScopeDenominator,
    SectionInput, ViewBuilder, ViewError,
};
use crate::report::csv::savings::{
    BillingPeriod, SavingsInputError, SavingsProjectionError, SavingsRecommendationInput,
    encode_savings_csv,
};
use crate::report::redaction::{AppliedRedactions, RedactionError, RedactionPolicy, share_view};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct UnpricedObservation<'a> {
    pub resource: &'a ResourceKey,
    pub scope: &'a [u8],
    pub source: &'a [u8],
    pub evidence_reference: EvidenceReference,
    pub period: u64,
    pub observed_at_ms: u64,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FindingClass {
    Waste,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Disposition {
    Finding(FindingClass),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum EconomicEffect {
    NoEconomicClaim(NoSavingsReason),
}

/// `savings_csv` is the share-safe output. `finding` keeps its raw identity and
/// must not be shared without its own redaction pass.
#[derive(Clone, Debug)]
pub struct UnpricedPublication {
    pub finding: Finding,
    pub disposition: Disposition,
    pub economic_effect: EconomicEffect,
    pub section_status: SectionStatus,
    pub eligible_resources: ResourceDenominator,
    pub default_resources: ResourceDenominator,
    pub expected_scopes: ScopeDenominator,
    pub savings_csv: String,
    /// Categories the caller's policy removed from the shared report.
    pub applied_redactions: AppliedRedactions,
    /// Whether the caller's policy consented to sharing cost data.
    pub cost_consent: bool,
}

#[derive(Debug, thiserror::Error)]
pub enum PublishError {
    #[error("RDS publication requires an unpriced assessment item")]
    NotUnpriced,
    #[error("RDS dependency scope does not match the resource account")]
    DependencyScopeMismatch,
    #[error("RDS unpriced item is assessed for a different resource")]
    SubjectMismatch,
    #[error("RDS unpriced finding is not bound in its assessment view")]
    UnboundFinding,
    #[error("RDS unpriced finding is blocked ({0:?}) and is not published as waste")]
    Blocked(Guidance),
    #[error("RDS unpriced publication has no section")]
    MissingSection,
    #[error(transparent)]
    Fact(#[from] FactError),
    #[error(transparent)]
    View(#[from] ViewError),
    #[error(transparent)]
    SavingsInput(#[from] SavingsInputError),
    #[error(transparent)]
    SavingsProjection(#[from] SavingsProjectionError),
    #[error(transparent)]
    Redaction(#[from] RedactionError),
}

/// Publishes one unpriced finding under the caller's redaction policy. The view
/// is built here, so the policy is applied to it here: a report shared from
/// another view would not match. Cost consent is only ever the caller's.
pub fn publish_unpriced(
    observation: UnpricedObservation<'_>,
    item: &AssessmentItem,
    redaction: &RedactionPolicy<'_>,
) -> Result<UnpricedPublication, PublishError> {
    let Classification::FindingUnpriced { guidance, reason } = item.classification else {
        return Err(PublishError::NotUnpriced);
    };
    if guidance != Guidance::ReviewAndCleanupEligible {
        return Err(PublishError::Blocked(guidance));
    }
    if item.subject_digest != Some(*observation.resource.digest().as_bytes()) {
        return Err(PublishError::SubjectMismatch);
    }
    let account = observation.resource.account.as_str().as_bytes();
    if observation.scope.strip_prefix(b"aws/") != Some(account) {
        return Err(PublishError::DependencyScopeMismatch);
    }
    let envelope = Envelope::new(
        EvidenceContext::known(Eligibility::Eligible, observation.scope)?,
        CoverageClass::Fresh,
        ReasonCode::None,
        observation.observed_at_ms,
        MAX_CONFIDENCE_PERMILLE,
        AmountBasis::Uncertain { usd_micros: 0 },
    )?;
    let finding = Finding::new(
        POLICY.id.as_str().as_bytes(),
        b"1",
        observation.resource.id.as_str().as_bytes(),
        observation.source,
        observation.evidence_reference,
        observation.period,
        envelope,
    )?;
    let findings = [&finding];
    let bindings = [FindingResourceBinding::new(&finding, observation.resource)];
    let coverage = [ResourceCoverageEvidence::new(
        observation.resource,
        Eligibility::Eligible,
        true,
        observation.source,
    )];
    let source_links = [(observation.resource, observation.source)];
    let mut builder = ViewBuilder::new();
    builder.add_section_with_finding_resources(
        SectionInput {
            id: "wrds08.unpriced",
            status: SectionStatus::Partial,
            findings: &findings,
            eligible_resources: ResourceDenominator::Known {
                eligible: 1,
                observed: 1,
            },
            default_resources: ResourceDenominator::Known {
                eligible: 0,
                observed: 0,
            },
            resource_coverage: &coverage,
            expected_scopes: ScopeDenominator::Known { expected: 0 },
            scope_outcomes: &[],
            source_links: &source_links,
            scope_explanations: &[],
            observed_at_ms: observation.observed_at_ms,
        },
        &bindings,
    )?;
    let view = builder.finish();
    let section = view
        .sections()
        .first()
        .ok_or(PublishError::MissingSection)?;
    let section_status = section.status();
    let eligible_resources = section.eligible_resources();
    let default_resources = section.default_resources();
    let expected_scopes = section.expected_scopes();
    let bound = view
        .findings()
        .find(|candidate| {
            candidate.stable_id() == finding.stable_id()
                && candidate.finding() == &finding
                && candidate.resource() == observation.resource
        })
        .ok_or(PublishError::UnboundFinding)?;
    let recommendations = [SavingsRecommendationInput::new(
        bound,
        None,
        "USD",
        BillingPeriod::Monthly,
    )?];
    let safe = share_view(&view, redaction)?;
    let savings_csv = encode_savings_csv(&view, &safe, &recommendations)?;
    Ok(UnpricedPublication {
        finding,
        disposition: Disposition::Finding(FindingClass::Waste),
        economic_effect: EconomicEffect::NoEconomicClaim(reason),
        section_status,
        eligible_resources,
        default_resources,
        expected_scopes,
        savings_csv,
        applied_redactions: safe.applied_redactions(),
        cost_consent: safe.cost_consent(),
    })
}
