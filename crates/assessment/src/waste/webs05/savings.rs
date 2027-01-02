use crate::evidence::fact::AmountBasis;
use crate::evidence::view::{AssessmentView, FindingView, SectionView};
use crate::report::csv::savings::{
    BillingPeriod, CurrencyCode, SavingsInputError, SavingsProjectionError,
    SavingsRecommendationInput, encode_savings_csv,
};
use crate::report::redaction::ShareSafeReport;
use crate::waste::webs05::flux_core::{Binding, SignalFacts, identity_gate, relation_gate};
use crate::waste::webs05::{
    BoundSignal, CheckId, Component, Evidence, Outcome, RULES, rule, volume_identity,
};
use inventory_core::inventory::ResourceKey;

#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
pub enum ProjectionError {
    #[error("priced amount cannot be represented exactly")]
    AmountNotRepresentable,
    #[error("invalid savings currency")]
    InvalidCurrency,
    #[error("currency does not match the assessment's USD price basis")]
    CurrencyMismatch,
    #[error("billing period does not match the monthly GiB rate")]
    BillingPeriodMismatch,
    #[error("assessment projection exceeds the supported row limit")]
    AssessmentLimit,
    #[error("priced amount does not match the finding's recorded basis")]
    AmountMismatch,
    #[error("finding identity is not bound to this check")]
    IdentityNotBound,
    #[error("assessment has no matching relation evidence and provenance")]
    RelationEvidenceMismatch,
}

impl From<SavingsInputError> for ProjectionError {
    fn from(error: SavingsInputError) -> Self {
        match error {
            SavingsInputError::InvalidAmount => Self::AmountNotRepresentable,
            SavingsInputError::InvalidCurrency => Self::InvalidCurrency,
            SavingsInputError::InvalidKnownZeroEvidence => Self::AmountMismatch,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Observation<'a> {
    pub subject_key: &'a [u8],
    pub resource: ResourceKey,
    pub check: CheckId,
    pub signal: Option<BoundSignal>,
    pub evidence: Evidence,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Assessment<'a> {
    pub subject_key: &'a [u8],
    pub resource: ResourceKey,
    pub check: CheckId,
    pub evidence: Evidence,
    pub signal: Option<BoundSignal>,
    pub outcome: Outcome,
}

impl Assessment<'_> {
    #[must_use]
    pub const fn rule_id(&self) -> &'static str {
        self.check.as_str()
    }

    #[must_use]
    pub fn remediation(&self) -> Option<&'static str> {
        match self.outcome {
            Outcome::Match { .. } => Some(rule(self.check).remediation),
            Outcome::NoMatch(_) | Outcome::NotAssessed(_) => None,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
pub enum AssessmentError {
    #[error("conflicting evidence for the same scoped resource and check")]
    ConflictingEvidence,
    #[error("resource identity does not match the subject key")]
    ResourceIdentityMismatch,
    #[error("relation evidence is absent or does not bind to the target resource and check")]
    RelationIdentityMismatch,
    #[error("assessment observation count exceeds the supported row limit")]
    TooManyObservations,
    #[error("assessment output allocation failed")]
    CapacityOverflow,
}

pub fn assess_observations<'a>(
    observations: &[Observation<'a>],
) -> Result<Vec<Assessment<'a>>, AssessmentError> {
    if observations.len() > crate::evidence::view::MAX_FINDINGS {
        return Err(AssessmentError::TooManyObservations);
    }
    let mut assessments: Vec<Assessment<'a>> = Vec::new();
    assessments
        .try_reserve_exact(observations.len())
        .map_err(|_| AssessmentError::CapacityOverflow)?;
    for observation in observations {
        let evidence = normalized_evidence(observation)?;
        if duplicate_assessment(&assessments, observation, evidence)? {
            continue;
        }
        assessments.push(assessment_for(observation, evidence));
    }
    Ok(assessments)
}

fn normalized_evidence(observation: &Observation<'_>) -> Result<Evidence, AssessmentError> {
    if observation
        .signal
        .as_ref()
        .is_some_and(|signal| !signal.binds(observation.check, &observation.resource))
    {
        return Err(AssessmentError::RelationIdentityMismatch);
    }
    if observation.resource.id.as_str().as_bytes() != observation.subject_key {
        return Err(AssessmentError::ResourceIdentityMismatch);
    }
    let mut evidence = observation.evidence;
    match &observation.signal {
        Some(signal) if !signal.clone().apply_to(observation.check, &mut evidence) => {
            Err(AssessmentError::RelationIdentityMismatch)
        }
        Some(_) => Ok(evidence),
        None => {
            evidence.instance_volume_attached = None;
            evidence.kubernetes_references = None;
            Ok(evidence)
        }
    }
}

fn duplicate_assessment(
    assessments: &[Assessment<'_>],
    observation: &Observation<'_>,
    evidence: Evidence,
) -> Result<bool, AssessmentError> {
    let Some(existing) = assessments.iter().find(|existing| {
        existing.resource == observation.resource && existing.check == observation.check
    }) else {
        return Ok(false);
    };
    if existing.evidence != evidence || existing.signal != observation.signal {
        return Err(AssessmentError::ConflictingEvidence);
    }
    Ok(true)
}

fn assessment_for<'a>(observation: &Observation<'a>, mut evidence: Evidence) -> Assessment<'a> {
    if observation.resource.kind.as_str() == "AWS::EC2::Snapshot" {
        evidence.resource_kind = crate::waste::webs05::ResourceKind::Snapshot;
    }
    let outcome = if observation.resource.kind.as_str() != "AWS::EC2::Volume" {
        Outcome::NoMatch(crate::waste::webs05::Exclusion::WrongKind)
    } else {
        crate::waste::webs05::classify_for_resource(
            observation.check,
            &evidence,
            &observation.resource.region,
        )
    };
    Assessment {
        subject_key: observation.subject_key,
        resource: observation.resource.clone(),
        check: observation.check,
        evidence,
        signal: observation.signal.clone(),
        outcome,
    }
}

#[must_use]
pub const fn priced_monthly_micros(outcome: Outcome) -> Option<i128> {
    match outcome {
        Outcome::Match {
            component: Component::Priced { monthly_micros },
            ..
        } => {
            if monthly_micros > 0 {
                Some(monthly_micros)
            } else {
                None
            }
        }
        Outcome::Match { .. } | Outcome::NoMatch(_) | Outcome::NotAssessed(_) => None,
    }
}

#[must_use]
pub fn savings_amount_text(micros: i128) -> Option<String> {
    if micros <= 0 {
        return None;
    }
    micros.checked_div(1_000_000)?;
    micros.checked_rem(1_000_000)?;
    Some(crate::waste::decimal::micros(
        micros,
        crate::waste::decimal::Style::Fixed,
    ))
}

fn recorded_gross_micros(finding: &FindingView<'_>) -> Option<u64> {
    match finding.amount_basis() {
        AmountBasis::Gross { usd_micros } if usd_micros > 0 => Some(usd_micros),
        AmountBasis::Absent
        | AmountBasis::KnownZero
        | AmountBasis::Gross { .. }
        | AmountBasis::Incremental { .. }
        | AmountBasis::Uncertain { .. } => None,
    }
}

fn require_usd_currency(currency: &str) -> Result<(), ProjectionError> {
    CurrencyCode::new(currency).map_err(|_| ProjectionError::InvalidCurrency)?;
    if currency == "USD" {
        Ok(())
    } else {
        Err(ProjectionError::CurrencyMismatch)
    }
}

fn require_monthly_period(period: BillingPeriod) -> Result<(), ProjectionError> {
    if period == BillingPeriod::Monthly {
        Ok(())
    } else {
        Err(ProjectionError::BillingPeriodMismatch)
    }
}

pub fn recommendation_for_assessment<'a>(
    assessment: &Assessment<'_>,
    sections: &[SectionView<'a>],
    context: ProjectionContext<'a>,
    outcome: Outcome,
    amount: &'a str,
) -> Result<Option<SavingsRecommendationInput<'a>>, ProjectionError> {
    let Some(micros) = priced_monthly_micros(outcome) else {
        return Ok(None);
    };
    let Outcome::Match { check, .. } = outcome else {
        return Ok(None);
    };
    if assessment.check != check {
        return Err(ProjectionError::RelationEvidenceMismatch);
    }
    let finding = current_finding(
        sections,
        &FindingIdentity {
            subject_key: assessment.subject_key,
            resource: &assessment.resource,
            check: assessment.check,
        },
        &context,
    )
    .map_err(|_| ProjectionError::IdentityNotBound)?;
    let selected_finding = finding.finding();
    let registered = rule_id(assessment.check).ok_or(ProjectionError::IdentityNotBound)?;
    let signal = assessment
        .signal
        .as_ref()
        .ok_or(ProjectionError::IdentityNotBound)?;
    let identity = Binding {
        resource: volume_identity(&assessment.resource),
        subject: assessment.subject_key,
        rule_id: registered.as_bytes(),
        rule_version: context.rule_version,
        period: context.period,
    };
    let selected_identity = Binding {
        resource: volume_identity(finding.resource()),
        subject: selected_finding.subject_key(),
        rule_id: selected_finding.rule_id(),
        rule_version: selected_finding.rule_version(),
        period: selected_finding.period(),
    };
    if !identity_gate(identity, selected_identity) {
        return Err(ProjectionError::IdentityNotBound);
    }
    let provenance = selected_finding.selected_provenance();
    let signal_reference = signal.reference();
    let finding_reference = provenance.evidence_reference();
    let signal_facts = SignalFacts {
        target: volume_identity(signal.target()),
        relation: signal.relation(),
        reference: signal_reference.as_bytes(),
        observed_at_ms: signal.observed_at_ms(),
    };
    if !relation_gate(
        assessment.check == CheckId::StoppedInstanceRetention,
        volume_identity(&assessment.resource),
        signal_facts,
        finding_reference.as_bytes(),
        provenance.observation().observed_at_ms(),
    ) {
        return Err(ProjectionError::RelationEvidenceMismatch);
    }
    require_bound_reference(assessment, &finding)?;
    require_usd_currency(context.currency)?;
    require_monthly_period(context.billing_period)?;
    let recorded = recorded_gross_micros(&finding).ok_or(ProjectionError::AmountMismatch)?;
    if recorded != u64::try_from(micros).map_err(|_| ProjectionError::AmountMismatch)? {
        return Err(ProjectionError::AmountMismatch);
    }
    let expected_amount =
        savings_amount_text(micros).ok_or(ProjectionError::AmountNotRepresentable)?;
    if amount != expected_amount.as_str() {
        return Err(ProjectionError::AmountMismatch);
    }
    SavingsRecommendationInput::new(
        finding,
        Some(amount),
        context.currency,
        context.billing_period,
    )
    .map(Some)
    .map_err(ProjectionError::from)
}

pub fn recommendation<'a>(
    _finding: FindingView<'a>,
    outcome: Outcome,
    _amount: &'a str,
    currency: &'a str,
    period: BillingPeriod,
) -> Result<Option<SavingsRecommendationInput<'a>>, ProjectionError> {
    if priced_monthly_micros(outcome).is_none() {
        return Ok(None);
    }
    require_usd_currency(currency)?;
    require_monthly_period(period)?;
    Err(ProjectionError::RelationEvidenceMismatch)
}

fn rule_id(check: CheckId) -> Option<&'static str> {
    RULES
        .iter()
        .find(|rule| rule.check == check)
        .map(|rule| rule.id)
}

fn require_bound_reference(
    assessment: &Assessment<'_>,
    finding: &FindingView<'_>,
) -> Result<(), ProjectionError> {
    let provenance = finding.finding().selected_provenance();
    let context = provenance.context();
    let signal = assessment
        .signal
        .as_ref()
        .ok_or(ProjectionError::RelationEvidenceMismatch)?;
    let mut derived = assessment.evidence;
    if !signal.clone().apply_to(assessment.check, &mut derived) {
        return Err(ProjectionError::RelationEvidenceMismatch);
    }
    let expected_outcome = crate::waste::webs05::classify_for_resource(
        assessment.check,
        &derived,
        &assessment.resource.region,
    );
    let expected_account = assessment.resource.account.as_str().as_bytes();
    if derived == assessment.evidence
        && expected_outcome == assessment.outcome
        && context.eligibility() == crate::evidence::fact::Eligibility::Eligible
        && matches!(context.scope(), crate::evidence::fact::ResourceScope::Known(id)
            if id.as_bytes().strip_prefix(b"aws/") == Some(expected_account))
    {
        Ok(())
    } else {
        Err(ProjectionError::RelationEvidenceMismatch)
    }
}

pub fn current_finding<'a>(
    sections: &[SectionView<'a>],
    identity: &FindingIdentity<'_>,
    context: &ProjectionContext<'a>,
) -> Result<FindingView<'a>, ProjectionError> {
    let registered = rule_id(identity.check).ok_or(ProjectionError::IdentityNotBound)?;
    let resolved_section =
        unique_section(sections, context.section_id).ok_or(ProjectionError::IdentityNotBound)?;
    let criteria = FindingMatch {
        rule_id: registered.as_bytes(),
        rule_version: context.rule_version,
        subject_key: identity.subject_key,
        resource: identity.resource,
        period: context.period,
    };
    unique_matching_finding(resolved_section.findings(), &criteria)
}

struct FindingMatch<'a> {
    rule_id: &'a [u8],
    rule_version: &'a [u8],
    subject_key: &'a [u8],
    resource: &'a ResourceKey,
    period: u64,
}

fn unique_matching_finding<'a>(
    views: &[FindingView<'a>],
    criteria: &FindingMatch<'_>,
) -> Result<FindingView<'a>, ProjectionError> {
    let mut matches = views
        .iter()
        .copied()
        .filter(|view| finding_matches(view, criteria));
    let Some(first) = matches.next() else {
        return Err(ProjectionError::IdentityNotBound);
    };
    if matches.next().is_some() {
        return Err(ProjectionError::IdentityNotBound);
    }
    Ok(first)
}

fn finding_matches(view: &FindingView<'_>, criteria: &FindingMatch<'_>) -> bool {
    let finding = view.finding();
    finding.rule_id() == criteria.rule_id
        && finding.rule_version() == criteria.rule_version
        && finding.subject_key() == criteria.subject_key
        && view.resource() == criteria.resource
        && finding.period() == criteria.period
}

fn unique_section<'a, 's>(
    sections: &'s [SectionView<'a>],
    section_id: &str,
) -> Option<&'s SectionView<'a>> {
    let mut matches = sections
        .iter()
        .filter(|candidate| candidate.id() == section_id);
    let first = matches.next()?;
    if matches.next().is_some() {
        return None;
    }
    Some(first)
}

#[derive(Clone, Copy)]
pub struct ProjectionContext<'a> {
    pub section_id: &'a str,
    pub rule_version: &'a [u8],
    pub period: u64,
    pub currency: &'a str,
    pub billing_period: BillingPeriod,
}

#[derive(Clone, Copy)]
pub struct FindingIdentity<'a> {
    pub subject_key: &'a [u8],
    pub resource: &'a ResourceKey,
    pub check: CheckId,
}

#[derive(Debug, thiserror::Error)]
pub enum AssessmentProjectionError {
    #[error(transparent)]
    Assessment(#[from] AssessmentError),
    #[error(transparent)]
    Projection(#[from] ProjectionError),
    #[error(transparent)]
    Csv(#[from] SavingsProjectionError),
}

pub fn project_assessment_csv<'data>(
    assessment: &Assessment<'_>,
    view: &AssessmentView<'data>,
    safe_report: &ShareSafeReport<'data>,
    context: ProjectionContext<'_>,
) -> Result<String, AssessmentProjectionError> {
    let Some(micros) = priced_monthly_micros(assessment.outcome) else {
        return Ok(encode_savings_csv(view, safe_report, &[])?);
    };
    require_usd_currency(context.currency)?;
    require_monthly_period(context.billing_period)?;
    let amount = savings_amount_text(micros).ok_or(ProjectionError::AmountNotRepresentable)?;
    let recommendation = recommendation_for_assessment(
        assessment,
        view.sections(),
        context,
        assessment.outcome,
        &amount,
    )?;
    Ok(encode_savings_csv(
        view,
        safe_report,
        recommendation.as_slice(),
    )?)
}

pub fn project_observations_csv<'data>(
    observations: &[Observation<'_>],
    view: &AssessmentView<'data>,
    safe_report: &ShareSafeReport<'data>,
    context: ProjectionContext<'_>,
) -> Result<String, AssessmentProjectionError> {
    let assessments = assess_observations(observations)?;
    let mut recommendations = Vec::new();
    if assessments.len() > crate::report::csv::savings::MAX_SAVINGS_RECOMMENDATIONS {
        return Err(ProjectionError::AssessmentLimit.into());
    }
    recommendations
        .try_reserve_exact(assessments.len())
        .map_err(|_| ProjectionError::AssessmentLimit)?;
    let mut amounts = Vec::new();
    amounts
        .try_reserve_exact(assessments.len())
        .map_err(|_| ProjectionError::AssessmentLimit)?;
    for assessment in &assessments {
        let amount = match priced_monthly_micros(assessment.outcome) {
            Some(micros) => {
                Some(savings_amount_text(micros).ok_or(ProjectionError::AmountNotRepresentable)?)
            }
            None => None,
        };
        amounts.push(amount);
    }
    for (assessment, amount) in assessments.iter().zip(&amounts) {
        let Some(present_amount) = amount.as_deref() else {
            continue;
        };
        let has_canonical_priced_sibling = assessment.check == CheckId::UnclaimedKubernetesDisk
            && assessments.iter().any(|candidate| {
                candidate.resource == assessment.resource
                    && candidate.check == CheckId::StoppedInstanceRetention
                    && priced_monthly_micros(candidate.outcome).is_some_and(|micros| {
                        current_finding(
                            view.sections(),
                            &FindingIdentity {
                                subject_key: candidate.subject_key,
                                resource: &candidate.resource,
                                check: candidate.check,
                            },
                            &context,
                        )
                        .ok()
                        .filter(|finding| require_bound_reference(candidate, finding).is_ok())
                        .and_then(|finding| recorded_gross_micros(&finding))
                            == u64::try_from(micros).ok()
                    })
            });
        if has_canonical_priced_sibling {
            continue;
        }
        require_usd_currency(context.currency)?;
        require_monthly_period(context.billing_period)?;
        let finding = current_finding(
            view.sections(),
            &FindingIdentity {
                subject_key: assessment.subject_key,
                resource: &assessment.resource,
                check: assessment.check,
            },
            &context,
        )?;
        require_bound_reference(assessment, &finding)?;
        if let Some(recommendation) = recommendation_for_assessment(
            assessment,
            view.sections(),
            context,
            assessment.outcome,
            present_amount,
        )? {
            recommendations.push(recommendation);
        }
    }
    Ok(encode_savings_csv(view, safe_report, &recommendations)?)
}

pub fn current_recommendation<'a>(
    sections: &[SectionView<'a>],
    outcome: Outcome,
    _amount: &'a str,
    identity: FindingIdentity<'a>,
    context: ProjectionContext<'a>,
) -> Result<Option<SavingsRecommendationInput<'a>>, ProjectionError> {
    let finding = current_finding(sections, &identity, &context)?;
    if priced_monthly_micros(outcome).is_some() {
        return Err(ProjectionError::RelationEvidenceMismatch);
    }
    let _ = finding;
    Ok(None)
}
