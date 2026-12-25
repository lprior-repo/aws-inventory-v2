//! wcontainers06 production consumer: projects priced Containers findings
//! (underutilized ECS memory, excess desired minimum) into the existing
//! savings CSV path.
//!
//! Bridge only: an item in the assessment's private publication plus the caller's
//! resolved price text become one [`SavingsRecommendationInput`] bound to the
//! matching view finding via the check's stable rule ID, the inventory subject
//! key, the finding's own evidence reference and its exact period. Overflow
//! items and every unpublished classification produce no bridge subject —
//! never an amount, never a zero savings line. Structural mismatch between the
//! published quantity and the caller-supplied price text is rejected as
//! [`ProjectionError::AmountMismatch`] before any projection runs.
//!
//! Subject linkage stays lossless: [`CheckId::as_str`] is the rule ID, the
//! inventory subject key is carried verbatim (bounded by the fact layer's own
//! limit), and the provenance chain is exactly the finding's evidence
//! reference and period. Nothing is invented here.

use crate::evidence::fact::{
    AmountBasis, CoverageClass, EvidenceReference, Finding as FactFinding, ReasonCode,
    ResourceScope,
};
use crate::evidence::view::{AssessmentView, FindingView, MAX_FINDINGS, MAX_SECTIONS};
use crate::report::csv::savings::{
    BillingPeriod, SavingsInputError, SavingsProjectionError, SavingsRecommendationInput,
    encode_savings_csv,
};
use crate::report::redaction::ShareSafeReport;

const MAX_CONTAINERS_FINDINGS: usize = MAX_FINDINGS * MAX_SECTIONS;

/// One published subject with the provenance fields a recommendation needs.
///
/// Private fields require both the actual assessment publication and a verified
/// finding identity; an `Overflow.items` entry cannot be substituted for a
/// published result.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ClassifiedSubject<'a> {
    check: crate::waste::wcontainers06::CheckId,
    monthly_savings: i128,
    evidence_reference: EvidenceReference,
    subject_key: &'a [u8],
    account_id: &'a str,
    region: &'a str,
    period: u64,
}

/// A verified ECS finding that was assessed but cannot be priced without a
/// supported ECS rate adapter. Its CSV row has unknown savings coverage.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct UnpricedContainersFinding {
    check: crate::waste::wcontainers06::CheckId,
    subject_id: String,
}

impl UnpricedContainersFinding {
    pub const fn check(&self) -> crate::waste::wcontainers06::CheckId {
        self.check
    }

    pub fn subject_id(&self) -> &str {
        &self.subject_id
    }

    pub const fn reason(&self) -> crate::waste::wcontainers06::NotAssessedReason {
        crate::waste::wcontainers06::NotAssessedReason::MissingRate
    }
}

/// Batch result from the public ECS-to-savings-report consumer.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct UnknownScopeContainersFinding {
    check: crate::waste::wcontainers06::CheckId,
    subject_id: String,
}

impl UnknownScopeContainersFinding {
    pub const fn check(&self) -> crate::waste::wcontainers06::CheckId {
        self.check
    }

    pub fn subject_id(&self) -> &str {
        &self.subject_id
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ContainersSavingsReport {
    csv: String,
    unpriced: Vec<UnpricedContainersFinding>,
    unknown_scope: Vec<UnknownScopeContainersFinding>,
}

impl ContainersSavingsReport {
    pub fn csv(&self) -> &str {
        &self.csv
    }

    pub fn unpriced(&self) -> &[UnpricedContainersFinding] {
        &self.unpriced
    }

    pub fn unknown_scope(&self) -> &[UnknownScopeContainersFinding] {
        &self.unknown_scope
    }
}

/// Projects unique ECS findings for a completed assessment into the existing
/// CSV report. Unknown scope is returned separately and cannot generate a
/// savings or unpriced-coverage row. The slice has no supported ECS pricing
/// resolver, so only `MissingRate` results with canonical known scope are
/// reported as unknown savings coverage; hygiene evidence is never a price.
pub fn containers_savings_report<'a>(
    assessment: &crate::waste::wcontainers06::ContainersAssessment,
    view: &'a AssessmentView<'a>,
    safe_report: &ShareSafeReport<'_>,
) -> Result<ContainersSavingsReport, BatchProjectionError> {
    use crate::waste::wcontainers06::{Classification, NotAssessedReason};
    let Some((items, _)) = assessment.total_state() else {
        return Ok(ContainersSavingsReport {
            csv: encode_savings_csv(view, safe_report, &[]).map_err(BatchProjectionError::Csv)?,
            unpriced: Vec::new(),
            unknown_scope: Vec::new(),
        });
    };
    if items.len() > crate::report::csv::savings::MAX_SAVINGS_RECOMMENDATIONS {
        return Err(BatchProjectionError::TooManyAssessmentItems);
    }
    let mut recommendations = Vec::new();
    recommendations
        .try_reserve_exact(items.len())
        .map_err(|_| BatchProjectionError::Allocation)?;
    let mut unpriced = Vec::new();
    unpriced
        .try_reserve_exact(items.len())
        .map_err(|_| BatchProjectionError::Allocation)?;
    let mut unknown_scope = Vec::new();
    unknown_scope
        .try_reserve_exact(items.len())
        .map_err(|_| BatchProjectionError::Allocation)?;
    for item in items {
        let Some(finding) = unique_finding_for_item(item, view) else {
            continue;
        };
        match finding.finding().selected_context().scope() {
            ResourceScope::Unknown => {
                unknown_scope.push(UnknownScopeContainersFinding {
                    check: item.check,
                    subject_id: item.subject_id.clone(),
                });
                continue;
            }
            ResourceScope::Known(_)
                if !scope_matches_resource(finding.finding(), finding.resource()) =>
            {
                continue;
            }
            ResourceScope::Known(_) => {}
        }
        if item.classification != Classification::NotAssessed(NotAssessedReason::MissingRate) {
            continue;
        }
        let section_is_partial = view.sections().iter().any(|section| {
            section.status() == crate::evidence::view::SectionStatus::Partial
                && section
                    .findings()
                    .iter()
                    .any(|candidate| candidate.stable_id() == finding.stable_id())
        });
        let envelope = finding.finding().envelope();
        if !section_is_partial
            || envelope.coverage_class() != CoverageClass::Fresh
            || envelope.reason_code() != ReasonCode::None
            || !matches!(
                envelope.amount_basis(),
                AmountBasis::Uncertain { usd_micros: 0 }
            )
        {
            continue;
        }
        let recommendation =
            SavingsRecommendationInput::new(finding, None, "USD", BillingPeriod::Monthly)
                .map_err(BatchProjectionError::Price)?;
        recommendations.push(recommendation);
        unpriced.push(UnpricedContainersFinding {
            check: item.check,
            subject_id: item.subject_id.clone(),
        });
    }
    let csv = encode_savings_csv(view, safe_report, &recommendations)
        .map_err(BatchProjectionError::Csv)?;
    Ok(ContainersSavingsReport {
        csv,
        unpriced,
        unknown_scope,
    })
}

/// Failure while composing the assessment with the savings CSV consumer.
#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
pub enum BatchProjectionError {
    #[error("assessment has too many items for the savings consumer")]
    TooManyAssessmentItems,
    #[error("savings recommendation could not be constructed: {0}")]
    Price(#[from] SavingsInputError),
    #[error("savings report projection failed: {0}")]
    Csv(#[from] SavingsProjectionError),
    #[error("unable to allocate Containers savings projection")]
    Allocation,
}

fn unique_finding_for_item<'a>(
    item: &crate::waste::wcontainers06::ContainersResult,
    view: &'a AssessmentView<'a>,
) -> Option<FindingView<'a>> {
    let mut matches = view
        .sections()
        .iter()
        .flat_map(|section| section.findings().iter().copied())
        .take(MAX_CONTAINERS_FINDINGS)
        .filter(|finding| {
            let fact = finding.finding();
            let resource = finding.resource();
            fact.rule_id() == item.check.as_str().as_bytes()
                && fact.evidence_source() == item.check.finding_source()
                && fact.subject_key() == resource.id.as_str().as_bytes()
                && resource.kind.as_str() == "AWS::ECS::Service"
                && resource.id.as_str() == item.subject_id
                && resource.account.as_str() == item.account_id
                && resource.region.as_str() == item.region
                && fact.period() == item.period
                && fact.selected_provenance().evidence_reference()
                    == item.evidence.evidence_reference
        });
    let finding = matches.next()?;
    matches.next().is_none().then_some(finding)
}

impl<'a> ClassifiedSubject<'a> {
    /// Select a priced subject only when the verified finding's rule and
    /// canonical ECS service identity match the assessment's actual publication.
    /// Returns `None` for overflow, unpublished items and identity mismatches.
    pub fn from_publication(
        assessment: &'a crate::waste::wcontainers06::ContainersAssessment,
        finding: FindingView<'a>,
    ) -> Option<Self> {
        use crate::waste::wcontainers06::{CheckId, Classification};
        let fact = finding.finding();
        let resource = finding.resource();
        let check = [
            CheckId::UnderutilizedEcsMemory,
            CheckId::ExcessDesiredMinimum,
        ]
        .into_iter()
        .find(|check| {
            fact.rule_id() == check.as_str().as_bytes()
                && fact.evidence_source() == check.finding_source()
        })?;
        if resource.kind.as_str() != "AWS::ECS::Service"
            || fact.subject_key() != resource.id.as_str().as_bytes()
            || !scope_matches_resource(fact, resource)
        {
            return None;
        }
        let (_, publication) = assessment.total_state()?;
        let mut selected = publication.iter().filter(|item| {
            item.check == check
                && item.subject_id == resource.id.as_str()
                && item.account_id == resource.account.as_str()
                && item.region == resource.region.as_str()
                && item.period == fact.period()
                && item.evidence.evidence_reference
                    == fact.selected_provenance().evidence_reference()
        });
        let result = selected.next()?;
        if selected.next().is_some() {
            return None;
        }
        let Classification::Priced { monthly_savings } = result.classification else {
            return None;
        };
        Some(Self {
            check: result.check,
            monthly_savings,
            evidence_reference: fact.selected_provenance().evidence_reference(),
            subject_key: fact.subject_key(),
            account_id: resource.account.as_str(),
            region: resource.region.as_str(),
            period: result.period,
        })
    }
}

/// Why a published subject could not become a savings recommendation.
#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
pub enum ProjectionError {
    #[error("finding rule id is not this check's stable rule id")]
    RuleIdMismatch,
    #[error("finding subject key does not match the classified subject")]
    SubjectMismatch,
    #[error("finding period does not match the classified period")]
    PeriodMismatch,
    #[error("container savings are denominated in USD")]
    CurrencyMismatch,
    #[error("container savings are monthly estimates")]
    BillingPeriodMismatch,
    #[error("price text is not a bounded non-negative decimal")]
    Price(#[source] SavingsInputError),
    #[error("price text does not match the published quantity")]
    AmountMismatch,
    #[error("price text is not a decimal amount")]
    UnparseablePrice,
}

/// Resolve the caller-supplied price text for a published priced subject.
///
/// Text that contradicts the published monthly-savings amount is rejected: it
/// must be the same non-negative quantity scaled to cents. Missing price text
/// remains explicitly unbookable rather than becoming a zero savings line.
fn scope_matches_resource(
    finding: &crate::evidence::fact::Finding,
    resource: &inventory_core::inventory::ResourceKey,
) -> bool {
    let ResourceScope::Known(scope) = finding.selected_context().scope() else {
        return false;
    };
    let mut parts = scope.as_bytes().split(|byte| *byte == b'/');
    parts.next() == Some(b"aws".as_slice())
        && parts.next() == Some(resource.account.as_str().as_bytes())
        && parts.next() == Some(resource.region.as_str().as_bytes())
        && parts.next() == Some(b"AWS::ECS::Service".as_slice())
        && parts.next() == Some(resource.id.as_str().as_bytes())
        && parts.next().is_none()
}

fn resolve_amount_text(
    monthly_savings: i128,
    amount: Option<&str>,
) -> Result<Option<&str>, ProjectionError> {
    let Some(text) = amount else {
        return Ok(None);
    };
    if parse_cents(text)? != monthly_savings {
        return Err(ProjectionError::AmountMismatch);
    }
    Ok(Some(text))
}

/// Bounded decimal text to whole cents, rejecting any non-numeric or
/// overflowing text. `""` is rejected; two decimal places are assumed because
/// the CSV amount is a decimal dollar figure.
fn parse_cents(text: &str) -> Result<i128, ProjectionError> {
    if text.is_empty() {
        return Err(ProjectionError::UnparseablePrice);
    }
    let (whole, fraction) = match text.split_once('.') {
        Some((whole, fraction)) => (whole, fraction),
        None => (text, ""),
    };
    if whole.is_empty()
        || fraction.len() > 2
        || !whole.bytes().all(|b| b.is_ascii_digit())
        || !fraction.bytes().all(|b| b.is_ascii_digit())
    {
        return Err(ProjectionError::UnparseablePrice);
    }
    let mut cents: i128 = 0;
    for digit in whole.bytes() {
        cents = cents
            .checked_mul(10)
            .and_then(|v| v.checked_add(i128::from(digit.checked_sub(b'0')?)))
            .ok_or(ProjectionError::UnparseablePrice)?;
    }
    let mut scale = 100i128;
    for digit in fraction.bytes() {
        cents = cents
            .checked_mul(10)
            .and_then(|v| v.checked_add(i128::from(digit.checked_sub(b'0')?)))
            .ok_or(ProjectionError::UnparseablePrice)?;
        scale /= 10;
    }
    cents
        .checked_mul(scale)
        .ok_or(ProjectionError::UnparseablePrice)
}

/// One recommendation input, or `None` when the published quantity lacks
/// resolved price text. The returned input is bound to `finding` and can be fed
/// straight into the existing `rows` / `encode_savings_csv` consumers.
pub fn recommendation_input<'a>(
    finding: FindingView<'a>,
    subject: &ClassifiedSubject<'a>,
    amount: Option<&'a str>,
    currency: &'a str,
    billing_period: BillingPeriod,
) -> Result<Option<SavingsRecommendationInput<'a>>, ProjectionError> {
    let expected_rule = subject.check.as_str().as_bytes();
    let finding_ref = finding.finding();
    if finding_ref.rule_id() != expected_rule
        || finding_ref.evidence_source() != subject.check.finding_source()
    {
        return Err(ProjectionError::RuleIdMismatch);
    }
    if finding_ref.subject_key() != subject.subject_key {
        return Err(ProjectionError::SubjectMismatch);
    }
    if finding_ref.period() != subject.period {
        return Err(ProjectionError::PeriodMismatch);
    }
    if finding_ref.selected_provenance().evidence_reference() != subject.evidence_reference {
        return Err(ProjectionError::SubjectMismatch);
    }
    let resource = finding.resource();
    if resource.kind.as_str() != "AWS::ECS::Service"
        || resource.account.as_str() != subject.account_id
        || resource.region.as_str() != subject.region
        || resource.id.as_str().as_bytes() != finding_ref.subject_key()
    {
        return Err(ProjectionError::SubjectMismatch);
    }
    if currency != "USD" {
        return Err(ProjectionError::CurrencyMismatch);
    }
    if billing_period != BillingPeriod::Monthly {
        return Err(ProjectionError::BillingPeriodMismatch);
    }
    let scope = match finding_ref.selected_context().scope() {
        ResourceScope::Known(scope) => scope,
        ResourceScope::Unknown => {
            return Err(ProjectionError::SubjectMismatch);
        }
    };
    let mut scope_parts = scope.as_bytes().split(|byte| *byte == b'/');
    if scope_parts.next() != Some(b"aws".as_slice())
        || scope_parts.next() != Some(subject.account_id.as_bytes())
        || scope_parts.next() != Some(subject.region.as_bytes())
        || scope_parts.next() != Some(b"AWS::ECS::Service".as_slice())
        || scope_parts.next() != Some(resource.id.as_str().as_bytes())
        || scope_parts.next().is_some()
    {
        return Err(ProjectionError::SubjectMismatch);
    }
    let resolved = resolve_amount_text(subject.monthly_savings, amount)?;
    match resolved {
        None => Ok(None),
        Some(text) => {
            SavingsRecommendationInput::new(finding, Some(text), currency, billing_period)
                .map(Some)
                .map_err(ProjectionError::Price)
        }
    }
}

/// The rule ID bytes a finding must carry for `CheckId` to own it.
pub const fn finding_rule_id(check: crate::waste::wcontainers06::CheckId) -> &'static str {
    check.as_str()
}

/// Build the canonical subject key for a finding under this slice's checks:
/// the finding's own rule id, subject key and period are the provenance keys.
pub fn subject_matches_finding(subject: &ClassifiedSubject<'_>, finding: &FactFinding) -> bool {
    finding.rule_id() == subject.check.as_str().as_bytes()
        && finding.subject_key() == subject.subject_key
        && finding.period() == subject.period
}
