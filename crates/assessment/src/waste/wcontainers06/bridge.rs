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

record! {
    #[derive(Clone, Debug, PartialEq, Eq)]
    pub struct UnpricedContainersFinding {
        check: crate::waste::wcontainers06::CheckId => const_value,
        subject_id: String => borrow &str,
    }
}

impl UnpricedContainersFinding {
    #[must_use]
    pub const fn reason(&self) -> crate::waste::wcontainers06::NotAssessedReason {
        crate::waste::wcontainers06::NotAssessedReason::MissingRate
    }
}

record! {
    #[derive(Clone, Debug, PartialEq, Eq)]
    pub struct UnknownScopeContainersFinding {
        check: crate::waste::wcontainers06::CheckId => const_value,
        subject_id: String => borrow &str,
    }
}

record! {
    #[derive(Clone, Debug, PartialEq, Eq)]
    pub struct ContainersSavingsReport {
        csv: String => borrow &str,
        unpriced: Vec<UnpricedContainersFinding> => borrow &[UnpricedContainersFinding],
        unknown_scope: Vec<UnknownScopeContainersFinding> => borrow &[UnknownScopeContainersFinding],
    }
}

pub fn containers_savings_report<'a>(
    assessment: &crate::waste::wcontainers06::ContainersAssessment,
    view: &'a AssessmentView<'a>,
    safe_report: &ShareSafeReport<'_>,
) -> Result<ContainersSavingsReport, BatchProjectionError> {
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
        project_container_item(
            item,
            view,
            &mut recommendations,
            &mut unpriced,
            &mut unknown_scope,
        )?;
    }
    let csv = encode_savings_csv(view, safe_report, &recommendations)
        .map_err(BatchProjectionError::Csv)?;
    Ok(ContainersSavingsReport {
        csv,
        unpriced,
        unknown_scope,
    })
}

fn project_container_item<'a>(
    item: &crate::waste::wcontainers06::ContainersResult,
    view: &'a AssessmentView<'a>,
    recommendations: &mut Vec<SavingsRecommendationInput<'a>>,
    unpriced: &mut Vec<UnpricedContainersFinding>,
    unknown_scope: &mut Vec<UnknownScopeContainersFinding>,
) -> Result<(), BatchProjectionError> {
    use crate::waste::wcontainers06::{Classification, NotAssessedReason};
    let Some(finding) = unique_finding_for_item(item, view) else {
        return Ok(());
    };
    match finding.finding().selected_context().scope() {
        ResourceScope::Unknown => {
            unknown_scope.push(UnknownScopeContainersFinding {
                check: item.check,
                subject_id: item.subject_id.clone(),
            });
            return Ok(());
        }
        ResourceScope::Known(_)
            if !scope_matches_resource(finding.finding(), finding.resource()) =>
        {
            return Ok(());
        }
        ResourceScope::Known(_) => {}
    }
    if item.classification != Classification::NotAssessed(NotAssessedReason::MissingRate) {
        return Ok(());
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
        return Ok(());
    }
    let recommendation =
        SavingsRecommendationInput::new(finding, None, "USD", BillingPeriod::Monthly)
            .map_err(BatchProjectionError::Price)?;
    recommendations.push(recommendation);
    unpriced.push(UnpricedContainersFinding {
        check: item.check,
        subject_id: item.subject_id.clone(),
    });
    Ok(())
}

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
    #[must_use]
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

#[must_use]
pub const fn finding_rule_id(check: crate::waste::wcontainers06::CheckId) -> &'static str {
    check.as_str()
}

#[must_use]
pub fn subject_matches_finding(subject: &ClassifiedSubject<'_>, finding: &FactFinding) -> bool {
    finding.rule_id() == subject.check.as_str().as_bytes()
        && finding.subject_key() == subject.subject_key
        && finding.period() == subject.period
}
