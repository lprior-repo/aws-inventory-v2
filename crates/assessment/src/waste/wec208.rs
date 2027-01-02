use crate::evidence::fact::{
    CoverageClass, DedupOutcome, Eligibility, Envelope, EvidenceContext, EvidenceReference,
    FactError, Finding, FindingLog, NextAction, ObservationKey, ReasonCode,
};
use crate::prices::p01::{Unit, UsageQuantity};
use crate::report::csv::field::{FieldError, append_field};
use inventory_core::inventory::ResourceKey;
use thiserror::Error;
#[path = "wec208/decision.rs"]
mod decision;
pub use decision::{CheckId, CoverageScope, NotAssessedReason};

pub const REQUIRED_LOOKBACK_HOURS: i128 = 720;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Exclusion {
    Protection,
    Retention,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum NoEconomicClaimReason {
    FixedCommitmentNotAvoidable,
    NoVerifiedOpportunity,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum EconomicEffect {
    IncurredCost { usd_micros: u64 },
    NoEconomicClaim(NoEconomicClaimReason),
}

labels! { NoEconomicClaimReason(self)
    FixedCommitmentNotAvoidable => "fixed_commitment_not_avoidable",
    NoVerifiedOpportunity => "no_verified_opportunity",
}

#[derive(Clone, Copy, Debug)]
pub struct Cur2UsageEvidence<'a> {
    pub resource: &'a ResourceKey,
    pub period: u64,
    pub eligible_hours: UsageQuantity,
    pub cur_complete: Option<bool>,
    pub attributed_amortized_plan_charge_usd_micros: Option<u64>,
}

#[derive(Clone, Copy, Debug)]
pub struct Evidence<'a> {
    pub resource: &'a ResourceKey,
    pub subject_key: &'a str,
    pub active_plan: Option<bool>,
    pub coverage_scope: CoverageScope,
    pub eligible_usage: Option<Cur2UsageEvidence<'a>>,
    pub coverage_period: Option<u64>,
    pub lookback_hours: Option<i128>,
    pub future_workload_owner: Option<bool>,
    pub exclusion: Option<Exclusion>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Outcome {
    Finding(EconomicEffect),
    NoFinding(NoEconomicClaimReason),
    NotAssessed(NotAssessedReason),
    NotEligible,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Assessment<'a> {
    pub id: CheckId,
    pub resource: &'a ResourceKey,
    pub subject_key: &'a str,
    pub outcome: Outcome,
}

#[must_use]
pub fn assess(_id: CheckId, evidence: &Evidence<'_>) -> Outcome {
    if let Some(reason) = evidence.exclusion {
        return Outcome::NotAssessed(match reason {
            Exclusion::Protection => NotAssessedReason::Protected,
            Exclusion::Retention => NotAssessedReason::Retained,
        });
    }
    match evidence.active_plan {
        Some(true) => {}
        Some(false) => return Outcome::NoFinding(NoEconomicClaimReason::NoVerifiedOpportunity),
        None => return Outcome::NotAssessed(NotAssessedReason::MissingPlanStatus),
    }
    match evidence.coverage_scope {
        CoverageScope::Unscoped => {}
        CoverageScope::SubjectScoped => {
            return Outcome::NoFinding(NoEconomicClaimReason::NoVerifiedOpportunity);
        }
        CoverageScope::Unknown => {
            return Outcome::NotAssessed(NotAssessedReason::MissingCoverageScope);
        }
    }
    if evidence.lookback_hours != Some(REQUIRED_LOOKBACK_HOURS) {
        return Outcome::NotAssessed(match evidence.lookback_hours {
            Some(_) => NotAssessedReason::IncompleteLookback,
            None => NotAssessedReason::MissingLookback,
        });
    }
    let Some(usage) = evidence.eligible_usage else {
        return Outcome::NotAssessed(NotAssessedReason::MissingEligibleUsage);
    };
    if usage.resource != evidence.resource || evidence.subject_key != evidence.resource.id.as_str()
    {
        return Outcome::NotAssessed(NotAssessedReason::MissingResourceBinding);
    }
    if evidence.coverage_period != Some(usage.period) {
        return Outcome::NotAssessed(NotAssessedReason::MissingPeriodBinding);
    }
    if usage.eligible_hours.unit() != Unit::Hours {
        return Outcome::NotAssessed(NotAssessedReason::InvalidQuantity);
    }
    let scaled_hours = usage.eligible_hours.amount().scaled_units();
    if !(0..=REQUIRED_LOOKBACK_HOURS * 10_000_000_000).contains(&scaled_hours) {
        return Outcome::NotAssessed(NotAssessedReason::InvalidQuantity);
    }
    let Some(cur_complete) = usage.cur_complete else {
        return Outcome::NotAssessed(NotAssessedReason::MissingCurCoverage);
    };
    if !cur_complete {
        return Outcome::NotAssessed(NotAssessedReason::IncompleteCurCoverage);
    }
    let Some(has_future_owner) = evidence.future_workload_owner else {
        return Outcome::NotAssessed(NotAssessedReason::MissingWorkloadOwnership);
    };
    if has_future_owner {
        return Outcome::NoFinding(NoEconomicClaimReason::NoVerifiedOpportunity);
    }
    if decision::eligible_usage_is_zero(scaled_hours) {
        let effect = match usage.attributed_amortized_plan_charge_usd_micros {
            Some(usd_micros) => EconomicEffect::IncurredCost { usd_micros },
            None => {
                EconomicEffect::NoEconomicClaim(NoEconomicClaimReason::FixedCommitmentNotAvoidable)
            }
        };
        Outcome::Finding(effect)
    } else {
        Outcome::NoFinding(NoEconomicClaimReason::NoVerifiedOpportunity)
    }
}

#[must_use]
pub fn assess_all<'a>(evidence: &'a Evidence<'a>) -> [Assessment<'a>; 1] {
    [Assessment {
        id: CheckId::UnscopedSavingsPlanCoverage,
        resource: evidence.resource,
        subject_key: evidence.subject_key,
        outcome: assess(CheckId::UnscopedSavingsPlanCoverage, evidence),
    }]
}

#[derive(Clone, Copy, Debug)]
pub struct PublicationMetadata {
    pub evidence_reference: EvidenceReference,
    pub period: u64,
    pub observed_at_ms: u64,
    pub confidence_permille: u16,
}

#[derive(Debug, Error, PartialEq, Eq)]
pub enum PublicationError {
    #[error(transparent)]
    Fact(#[from] FactError),
    #[error(transparent)]
    Csv(#[from] FieldError),
    #[error("finding contains non-UTF-8 text")]
    InvalidFindingText,
    #[error("duplicate observation for {0:?}")]
    DuplicateObservation(ObservationKey),
    #[error("published finding disappeared for {0:?}")]
    MissingPublishedFinding(ObservationKey),
    #[error(
        "observation period {observation_period} does not match coverage period {coverage_period}"
    )]
    ObservationPeriodMismatch {
        observation_period: u64,
        coverage_period: u64,
    },
}

#[derive(Clone, Copy, Debug)]
pub struct PublicationRequest<'a> {
    pub id: CheckId,
    pub evidence: &'a Evidence<'a>,
    pub observation: PublicationMetadata,
}

pub fn publish_batch<'a>(
    requests: &[PublicationRequest<'a>],
    log: &mut FindingLog,
) -> Result<Vec<Option<String>>, PublicationError> {
    for request in requests {
        if let Some(coverage_period) = request.evidence.coverage_period
            && coverage_period != request.observation.period
        {
            invalidate_mislabeled_observation(
                request.id,
                request.evidence,
                request.observation,
                coverage_period,
                log,
            )?;
            return Err(PublicationError::ObservationPeriodMismatch {
                observation_period: request.observation.period,
                coverage_period,
            });
        }
    }
    let mut output = crate::try_vec_exact(requests.len(), FactError::AllocationFailed)?;
    for request in requests {
        output.push(publish(
            request.id,
            request.evidence,
            request.observation,
            log,
        )?);
    }
    Ok(output)
}

fn publication_fields(
    outcome: Outcome,
    confidence_permille: u16,
) -> Option<(
    CoverageClass,
    ReasonCode,
    crate::evidence::fact::AmountBasis,
    u16,
    Eligibility,
)> {
    match outcome {
        Outcome::Finding(EconomicEffect::IncurredCost { usd_micros }) => Some((
            CoverageClass::Fresh,
            ReasonCode::None,
            crate::evidence::fact::AmountBasis::Gross { usd_micros },
            confidence_permille,
            Eligibility::Eligible,
        )),
        Outcome::Finding(EconomicEffect::NoEconomicClaim(_)) => Some((
            CoverageClass::Fresh,
            ReasonCode::None,
            crate::evidence::fact::AmountBasis::Uncertain { usd_micros: 0 },
            0,
            Eligibility::Eligible,
        )),
        Outcome::NoFinding(_) => Some((
            CoverageClass::Fresh,
            ReasonCode::None,
            crate::evidence::fact::AmountBasis::Uncertain { usd_micros: 0 },
            confidence_permille,
            Eligibility::Eligible,
        )),
        Outcome::NotAssessed(_) => Some((
            CoverageClass::NoCoverage,
            ReasonCode::FieldAbsent,
            crate::evidence::fact::AmountBasis::Absent,
            0,
            Eligibility::Unknown,
        )),
        Outcome::NotEligible => None,
    }
}

pub fn publish<'a>(
    id: CheckId,
    evidence: &'a Evidence<'a>,
    observation: PublicationMetadata,
    log: &mut FindingLog,
) -> Result<Option<String>, PublicationError> {
    if let Some(coverage_period) = evidence.coverage_period
        && coverage_period != observation.period
    {
        invalidate_mislabeled_observation(id, evidence, observation, coverage_period, log)?;
        return Err(PublicationError::ObservationPeriodMismatch {
            observation_period: observation.period,
            coverage_period,
        });
    }
    if !decision::text_is_present(evidence.subject_key) {
        return Ok(None);
    }
    let outcome = assess(id, evidence);
    if outcome == Outcome::NotEligible {
        return Ok(None);
    }
    let Some((coverage, reason, basis, confidence, eligibility)) =
        publication_fields(outcome, observation.confidence_permille)
    else {
        return Ok(None);
    };
    let resource_scope = evidence.resource.digest();
    let subject_key = hex(resource_scope.as_bytes());
    let context = match evidence.coverage_scope {
        CoverageScope::Unknown => EvidenceContext::unknown_scope(eligibility),
        CoverageScope::Unscoped | CoverageScope::SubjectScoped => {
            EvidenceContext::known(eligibility, resource_scope.as_bytes())?
        }
    };
    let envelope = Envelope::new(&crate::evidence::fact::EnvelopeInput {
        context,
        coverage_class: coverage,
        reason_code: reason,
        observed_at_ms: observation.observed_at_ms,
        confidence_permille: confidence,
        amount_basis: basis,
    })?;
    let finding = Finding::new(&crate::evidence::fact::FindingInput {
        rule_id: id.finding_rule_id(),
        rule_version: b"1",
        subject_key: subject_key.as_bytes(),
        evidence_source: b"wec208.cur2",
        evidence_reference: observation.evidence_reference,
        period: observation.period,
        envelope,
    })?;
    match log.record(&finding)? {
        DedupOutcome::Added | DedupOutcome::Replaced { .. } => {
            let key = finding.observation_key();
            let retained = log
                .entries()
                .iter()
                .find(|entry| entry.observation_key() == key)
                .ok_or(PublicationError::MissingPublishedFinding(key))?;
            let retained_provenance = retained.selected_provenance();
            let incoming_provenance = finding.selected_provenance();
            if retained.envelope() != finding.envelope()
                || retained_provenance.source() != incoming_provenance.source()
                || retained_provenance.evidence_reference()
                    != incoming_provenance.evidence_reference()
                || retained_provenance.observation().observed_at_ms()
                    != incoming_provenance.observation().observed_at_ms()
            {
                return Ok(None);
            }
            Ok(Some(encode_csv(retained, outcome, evidence.resource)?))
        }
        DedupOutcome::Duplicate { observation_key } => {
            Err(PublicationError::DuplicateObservation(observation_key))
        }
    }
}

fn invalidate_mislabeled_observation<'a>(
    id: CheckId,
    evidence: &'a Evidence<'a>,
    mut observation: PublicationMetadata,
    coverage_period: u64,
    log: &mut FindingLog,
) -> Result<(), PublicationError> {
    let prior_observed_at = log
        .entries()
        .iter()
        .find(|finding| {
            finding.rule_id() == id.finding_rule_id()
                && finding.rule_version() == b"1"
                && finding.subject_key() == hex(evidence.resource.digest().as_bytes()).as_bytes()
                && finding.period() == coverage_period
        })
        .map(|finding| finding.envelope().observed_at_ms());
    if prior_observed_at.is_some_and(|prior| observation.observed_at_ms <= prior) {
        return Ok(());
    }
    let mut unknown = *evidence;
    unknown.coverage_period = None;
    observation.period = coverage_period;
    match publish(id, &unknown, observation, log) {
        Ok(_)
        | Err(PublicationError::DuplicateObservation(_))
        | Err(PublicationError::Fact(FactError::RevokedObservation)) => Ok(()),
        Err(error) => Err(error),
    }
}

#[derive(Default)]
struct CsvRow {
    output: String,
    first: bool,
}

impl CsvRow {
    fn push(&mut self, value: &str) -> Result<(), FieldError> {
        if !self.first {
            self.output.push(',');
        }
        append_field(&mut self.output, value)?;
        self.first = false;
        Ok(())
    }

    fn finish(mut self) -> String {
        self.output.push('\n');
        self.output
    }
}

fn finding_text(bytes: &[u8]) -> Result<&str, PublicationError> {
    std::str::from_utf8(bytes).map_err(|_| PublicationError::InvalidFindingText)
}

fn hex_digit(nibble: u8) -> char {
    match nibble & 0x0f {
        0 => '0',
        1 => '1',
        2 => '2',
        3 => '3',
        4 => '4',
        5 => '5',
        6 => '6',
        7 => '7',
        8 => '8',
        9 => '9',
        10 => 'a',
        11 => 'b',
        12 => 'c',
        13 => 'd',
        14 => 'e',
        _ => 'f',
    }
}

fn hex(bytes: &[u8]) -> String {
    let mut output = String::with_capacity(bytes.len().saturating_mul(2));
    for byte in bytes {
        output.push(hex_digit(byte >> 4));
        output.push(hex_digit(byte & 0x0f));
    }
    output
}

fn coverage_label(value: CoverageClass) -> &'static str {
    match value {
        CoverageClass::Fresh => "fresh",
        CoverageClass::Stale => "stale",
        CoverageClass::Partial => "partial",
        CoverageClass::NoCoverage => "no_coverage",
        CoverageClass::Unreadable => "unreadable",
    }
}

fn reason_label(value: ReasonCode) -> &'static str {
    match value {
        ReasonCode::FieldAbsent => "field_absent",
        ReasonCode::PartialCoverage => "partial_coverage",
        ReasonCode::StaleWindow => "stale_window",
        ReasonCode::SourceUnreadable => "source_unreadable",
        ReasonCode::RuleVersionMismatch => "rule_version_mismatch",
        ReasonCode::SuppressionExpired => "suppression_expired",
        ReasonCode::None => "none",
    }
}

fn next_action_label(value: NextAction) -> &'static str {
    match value {
        NextAction::Assess => "assess",
        NextAction::Refresh => "refresh",
        NextAction::CollectMissing => "collect_missing",
        NextAction::RestoreAccess => "restore_access",
        NextAction::ReviewRule => "review_rule",
        NextAction::ReviewSuppression => "review_suppression",
        NextAction::ReviewEligibility => "review_eligibility",
        NextAction::ResolveScope => "resolve_scope",
    }
}

fn amount_fields(value: crate::evidence::fact::AmountBasis) -> (&'static str, String) {
    match value {
        crate::evidence::fact::AmountBasis::Absent => ("absent", String::new()),
        crate::evidence::fact::AmountBasis::KnownZero => ("known_zero", "0".to_string()),
        crate::evidence::fact::AmountBasis::Gross { usd_micros } => {
            ("gross", usd_micros.to_string())
        }
        crate::evidence::fact::AmountBasis::Incremental { usd_micros } => {
            ("incremental", usd_micros.to_string())
        }
        crate::evidence::fact::AmountBasis::Uncertain { usd_micros } => {
            ("uncertain", usd_micros.to_string())
        }
    }
}

fn outcome_fields(outcome: Outcome) -> (&'static str, &'static str) {
    match outcome {
        Outcome::Finding(EconomicEffect::IncurredCost { .. }) => ("finding", "incurred_cost"),
        Outcome::Finding(EconomicEffect::NoEconomicClaim(reason)) => ("finding", reason.as_str()),
        Outcome::NoFinding(reason) => ("no_finding", reason.as_str()),
        Outcome::NotAssessed(reason) => ("not_assessed", reason.as_str()),
        Outcome::NotEligible => ("not_eligible", ""),
    }
}

fn encode_csv(
    finding: &Finding,
    outcome: Outcome,
    resource: &ResourceKey,
) -> Result<String, PublicationError> {
    const HEADER: &str = "rule_id,rule_version,subject_key,period,observed_at_ms,coverage_class,reason_code,amount_basis,amount_usd_micros,amount_semantics,outcome,not_assessed_reason,evidence_source,evidence_reference,confidence_permille,next_action,stable_id,identity_id,account_id,region,resource_kind,resource_id";
    let envelope = finding.envelope();
    let provenance = finding.selected_provenance();
    let (basis, amount) = amount_fields(envelope.amount_basis());
    let semantics = match (envelope.amount_basis(), outcome) {
        (
            crate::evidence::fact::AmountBasis::Gross { .. },
            Outcome::Finding(EconomicEffect::IncurredCost { .. }),
        ) => "incurred_cost",
        (crate::evidence::fact::AmountBasis::Absent, _) => "absent",
        (crate::evidence::fact::AmountBasis::KnownZero, _) => "known_zero",
        (crate::evidence::fact::AmountBasis::Uncertain { .. }, _) => "no_economic_claim",
        (crate::evidence::fact::AmountBasis::Gross { .. }, _) => "gross",
        (crate::evidence::fact::AmountBasis::Incremental { .. }, _) => "incremental",
    };
    let (inner_outcome, detail) = outcome_fields(outcome);
    let evidence_reference = hex(provenance.evidence_reference().as_bytes());
    let stable_id = hex(finding.stable_id().as_bytes());
    let identity_id = hex(finding.observation_key().stable_id().as_bytes());
    let mut row = CsvRow {
        output: String::new(),
        first: true,
    };
    row.push(finding_text(finding.rule_id())?)?;
    row.push(finding_text(finding.rule_version())?)?;
    row.push(resource.id.as_str())?;
    row.push(&finding.period().to_string())?;
    row.push(&envelope.observed_at_ms().to_string())?;
    row.push(coverage_label(envelope.coverage_class()))?;
    row.push(reason_label(envelope.reason_code()))?;
    row.push(basis)?;
    row.push(&amount)?;
    row.push(semantics)?;
    row.push(inner_outcome)?;
    row.push(detail)?;
    row.push(finding_text(provenance.source())?)?;
    row.push(&evidence_reference)?;
    row.push(&envelope.confidence_permille().to_string())?;
    row.push(next_action_label(envelope.next_action()))?;
    row.push(&stable_id)?;
    row.push(&identity_id)?;
    row.push(resource.account.as_str())?;
    row.push(resource.region.as_str())?;
    row.push(resource.kind.as_str())?;
    row.push(resource.id.as_str())?;
    Ok(format!("{HEADER}\n{}", row.finish()))
}

#[cfg(test)]
#[path = "wec208/tests.rs"]
mod tests;
