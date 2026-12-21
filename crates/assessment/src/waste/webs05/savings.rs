//! Production-bound projection of [`crate::waste::webs05::Outcome`]s into the
//! existing savings report boundary
//! ([`crate::report::csv::savings`]).
//!
//! Fail-closed: only a proven priced match yields a recommendation.
//! Unpriced matches, exclusions and unknown outcomes yield `Ok(None)` —
//! never a zero, a fabricated amount, or a recommendation without proven
//! price. The monthly micros the classifier computed are rendered as exact
//! six-fractional-digit USD text (quotient dollars + remainder zero-padded
//! to six digits); a non-positive amount is rejected rather than rounded.
//! A priced outcome is published only when its micros equal the finding's
//! own recorded `AmountBasis` gross micros — an overtly mispriced outcome is
//! rejected, never published.

use crate::evidence::fact::AmountBasis;
use crate::evidence::view::{AssessmentView, FindingView, SectionView};
use crate::report::csv::savings::{
    BillingPeriod, CurrencyCode, SavingsInputError, SavingsProjectionError,
    SavingsRecommendationInput, encode_savings_csv,
};
use crate::report::redaction::ShareSafeReport;
use crate::waste::webs05::{CheckId, Component, Evidence, Outcome, RULES, classify, rule};

/// Why a classifier outcome could not be projected into the savings boundary.
#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
pub enum ProjectionError {
    /// The priced micros cannot be rendered exactly as bounded decimal text.
    #[error("priced amount cannot be represented exactly")]
    AmountNotRepresentable,
    /// The currency code was rejected by the savings input validation.
    #[error("invalid savings currency")]
    InvalidCurrency,
    /// USD micros cannot be published under a different currency label.
    #[error("currency does not match the assessment's USD price basis")]
    CurrencyMismatch,
    /// A monthly GiB rate cannot be published under another billing period.
    #[error("billing period does not match the monthly GiB rate")]
    BillingPeriodMismatch,
    /// Assessment projection exceeded its bounded row capacity.
    #[error("assessment projection exceeds the supported row limit")]
    AssessmentLimit,
    /// The finding's recorded `AmountBasis` micros differ from the outcome's
    /// priced monthly micros, the finding records no positive price, or the
    /// caller's amount text differs from the exact classifier rendering. The
    /// recorded basis is authoritative; a price detached from provenance is
    /// never published.
    #[error("priced amount does not match the finding's recorded basis")]
    AmountMismatch,
    /// The finding carries a different rule ID, version, subject or period
    /// than the identity the projection was asked to bind. A sibling rule's
    /// price must never leak to another check.
    #[error("finding identity is not bound to this check")]
    IdentityNotBound,
}

/// One deployed EBS observation submitted to the pure consumer boundary.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Observation<'a> {
    pub subject_key: &'a [u8],
    pub check: CheckId,
    pub evidence: Evidence,
}

/// The stable identity, source evidence and decision for one subject and ID.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Assessment<'a> {
    pub subject_key: &'a [u8],
    pub check: CheckId,
    pub evidence: Evidence,
    pub outcome: Outcome,
}

impl Assessment<'_> {
    pub const fn rule_id(&self) -> &'static str {
        self.check.as_str()
    }

    /// Cleanup guidance exists only for a match; exclusions and unknowns have
    /// no remediation, and unpriced matches still have no billing component.
    pub fn remediation(&self) -> Option<&'static str> {
        match self.outcome {
            Outcome::Match { .. } => Some(rule(self.check).remediation),
            Outcome::NoMatch(_) | Outcome::NotAssessed(_) => None,
        }
    }
}

/// Why a batch of observations could not be assessed without ambiguity.
#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
pub enum AssessmentError {
    #[error("conflicting evidence for the same subject and check")]
    ConflictingEvidence,
    #[error("assessment observation count exceeds the supported row limit")]
    TooManyObservations,
    #[error("assessment output allocation failed")]
    CapacityOverflow,
}

/// Assesses each distinct `(subject, check)` once, preserving first-seen order.
/// Exact duplicate evidence is idempotent. Conflicting duplicates reject the
/// whole batch, so a caller cannot publish a prefix or choose a stale winner.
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
        if let Some(existing) = assessments.iter().find(|existing| {
            existing.subject_key == observation.subject_key && existing.check == observation.check
        }) {
            if existing.evidence != observation.evidence {
                return Err(AssessmentError::ConflictingEvidence);
            }
            continue;
        }
        assessments.push(Assessment {
            subject_key: observation.subject_key,
            check: observation.check,
            evidence: observation.evidence,
            outcome: classify(observation.check, observation.evidence),
        });
    }
    Ok(assessments)
}

/// The proven priced monthly micros of a match. `None` for unpriced matches,
/// exclusions and unknown outcomes; a priced amount is always strictly
/// positive, so `None` is never a silently-zeroed claim.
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
        _ => None,
    }
}

/// Exact USD decimal text for a whole-micro USD amount: the quotient in
/// whole dollars joined to the remainder zero-padded to exactly six
/// fractional digits (1 micro = `0.000001`). Fails closed on zero or
/// negative amounts, which a priced match never emits.
pub fn savings_amount_text(micros: i128) -> Option<String> {
    if micros <= 0 {
        return None;
    }
    let whole = micros.checked_div(1_000_000)?;
    let fraction = micros.checked_rem(1_000_000)?;
    Some(format!("{whole}.{fraction:06}"))
}

/// The finding's own recorded price, in USD micros, when it carries exactly
/// one positive `Gross` amount. `None` for zero, absent, incremental or
/// uncertain bases, none of which can back a priced recommendation.
fn recorded_gross_micros(finding: &FindingView<'_>) -> Option<u64> {
    match finding.amount_basis() {
        AmountBasis::Gross { usd_micros } if usd_micros > 0 => Some(usd_micros),
        _ => None,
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

/// Builds a savings recommendation for a priced outcome from the current
/// view's own finding. `Ok(None)` when the outcome carries no priced
/// component: no recommendation is fabricated for unpriced matches,
/// exclusions or unknowns. The caller owns `amount` storage; it must be the
/// exact [`savings_amount_text`] rendering of the outcome's micros. The
/// currency and period are the terms the resolved rate was proven in
/// (GiB-month rates are `BillingPeriod::Monthly`).
pub fn recommendation<'a>(
    finding: FindingView<'a>,
    outcome: Outcome,
    amount: &'a str,
    currency: &'a str,
    period: BillingPeriod,
) -> Result<Option<SavingsRecommendationInput<'a>>, ProjectionError> {
    let Some(micros) = priced_monthly_micros(outcome) else {
        return Ok(None);
    };
    let Outcome::Match { check, .. } = outcome else {
        return Ok(None);
    };
    let registered = rule_id(check).ok_or(ProjectionError::IdentityNotBound)?;
    require_usd_currency(currency)?;
    require_monthly_period(period)?;
    if finding.finding().rule_id() != registered.as_bytes() {
        return Err(ProjectionError::IdentityNotBound);
    }
    // The finding's recorded basis is authoritative: the classifier's micros
    // must equal it exactly, and the basis itself must carry a positive
    // gross price. Otherwise the projection refuses to publish.
    let recorded = recorded_gross_micros(&finding).ok_or(ProjectionError::AmountMismatch)?;
    if recorded != u64::try_from(micros).map_err(|_| ProjectionError::AmountMismatch)? {
        return Err(ProjectionError::AmountMismatch);
    }
    let expected_amount =
        savings_amount_text(micros).ok_or(ProjectionError::AmountNotRepresentable)?;
    if amount != expected_amount.as_str() {
        return Err(ProjectionError::AmountMismatch);
    }
    SavingsRecommendationInput::new(finding, Some(amount), currency, period)
        .map(Some)
        .map_err(|error| match error {
            SavingsInputError::InvalidAmount => ProjectionError::AmountNotRepresentable,
            SavingsInputError::InvalidCurrency => ProjectionError::InvalidCurrency,
        })
}

/// The registered rule ID of one webs05 check. Every check is registered, so
/// an unregistered check has no rule ID to price under and yields `None`
/// rather than a guessed identity.
fn rule_id(check: CheckId) -> Option<&'static str> {
    RULES
        .iter()
        .find(|rule| rule.check == check)
        .map(|rule| rule.id)
}

/// Locates the finding for one exact identity in the current assessment's
/// current sections only — history is never searched, so a withdrawn or
/// superseded finding cannot adopt a prior price. The section must exist once
/// and carry exactly that finding; missing or ambiguous identities both yield
/// [`ProjectionError::IdentityNotBound`].
pub fn current_finding<'a>(
    sections: &[SectionView<'a>],
    section_id: &str,
    rule_version: &[u8],
    subject_key: &[u8],
    period: u64,
    check: CheckId,
) -> Result<FindingView<'a>, ProjectionError> {
    let registered = rule_id(check).ok_or(ProjectionError::IdentityNotBound)?;
    let mut section = None;
    for candidate in sections {
        if candidate.id() == section_id {
            if section.is_some() {
                return Err(ProjectionError::IdentityNotBound);
            }
            section = Some(candidate);
        }
    }
    let section = section.ok_or(ProjectionError::IdentityNotBound)?;
    let mut matched = None;
    for view in section.findings() {
        let finding = view.finding();
        if finding.rule_id() == registered.as_bytes()
            && finding.rule_version() == rule_version
            && finding.subject_key() == subject_key
            && finding.period() == period
        {
            if matched.is_some() {
                return Err(ProjectionError::IdentityNotBound);
            }
            matched = Some(*view);
        }
    }
    matched.ok_or(ProjectionError::IdentityNotBound)
}

/// Error from the owned, end-to-end assessment projection API.
#[derive(Debug, thiserror::Error)]
pub enum AssessmentProjectionError {
    #[error(transparent)]
    Assessment(#[from] AssessmentError),
    #[error(transparent)]
    Projection(#[from] ProjectionError),
    #[error(transparent)]
    Csv(#[from] SavingsProjectionError),
}

/// A current stopped finding owns the same subject's canonical credit only
/// when its recorded gross basis matches the stopped assessment amount.
fn has_same_subject_stopped_credit(
    finding: &FindingView<'_>,
    sections: &[SectionView<'_>],
    section_id: &str,
    rule_version: &[u8],
    period: u64,
    check: CheckId,
    expected_stopped_micros: Option<i128>,
) -> bool {
    if check != CheckId::UnclaimedKubernetesDisk {
        return false;
    }
    let Some(expected_stopped_micros) = expected_stopped_micros else {
        return false;
    };
    let Ok(sibling) = current_finding(
        sections,
        section_id,
        rule_version,
        finding.finding().subject_key(),
        period,
        CheckId::StoppedInstanceRetention,
    ) else {
        return false;
    };
    u64::try_from(expected_stopped_micros)
        .ok()
        .is_some_and(|micros| recorded_gross_micros(&sibling) == Some(micros))
}

/// Projects one public assessment through the real finding lookup,
/// recommendation validation and CSV encoder. The USD amount is derived inside
/// this production boundary and is only borrowed while the CSV is encoded;
/// the returned CSV owns its storage. Unpriced and adverse outcomes therefore
/// produce the header-only report without requiring a finding. Since the
/// recorded basis is USD micros, priced outcomes reject non-USD currency labels.
pub fn project_assessment_csv<'data>(
    assessment: &Assessment<'_>,
    view: &AssessmentView<'data>,
    safe_report: &ShareSafeReport<'data>,
    section_id: &str,
    rule_version: &[u8],
    period: u64,
    currency: &str,
    billing_period: BillingPeriod,
) -> Result<String, AssessmentProjectionError> {
    let Some(micros) = priced_monthly_micros(assessment.outcome) else {
        return Ok(encode_savings_csv(view, safe_report, &[])?);
    };
    require_usd_currency(currency)?;
    require_monthly_period(billing_period)?;
    let finding = current_finding(
        view.sections(),
        section_id,
        rule_version,
        assessment.subject_key,
        period,
        assessment.check,
    )?;
    if has_same_subject_stopped_credit(
        &finding,
        view.sections(),
        section_id,
        rule_version,
        period,
        assessment.check,
        priced_monthly_micros(classify(
            CheckId::StoppedInstanceRetention,
            assessment.evidence,
        )),
    ) {
        return Ok(encode_savings_csv(view, safe_report, &[])?);
    }
    let amount = savings_amount_text(micros).ok_or(ProjectionError::AmountNotRepresentable)?;
    let recommendation = recommendation(
        finding,
        assessment.outcome,
        &amount,
        currency,
        billing_period,
    )?;
    match recommendation {
        Some(recommendation) => Ok(encode_savings_csv(view, safe_report, &[recommendation])?),
        None => Ok(encode_savings_csv(view, safe_report, &[])?),
    }
}

/// Assesses and projects one bounded observation batch through the production
/// current-finding and savings CSV boundary. Duplicate identical observations
/// collapse; conflicting duplicates reject the entire batch. Each priced row
/// must bind its own unique current finding, whose recorded USD micros match
/// the calculated monthly rate product. Multiple priced checks on one subject
/// are assessed independently, but a priced stopped-instance check is the
/// canonical charge credit for that subject even if observations disagree on
/// capacity. No historical finding can supply it.
pub fn project_observations_csv<'data>(
    observations: &[Observation<'_>],
    view: &AssessmentView<'data>,
    safe_report: &ShareSafeReport<'data>,
    section_id: &str,
    rule_version: &[u8],
    period: u64,
    currency: &str,
    billing_period: BillingPeriod,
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
        let Some(amount) = amount.as_deref() else {
            continue;
        };
        let has_canonical_priced_sibling = assessment.check == CheckId::UnclaimedKubernetesDisk
            && assessments.iter().any(|candidate| {
                candidate.subject_key == assessment.subject_key
                    && candidate.check == CheckId::StoppedInstanceRetention
                    && priced_monthly_micros(candidate.outcome).is_some_and(|micros| {
                        current_finding(
                            view.sections(),
                            section_id,
                            rule_version,
                            candidate.subject_key,
                            period,
                            candidate.check,
                        )
                        .ok()
                        .and_then(|finding| recorded_gross_micros(&finding))
                        == u64::try_from(micros).ok()
                    })
            });
        if has_canonical_priced_sibling {
            continue;
        }
        require_usd_currency(currency)?;
        require_monthly_period(billing_period)?;
        let finding = current_finding(
            view.sections(),
            section_id,
            rule_version,
            assessment.subject_key,
            period,
            assessment.check,
        )?;
        if let Some(recommendation) = recommendation(
            finding,
            assessment.outcome,
            amount,
            currency,
            billing_period,
        )? {
            recommendations.push(recommendation);
        }
    }
    Ok(encode_savings_csv(view, safe_report, &recommendations)?)
}

/// Full current-only projection for one priced outcome: binds the exact
/// identity (rule ID + version + subject + period) in the current sections,
/// then builds the recommendation through [`recommendation`]. The generic CSV
/// matcher may search history downstream; this lookup never does.
pub fn current_recommendation<'a>(
    sections: &[SectionView<'a>],
    section_id: &str,
    outcome: Outcome,
    amount: &'a str,
    rule_version: &'a [u8],
    subject_key: &'a [u8],
    period: u64,
    check: CheckId,
    currency: &'a str,
    billing_period: BillingPeriod,
) -> Result<Option<SavingsRecommendationInput<'a>>, ProjectionError> {
    let finding = current_finding(
        sections,
        section_id,
        rule_version,
        subject_key,
        period,
        check,
    )?;
    recommendation(finding, outcome, amount, currency, billing_period)
}
