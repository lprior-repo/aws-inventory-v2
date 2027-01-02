use super::{CheckId, Classification, Evidence, FactBuildError, NotAssessedReason, classify};
use crate::evidence::fact::{
    AmountBasis, CoverageClass, Eligibility, Envelope, EvidenceContext, EvidenceReference,
    FactError, Finding, FindingLog, ReasonCode,
};
use crate::evidence::view::{AssessmentView, FindingView, SectionView};
use crate::report::csv::savings::{
    BillingPeriod, SavingsInputError, SavingsProjectionError, SavingsRecommendationInput,
    encode_savings_csv,
};
use crate::report::redaction::ShareSafeReport;

const LOOKBACK_MS: u64 = 2_592_000_000;
pub const RULE_VERSION: &[u8] = b"1";
pub const CURRENCY: &str = "USD";
pub const SUBJECT_MQ: &[u8] = b"b-wother06";
pub const SUBJECT_DOCDB: &[u8] = b"docdb-wother06";

#[derive(Clone, Copy, Debug)]
pub struct CurrentObservation<'a> {
    pub check: CheckId,
    pub provenance: &'a crate::evidence::meter::SeriesProvenance,
    pub resource: &'a inventory_core::inventory::ResourceKey,
    pub period: u64,
    pub window_start_ms: u64,
    pub observed_at_ms: u64,
    pub confidence_permille: u16,
    pub cleanup_blocked: bool,
    pub observations: &'a [super::observation::DailyMetricObservation],
}

#[derive(Debug, PartialEq, Eq, thiserror::Error)]
pub enum CurrentProjectionError {
    #[error(transparent)]
    Observation(#[from] super::observation::ObservationError),
    #[error("current finding does not match its source observation")]
    FindingMismatch,
    #[error(transparent)]
    FactBuild(#[from] super::FactBuildError),
    #[error("conflicting duplicate check/resource observations in one batch")]
    ConflictingObservation,
    #[error("batch exceeds the savings recommendation limit")]
    TooManyObservations,
    #[error("recommendation allocation failed")]
    AllocationFailed,
    #[error(transparent)]
    SavingsInput(#[from] SavingsInputError),
    #[error(transparent)]
    Report(#[from] SavingsProjectionError),
}

#[derive(Clone)]
struct BatchIdentity<'a> {
    check: CheckId,
    resource: inventory_core::inventory::ResourceKey,
    evidence_reference: EvidenceReference,
    period: u64,
    observed_at_ms: u64,
    confidence_permille: u16,
    evidence: Evidence,
    observations: &'a [super::observation::DailyMetricObservation],
    evidence_source: &'a [u8],
    context: EvidenceContext,
}

pub fn current_savings_inputs<'data>(
    view: &AssessmentView<'data>,
    observations: &[CurrentObservation<'_>],
) -> Result<Vec<SavingsRecommendationInput<'data>>, CurrentProjectionError> {
    if observations.len() > crate::report::csv::savings::MAX_SAVINGS_RECOMMENDATIONS {
        return Err(CurrentProjectionError::TooManyObservations);
    }
    let mut identities =
        crate::try_vec_exact(observations.len(), CurrentProjectionError::AllocationFailed)?;
    let mut recommendations =
        crate::try_vec_exact(observations.len(), CurrentProjectionError::AllocationFailed)?;
    for candidate in observations {
        project_candidate(view, candidate, &mut identities, &mut recommendations)?;
    }
    Ok(recommendations)
}

fn project_candidate<'data, 'input>(
    view: &AssessmentView<'data>,
    candidate: &CurrentObservation<'input>,
    identities: &mut Vec<BatchIdentity<'input>>,
    recommendations: &mut Vec<SavingsRecommendationInput<'data>>,
) -> Result<(), CurrentProjectionError> {
    let (evidence, source) = super::observation::evidence_from_daily_series(
        candidate.check,
        candidate.provenance,
        candidate.resource.clone(),
        super::observation::ObservationWindow {
            period: candidate.period,
            window_start_ms: candidate.window_start_ms,
            observed_at_ms: candidate.observed_at_ms,
        },
        candidate.confidence_permille,
        candidate.cleanup_blocked,
        candidate.observations,
    )?;
    let classification = classify(candidate.check, evidence);
    let identity = BatchIdentity {
        check: candidate.check,
        resource: candidate.resource.clone(),
        evidence_reference: source.evidence_reference,
        period: source.period,
        observed_at_ms: source.observed_at_ms,
        confidence_permille: source.confidence_permille,
        evidence,
        observations: candidate.observations,
        evidence_source: source.evidence_source,
        context: source.context,
    };
    if let Some(prior) = identities
        .iter()
        .find(|prior| prior.check == identity.check && prior.resource == identity.resource)
    {
        return if prior.evidence_reference == identity.evidence_reference
            && prior.period == identity.period
            && prior.observed_at_ms == identity.observed_at_ms
            && prior.confidence_permille == identity.confidence_permille
            && prior.evidence == identity.evidence
            && prior.observations == identity.observations
            && prior.evidence_source == identity.evidence_source
            && prior.context == identity.context
        {
            Ok(())
        } else {
            Err(CurrentProjectionError::ConflictingObservation)
        };
    }
    identities.push(identity);
    if classification != Classification::FindingUnpriced {
        return Ok(());
    }
    let expected = finding_for(
        candidate.check,
        source.resource.id.as_str().as_bytes(),
        &evidence,
        source.clone(),
    )?
    .ok_or(CurrentProjectionError::FindingMismatch)?;
    let current = current_finding(view, candidate.check, &source, &expected)?
        .ok_or(CurrentProjectionError::FindingMismatch)?;
    recommendations.push(SavingsRecommendationInput::new(
        current,
        None,
        CURRENCY,
        BillingPeriod::Monthly,
    )?);
    Ok(())
}

fn current_finding<'data>(
    view: &AssessmentView<'data>,
    check: CheckId,
    source: &ObservationProvenance<'_>,
    expected: &Finding,
) -> Result<Option<FindingView<'data>>, CurrentProjectionError> {
    let input = CurrentFindingScan {
        view,
        check,
        source,
        expected,
    };
    let mut matched = None;
    for section in view.sections() {
        scan_section_findings(section, &input, &mut matched)?;
    }
    Ok(matched)
}

#[derive(Clone, Copy)]
struct CurrentFindingScan<'data, 'source, 'input> {
    view: &'input AssessmentView<'data>,
    check: CheckId,
    source: &'input ObservationProvenance<'source>,
    expected: &'input Finding,
}

fn scan_section_findings<'data>(
    section: &SectionView<'data>,
    input: &CurrentFindingScan<'data, '_, '_>,
    matched: &mut Option<FindingView<'data>>,
) -> Result<(), CurrentProjectionError> {
    let CurrentFindingScan {
        view,
        check,
        source,
        expected,
    } = *input;
    for finding in section.findings() {
        if finding.finding().rule_id() != check.as_str().as_bytes()
            || finding.finding().subject_key() != source.resource.id.as_str().as_bytes()
            || finding.resource() != &source.resource
            || !section.source_links().iter().any(|link| {
                link.resource() == finding.resource()
                    && link.evidence_source() == source.evidence_source
            })
            || is_historical(view, finding)
        {
            continue;
        }
        let provenance = finding.finding().selected_provenance();
        if provenance.source() != source.evidence_source
            || provenance.evidence_reference() != source.evidence_reference
            || provenance.context() != &source.context
            || finding.finding().period() != source.period
        {
            continue;
        }
        if !finding_matches(check, source.resource.id.as_str().as_bytes(), finding)
            || finding.finding().rule_version() != RULE_VERSION
            || finding.finding().envelope() != expected.envelope()
        {
            return Err(CurrentProjectionError::FindingMismatch);
        }
        if matched.replace(*finding).is_some() {
            return Err(CurrentProjectionError::FindingMismatch);
        }
    }
    Ok(())
}

fn is_historical(view: &AssessmentView<'_>, finding: &FindingView<'_>) -> bool {
    view.historical_sections()
        .iter()
        .flat_map(|section| section.findings().iter())
        .any(|historical| historical.finding() == finding.finding())
}

pub fn encode_current_savings_csv<'data>(
    view: &AssessmentView<'data>,
    safe_report: &ShareSafeReport<'data>,
    observations: &[CurrentObservation<'_>],
) -> Result<String, CurrentProjectionError> {
    let inputs = current_savings_inputs(view, observations)?;
    encode_savings_csv(view, safe_report, &inputs).map_err(CurrentProjectionError::from)
}

#[derive(Clone, Debug)]
pub struct ObservationProvenance<'a> {
    pub resource: inventory_core::inventory::ResourceKey,
    pub evidence_source: &'a [u8],
    pub evidence_reference: EvidenceReference,
    pub period: u64,
    pub window_start_ms: u64,
    pub window_end_ms: u64,
    pub context: EvidenceContext,
    pub observed_at_ms: u64,
    pub confidence_permille: u16,
    pub cleanup_blocked: bool,
}

fn unpriced_finding(
    check: CheckId,
    subject_key: &[u8],
    source: ObservationProvenance<'_>,
) -> Result<Finding, FactBuildError> {
    let envelope = Envelope::new(&crate::evidence::fact::EnvelopeInput {
        context: source.context,
        coverage_class: CoverageClass::NoCoverage,
        reason_code: ReasonCode::FieldAbsent,
        observed_at_ms: source.observed_at_ms,
        confidence_permille: source.confidence_permille,
        amount_basis: AmountBasis::Absent,
    })
    .map_err(FactBuildError::from)?;
    Finding::new(&crate::evidence::fact::FindingInput {
        rule_id: check.as_str().as_bytes(),
        rule_version: RULE_VERSION,
        subject_key,
        evidence_source: source.evidence_source,
        evidence_reference: source.evidence_reference,
        period: source.period,
        envelope,
    })
    .map_err(FactBuildError::from)
}

pub fn finding_for(
    check: CheckId,
    subject_key: &[u8],
    evidence: &Evidence,
    source: ObservationProvenance<'_>,
) -> Result<Option<Finding>, FactBuildError> {
    if evidence.kind != super::rule_for(check).kind {
        return Ok(None);
    }
    if classify(check, *evidence) != Classification::FindingUnpriced {
        return Ok(None);
    }
    validate_resource(
        check,
        subject_key,
        &source,
        evidence.observed_days,
        (false, false),
    )?;
    Ok(Some(unpriced_finding(check, subject_key, source)?))
}

fn validate_resource(
    check: CheckId,
    subject_key: &[u8],
    source: &ObservationProvenance<'_>,
    observed_days: u16,
    (allow_missing_scope, allow_partial_interval): (bool, bool),
) -> Result<(), FactBuildError> {
    let resource = &source.resource;
    let kind_matches = check
        .eligible_kinds()
        .first()
        .is_some_and(|kind| resource.kind.as_str() == *kind);
    let scope_matches = match source.context.scope() {
        crate::evidence::fact::ResourceScope::Known(scope) => {
            scope.as_bytes().strip_prefix(b"aws/") == Some(resource.account.as_str().as_bytes())
        }
        crate::evidence::fact::ResourceScope::Unknown => allow_missing_scope,
    };
    let window_ms = source.window_end_ms.checked_sub(source.window_start_ms);
    let expected_window_ms = u64::from(observed_days).checked_mul(86_400_000);
    let window_matches = window_ms == expected_window_ms
        || (allow_partial_interval
            && observed_days < super::LOOKBACK_DAYS
            && window_ms == Some(LOOKBACK_MS));
    let eligibility_matches = match source.context.scope() {
        crate::evidence::fact::ResourceScope::Known(_) => {
            source.context.eligibility() == Eligibility::Eligible
        }
        crate::evidence::fact::ResourceScope::Unknown => {
            allow_missing_scope && source.context.eligibility() == Eligibility::Unknown
        }
    };
    let provenance_matches = source.period > 0
        && source.window_start_ms > 0
        && source.window_end_ms > source.window_start_ms
        && window_matches
        && source.observed_at_ms >= source.window_end_ms
        && source.confidence_permille > 0
        && !source.evidence_source.is_empty()
        && source
            .evidence_reference
            .as_bytes()
            .iter()
            .any(|byte| *byte != 0)
        && subject_key == resource.id.as_str().as_bytes();
    if !kind_matches
        || !scope_matches
        || !eligibility_matches
        || !provenance_matches
        || subject_key != source.resource.id.as_str().as_bytes()
    {
        return Err(FactBuildError::Field);
    }
    Ok(())
}

pub fn savings_recommendation<'a>(
    check: CheckId,
    subject_key: &[u8],
    evidence: &Evidence,
    finding: &crate::evidence::view::FindingView<'a>,
) -> Result<SavingsRecommendationInput<'a>, ProjectionError> {
    if finding
        .finding()
        .selected_provenance()
        .context()
        .eligibility()
        != Eligibility::Eligible
        || classify(check, *evidence) != Classification::FindingUnpriced
        || !finding_matches(check, subject_key, finding)
    {
        return Err(ProjectionError::UnmatchedFinding);
    }
    SavingsRecommendationInput::new(*finding, None, CURRENCY, BillingPeriod::Monthly)
        .map_err(ProjectionError::InvalidSavingsInput)
}

fn finding_matches(
    check: CheckId,
    subject_key: &[u8],
    finding: &crate::evidence::view::FindingView<'_>,
) -> bool {
    let entry = finding.finding();
    let resource = finding.resource();
    let source = entry.selected_provenance();
    let expected_kind = check
        .eligible_kinds()
        .first()
        .is_some_and(|kind| resource.kind.as_str() == *kind);
    let known_scope = match source.context().scope() {
        crate::evidence::fact::ResourceScope::Known(scope) => {
            scope.as_bytes().strip_prefix(b"aws/") == Some(resource.account.as_str().as_bytes())
        }
        crate::evidence::fact::ResourceScope::Unknown => false,
    };
    let provenance_matches = entry.provenance().iter().any(|item| {
        item.source() == entry.evidence_source()
            && item.observation().context().eligibility() == Eligibility::Eligible
            && matches!(
                item.observation().context().scope(),
                crate::evidence::fact::ResourceScope::Known(_)
            )
            && item
                .evidence_reference()
                .as_bytes()
                .iter()
                .any(|byte| *byte != 0)
    });
    entry.rule_id() == check.as_str().as_bytes()
        && entry.rule_version() == RULE_VERSION
        && entry.subject_key() == subject_key
        && resource.id.as_str().as_bytes() == subject_key
        && expected_kind
        && entry.subject_key() == resource.id.as_str().as_bytes()
        && entry.period() > 0
        && !entry.evidence_source().is_empty()
        && source.source() == entry.evidence_source()
        && source
            .evidence_reference()
            .as_bytes()
            .iter()
            .any(|byte| *byte != 0)
        && provenance_matches
        && source.context().eligibility() == Eligibility::Eligible
        && known_scope
        && finding.coverage_class() == CoverageClass::NoCoverage
        && finding.amount_basis() == AmountBasis::Absent
}

#[must_use]
pub const fn permits_priced_amount(_check: CheckId) -> bool {
    false
}

pub fn not_assessed_finding(
    check: CheckId,
    subject_key: &[u8],
    evidence: &Evidence,
    source: ObservationProvenance<'_>,
) -> Result<Option<Finding>, FactBuildError> {
    let rule = super::rule_for(check);
    if evidence.kind != rule.kind {
        return Ok(None);
    }
    let classification = classify(check, *evidence);
    let is_missing_scope =
        classification == Classification::NotAssessed(NotAssessedReason::MissingScope);
    let is_missing_interval =
        classification == Classification::NotAssessed(NotAssessedReason::MissingInterval);
    validate_resource(
        check,
        subject_key,
        &source,
        evidence.observed_days,
        (is_missing_scope, is_missing_interval),
    )?;
    let Some((coverage, reason)) = missing_coverage(classification) else {
        return Ok(None);
    };
    let context_matches = if is_missing_scope {
        source.context.eligibility() == Eligibility::Unknown
            && matches!(
                source.context.scope(),
                crate::evidence::fact::ResourceScope::Unknown
            )
    } else {
        source.context.eligibility() == Eligibility::Eligible
            && matches!(
                source.context.scope(),
                crate::evidence::fact::ResourceScope::Known(_)
            )
    };
    if !context_matches {
        return Err(FactBuildError::Field);
    }
    let finding = not_assessed_finding_from_source(check, subject_key, source, coverage, reason)?;
    Ok(Some(finding))
}

fn not_assessed_finding_from_source(
    check: CheckId,
    subject_key: &[u8],
    source: ObservationProvenance<'_>,
    coverage: CoverageClass,
    reason: ReasonCode,
) -> Result<Finding, FactBuildError> {
    let amount_basis = match coverage {
        CoverageClass::NoCoverage => AmountBasis::Absent,
        CoverageClass::Partial | CoverageClass::Unreadable => {
            AmountBasis::Uncertain { usd_micros: 0 }
        }
        CoverageClass::Fresh | CoverageClass::Stale => return Err(FactBuildError::Field),
    };
    let confidence_permille = if coverage == CoverageClass::Unreadable {
        source
            .confidence_permille
            .min(crate::evidence::fact::MAX_CONFIDENCE_PERMILLE - 1)
    } else {
        source.confidence_permille
    };
    let envelope = Envelope::new(&crate::evidence::fact::EnvelopeInput {
        context: source.context,
        coverage_class: coverage,
        reason_code: reason,
        observed_at_ms: source.observed_at_ms,
        confidence_permille,
        amount_basis,
    })
    .map_err(FactBuildError::from)?;
    Finding::new(&crate::evidence::fact::FindingInput {
        rule_id: check.as_str().as_bytes(),
        rule_version: RULE_VERSION,
        subject_key,
        evidence_source: source.evidence_source,
        evidence_reference: source.evidence_reference,
        period: source.period,
        envelope,
    })
    .map_err(FactBuildError::from)
}

fn missing_coverage(classification: Classification) -> Option<(CoverageClass, ReasonCode)> {
    match classification {
        Classification::NotAssessed(NotAssessedReason::MissingScope) => {
            Some((CoverageClass::NoCoverage, ReasonCode::FieldAbsent))
        }
        Classification::NotAssessed(NotAssessedReason::MissingInterval) => {
            Some((CoverageClass::Partial, ReasonCode::PartialCoverage))
        }
        Classification::NotAssessed(NotAssessedReason::MissingSignal) => {
            Some((CoverageClass::NoCoverage, ReasonCode::FieldAbsent))
        }
        Classification::NotAssessed(
            NotAssessedReason::WrongSignal | NotAssessedReason::InvalidValue,
        ) => Some((CoverageClass::Unreadable, ReasonCode::SourceUnreadable)),
        Classification::FindingUnpriced | Classification::NotEligible => None,
    }
}

#[cfg_attr(not(inventory_verus), derive(thiserror::Error))]
#[derive(Debug, PartialEq, Eq)]
pub enum ProjectionError {
    #[cfg_attr(
        not(inventory_verus),
        error("finding does not match an eligible policy result")
    )]
    UnmatchedFinding,
    #[cfg_attr(not(inventory_verus), error("invalid savings boundary input: {0}"))]
    InvalidSavingsInput(#[cfg_attr(not(inventory_verus), source)] SavingsInputError),
}

pub fn ingest_findings(findings: &[&Finding]) -> Result<Vec<Finding>, FactError> {
    let mut log = FindingLog::new();
    for finding in findings {
        log.record(finding)?;
    }
    let count = log.len();
    let mut accepted = crate::try_vec_exact(count, FactError::AllocationFailed)?;
    for index in 0..count {
        let entry = log.entries().get(index).ok_or(FactError::OutputTooSmall {
            needed: count,
            available: index,
        })?;
        accepted.push(*entry);
    }
    Ok(accepted)
}
