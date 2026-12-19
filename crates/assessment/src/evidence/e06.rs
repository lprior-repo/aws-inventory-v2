use super::e04::{Finding as IntakeFinding, FindingReason, IntakePlan, ResourceEligibility};
use inventory_core::inventory::ResourceKey;
use thiserror::Error;

mod decision;

pub use crate::evidence_types::RuleCheck;

pub const MAX_RULES: usize = 64;
pub const MAX_EVALUATIONS: usize = 1_000_000;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct RuleDefinition<'a> {
    id: &'a str,
    version: &'a str,
    check: RuleCheck,
}

impl<'a> RuleDefinition<'a> {
    pub fn new(id: &'a str, version: &'a str, check: RuleCheck) -> Result<Self, RegistryError> {
        validate_identifier(id, super::fact::MAX_RULE_ID_BYTES)
            .map_err(|_| RegistryError::InvalidRuleId)?;
        validate_identifier(version, super::fact::MAX_RULE_VERSION_BYTES)
            .map_err(|_| RegistryError::InvalidRuleVersion)?;
        Ok(Self { id, version, check })
    }

    pub fn id(&self) -> &str {
        self.id
    }

    pub fn version(&self) -> &str {
        self.version
    }

    pub fn check(&self) -> RuleCheck {
        self.check
    }
}

#[derive(Debug)]
pub struct RuleRegistry<'r, 'text> {
    rules: Vec<&'r RuleDefinition<'text>>,
}

impl<'r, 'text> RuleRegistry<'r, 'text> {
    pub fn new(definitions: &'r [RuleDefinition<'text>]) -> Result<Self, RegistryError> {
        if definitions.len() > MAX_RULES {
            return Err(RegistryError::TooManyRules {
                maximum: MAX_RULES,
            });
        }
        let mut rules: Vec<&'r RuleDefinition<'text>> = Vec::new();
        rules
            .try_reserve_exact(definitions.len())
            .map_err(|_| RegistryError::Allocation)?;
        rules.extend(definitions.iter());
        rules.sort_unstable_by(|left, right| left.id.cmp(right.id));
        if rules
            .iter()
            .zip(rules.iter().skip(1))
            .any(|(left, right)| left.id == right.id)
        {
            return Err(RegistryError::DuplicateRuleId);
        }
        Ok(Self { rules })
    }

    pub fn definitions(&self) -> impl ExactSizeIterator<Item = &RuleDefinition<'text>> {
        self.rules.iter().copied()
    }

    pub fn rule(&self, id: &str) -> Option<&RuleDefinition<'text>> {
        self.rules
            .binary_search_by(|definition| definition.id.cmp(id))
            .ok()
            .and_then(|index| self.rules.get(index).copied())
    }

    pub fn select(&self, ids: &[&str]) -> Result<RuleSelection<'r, 'text>, SelectionError> {
        if ids.len() > MAX_RULES {
            return Err(SelectionError::TooManySelected { maximum: MAX_RULES });
        }
        let has_duplicate = ids
            .iter()
            .enumerate()
            .any(|(index, id)| ids.iter().take(index).any(|earlier| earlier == id));
        if has_duplicate {
            return Err(SelectionError::DuplicateSelectionId);
        }
        let mut selected = Vec::new();
        selected
            .try_reserve_exact(ids.len())
            .map_err(|_| SelectionError::Allocation)?;
        for id in ids {
            let index = self
                .rules
                .binary_search_by(|definition| definition.id.cmp(id))
                .map_err(|_| SelectionError::UnknownRuleId)?;
            let definition = self.rules.get(index).ok_or(SelectionError::UnknownRuleId)?;
            selected.push(*definition);
        }
        selected.sort_unstable_by(|left, right| left.id.cmp(right.id));
        Ok(RuleSelection { rules: selected })
    }

    pub fn len(&self) -> usize {
        self.rules.len()
    }

    pub fn is_empty(&self) -> bool {
        self.rules.is_empty()
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RuleSkipReason<'a> {
    Held(FindingReason<'a>),
    Suppressed(FindingReason<'a>),
    UnknownEvidence(FindingReason<'a>),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct RuleFinding<'p, 'data> {
    rule_id: &'p str,
    rule_version: &'p str,
    check: RuleCheck,
    fact: &'p IntakeFinding<'data>,
}

impl<'p, 'data> RuleFinding<'p, 'data> {
    pub fn rule_id(&self) -> &str {
        self.rule_id
    }

    pub fn rule_version(&self) -> &str {
        self.rule_version
    }

    pub fn check(&self) -> RuleCheck {
        self.check
    }

    pub fn fact(&self) -> &IntakeFinding<'data> {
        self.fact
    }

    pub fn shares_fact_with(&self, other: &Self) -> bool {
        std::ptr::eq(self.fact, other.fact)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct RuleNonMatch<'p, 'data> {
    rule_id: &'p str,
    rule_version: &'p str,
    check: RuleCheck,
    fact: &'p IntakeFinding<'data>,
}

impl<'p, 'data> RuleNonMatch<'p, 'data> {
    pub fn rule_id(&self) -> &str {
        self.rule_id
    }

    pub fn rule_version(&self) -> &str {
        self.rule_version
    }

    pub fn check(&self) -> RuleCheck {
        self.check
    }

    pub fn fact(&self) -> &IntakeFinding<'data> {
        self.fact
    }

    pub fn subject_key(&self) -> &ResourceKey {
        self.fact.key
    }

    pub fn eligibility(&self) -> ResourceEligibility {
        self.fact.eligibility
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct RuleSkip<'p, 'data> {
    fact: &'p IntakeFinding<'data>,
    reason: RuleSkipReason<'data>,
}

impl<'p, 'data> RuleSkip<'p, 'data> {
    pub fn fact(&self) -> &IntakeFinding<'data> {
        self.fact
    }

    pub fn reason(&self) -> RuleSkipReason<'data> {
        self.reason
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct RuleCoverage {
    facts: usize,
    findings: usize,
    skipped: usize,
    not_matched: usize,
    evaluated: usize,
}

impl RuleCoverage {
    pub fn facts(&self) -> usize {
        self.facts
    }

    pub fn findings(&self) -> usize {
        self.findings
    }

    pub fn skipped(&self) -> usize {
        self.skipped
    }

    pub fn not_matched(&self) -> usize {
        self.not_matched
    }

    pub fn evaluated(&self) -> usize {
        self.evaluated
    }
}

#[derive(Debug)]
pub struct RuleEvaluation<'p, 'data> {
    rule_id: &'p str,
    rule_version: &'p str,
    check: RuleCheck,
    coverage: RuleCoverage,
    findings: Vec<RuleFinding<'p, 'data>>,
    non_matches: Vec<RuleNonMatch<'p, 'data>>,
    skips: Vec<RuleSkip<'p, 'data>>,
}

impl<'p, 'data> RuleEvaluation<'p, 'data> {
    pub fn rule_id(&self) -> &str {
        self.rule_id
    }

    pub fn rule_version(&self) -> &str {
        self.rule_version
    }

    pub fn check(&self) -> RuleCheck {
        self.check
    }

    pub fn coverage(&self) -> RuleCoverage {
        self.coverage
    }

    pub fn findings(&self) -> &[RuleFinding<'p, 'data>] {
        &self.findings
    }

    pub fn not_matched(&self) -> &[RuleNonMatch<'p, 'data>] {
        &self.non_matches
    }

    pub fn skips(&self) -> &[RuleSkip<'p, 'data>] {
        &self.skips
    }
}

#[derive(Debug)]
pub struct Evaluation<'p, 'data> {
    facts: usize,
    rules: Vec<RuleEvaluation<'p, 'data>>,
}

impl<'p, 'data> Evaluation<'p, 'data> {
    pub fn facts(&self) -> usize {
        self.facts
    }

    pub fn rules(&self) -> &[RuleEvaluation<'p, 'data>] {
        &self.rules
    }

    pub fn rule(&self, id: &str) -> Option<&RuleEvaluation<'p, 'data>> {
        self.rules
            .binary_search_by(|result| result.rule_id.cmp(id))
            .ok()
            .and_then(|index| self.rules.get(index))
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Error)]
pub enum SelectionError {
    #[error("selection contains a duplicate rule identifier")]
    DuplicateSelectionId,
    #[error("selection contains an unknown rule identifier")]
    UnknownRuleId,
    #[error("selection exceeds its supported size of {maximum}")]
    TooManySelected { maximum: usize },
    #[error("selection allocation failed")]
    Allocation,
    #[error(transparent)]
    Evaluation(#[from] RegistryError),
}

#[derive(Debug)]
pub struct RuleSelection<'r, 'text> {
    rules: Vec<&'r RuleDefinition<'text>>,
}

impl<'r, 'text> RuleSelection<'r, 'text> {
    pub fn len(&self) -> usize {
        self.rules.len()
    }

    pub fn is_empty(&self) -> bool {
        self.rules.is_empty()
    }

    pub fn rule_ids(&self) -> impl ExactSizeIterator<Item = &str> {
        self.rules.iter().map(|definition| definition.id)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Error)]
pub enum RegistryError {
    #[error("rule identifier is empty, padded, or over its supported byte limit")]
    InvalidRuleId,
    #[error("rule version is empty, padded, or over its supported byte limit")]
    InvalidRuleVersion,
    #[error("rule registry contains duplicate identifiers")]
    DuplicateRuleId,
    #[error("rule registry exceeds its supported size of {maximum}")]
    TooManyRules { maximum: usize },
    #[error("rule evaluation would exceed its work limit")]
    EvaluationLimit,
    #[error("rule evaluation allocation failed")]
    Allocation,
}

fn validate_identifier(value: &str, maximum: usize) -> Result<(), ()> {
    if value.is_empty()
        || value.trim() != value
        || value.len() > maximum
        || value.bytes().any(|byte| byte.is_ascii_control())
    {
        return Err(());
    }
    Ok(())
}

pub fn evaluate<'p, 'data>(
    registry: &'p RuleRegistry<'_, '_>,
    intake: &'p IntakePlan<'data>,
) -> Result<Evaluation<'p, 'data>, RegistryError> {
    evaluate_rules(&registry.rules, intake)
}

pub fn evaluate_selected<'p, 'r, 'text, 'data>(
    selection: &'p RuleSelection<'r, 'text>,
    intake: &'p IntakePlan<'data>,
) -> Result<Evaluation<'p, 'data>, SelectionError> {
    evaluate_rules(&selection.rules, intake).map_err(SelectionError::Evaluation)
}

fn evaluate_rules<'p, 'text, 'data>(
    rules: &'p [&'p RuleDefinition<'text>],
    intake: &'p IntakePlan<'data>,
) -> Result<Evaluation<'p, 'data>, RegistryError> {
    let facts = intake.findings();
    let work = rules
        .len()
        .checked_mul(facts.len())
        .ok_or(RegistryError::EvaluationLimit)?;
    if work > MAX_EVALUATIONS {
        return Err(RegistryError::EvaluationLimit);
    }
    let mut results = Vec::new();
    results
        .try_reserve_exact(rules.len())
        .map_err(|_| RegistryError::Allocation)?;
    for definition in rules {
        results.push(evaluate_rule(definition, facts)?);
    }
    Ok(Evaluation {
        facts: facts.len(),
        rules: results,
    })
}

fn evaluate_rule<'p, 'data>(
    definition: &'p RuleDefinition<'_>,
    facts: &'p [IntakeFinding<'data>],
) -> Result<RuleEvaluation<'p, 'data>, RegistryError> {
    let mut result = RuleEvaluation {
        rule_id: definition.id,
        rule_version: definition.version,
        check: definition.check,
        coverage: RuleCoverage {
            facts: facts.len(),
            ..RuleCoverage::default()
        },
        findings: Vec::new(),
        non_matches: Vec::new(),
        skips: Vec::new(),
    };
    for fact in facts {
        let classified = decision::classify_fact(
            fact,
            decision::CheckInput {
                check: definition.check,
                eligibility: fact.eligibility,
                status: fact.status,
            },
            decision::SkipReasons {
                held: RuleSkipReason::Held(fact.reason),
                suppressed: RuleSkipReason::Suppressed(fact.reason),
                unknown: RuleSkipReason::UnknownEvidence(fact.reason),
            },
        );
        match classified.disposition {
            decision::FactDisposition::Finding => {
                result
                    .findings
                    .try_reserve(1)
                    .map_err(|_| RegistryError::Allocation)?;
                result.findings.push(RuleFinding {
                    rule_id: definition.id,
                    rule_version: definition.version,
                    check: definition.check,
                    fact: classified.fact,
                });
                result.coverage.findings = result
                    .coverage
                    .findings
                    .checked_add(1)
                    .ok_or(RegistryError::EvaluationLimit)?;
                result.coverage.evaluated = result
                    .coverage
                    .evaluated
                    .checked_add(1)
                    .ok_or(RegistryError::EvaluationLimit)?;
            }
            decision::FactDisposition::HeldSkip(reason)
            | decision::FactDisposition::SuppressedSkip(reason)
            | decision::FactDisposition::UnknownSkip(reason) => {
                result
                    .skips
                    .try_reserve(1)
                    .map_err(|_| RegistryError::Allocation)?;
                result.skips.push(RuleSkip {
                    fact: classified.fact,
                    reason,
                });
                result.coverage.skipped = result
                    .coverage
                    .skipped
                    .checked_add(1)
                    .ok_or(RegistryError::EvaluationLimit)?;
            }
            decision::FactDisposition::NotMatched => {
                result
                    .non_matches
                    .try_reserve(1)
                    .map_err(|_| RegistryError::Allocation)?;
                result.non_matches.push(RuleNonMatch {
                    rule_id: definition.id,
                    rule_version: definition.version,
                    check: definition.check,
                    fact: classified.fact,
                });
                result.coverage.not_matched = result
                    .coverage
                    .not_matched
                    .checked_add(1)
                    .ok_or(RegistryError::EvaluationLimit)?;
                result.coverage.evaluated = result
                    .coverage
                    .evaluated
                    .checked_add(1)
                    .ok_or(RegistryError::EvaluationLimit)?;
            }
        }
    }
    Ok(result)
}


#[cfg(kani)]
mod proofs {
    use super::{RegistryError, RuleCheck, RuleDefinition, RuleRegistry};

    #[kani::proof]
    fn adjacent_duplicate_ids_rejected_before_registry_publication() {
        let first = RuleDefinition::new("a.rule", "1", RuleCheck::AnySelected);
        let duplicate = RuleDefinition::new("a.rule", "2", RuleCheck::AnySelected);
        let other = RuleDefinition::new("z.rule", "1", RuleCheck::AnySelected);
        let (Ok(first), Ok(duplicate), Ok(other)) = (first, duplicate, other) else {
            return;
        };
        let definitions = [other, first, duplicate];
        let result = RuleRegistry::new(&definitions);
        assert_eq!(result.err(), Some(RegistryError::DuplicateRuleId));
        assert_eq!(definitions.len(), 3);
    }

    #[kani::proof]
    fn unselected_statuses_never_match_any_rule_check() {
        let check: u8 = kani::any();
        let eligibility: u8 = kani::any();
        let expected_eligibility: u8 = kani::any();
        let status: u8 = kani::any();
        let matched = super::decision::check_matches(
            check,
            eligibility,
            expected_eligibility,
            status,
        );
        assert(!matched || super::decision::selected(status));
        kani::cover!(status == super::decision::HELD, "held status covered");
        kani::cover!(status == super::decision::SUPPRESSED, "suppressed status covered");
        kani::cover!(status == super::decision::UNKNOWN, "unknown status covered");
    }

    #[kani::proof]
    fn selected_default_requires_default_eligibility_and_status() {
        let eligibility: u8 = kani::any();
        let status: u8 = kani::any();
        let matched = super::decision::check_matches(
            super::decision::CHECK_SELECTED_DEFAULT,
            eligibility,
            super::decision::ELIGIBLE,
            status,
        );
        assert_eq!(
            matched,
            eligibility == super::decision::DEFAULT_RESOURCE
                && status == super::decision::SELECTED_DEFAULT,
        );
        kani::cover!(matched, "selected default state matched");
        kani::cover!(
            eligibility == super::decision::ELIGIBLE
                && status == super::decision::SELECTED_DEFAULT,
            "eligible status does not match default check",
        );
    }
    #[kani::proof]
    fn invalid_empty_and_oversized_identifiers_are_rejected() {
        let empty_id = RuleDefinition::new("", "1", RuleCheck::AnySelected);
        let empty_version = RuleDefinition::new("valid", "", RuleCheck::AnySelected);
        let id = RuleDefinition::new("a", "1", RuleCheck::AnySelected);
        let version = RuleDefinition::new("a", "v", RuleCheck::AnySelected);
        let oversized = [b'r'; crate::evidence::fact::MAX_RULE_ID_BYTES + 1];
        let long_id = std::str::from_utf8(&oversized)
            .map_err(|_| RegistryError::InvalidRuleId)
            .and_then(|id| RuleDefinition::new(id, "1", RuleCheck::AnySelected));
        assert_eq!(empty_id.err(), Some(RegistryError::InvalidRuleId));
        assert_eq!(empty_version.err(), Some(RegistryError::InvalidRuleVersion));
        assert_eq!(id.map(|definition| definition.id()), Ok("a"));
        assert_eq!(version.map(|definition| definition.version()), Ok("v"));
        assert_eq!(long_id.err(), Some(RegistryError::InvalidRuleId));
    }
}

