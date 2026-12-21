//! Public, pure consumer boundary for the expired-preview policy.
//!
//! [`publish`] classifies caller-supplied [`PreviewEvidence`], deduplicates
//! identical observations by `(check ID, dependency scope, subject)`, and returns
//! one complete publication or an error. Since this boundary has no verified finding/resource
//! binding, it withholds all actionable remediation. It never retains a prior
//! successful result; conflicting observations reject the whole batch.

use super::{
    CheckId, Classification, NotAssessedReason, PolicyDefinition, PreviewEvidence, classify,
};
use std::fmt;

/// Maximum number of observations accepted by one atomic publication.
pub const MAX_OBSERVATIONS: usize = 256;

/// Untrusted pricing metadata supplied by a caller. These claims are checked
/// for currency, units, and resource/scope consistency, but are not a resolved
/// AWS quote and therefore can never authorize a savings amount.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct MonthlyQuoteClaim<'a> {
    /// Caller-reported monthly amount; never published as savings.
    pub amount: i128,
    /// Claimed ISO currency code.
    pub currency: &'a str,
    /// Claimed quote unit.
    pub unit: &'a str,
    /// Resource identity the caller associates with the claim.
    pub subject: &'a str,
    /// Dependency scope the caller associates with the claim.
    pub scope: &'a str,
}

/// One deployed Containers observation at the public waste boundary.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Observation<'a> {
    /// Stable policy ID under which this observation is assessed.
    pub check_id: CheckId,
    /// Stable identity of the deployed preview environment.
    pub subject: &'a str,
    /// Proven dependency scope; absent or empty scope makes the result unknown.
    pub dependency_scope: Option<&'a str>,
    /// Observed lifecycle, interval, and cost evidence.
    pub evidence: PreviewEvidence,
    /// Optional untrusted quote metadata, never an authority to price.
    pub monthly_quote: Option<MonthlyQuoteClaim<'a>>,
}

/// Why an expired environment has no joined price.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum UnpricedReason {
    /// No proven monthly cost was supplied by the pricing evidence.
    MissingProvenMonthlyCost,
    /// No AWS quote is bound to this exact resource and dependency scope.
    NoResourceBoundMonthlyQuote,
}

/// Why the affected subject and ID could not be assessed.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum UnknownReason {
    /// The required dependency scope was not observed.
    MissingDependencyScope,
    /// Caller quote metadata contains a negative amount.
    InvalidQuoteAmount,
    /// Caller quote metadata does not use USD.
    WrongQuoteCurrency,
    /// Caller quote metadata is not expressed per month.
    WrongQuoteUnit,
    /// Caller quote metadata names another resource.
    WrongQuoteSubject,
    /// Caller quote metadata names another dependency scope.
    WrongQuoteScope,
    /// The policy evidence was absent or invalid.
    Evidence(NotAssessedReason),
}

/// Observable outcome projected from the shared policy classifier.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Outcome {
    /// The proven monthly component in USD cents; never an inferred price.
    Priced {
        /// Proven monthly savings component in USD cents.
        monthly_savings_usd_cents: i128,
    },
    /// The environment matched, but its price is explicitly unavailable.
    Unpriced(UnpricedReason),
    /// Evidence is insufficient; this is not a zero savings claim.
    NotAssessed(UnknownReason),
    /// Protection or retention excludes the subject from cleanup guidance.
    Excluded,
    /// The observation is inside the grace threshold.
    BelowThreshold {
        /// Proven elapsed observation interval in milliseconds.
        expired_ms: i128,
    },
}

/// One published result for exactly one scoped subject and stable policy ID.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Item<'a> {
    /// The only policy ID that produced this result.
    pub check_id: CheckId,
    /// Deployed Containers subject identity.
    pub subject: &'a str,
    /// Proven dependency scope associated with this subject, if observed.
    pub dependency_scope: Option<&'a str>,
    /// Source evidence used for this result.
    pub evidence: PreviewEvidence,
    /// Priced component, explicit unpriced reason, or non-priced outcome.
    pub outcome: Outcome,
    /// Cleanup remediation, withheld until verified resource evidence is bound.
    pub remediation: Option<&'static str>,
}

impl Item<'_> {
    /// Stable external registration key for this item's only policy ID.
    pub fn check_key(&self) -> &'static str {
        self.check_id.as_str()
    }
}

/// A complete atomic result returned to the caller.
#[derive(Debug, PartialEq, Eq)]
pub struct Publication<'a> {
    items: Vec<Item<'a>>,
}

impl<'a> Publication<'a> {
    /// Published items, with at most one per `(check ID, dependency scope, subject)` tuple.
    pub fn items(&self) -> &[Item<'a>] {
        &self.items
    }
}

/// Why an atomic publication was rejected in full.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PublishError<'a> {
    /// The input exceeds the fixed publication bound.
    TooManyObservations {
        /// Number of supplied observations.
        actual: usize,
    },
    /// A subject identity is required for aggregation.
    EmptySubject,
    /// Different evidence was supplied for one scoped subject and policy ID.
    ConflictingEvidence {
        /// Policy ID with conflicting observations.
        check_id: CheckId,
        /// Subject with conflicting observations.
        subject: &'a str,
    },
    /// The bounded result buffer could not be allocated.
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

/// Return the table-driven policy row for a stable check ID.
pub const fn policy_for(check_id: CheckId) -> PolicyDefinition {
    match check_id {
        CheckId::ExpiredPreviewEnvironment => PolicyDefinition::CONTAINERS_EXPIRED_PREVIEW,
    }
}

/// Assess and atomically publish a bounded batch of caller-supplied Containers
/// observations. This API has no verified finding/resource binding, so every
/// published item withholds actionable remediation. Identical duplicates of one
/// scoped subject collapse to one item; conflicts or invalid subjects reject the batch.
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
    let outcome = if scope_missing {
        Outcome::NotAssessed(UnknownReason::MissingDependencyScope)
    } else if let Some(reason) = quote_error {
        Outcome::NotAssessed(reason)
    } else {
        match classification {
            Classification::Priced { .. } => {
                Outcome::Unpriced(UnpricedReason::NoResourceBoundMonthlyQuote)
            }
            Classification::ExpiredUnpriced => {
                Outcome::Unpriced(UnpricedReason::MissingProvenMonthlyCost)
            }
            Classification::NotAssessed(reason) => {
                Outcome::NotAssessed(UnknownReason::Evidence(reason))
            }
            Classification::Excluded => Outcome::Excluded,
            Classification::BelowThreshold { expired_ms } => Outcome::BelowThreshold { expired_ms },
            Classification::NotEligible => return None,
        }
    };
    // Caller-supplied observations, subject IDs, scopes, and quote claims are
    // not bound to a verified finding/resource; never expose a deletion action.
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
