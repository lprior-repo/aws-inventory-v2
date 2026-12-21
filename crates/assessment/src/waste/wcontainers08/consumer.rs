use super::{
    CheckId, Classification, NotAssessedReason, PolicyDefinition, PreviewEvidence, classify,
    project,
};
pub use super::{Outcome, UnknownReason, UnpricedReason};
use std::fmt;

pub const MAX_OBSERVATIONS: usize = 256;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct MonthlyQuoteClaim<'a> {
    pub amount: i128,
    pub currency: &'a str,
    pub unit: &'a str,
    pub subject: &'a str,
    pub scope: &'a str,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Observation<'a> {
    pub check_id: CheckId,
    pub subject: &'a str,
    pub dependency_scope: Option<&'a str>,
    pub evidence: PreviewEvidence,
    pub monthly_quote: Option<MonthlyQuoteClaim<'a>>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Item<'a> {
    pub check_id: CheckId,
    pub subject: &'a str,
    pub dependency_scope: Option<&'a str>,
    pub evidence: PreviewEvidence,
    pub outcome: Outcome,
    pub remediation: Option<&'static str>,
}

impl Item<'_> {
    pub fn check_key(&self) -> &'static str {
        self.check_id.as_str()
    }
}

#[derive(Debug, PartialEq, Eq)]
pub struct Publication<'a> {
    items: Vec<Item<'a>>,
}

impl<'a> Publication<'a> {
    pub fn items(&self) -> &[Item<'a>] {
        &self.items
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PublishError<'a> {
    TooManyObservations { actual: usize },
    EmptySubject,
    ConflictingEvidence { check_id: CheckId, subject: &'a str },
    AllocationFailed,
}

impl fmt::Display for PublishError<'_> {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            PublishError::TooManyObservations { actual } => write!(
                formatter,
                "observation count {actual} exceeds limit {MAX_OBSERVATIONS}"
            ),
            PublishError::EmptySubject => formatter.write_str("subject must not be empty"),
            PublishError::ConflictingEvidence { check_id, subject } => write!(
                formatter,
                "conflicting evidence for {} and subject {subject}",
                check_id.as_str()
            ),
            PublishError::AllocationFailed => {
                formatter.write_str("publication buffer allocation failed")
            }
        }
    }
}

impl std::error::Error for PublishError<'_> {}

pub const fn policy_for(check_id: CheckId) -> PolicyDefinition {
    match check_id {
        CheckId::ExpiredPreviewEnvironment => PolicyDefinition::CONTAINERS_EXPIRED_PREVIEW,
    }
}

pub fn publish<'a>(observations: &[Observation<'a>]) -> Result<Publication<'a>, PublishError<'a>> {
    if observations.len() > MAX_OBSERVATIONS {
        return Err(PublishError::TooManyObservations {
            actual: observations.len(),
        });
    }
    let mut items = Vec::new();
    items
        .try_reserve(observations.len())
        .map_err(|_| PublishError::AllocationFailed)?;
    for (index, observation) in observations.iter().enumerate() {
        if observation.subject.is_empty() {
            return Err(PublishError::EmptySubject);
        }
        if duplicate_or_conflict(observations, index, observation)? {
            continue;
        }
        if let Some(item) = project(observation) {
            items.push(item);
        }
    }
    Ok(Publication { items })
}

fn duplicate_or_conflict<'a>(
    observations: &[Observation<'a>],
    index: usize,
    current: &Observation<'a>,
) -> Result<bool, PublishError<'a>> {
    let prior = observations.iter().take(index).find(|candidate| {
        candidate.subject == current.subject
            && candidate.dependency_scope == current.dependency_scope
            && candidate.check_id == current.check_id
    });
    match prior {
        None => Ok(false),
        Some(prior) if prior == current => Ok(true),
        Some(_) => Err(PublishError::ConflictingEvidence {
            check_id: current.check_id,
            subject: current.subject,
        }),
    }
}

fn project<'a>(observation: &Observation<'a>) -> Option<Item<'a>> {
    let policy = policy_for(observation.check_id);
    let classification = classify(observation.evidence, policy.threshold_ms);
    if classification == Classification::NotEligible {
        return None;
    }
    let scope_missing = observation
        .dependency_scope
        .is_none_or(|scope| scope.is_empty());
    let quote_error = observation.monthly_quote.and_then(|claim| {
        if claim.amount < 0 {
            Some(UnknownReason::InvalidQuoteAmount)
        } else if claim.currency != "USD" {
            Some(UnknownReason::WrongQuoteCurrency)
        } else if claim.unit != "USD/month" {
            Some(UnknownReason::WrongQuoteUnit)
        } else if claim.subject != observation.subject {
            Some(UnknownReason::WrongQuoteSubject)
        } else if Some(claim.scope) != observation.dependency_scope {
            Some(UnknownReason::WrongQuoteScope)
        } else {
            None
        }
    });
    let Some(outcome) = super::project_consumer(classification, scope_missing, quote_error) else {
        return None;
    };
    let remediation = None;
    Some(Item {
        check_id: observation.check_id,
        subject: observation.subject,
        dependency_scope: observation.dependency_scope,
        evidence: observation.evidence,
        outcome,
        remediation,
    })
}
