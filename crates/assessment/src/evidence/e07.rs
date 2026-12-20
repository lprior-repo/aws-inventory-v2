use super::e04::{self, FindingStatus, ResourceEligibility, ScopeStatus};
use super::e05::{self, VerifiedTotal};
use super::e06;
use super::fact::NextAction;
use crate::prices::p01::Money;
use inventory_core::inventory::{ResourceKey, ScopeKey, ScopeOutcome};
use thiserror::Error;

mod decision;

pub const MAX_OPPORTUNITIES: usize = 4096;
const MAX_SCOPE_EXPLANATIONS: usize =
    e04::MAX_INPUT_RESOURCES + e04::MAX_INPUT_SCOPES + e05::MAX_SCOPES;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Opportunity {
    pub resource: ResourceKey,
    pub component: String,
    pub interval_start_ms: i64,
    pub interval_end_ms: i64,
    pub amount: Money,
    pub basis: e05::EstimateBasis,
    pub uncertainty: Option<Money>,
    pub source_evidence: Box<[String]>,
    pub next_action: NextAction,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct UnknownScopeExplanation {
    pub resource: Option<ResourceKey>,
    pub scope_identity: String,
    pub status: Option<ScopeStatus>,
    pub outcome: Option<ScopeOutcome>,
    pub source_evidence: Box<[String]>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RuleSkipKind {
    Held,
    Suppressed,
    UnknownEvidence,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RuleSkipExplanation {
    pub resource: ResourceKey,
    pub source_scope: ScopeKey,
    pub kind: RuleSkipKind,
    pub source_evidence: String,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum NotAssessedReason {
    PartialScopeEvidence,
    PartialRuleEvidence,
    PartialRuleExclusion,
    NoCoveredEligibleSubjects,
    UnverifiedOpportunity,
    IncomparableOpportunityAmounts,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Assessment {
    Assessed {
        eligible_resources: u32,
        default_resources: u32,
        opportunities: Box<[Opportunity]>,
    },
    NotAssessed {
        reason: NotAssessedReason,
        eligible_resources: u32,
        uncovered_eligible_resources: u32,
        default_resources: u32,
        unknown_scopes: Box<[UnknownScopeExplanation]>,
        rule_skips: Box<[RuleSkipExplanation]>,
    },
}

#[derive(Debug, Error, PartialEq, Eq)]
pub enum Error {
    #[error(transparent)]
    Intake(#[from] e04::IntakeError),
    #[error(transparent)]
    Deduplication(#[from] e05::AssessmentError),
    #[error(transparent)]
    RuleEvaluation(#[from] e06::RegistryError),
    #[error("requested rule is absent from the evaluation")]
    RuleMissing,
    #[error("opportunity records exceed the supported bound")]
    TooManyOpportunities,
    #[error("opportunity evidence allocation failed")]
    Allocation,
    #[error("covered denominator exceeds the supported range")]
    DenominatorOverflow,
    #[error("explanation identity exceeds the supported range")]
    IdentityTooLarge,
    #[error("scope explanations exceed the supported range")]
    TooManyScopeExplanations,
}

pub struct ExecutiveInput<'a> {
    pub age_policy: e04::AgePolicy,
    pub resources: &'a [e04::ResourceInput<'a>],
    pub exclusions: &'a [e04::ExcludedResource<'a>],
    pub suppressions: &'a [e04::SuppressionAllowance<'a>],
    pub intake_scopes: &'a [e04::ScopeEvidence<'a>],
    pub recommendations: &'a [e05::Recommendation<'a>],
    pub opportunity_scopes: &'a [e05::ResourceScope<'a>],
    pub rules: &'a [e06::RuleDefinition<'a>],
    pub rule_id: &'a str,
    pub top: usize,
}

pub fn assess_from_inputs(input: ExecutiveInput<'_>) -> Result<Assessment, Error> {
    let intake = e04::compile_intake(
        input.age_policy,
        input.resources,
        input.exclusions,
        input.suppressions,
        input.intake_scopes,
    )?;
    let opportunity_evidence = e05::deduplicate(input.recommendations, input.opportunity_scopes)?;
    let registry = e06::RuleRegistry::new(input.rules)?;
    let evaluation = e06::evaluate(&registry, &intake)?;
    assess(
        &intake,
        &evaluation,
        input.rule_id,
        &opportunity_evidence,
        input.top,
    )
}

impl NotAssessedReason {
    pub fn next_action(self) -> NextAction {
        match self {
            Self::PartialScopeEvidence => NextAction::ResolveScope,
            Self::PartialRuleEvidence | Self::PartialRuleExclusion => NextAction::CollectMissing,
            Self::NoCoveredEligibleSubjects => NextAction::ReviewEligibility,
            Self::UnverifiedOpportunity => NextAction::CollectMissing,
            Self::IncomparableOpportunityAmounts => NextAction::ReviewRule,
        }
    }
}

pub fn assess(
    intake: &e04::IntakePlan<'_>,
    evaluation: &e06::Evaluation<'_, '_>,
    rule_id: &str,
    opportunity_evidence: &e05::Assessment,
    top: usize,
) -> Result<Assessment, Error> {
    if opportunity_evidence.amounts().len() > MAX_OPPORTUNITIES || top > MAX_OPPORTUNITIES {
        return Err(Error::TooManyOpportunities);
    }
    let Some(rule) = evaluation.rule(rule_id) else {
        return Err(Error::RuleMissing);
    };
    let context = assessment_context(intake, rule, opportunity_evidence)?;
    let has_eligible_resources = context.eligible_resources > 0;
    if !decision::publishable(context.rule_complete, true, has_eligible_resources, true) {
        let reason = if context.rule_complete {
            NotAssessedReason::NoCoveredEligibleSubjects
        } else {
            partial_reason(&context)
        };
        return Ok(context.denied(reason));
    }
    publish_opportunities(rule, opportunity_evidence, top, context)
}

struct Publishing {
    rule_complete: bool,
    eligible_resources: u32,
    uncovered_eligible_resources: u32,
    default_resources: u32,
    unknown_scopes: Box<[UnknownScopeExplanation]>,
    rule_skips: Box<[RuleSkipExplanation]>,
}

fn partial_reason(context: &Publishing) -> NotAssessedReason {
    if !context.unknown_scopes.is_empty() {
        return NotAssessedReason::PartialScopeEvidence;
    }
    if context
        .rule_skips
        .iter()
        .any(|skip| skip.kind != RuleSkipKind::Suppressed)
    {
        NotAssessedReason::PartialRuleEvidence
    } else {
        NotAssessedReason::PartialRuleExclusion
    }
}

fn assessment_context(
    intake: &e04::IntakePlan<'_>,
    rule: &e06::RuleEvaluation<'_, '_>,
    opportunity_evidence: &e05::Assessment,
) -> Result<Publishing, Error> {
    let unknown_scopes = unknown_scope_explanations(intake, rule, opportunity_evidence)?;
    let rule_skips = rule_skip_explanations(rule)?;
    let rule_complete = decision::evidence_complete(unknown_scopes.len(), rule_skips.len());
    Ok(Publishing {
        rule_complete,
        eligible_resources: count_covered_eligible_subjects(rule, opportunity_evidence)?,
        uncovered_eligible_resources: count_uncovered_eligible_subjects(
            rule,
            opportunity_evidence,
        )?,
        default_resources: count_evaluated_subjects(
            rule,
            FindingStatus::SelectedDefault,
            ResourceEligibility::Default,
        )?,
        unknown_scopes,
        rule_skips,
    })
}

impl Publishing {
    fn denied(self, reason: NotAssessedReason) -> Assessment {
        Assessment::NotAssessed {
            reason,
            eligible_resources: self.eligible_resources,
            uncovered_eligible_resources: self.uncovered_eligible_resources,
            default_resources: self.default_resources,
            unknown_scopes: self.unknown_scopes,
            rule_skips: self.rule_skips,
        }
    }

    fn assessed(self, opportunities: Box<[Opportunity]>) -> Assessment {
        Assessment::Assessed {
            eligible_resources: self.eligible_resources,
            default_resources: self.default_resources,
            opportunities,
        }
    }
}

fn publish_opportunities(
    rule: &e06::RuleEvaluation<'_, '_>,
    opportunity_evidence: &e05::Assessment,
    top: usize,
    context: Publishing,
) -> Result<Assessment, Error> {
    let mut rows = Vec::new();
    rows.try_reserve_exact(opportunity_evidence.amounts().len())
        .map_err(|_| Error::Allocation)?;
    let mut currency = None;
    let mut basis = None;
    for amount in opportunity_evidence.amounts() {
        let rule_covered = rule_covers_key(rule, &amount.resource);
        if !decision::publishable(true, true, amount.eligible, rule_covered) {
            continue;
        }
        let verified_amount = match amount.verified {
            VerifiedTotal::Complete(verified) => verified,
            VerifiedTotal::Incomplete => {
                return Ok(context.denied(NotAssessedReason::UnverifiedOpportunity));
            }
        };
        if !decision::positive_amount(verified_amount.scaled_units()) {
            continue;
        }
        let current_basis = estimate_basis(amount);
        if currency.is_some_and(|current| current != verified_amount.currency())
            || basis.is_some_and(|current| current != current_basis)
            || amount.amount.currency() != verified_amount.currency()
        {
            return Ok(context.denied(NotAssessedReason::IncomparableOpportunityAmounts));
        }
        currency = Some(verified_amount.currency());
        basis = Some(current_basis);
        rows.push(Opportunity {
            resource: amount.resource.clone(),
            component: amount.component.clone(),
            interval_start_ms: amount.interval_start_ms,
            interval_end_ms: amount.interval_end_ms,
            amount: verified_amount,
            basis: current_basis,
            uncertainty: amount.uncertain,
            source_evidence: amount.source_evidence.clone(),
            next_action: next_action(amount.uncertain.is_some()),
        });
    }
    sort_opportunities(&mut rows);
    rows.truncate(top);
    Ok(context.assessed(rows.into_boxed_slice()))
}

fn sort_opportunities(rows: &mut [Opportunity]) {
    rows.sort_by(|left, right| {
        match decision::executive_precedes(left.amount.scaled_units(), right.amount.scaled_units())
        {
            true => std::cmp::Ordering::Less,
            false => match decision::executive_precedes(
                right.amount.scaled_units(),
                left.amount.scaled_units(),
            ) {
                true => std::cmp::Ordering::Greater,
                false => left
                    .resource
                    .cmp(&right.resource)
                    .then_with(|| left.component.cmp(&right.component))
                    .then_with(|| left.interval_start_ms.cmp(&right.interval_start_ms))
                    .then_with(|| left.interval_end_ms.cmp(&right.interval_end_ms))
                    .then_with(|| left.source_evidence.cmp(&right.source_evidence)),
            },
        }
    });
}

fn estimate_basis(amount: &e05::DeduplicatedAmount) -> e05::EstimateBasis {
    match (
        amount.gross.is_some(),
        amount.incremental.is_some(),
        amount.uncertain.is_some(),
    ) {
        (true, false, false) => e05::EstimateBasis::Gross,
        (false, true, false) => e05::EstimateBasis::Incremental,
        (false, false, true) => e05::EstimateBasis::Uncertain,
        _ => e05::EstimateBasis::Mixed,
    }
}

fn next_action(uncertain: bool) -> NextAction {
    if uncertain {
        NextAction::CollectMissing
    } else {
        NextAction::Assess
    }
}

fn rule_covers_key(rule: &e06::RuleEvaluation<'_, '_>, key: &ResourceKey) -> bool {
    rule.findings()
        .binary_search_by(|finding| finding.fact().key.cmp(key))
        .ok()
        .and_then(|index| rule.findings().get(index))
        .is_some_and(|finding| {
            finding.fact().status == FindingStatus::SelectedEligible
                && finding.fact().eligibility == ResourceEligibility::Eligible
        })
}

fn selected_eligible(fact: &e04::Finding<'_>) -> bool {
    fact.status == FindingStatus::SelectedEligible
        && fact.eligibility == ResourceEligibility::Eligible
}

fn count_uncovered_eligible_subjects(
    rule: &e06::RuleEvaluation<'_, '_>,
    evidence: &e05::Assessment,
) -> Result<u32, Error> {
    let skipped = rule
        .skips()
        .iter()
        .filter(|skip| skip.fact().eligibility == ResourceEligibility::Eligible)
        .count();
    let missing_opportunity_scopes = rule
        .findings()
        .iter()
        .map(|finding| finding.fact())
        .chain(rule.not_matched().iter().map(|finding| finding.fact()))
        .filter(|fact| {
            selected_eligible(fact) && !has_complete_opportunity_scope(evidence, fact.key)
        })
        .count();
    let count = skipped
        .checked_add(missing_opportunity_scopes)
        .ok_or(Error::DenominatorOverflow)?;
    u32::try_from(count).map_err(|_| Error::DenominatorOverflow)
}

fn count_covered_eligible_subjects(
    rule: &e06::RuleEvaluation<'_, '_>,
    evidence: &e05::Assessment,
) -> Result<u32, Error> {
    let findings = rule
        .findings()
        .iter()
        .filter(|finding| {
            selected_eligible(finding.fact())
                && has_complete_opportunity_scope(evidence, finding.fact().key)
        })
        .count();
    let non_matches = rule
        .not_matched()
        .iter()
        .filter(|finding| {
            selected_eligible(finding.fact())
                && has_complete_opportunity_scope(evidence, finding.fact().key)
        })
        .count();
    let count = findings
        .checked_add(non_matches)
        .ok_or(Error::DenominatorOverflow)?;
    u32::try_from(count).map_err(|_| Error::DenominatorOverflow)
}

fn count_evaluated_subjects(
    rule: &e06::RuleEvaluation<'_, '_>,
    status: FindingStatus,
    eligibility: ResourceEligibility,
) -> Result<u32, Error> {
    let findings = rule
        .findings()
        .iter()
        .filter(|finding| {
            finding.fact().status == status && finding.fact().eligibility == eligibility
        })
        .count();
    let non_matches = rule
        .not_matched()
        .iter()
        .filter(|finding| {
            finding.fact().status == status && finding.fact().eligibility == eligibility
        })
        .count();
    let count = findings
        .checked_add(non_matches)
        .ok_or(Error::DenominatorOverflow)?;
    u32::try_from(count).map_err(|_| Error::DenominatorOverflow)
}

fn rule_skip_explanations(
    rule: &e06::RuleEvaluation<'_, '_>,
) -> Result<Box<[RuleSkipExplanation]>, Error> {
    let mut explanations = Vec::new();
    explanations
        .try_reserve_exact(rule.skips().len())
        .map_err(|_| Error::Allocation)?;
    for skipped in rule
        .skips()
        .iter()
        .filter(|skip| skip.fact().eligibility == ResourceEligibility::Eligible)
    {
        let finding = skipped.fact();
        explanations.push(RuleSkipExplanation {
            resource: finding.key.clone(),
            source_scope: (*finding.source_scope).clone(),
            kind: match skipped.reason() {
                e06::RuleSkipReason::Held(_) => RuleSkipKind::Held,
                e06::RuleSkipReason::Suppressed(_) => RuleSkipKind::Suppressed,
                e06::RuleSkipReason::UnknownEvidence(_) => RuleSkipKind::UnknownEvidence,
            },
            source_evidence: joined_identity(
                "intake-scope/",
                [
                    finding.source_scope.account().as_str(),
                    finding.source_scope.region().as_str(),
                    finding.source_scope.service().as_str(),
                    finding.source_scope.operation().as_str(),
                ],
            )?,
        });
    }
    Ok(explanations.into_boxed_slice())
}

fn joined_identity(prefix: &str, segments: [&str; 4]) -> Result<String, Error> {
    let capacity = segments
        .iter()
        .try_fold(prefix.len(), |total, segment| {
            total.checked_add(segment.len())
        })
        .and_then(|total| total.checked_add(segments.len().saturating_sub(1)))
        .ok_or(Error::IdentityTooLarge)?;
    let mut identity = String::new();
    identity
        .try_reserve_exact(capacity)
        .map_err(|_| Error::Allocation)?;
    identity.push_str(prefix);
    for (index, segment) in segments.into_iter().enumerate() {
        if index != 0 {
            identity.push('/');
        }
        identity.push_str(segment);
    }
    Ok(identity)
}

fn has_opportunity_scope(evidence: &e05::Assessment, key: &ResourceKey) -> bool {
    evidence
        .scopes()
        .binary_search_by(|scope| scope.resource.cmp(key))
        .is_ok()
}

fn has_complete_opportunity_scope(evidence: &e05::Assessment, key: &ResourceKey) -> bool {
    evidence
        .scopes()
        .binary_search_by(|scope| scope.resource.cmp(key))
        .ok()
        .and_then(|index| evidence.scopes().get(index))
        .is_some_and(|scope| scope.outcome == ScopeOutcome::Complete)
}

fn missing_eligible_scopes(intake: &e04::IntakePlan<'_>, evidence: &e05::Assessment) -> usize {
    intake
        .findings()
        .iter()
        .filter(|finding| {
            finding.status == FindingStatus::SelectedEligible
                && finding.eligibility == ResourceEligibility::Eligible
                && !has_opportunity_scope(evidence, finding.key)
        })
        .count()
}

fn intake_scope_includes_eligible_subject(intake: &e04::IntakePlan<'_>, scope: &ScopeKey) -> bool {
    intake.findings().iter().any(|finding| {
        finding.eligibility == ResourceEligibility::Eligible && finding.source_scope == scope
    })
}

fn intake_finding_is_eligible(intake: &e04::IntakePlan<'_>, resource: &ResourceKey) -> bool {
    intake
        .findings()
        .binary_search_by(|finding| finding.key.cmp(resource))
        .ok()
        .and_then(|index| intake.findings().get(index))
        .is_some_and(|finding| finding.eligibility == ResourceEligibility::Eligible)
}

fn eligible_unknown_opportunity_scopes(
    intake: &e04::IntakePlan<'_>,
    evidence: &e05::Assessment,
) -> usize {
    evidence
        .unknown_scopes()
        .iter()
        .filter(|scope| intake_finding_is_eligible(intake, &scope.resource))
        .count()
}

fn resource_identity(finding_key: &ResourceKey) -> Result<String, Error> {
    joined_identity(
        "",
        [
            finding_key.account.as_str(),
            finding_key.region.as_str(),
            finding_key.kind.as_str(),
            finding_key.id.as_str(),
        ],
    )
}

fn scope_identity(scope: &ScopeKey) -> Result<String, Error> {
    joined_identity(
        "",
        [
            scope.account().as_str(),
            scope.region().as_str(),
            scope.service().as_str(),
            scope.operation().as_str(),
        ],
    )
}

fn scope_identity_with_prefix(prefix: &str, scope: &ScopeKey) -> Result<String, Error> {
    joined_identity(
        prefix,
        [
            scope.account().as_str(),
            scope.region().as_str(),
            scope.service().as_str(),
            scope.operation().as_str(),
        ],
    )
}

fn single_source(source: String) -> Result<Box<[String]>, Error> {
    let mut sources = Vec::new();
    sources
        .try_reserve_exact(1)
        .map_err(|_| Error::Allocation)?;
    sources.push(source);
    Ok(sources.into_boxed_slice())
}

fn unobserved_resource_explanations(
    rule: &e06::RuleEvaluation<'_, '_>,
    evidence: &e05::Assessment,
    explanations: &mut Vec<UnknownScopeExplanation>,
) -> Result<(), Error> {
    for finding in rule
        .findings()
        .iter()
        .map(|finding| finding.fact())
        .chain(rule.not_matched().iter().map(|finding| finding.fact()))
        .filter(|finding| {
            selected_eligible(finding) && !has_opportunity_scope(evidence, finding.key)
        })
    {
        explanations.push(UnknownScopeExplanation {
            resource: Some(finding.key.clone()),
            scope_identity: resource_identity(finding.key)?,
            status: Some(ScopeStatus::Missing),
            outcome: Some(ScopeOutcome::Unobserved),
            source_evidence: Box::new([]),
        });
    }
    Ok(())
}

fn incomplete_intake_scope_explanations(
    intake: &e04::IntakePlan<'_>,
    explanations: &mut Vec<UnknownScopeExplanation>,
) -> Result<(), Error> {
    for scope in intake.scopes().iter().filter(|scope| {
        scope.status != ScopeStatus::Complete
            && intake_scope_includes_eligible_subject(intake, scope.scope)
    }) {
        explanations.push(UnknownScopeExplanation {
            resource: None,
            scope_identity: scope_identity(scope.scope)?,
            status: Some(scope.status),
            outcome: match scope.status {
                ScopeStatus::Unknown(outcome) => Some(outcome),
                _ => None,
            },
            source_evidence: single_source(scope_identity_with_prefix(
                "intake-scope/",
                scope.scope,
            )?)?,
        });
    }
    Ok(())
}

fn unknown_opportunity_scope_explanations(
    intake: &e04::IntakePlan<'_>,
    evidence: &e05::Assessment,
    explanations: &mut Vec<UnknownScopeExplanation>,
) -> Result<(), Error> {
    for scope in evidence
        .unknown_scopes()
        .iter()
        .filter(|scope| intake_finding_is_eligible(intake, &scope.resource))
    {
        explanations.push(UnknownScopeExplanation {
            resource: Some(scope.resource.clone()),
            scope_identity: resource_identity(&scope.resource)?,
            status: None,
            outcome: Some(scope.outcome),
            source_evidence: scope.source_evidence.clone(),
        });
    }
    Ok(())
}

fn explanation_capacity(
    intake: &e04::IntakePlan<'_>,
    evidence: &e05::Assessment,
) -> Result<usize, Error> {
    let missing_scopes = missing_eligible_scopes(intake, evidence);
    let incomplete_intake_scopes = intake
        .scopes()
        .iter()
        .filter(|scope| {
            scope.status != ScopeStatus::Complete
                && intake_scope_includes_eligible_subject(intake, scope.scope)
        })
        .count();
    let bound = incomplete_intake_scopes
        .checked_add(eligible_unknown_opportunity_scopes(intake, evidence))
        .and_then(|total| total.checked_add(missing_scopes))
        .filter(|total| *total <= MAX_SCOPE_EXPLANATIONS)
        .ok_or(Error::TooManyScopeExplanations)?;
    Ok(bound)
}

fn unknown_scope_explanations(
    intake: &e04::IntakePlan<'_>,
    rule: &e06::RuleEvaluation<'_, '_>,
    evidence: &e05::Assessment,
) -> Result<Box<[UnknownScopeExplanation]>, Error> {
    let bound = explanation_capacity(intake, evidence)?;
    let mut explanations = Vec::new();
    explanations
        .try_reserve_exact(bound)
        .map_err(|_| Error::Allocation)?;
    unobserved_resource_explanations(rule, evidence, &mut explanations)?;
    incomplete_intake_scope_explanations(intake, &mut explanations)?;
    unknown_opportunity_scope_explanations(intake, evidence, &mut explanations)?;
    Ok(explanations.into_boxed_slice())
}
