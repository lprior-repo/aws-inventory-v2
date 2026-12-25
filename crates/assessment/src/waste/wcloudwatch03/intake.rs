//! wcloudwatch03 intake — evidence-to-savings adapter for the two CloudWatch
//! checks.
//!
//! CloudWatch-specific intake path shaped after the shared backup intake
//! reference (kept there; not copied into a dependency): observations enter
//! through the canonical ledger [`FindingLog::record_observation`] keyed on a
//! canonical [`ResourceKey`] subject and this check's rule ID, then one
//! section per subject carries that subject's findings and is published with
//! [`ViewBuilder`] (add on first publish, replace afterwards). Savings input
//! is built ONLY from the CURRENT published section's finding, matched by
//! exact rule identity and observation period — never `.first()` — so a
//! section with several subjects projects exactly the requested finding. A
//! replaced section is retired to history as `Unavailable` by the builder, so
//! a stale historical price never stays current.
//!
//! Recording and publishing are separate turns. A published view borrows its
//! findings, so the ledger cannot stay mutably borrowed while the view is
//! projected: [`record_cloudwatch_observation`] performs the ledger turn
//! alone, [`cloudwatch_subject_findings`] snapshots the subject's current
//! findings (`Finding` is `Copy`), and [`publish_cloudwatch_section`] builds
//! or replaces the section from that snapshot. A caller that republishes after
//! further ledger turns keeps each snapshot alive for as long as the sections
//! built from it, so retired history never dangles and the ledger stays
//! writable between publications.
//!
//! Missing assessments and exclusions are recorded as an absent, no-coverage
//! observation and published like any newer result, retiring any earlier
//! priced assessment. Projection still returns the classifier's specific
//! reason and never falls back to the older section. A later valid observation
//! replaces that unavailable state normally.

use inventory_core::inventory::{InventoryError, ResourceKey};

const MICROS_PER_UNIT: u64 = 1_000_000;
const MAX_DIGITS: usize = 20;

use crate::evidence::fact::{
    AmountBasis, CoverageClass, DedupOutcome, Eligibility, Envelope, EvidenceContext,
    EvidenceReference, FactError, Finding, FindingLog, ObservationInput, ReasonCode, ResourceScope,
};
use crate::evidence::view::{
    FindingResourceBinding, FindingView, ResourceCoverageEvidence, ResourceDenominator,
    ScopeDenominator, SectionInput, SectionStatus, ViewBuilder, ViewError,
};
use crate::report::csv::savings::{BillingPeriod, SavingsRecommendationInput};
use crate::waste::wcloudwatch03::{
    CheckId, Classification, CloudWatchEvidence, CloudWatchPolicy, NotAssessedReason, classify,
};

/// The ledger subject identity is the AWS resource ID, matching the shared
/// finding-resource binding contract. Account and region isolation is provided
/// by one `FindingLog` per (account, region).
pub fn cloudwatch_subject_key(resource: &ResourceKey) -> &[u8] {
    resource.id.as_str().as_bytes()
}

fn cloudwatch_scope(resource: &ResourceKey) -> [u8; 16] {
    let mut scope = *b"aws/000000000000";
    for (destination, source) in scope
        .iter_mut()
        .skip(4)
        .zip(resource.account.as_str().bytes())
    {
        *destination = source;
    }
    scope
}

/// Stable rule IDs — one per check, matching [`CheckId::as_str`].
pub const METRIC_RULE_ID: &[u8] = b"wcloudwatch03.unused_custom_metrics";
pub const ALARM_RULE_ID: &[u8] = b"wcloudwatch03.orphaned_paid_alarms";
const RULE_VERSION: &[u8] = b"1";

/// Proved, bounded observation for one subject at one period. It carries no
/// amount and no rule ID: both come only from [`classify`] and
/// [`rule_id_for`], so a caller cannot override the price or bind the
/// observation to a different rule.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct CloudWatchObservation<'a> {
    pub check: CheckId,
    pub evidence: CloudWatchEvidence,
    pub policy: CloudWatchPolicy,
    pub resource: &'a ResourceKey,
    pub evidence_source: &'a [u8],
    pub evidence_reference: EvidenceReference,
    pub period: u64,
    pub observed_at_ms: u64,
}

/// Errors surfaced by this intake adapter.
#[derive(Debug, PartialEq, Eq, thiserror::Error)]
pub enum CloudWatchIntakeError {
    #[error("observation rejected by finding log: {0}")]
    Fact(#[from] FactError),
    #[error("section rejected by view builder: {0}")]
    View(#[from] ViewError),
    #[error("same CloudWatch observation identity carries conflicting classified amounts")]
    ConflictingObservation,
    #[error(
        "evidence is insufficient to assess this observation ({0:?}); no savings claim is made"
    )]
    NotAssessed(NotAssessedReason),
    #[error("observation does not satisfy this check's rule; no savings finding is projected")]
    NoMatch,
    #[error("classified amount does not fit the ledger's USD micros representation")]
    AmountOutOfRange,
    #[error("the classified observation is absent from the publication snapshot")]
    ObservationNotRecorded,
    #[error("the published finding does not match its classified observation")]
    ObservationMismatch,
}

fn finding_matches_observation(finding: &Finding, observation: &CloudWatchObservation<'_>) -> bool {
    finding.rule_id() == rule_id_for(observation.check)
        && finding.rule_version() == RULE_VERSION
        && finding.subject_key() == cloudwatch_subject_key(observation.resource)
        && finding.period() == observation.period
}

/// The sole observation-to-ledger amount conversion. Both recording and
/// projection call this helper, so neither can supply an independent price.
fn classification_amount_basis(
    classification: Classification,
) -> Result<AmountBasis, CloudWatchIntakeError> {
    match classification {
        Classification::Priced { monthly_savings } => Ok(AmountBasis::Gross {
            usd_micros: u64::try_from(monthly_savings)
                .map_err(|_| CloudWatchIntakeError::AmountOutOfRange)?,
        }),
        Classification::BelowThreshold { .. } => Ok(AmountBasis::KnownZero),
        Classification::NotAssessed(reason) => Err(CloudWatchIntakeError::NotAssessed(reason)),
        Classification::NotEligible | Classification::Excluded(_) => {
            Err(CloudWatchIntakeError::NoMatch)
        }
    }
}

fn validated_classification(
    observation: &CloudWatchObservation<'_>,
) -> Result<Classification, CloudWatchIntakeError> {
    let classification = classify(observation.check, observation.evidence, observation.policy);
    if matches!(
        classification,
        Classification::Priced { .. } | Classification::BelowThreshold { .. }
    ) && observation.evidence.rate_quote.is_some_and(|quote| {
        !quote.matches_observation(
            observation.check,
            observation.resource.region.as_str(),
            observation.observed_at_ms,
        )
    }) {
        return Err(CloudWatchIntakeError::NotAssessed(
            NotAssessedReason::MissingRate,
        ));
    }
    Ok(classification)
}

fn classified_amount_basis(
    observation: &CloudWatchObservation<'_>,
) -> Result<AmountBasis, CloudWatchIntakeError> {
    classification_amount_basis(validated_classification(observation)?)
}

fn is_pricing_failure(reason: NotAssessedReason) -> bool {
    matches!(
        reason,
        NotAssessedReason::MissingRate
            | NotAssessedReason::PriceUnavailable(_)
            | NotAssessedReason::InvalidRate
            | NotAssessedReason::ArithmeticOverflow
    )
}

fn classified_observation_input<'a>(
    observation: &'a CloudWatchObservation<'_>,
    subject_key: &'a [u8],
    context: EvidenceContext,
) -> Result<(ObservationInput<'a>, CloudWatchIntakeOutcome), CloudWatchIntakeError> {
    let (coverage_class, reason_code, amount_basis, outcome) =
        match validated_classification(observation) {
            Ok(Classification::Priced { monthly_savings }) => (
                CoverageClass::Fresh,
                ReasonCode::None,
                AmountBasis::Gross {
                    usd_micros: u64::try_from(monthly_savings)
                        .map_err(|_| CloudWatchIntakeError::AmountOutOfRange)?,
                },
                CloudWatchIntakeOutcome::Published,
            ),
            Ok(Classification::BelowThreshold { .. }) => (
                CoverageClass::Fresh,
                ReasonCode::None,
                AmountBasis::KnownZero,
                CloudWatchIntakeOutcome::Published,
            ),
            Ok(Classification::NotAssessed(reason))
            | Err(CloudWatchIntakeError::NotAssessed(reason))
                if is_pricing_failure(reason) =>
            {
                (
                    CoverageClass::Fresh,
                    ReasonCode::None,
                    AmountBasis::Uncertain { usd_micros: 0 },
                    CloudWatchIntakeOutcome::NotAssessed(reason),
                )
            }
            Ok(Classification::NotAssessed(reason))
            | Err(CloudWatchIntakeError::NotAssessed(reason)) => (
                CoverageClass::NoCoverage,
                ReasonCode::FieldAbsent,
                AmountBasis::Absent,
                CloudWatchIntakeOutcome::NotAssessed(reason),
            ),
            Ok(Classification::NotEligible | Classification::Excluded(_))
            | Err(CloudWatchIntakeError::NoMatch) => (
                CoverageClass::NoCoverage,
                ReasonCode::FieldAbsent,
                AmountBasis::Absent,
                CloudWatchIntakeOutcome::NoMatch,
            ),
            Err(error) => return Err(error),
        };
    Ok((
        ObservationInput {
            rule_id: rule_id_for(observation.check),
            rule_version: RULE_VERSION,
            subject_key,
            evidence_source: observation.evidence_source,
            evidence_reference: observation.evidence_reference,
            period: observation.period,
            context,
            coverage_class,
            reason_code,
            observed_at_ms: observation.observed_at_ms,
            confidence_permille: 1000,
            amount_basis,
        },
        outcome,
    ))
}

/// Outcome of one intake turn.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CloudWatchIntakeOutcome {
    /// First priced or assessed-zero observation for this subject/period.
    Published,
    /// Identical re-observation; the current section stays as published.
    Duplicate,
    /// Newer observation superseded the prior one; section replaced and the
    /// previous one retired to history as unavailable.
    Replaced,
    /// A newer input was accepted but cannot support a savings assessment.
    NotAssessed(NotAssessedReason),
    /// A newer input proves the resource is excluded or no longer matches.
    NoMatch,
}

/// Why a current savings projection is refused.
#[derive(Debug, PartialEq, Eq, thiserror::Error)]
pub enum CloudWatchProjectionError {
    #[error("observation rejected by CloudWatch intake: {0}")]
    Intake(#[from] CloudWatchIntakeError),
    #[error("current section is not published; no recommendation is current")]
    SectionNotCurrent,
    #[error("no finding for the requested rule identity and period")]
    FindingNotFound,
    #[error("finding carries no priced amount; no savings claim is made")]
    NoPricedAmount,
    #[error("savings amount text allocation failed")]
    Allocation,
    #[error("savings input rejected: {0}")]
    Input(crate::report::csv::savings::SavingsInputError),
    #[error("the published amount differs from the classified observation")]
    ObservationMismatch,
    #[error("CloudWatch savings quotes are denominated in USD")]
    UnsupportedCurrency,
    #[error("CloudWatch classification amounts are monthly; other billing periods are unsupported")]
    UnsupportedBillingPeriod,
}

/// Return a duplicate decision only for a fully valid matching observation.
/// Invalid replays return `Ok(None)` so the canonical recorder retains its
/// rejected-replay audit behavior instead of being bypassed.
fn validated_duplicate_outcome(
    log: &FindingLog,
    observation: &CloudWatchObservation<'_>,
    input: &ObservationInput<'_>,
) -> Result<Option<CloudWatchIntakeOutcome>, CloudWatchIntakeError> {
    let Some(existing) = log
        .entries()
        .iter()
        .find(|existing| finding_matches_observation(existing, observation))
    else {
        return Ok(None);
    };
    let validated = Envelope::new(
        input.context,
        input.coverage_class,
        input.reason_code,
        input.observed_at_ms,
        input.confidence_permille,
        input.amount_basis,
    )
    .and_then(|envelope| {
        Finding::new(
            input.rule_id,
            input.rule_version,
            input.subject_key,
            input.evidence_source,
            input.evidence_reference,
            input.period,
            envelope,
        )
    });
    if validated.is_err() {
        return Ok(None);
    }
    if existing.envelope().amount_basis() != input.amount_basis {
        if input.amount_basis == AmountBasis::Absent {
            return Ok(None);
        }
        return Err(CloudWatchIntakeError::ConflictingObservation);
    }
    Ok(Some(CloudWatchIntakeOutcome::Duplicate))
}

/// Record one observation in the ledger. Invalid envelopes are rejected before
/// a section is touched. Classified NotAssessed, exclusion, and no-match
/// results are recorded as absent evidence and revoke any earlier price. The
/// classified amount comes only from [`classify`]; callers cannot supply or
/// override a price.
///
/// Units: the resolved catalog quote and classified `monthly_savings` are USD
/// micros per unit-month and USD micros, respectively. The checked amount is
/// stored directly in the ledger's USD-micros representation; CSV projection
/// renders those micros as a USD amount string.
pub fn record_cloudwatch_observation(
    log: &mut FindingLog,
    observation: CloudWatchObservation<'_>,
) -> Result<CloudWatchIntakeOutcome, CloudWatchIntakeError> {
    let subject_key = cloudwatch_subject_key(observation.resource);
    let context = EvidenceContext::known(
        Eligibility::Eligible,
        &cloudwatch_scope(observation.resource),
    )?;
    let (input, outcome) = classified_observation_input(&observation, subject_key, context)?;
    // Reject conflicts and accept identical valid replays before any ledger
    // mutation. Invalid replays fall through to the canonical recorder.
    if let Some(CloudWatchIntakeOutcome::Duplicate) =
        validated_duplicate_outcome(log, &observation, &input)?
    {
        return Ok(CloudWatchIntakeOutcome::Duplicate);
    }
    let dedup = log.record_observation(input)?;
    Ok(match dedup {
        DedupOutcome::Added => outcome,
        DedupOutcome::Duplicate { .. } => CloudWatchIntakeOutcome::Duplicate,
        DedupOutcome::Replaced { .. } => match outcome {
            CloudWatchIntakeOutcome::Published => CloudWatchIntakeOutcome::Replaced,
            unavailable => unavailable,
        },
    })
}

/// Snapshot one subject's current findings. The copies let a published view
/// borrow stable findings without holding a borrow of the ledger, so further
/// observations can still be recorded between publications.
pub fn cloudwatch_subject_findings(log: &FindingLog, resource: &ResourceKey) -> Vec<Finding> {
    let subject_key = cloudwatch_subject_key(resource);
    log.entries()
        .iter()
        .filter(|finding| finding.subject_key() == subject_key)
        .filter(|finding| {
            !log.entries().iter().any(|newer| {
                newer.subject_key() == subject_key
                    && newer.rule_id() == finding.rule_id()
                    && newer.rule_version() == finding.rule_version()
                    && newer.period() > finding.period()
            })
        })
        .filter(|finding| finding.envelope().amount_basis() != AmountBasis::Absent)
        .copied()
        .collect()
}

/// Build and publish or replace the current section from a findings snapshot.
/// The section carries every finding for this observation's subject, so a
/// subject holding both a priced metric and a priced alarm finding stays fully
/// represented. The snapshot must outlive every section built from it,
/// including sections retired to history.
pub fn publish_cloudwatch_section<'view>(
    snapshot: &'view [Finding],
    builder: &mut ViewBuilder<'view>,
    observation: CloudWatchObservation<'view>,
    section_id: &'view str,
) -> Result<(), CloudWatchIntakeError> {
    let context = EvidenceContext::known(
        Eligibility::Eligible,
        &cloudwatch_scope(observation.resource),
    )?;
    let subject_key = cloudwatch_subject_key(observation.resource);
    let (expected, _outcome) = classified_observation_input(&observation, subject_key, context)?;
    let mut matching = snapshot
        .iter()
        .filter(|finding| finding_matches_observation(finding, &observation));
    let finding = matching.next();
    match (expected.amount_basis, finding) {
        (AmountBasis::Absent, None) => {}
        (AmountBasis::Absent, Some(_)) | (_, None) => {
            return Err(CloudWatchIntakeError::ObservationNotRecorded);
        }
        (basis, Some(finding)) => {
            if matching.next().is_some()
                || finding.envelope().amount_basis() != basis
                || finding.envelope().context() != context
                || finding.envelope().coverage_class() != expected.coverage_class
                || finding.envelope().reason_code() != expected.reason_code
                || finding.evidence_source() != observation.evidence_source
                || finding.selected_provenance().evidence_reference()
                    != observation.evidence_reference
                || finding.envelope().observed_at_ms() != observation.observed_at_ms
            {
                return Err(CloudWatchIntakeError::ObservationMismatch);
            }
        }
    }
    let findings: Vec<&Finding> = snapshot.iter().collect();
    let incomplete_observation = expected.coverage_class != CoverageClass::Fresh
        || expected.amount_basis == AmountBasis::Absent;
    let uncertain_finding = findings.iter().any(|finding| {
        matches!(
            finding.envelope().amount_basis(),
            AmountBasis::Uncertain { .. }
        )
    });
    let section_status = if incomplete_observation || uncertain_finding {
        SectionStatus::Partial
    } else {
        SectionStatus::Complete
    };
    let resource_coverage = [ResourceCoverageEvidence::new(
        observation.resource,
        Eligibility::Eligible,
        true,
        observation.evidence_source,
    )];
    let resource_coverage = &resource_coverage;
    let links = [(observation.resource, observation.evidence_source)];
    let links = &links;
    let bindings: Vec<FindingResourceBinding<'_>> = findings
        .iter()
        .map(|finding| FindingResourceBinding::new(finding, observation.resource))
        .collect();
    let input = SectionInput {
        id: section_id,
        status: section_status,
        findings: &findings,
        eligible_resources: ResourceDenominator::Known {
            eligible: 1,
            observed: 1,
        },
        default_resources: ResourceDenominator::Known {
            eligible: 0,
            observed: 0,
        },
        resource_coverage,
        expected_scopes: ScopeDenominator::Known { expected: 0 },
        scope_outcomes: &[],
        source_links: links,
        scope_explanations: &[],
        observed_at_ms: observation.observed_at_ms,
    };
    // First publish adds; every later turn replaces so the current section
    // always mirrors the ledger. A retired section id stays rejected and is
    // re-added through the same replace path, so no section state is guessed.
    match builder.section(section_id) {
        Some(_) => {
            builder.replace_section_with_finding_resources(input, &bindings)?;
            Ok(())
        }
        None => builder
            .add_section_with_finding_resources(input, &bindings)
            .map_err(Into::into),
    }
}

/// Savings recommendation built ONLY from the current published section,
/// matched by exact rule identity and period — never by section position.
///
/// Returns [`CloudWatchProjectionError::SectionNotCurrent`] when the section
/// has never been published or is no longer current, and
/// [`CloudWatchProjectionError::FindingNotFound`] when the current section
/// does not carry the requested finding. No historical fallback: the generic
/// CSV matcher also searches history, so callers must treat these errors as
/// "no current claim".
///
/// The caller supplies the amount buffer, so the returned recommendation
/// borrows it directly and the CSV projection needs no extra copy.
pub fn current_savings_recommendation<'view, 'a>(
    builder: &'view ViewBuilder<'a>,
    observation: &CloudWatchObservation<'_>,
    section_id: &str,
    amount_buffer: &'a mut String,
    currency: &'a str,
    billing_period: BillingPeriod,
) -> Result<SavingsRecommendationInput<'a>, CloudWatchProjectionError>
where
    'a: 'view,
{
    if currency != "USD" {
        return Err(CloudWatchProjectionError::UnsupportedCurrency);
    }
    if billing_period != BillingPeriod::Monthly {
        return Err(CloudWatchProjectionError::UnsupportedBillingPeriod);
    }
    let expected = classified_amount_basis(observation)?;
    let section = builder
        .section(section_id)
        .filter(|section| section.status() == SectionStatus::Complete)
        .ok_or(CloudWatchProjectionError::SectionNotCurrent)?;
    let finding: FindingView<'a> = *section
        .findings()
        .iter()
        .find(|finding| finding_matches_observation(finding.finding(), observation))
        .ok_or(CloudWatchProjectionError::FindingNotFound)?;
    if finding.finding().envelope().amount_basis() != expected {
        return Err(CloudWatchProjectionError::ObservationMismatch);
    }
    let amount =
        priced_amount_micros(finding.finding()).ok_or(CloudWatchProjectionError::NoPricedAmount)?;
    write_amount(amount_buffer, amount)?;
    // `&mut *amount_buffer` reborrows the same buffer: the recommendation
    // carries the caller's buffer contents without any intermediate owned
    // copy, and the buffer outlives the recommendation.
    SavingsRecommendationInput::new(finding, Some(&*amount_buffer), currency, billing_period)
        .map_err(CloudWatchProjectionError::Input)
}

/// Bounded write of a non-negative USD micros figure into the caller's amount
/// buffer as a USD amount string, with no temporary formatting allocation.
fn write_amount(amount_buffer: &mut String, amount: u64) -> Result<(), CloudWatchProjectionError> {
    amount_buffer.clear();
    append_usd(amount_buffer, amount)
}

/// Project one savings recommendation per priced finding for the SAME subject
/// section across BOTH check IDs. The section carries every finding for the
/// subject; each check's rule identity and observation period are matched
/// exactly, and only that ID's own priced amount is projected.
pub fn current_savings_recommendations<'view, 'a>(
    builder: &'view ViewBuilder<'a>,
    observations: [CloudWatchObservation<'_>; 2],
    section_id: &str,
    amount_buffers: [&'a mut String; 2],
    currency: &'a str,
    billing_period: BillingPeriod,
) -> Result<Vec<SavingsRecommendationInput<'a>>, CloudWatchProjectionError>
where
    'a: 'view,
{
    if currency != "USD" {
        return Err(CloudWatchProjectionError::UnsupportedCurrency);
    }
    if billing_period != BillingPeriod::Monthly {
        return Err(CloudWatchProjectionError::UnsupportedBillingPeriod);
    }
    let [metric, alarm] = observations;
    if metric.check != CheckId::UnusedCustomMetrics
        || alarm.check != CheckId::OrphanedPaidAlarms
        || metric.resource != alarm.resource
        || metric.period != alarm.period
    {
        return Err(CloudWatchProjectionError::ObservationMismatch);
    }
    let [metric_buffer, alarm_buffer] = amount_buffers;
    let mut recommendations = Vec::new();
    recommendations
        .try_reserve_exact(2)
        .map_err(|_| CloudWatchProjectionError::Allocation)?;
    recommendations.push(current_savings_recommendation(
        builder,
        &metric,
        section_id,
        metric_buffer,
        currency,
        billing_period,
    )?);
    recommendations.push(current_savings_recommendation(
        builder,
        &alarm,
        section_id,
        alarm_buffer,
        currency,
        billing_period,
    )?);
    Ok(recommendations)
}

/// Price one observation through the same validated path as recording and
/// projection: only a `Priced` result whose rate quote matches the observation
/// carries a savings amount, returned as USD micros. Below-threshold,
/// not-assessed, ineligible and excluded outcomes all yield `None` — never a
/// guessed number and never a zero dressed up as a price.
pub fn observation_amount(observation: &CloudWatchObservation<'_>) -> Option<u64> {
    match classified_amount_basis(observation) {
        Ok(AmountBasis::Gross { usd_micros }) => Some(usd_micros),
        _ => None,
    }
}

/// Extract a priced monthly amount only from a fully assessed finding: fresh
/// coverage, no review reason, eligible, known scope, gross basis.
fn priced_amount_micros(finding: &Finding) -> Option<u64> {
    let envelope = finding.envelope();
    let eligible = envelope.context().eligibility() == Eligibility::Eligible;
    let known_scope = matches!(envelope.context().scope(), ResourceScope::Known(_));
    if envelope.coverage_class() != CoverageClass::Fresh
        || envelope.reason_code() != ReasonCode::None
        || !eligible
        || !known_scope
    {
        return None;
    }
    match envelope.amount_basis() {
        AmountBasis::Gross { usd_micros } => Some(usd_micros),
        _ => None,
    }
}

/// Bounded USD rendering of a non-negative USD micros figure: whole dollars
/// for an exact dollar amount, otherwise dollars plus a fractional part of up
/// to six digits with trailing zeros trimmed. ASCII digits and at most one
/// decimal point only — no sign, no exponent, no grouping — and within the
/// savings input's 64-byte amount limit (20 whole digits + '.' + 6 fraction
/// digits).
#[cfg(test)]
fn usd_string(usd_micros: u64) -> Result<String, CloudWatchProjectionError> {
    let mut text = String::new();
    append_usd(&mut text, usd_micros)?;
    Ok(text)
}

/// Shared bounded rendering for caller-provided buffers and test conveniences.
fn append_usd(text: &mut String, usd_micros: u64) -> Result<(), CloudWatchProjectionError> {
    const MAX_WHOLE_DIGITS: usize = 20;
    const FRACTION_DIGITS: usize = 6;
    text.try_reserve_exact(MAX_WHOLE_DIGITS + 1 + FRACTION_DIGITS)
        .map_err(|_| CloudWatchProjectionError::Allocation)?;
    let whole = usd_micros / MICROS_PER_UNIT;
    let fraction = usd_micros % MICROS_PER_UNIT;
    push_digits(text, whole);
    if fraction != 0 {
        text.push('.');
        let mut digits = [b'0'; 6];
        let mut remaining = fraction;
        for slot in digits.iter_mut().rev() {
            *slot = match remaining % 10 {
                0 => b'0',
                1 => b'1',
                2 => b'2',
                3 => b'3',
                4 => b'4',
                5 => b'5',
                6 => b'6',
                7 => b'7',
                8 => b'8',
                9 => b'9',
                _ => b'0',
            };
            remaining /= 10;
        }
        let significant = digits
            .iter()
            .rev()
            .take_while(|digit| **digit == b'0')
            .count();
        let significant = FRACTION_DIGITS.saturating_sub(significant);
        if let Some(bytes) = digits.get(..significant) {
            for byte in bytes {
                text.push(char::from(*byte));
            }
        }
    }
    Ok(())
}

/// Append the ASCII decimal digits of a non-negative `u64` (at most 20).
fn push_digits(text: &mut String, value: u64) {
    if value == 0 {
        text.push('0');
        return;
    }
    let mut reversed = [0u8; MAX_DIGITS];
    let mut remaining = value;
    for slot in &mut reversed {
        if remaining == 0 {
            break;
        }
        *slot = match remaining % 10 {
            0 => b'0',
            1 => b'1',
            2 => b'2',
            3 => b'3',
            4 => b'4',
            5 => b'5',
            6 => b'6',
            7 => b'7',
            8 => b'8',
            9 => b'9',
            _ => b'0',
        };
        remaining /= 10;
    }
    let len = reversed
        .iter()
        .rposition(|digit| *digit != 0)
        .map_or(0, |last| last.saturating_add(1));
    for byte in reversed.iter().take(len).rev() {
        text.push(char::from(*byte));
    }
}

/// Convenience for constructing a canonical [`ResourceKey`] from string parts.
pub fn cloudwatch_resource_key(
    account: &str,
    region: &str,
    kind: &str,
    id: &str,
) -> Result<ResourceKey, InventoryError> {
    use inventory_core::inventory::{AccountId, Kind, Region, ResourceId};
    Ok(ResourceKey {
        account: AccountId::parse(account)?,
        region: Region::parse(region)?,
        kind: Kind::parse(kind)?,
        id: ResourceId::parse(id)?,
    })
}

/// Map a check to the rule ID this adapter binds for it.
pub fn rule_id_for(check: CheckId) -> &'static [u8] {
    match check {
        CheckId::UnusedCustomMetrics => METRIC_RULE_ID,
        CheckId::OrphanedPaidAlarms => ALARM_RULE_ID,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::waste::wcloudwatch03::{
        AlarmKind, CloudWatchEvidence, NamespaceClass, ResourceKind,
    };

    fn must<T, E: std::fmt::Debug>(result: Result<T, E>) -> T {
        let is_ok = result.is_ok();
        assert!(
            is_ok,
            "valid test fixture failed: {:?}",
            result.as_ref().err()
        );
        match result {
            Ok(value) => value,
            Err(_) => std::process::abort(),
        }
    }

    fn key() -> ResourceKey {
        must(cloudwatch_resource_key(
            "123456789012",
            "us-east-1",
            "AWS::CloudWatch::Alarm",
            "alarm-1",
        ))
    }

    fn alarm_evidence(count: i128) -> CloudWatchEvidence {
        CloudWatchEvidence {
            resource_kind: ResourceKind::Alarm,
            namespace_class: NamespaceClass::CustomNamespace,
            unused_metric_count: 0,
            datapoints: None,
            metric_reads: None,
            dashboard_references: None,
            metric_queries: None,
            dependency_references: Some(0),
            alarm_kind: Some(AlarmKind::StandardResolution),
            alarm_metric_present: Some(false),
            alarm_target_exists: Some(false),
            required_notification: Some(false),
            orphaned_alarm_count: Some(count),
            lookback_days: Some(14),
            rate_quote: Some(
                crate::waste::wcloudwatch03::CloudWatchRateQuote::test_fixture(
                    CheckId::OrphanedPaidAlarms,
                    "us-east-1",
                    10_000_000,
                )
                .resolve_for_test(1_735_689_600_000),
            ),
            rate_failure: None,
            protection: Some(false),
            retention_days: None,
        }
    }

    fn observation<'a>(
        resource: &'a ResourceKey,
        period: u64,
        count: i128,
    ) -> CloudWatchObservation<'a> {
        CloudWatchObservation {
            check: CheckId::OrphanedPaidAlarms,
            evidence: alarm_evidence(count),
            policy: CloudWatchPolicy::default_policy(),
            resource,
            evidence_source: b"cloudwatch:DescribeAlarms",
            evidence_reference: EvidenceReference::from_bytes([11u8; 32]),
            period,
            observed_at_ms: 1_735_689_600_000,
        }
    }

    /// One ledger turn plus publication from a fresh snapshot. Every
    /// publication needs its own snapshot variable, declared before the
    /// builder, because a published section borrows its snapshot; ledger-only
    /// turns (duplicates, rejected conflicts) call
    /// [`record_cloudwatch_observation`] directly.
    fn turn<'a>(
        log: &mut FindingLog,
        builder: &mut ViewBuilder<'a>,
        snapshot: &'a mut Vec<Finding>,
        observation: CloudWatchObservation<'a>,
    ) -> Result<CloudWatchIntakeOutcome, CloudWatchIntakeError> {
        let replacing = builder.section("cloudwatch").is_some();
        let outcome = record_cloudwatch_observation(log, observation)?;
        if matches!(outcome, CloudWatchIntakeOutcome::Duplicate) {
            return Ok(outcome);
        }
        *snapshot = cloudwatch_subject_findings(log, observation.resource);
        publish_cloudwatch_section(snapshot, builder, observation, "cloudwatch")?;
        Ok(
            if replacing && matches!(outcome, CloudWatchIntakeOutcome::Published) {
                CloudWatchIntakeOutcome::Replaced
            } else {
                outcome
            },
        )
    }

    #[test]
    fn subject_key_is_the_resource_id() {
        let key = key();
        assert_eq!(cloudwatch_subject_key(&key), b"alarm-1");

        let other_account = must(cloudwatch_resource_key(
            "210987654321",
            "us-east-1",
            "AWS::CloudWatch::Alarm",
            "alarm/shared",
        ));
        let other_region = must(cloudwatch_resource_key(
            "123456789012",
            "us-west-2",
            "AWS::CloudWatch::Alarm",
            "alarm/shared",
        ));
        let other_kind = must(cloudwatch_resource_key(
            "123456789012",
            "us-east-1",
            "AWS::CloudWatch::Metric",
            "alarm/shared",
        ));
        let other_id = must(cloudwatch_resource_key(
            "123456789012",
            "us-east-1",
            "AWS::CloudWatch::Alarm",
            "alarm/other",
        ));
        assert_eq!(cloudwatch_subject_key(&other_account), b"alarm/shared");
        assert_eq!(cloudwatch_subject_key(&other_region), b"alarm/shared");
        assert_eq!(cloudwatch_subject_key(&other_kind), b"alarm/shared");
        assert_eq!(cloudwatch_subject_key(&other_id), b"alarm/other");
    }

    #[test]
    fn unpriced_classification_yields_no_amount() {
        let key = key();
        let mut unpriced = observation(&key, 1, 3);
        unpriced.evidence.rate_quote = None;
        assert_eq!(observation_amount(&unpriced), None);
        assert_eq!(
            observation_amount(&observation(&key, 1, 3)),
            Some(30_000_000)
        );
    }

    #[test]
    fn observation_amount_refuses_quote_for_another_region_or_date() {
        let key = key();
        let other_region = must(cloudwatch_resource_key(
            "123456789012",
            "us-west-2",
            "AWS::CloudWatch::Alarm",
            "alarm-1",
        ));
        assert_eq!(
            observation_amount(&observation(&other_region, 1, 3)),
            None,
            "a quote resolved for us-east-1 must not price a us-west-2 observation"
        );
        let next_day = CloudWatchObservation {
            observed_at_ms: 1_735_689_600_000 + 86_400_000,
            ..observation(&key, 1, 3)
        };
        assert_eq!(
            observation_amount(&next_day),
            None,
            "a quote resolved on 2025-01-01 must not price a 2025-01-02 observation"
        );
    }

    #[test]
    fn missing_rate_supersedes_price_until_recovery() {
        let key = key();
        let mut log = FindingLog::new();
        let mut snapshot = Vec::new();
        let mut amount_buffer = String::new();
        let mut still_buffer = String::new();
        let mut builder = ViewBuilder::new();
        let good = observation(&key, 1, 3);
        assert_eq!(
            turn(&mut log, &mut builder, &mut snapshot, good),
            Ok(CloudWatchIntakeOutcome::Published)
        );
        let first = must(current_savings_recommendation(
            &builder,
            &good,
            "cloudwatch",
            &mut amount_buffer,
            "USD",
            BillingPeriod::Monthly,
        ));
        assert_eq!(first.evidence_period(), 1);

        // Missing rate supersedes the priced state so no later projection can
        // mistake yesterday's savings amount for current evidence.
        let invalid = CloudWatchObservation {
            evidence: {
                let mut evidence = alarm_evidence(4);
                evidence.rate_quote = None;
                evidence
            },
            evidence_reference: EvidenceReference::from_bytes([12u8; 32]),
            observed_at_ms: 1_735_689_600_001,
            ..observation(&key, 2, 3)
        };
        assert_eq!(
            record_cloudwatch_observation(&mut log, invalid),
            Ok(CloudWatchIntakeOutcome::NotAssessed(
                NotAssessedReason::MissingRate
            ))
        );
        let invalid_snapshot = cloudwatch_subject_findings(&log, &key);
        must(publish_cloudwatch_section(
            &invalid_snapshot,
            &mut builder,
            invalid,
            "cloudwatch",
        ));
        assert_eq!(log.entries().len(), 2);
        let missing_snapshot = cloudwatch_subject_findings(&log, &key);
        assert_eq!(missing_snapshot.len(), 1);
        assert!(matches!(
            current_savings_recommendation(
                &builder,
                &invalid,
                "cloudwatch",
                &mut still_buffer,
                "USD",
                BillingPeriod::Monthly,
            ),
            Err(CloudWatchProjectionError::Intake(
                CloudWatchIntakeError::NotAssessed(NotAssessedReason::MissingRate)
            ))
        ));
    }

    #[test]
    fn recovered_observation_replaces_the_current_section_normally() {
        let key = key();
        let mut log = FindingLog::new();
        let mut first_snapshot = Vec::new();
        let mut recovered_snapshot = Vec::new();
        let mut amount_buffer = String::new();
        let mut builder = ViewBuilder::new();
        let first = observation(&key, 1, 3);
        assert_eq!(
            turn(&mut log, &mut builder, &mut first_snapshot, first),
            Ok(CloudWatchIntakeOutcome::Published)
        );
        let recovered = observation(&key, 2, 1);
        assert_eq!(
            turn(&mut log, &mut builder, &mut recovered_snapshot, recovered),
            Ok(CloudWatchIntakeOutcome::Replaced)
        );
        let current = must(current_savings_recommendation(
            &builder,
            &recovered,
            "cloudwatch",
            &mut amount_buffer,
            "USD",
            BillingPeriod::Monthly,
        ));
        assert_eq!(current.evidence_period(), 2);
        assert_eq!(current.amount().map(|amount| amount.as_str()), Some("10"));
        // The superseded publication is retired, never left current.
        let view = builder.finish();
        assert_eq!(view.sections().len(), 1);
        assert_eq!(view.historical_sections().len(), 1);
        assert_eq!(log.entries().len(), 2, "history remains in the ledger");
        assert_eq!(cloudwatch_subject_findings(&log, &key).len(), 1);
    }

    #[test]
    fn duplicate_observation_leaves_the_published_section() {
        let key = key();
        let mut log = FindingLog::new();
        let mut snapshot = Vec::new();
        let mut builder = ViewBuilder::new();
        let same = observation(&key, 1, 3);
        assert_eq!(
            turn(&mut log, &mut builder, &mut snapshot, same),
            Ok(CloudWatchIntakeOutcome::Published)
        );
        assert_eq!(
            record_cloudwatch_observation(&mut log, same),
            Ok(CloudWatchIntakeOutcome::Duplicate)
        );
        assert_eq!(log.entries().len(), 1);
        let view = builder.finish();
        assert_eq!(view.sections().len(), 1);
        assert_eq!(view.historical_sections().len(), 0);
    }

    #[test]
    fn below_threshold_finding_is_an_assessed_zero_with_no_price() {
        let key = key();
        let mut log = FindingLog::new();
        let mut snapshot = Vec::new();
        let mut amount_buffer = String::new();
        let mut builder = ViewBuilder::new();
        let below = CloudWatchObservation {
            policy: CloudWatchPolicy {
                alarms_flag_threshold: 100,
                ..CloudWatchPolicy::default_policy()
            },
            evidence: {
                let mut evidence = alarm_evidence(3);
                evidence.rate_quote = Some(
                    crate::waste::wcloudwatch03::CloudWatchRateQuote::test_fixture(
                        CheckId::OrphanedPaidAlarms,
                        "us-east-1",
                        10,
                    )
                    .resolve_for_test(1_735_689_600_000),
                );
                evidence
            },
            ..observation(&key, 1, 3)
        };
        assert_eq!(
            turn(&mut log, &mut builder, &mut snapshot, below),
            Ok(CloudWatchIntakeOutcome::Published)
        );
        let findings = cloudwatch_subject_findings(&log, &key);
        assert_eq!(findings.len(), 1);
        assert_eq!(
            findings[0].envelope().amount_basis(),
            AmountBasis::KnownZero
        );
        assert_eq!(
            builder
                .section("cloudwatch")
                .map(|section| section.status()),
            Some(SectionStatus::Complete)
        );
        assert_eq!(
            findings[0].envelope().coverage_class(),
            CoverageClass::Fresh
        );
        assert_eq!(findings[0].envelope().reason_code(), ReasonCode::None);
        assert_eq!(
            current_savings_recommendation(
                &builder,
                &below,
                "cloudwatch",
                &mut amount_buffer,
                "USD",
                BillingPeriod::Monthly,
            ),
            Err(CloudWatchProjectionError::NoPricedAmount)
        );
    }

    #[test]
    fn exclusion_revokes_prior_price_and_recovery_is_singular() {
        let key = key();
        let mut log = FindingLog::new();
        let mut priced_snapshot = Vec::new();
        let mut excluded_snapshot = Vec::new();
        let mut recovered_snapshot = Vec::new();
        let mut amount_buffer = String::new();
        let mut builder = ViewBuilder::new();
        let priced = observation(&key, 1, 3);
        assert_eq!(
            turn(&mut log, &mut builder, &mut priced_snapshot, priced),
            Ok(CloudWatchIntakeOutcome::Published)
        );
        // Protected resources are excluded; the current finding carries no
        // savings, so the earlier paid-alarm amount cannot remain claimable.
        let excluded = CloudWatchObservation {
            evidence: CloudWatchEvidence {
                protection: Some(true),
                ..alarm_evidence(3)
            },
            ..observation(&key, 2, 3)
        };
        assert_eq!(
            turn(&mut log, &mut builder, &mut excluded_snapshot, excluded),
            Ok(CloudWatchIntakeOutcome::NoMatch)
        );
        assert_eq!(log.entries().len(), 2);
        assert_eq!(
            current_savings_recommendation(
                &builder,
                &excluded,
                "cloudwatch",
                &mut amount_buffer,
                "USD",
                BillingPeriod::Monthly,
            ),
            Err(CloudWatchProjectionError::Intake(
                CloudWatchIntakeError::NoMatch
            ))
        );
        let recovery = observation(&key, 3, 1);
        assert_eq!(
            turn(&mut log, &mut builder, &mut recovered_snapshot, recovery),
            Ok(CloudWatchIntakeOutcome::Replaced)
        );
        let current = must(current_savings_recommendation(
            &builder,
            &recovery,
            "cloudwatch",
            &mut amount_buffer,
            "USD",
            BillingPeriod::Monthly,
        ));
        assert_eq!(current.amount().map(|amount| amount.as_str()), Some("10"));
        assert_eq!(cloudwatch_subject_findings(&log, &key).len(), 1);
        let view = builder.finish();
        assert_eq!(view.sections().len(), 1);
        assert_eq!(view.historical_sections().len(), 2);
    }

    #[test]
    fn stale_resolved_quote_is_recorded_without_savings() {
        let key = key();
        let mut log = FindingLog::new();
        let stale = CloudWatchObservation {
            observed_at_ms: 1_735_776_000_000,
            ..observation(&key, 1, 3)
        };
        assert_eq!(
            record_cloudwatch_observation(&mut log, stale),
            Ok(CloudWatchIntakeOutcome::NotAssessed(
                NotAssessedReason::MissingRate
            )),
        );
        assert_eq!(log.entries().len(), 1);
        assert_eq!(
            log.entries()
                .first()
                .map(|entry| entry.envelope().coverage_class()),
            Some(CoverageClass::Fresh)
        );
        assert_eq!(
            log.entries()
                .first()
                .map(|entry| entry.envelope().amount_basis()),
            Some(AmountBasis::Uncertain { usd_micros: 0 })
        );
        assert_eq!(
            log.entries()
                .first()
                .map(|entry| entry.envelope().reason_code()),
            Some(ReasonCode::None)
        );
    }

    #[test]
    fn quote_region_mismatch_is_recorded_unpriced_and_recovers() {
        let key = must(cloudwatch_resource_key(
            "123456789012",
            "eu-west-1",
            "AWS::CloudWatch::Alarm",
            "alarm-1",
        ));
        let mut log = FindingLog::new();
        let mismatched = observation(&key, 1, 3);
        assert_eq!(
            record_cloudwatch_observation(&mut log, mismatched),
            Ok(CloudWatchIntakeOutcome::NotAssessed(
                NotAssessedReason::MissingRate
            )),
        );
        assert_eq!(log.entries().len(), 1);
        assert_eq!(
            log.entries()
                .first()
                .map(|entry| entry.envelope().amount_basis()),
            Some(AmountBasis::Uncertain { usd_micros: 0 })
        );

        let recovered = CloudWatchObservation {
            period: 2,
            evidence: {
                let mut evidence = alarm_evidence(3);
                evidence.rate_quote = Some(
                    crate::waste::wcloudwatch03::CloudWatchRateQuote::test_fixture(
                        CheckId::OrphanedPaidAlarms,
                        "eu-west-1",
                        10_000_000,
                    ),
                );
                evidence
            },
            ..mismatched
        };
        assert_eq!(
            record_cloudwatch_observation(&mut log, recovered),
            Ok(CloudWatchIntakeOutcome::Published),
        );
        assert_eq!(log.entries().len(), 2);
    }

    #[test]
    fn projection_rejects_non_usd_without_creating_a_recommendation() {
        let key = key();
        let mut log = FindingLog::new();
        let mut snapshot = Vec::new();
        let mut amount = String::new();
        let mut builder = ViewBuilder::new();
        let good = observation(&key, 1, 3);
        assert_eq!(
            turn(&mut log, &mut builder, &mut snapshot, good),
            Ok(CloudWatchIntakeOutcome::Published)
        );
        assert!(matches!(
            current_savings_recommendation(
                &builder,
                &good,
                "cloudwatch",
                &mut amount,
                "EUR",
                BillingPeriod::Monthly,
            ),
            Err(CloudWatchProjectionError::UnsupportedCurrency),
        ));
    }

    #[test]
    fn invalid_quote_authority_is_rejected_and_recovery_preserves_price() {
        let key = key();
        let mut log = FindingLog::new();
        let mut invalid = observation(&key, 1, 3);
        let mut bad_evidence = invalid.evidence;
        let has_quote = bad_evidence.rate_quote.is_some();
        assert!(has_quote, "fixture quote is present");
        let quote_result = bad_evidence.rate_quote.ok_or("fixture quote is present");
        assert!(quote_result.is_ok(), "fixture quote is present");
        let Ok(mut quote) = quote_result else {
            std::process::abort();
        };
        quote.currency = *b"EUR";
        bad_evidence.rate_quote = Some(quote);
        invalid.evidence = bad_evidence;
        assert_eq!(
            record_cloudwatch_observation(&mut log, invalid),
            Ok(CloudWatchIntakeOutcome::NotAssessed(
                NotAssessedReason::MissingRate
            )),
        );
        assert_eq!(log.entries().len(), 1);

        let recovered = observation(&key, 2, 3);
        assert_eq!(
            record_cloudwatch_observation(&mut log, recovered),
            Ok(CloudWatchIntakeOutcome::Published),
        );
        assert_eq!(log.entries().len(), 2);
    }

    #[test]
    fn price_failure_reason_survives_intake_and_valid_quote_recovers() {
        let key = key();
        let mut log = FindingLog::new();
        let mut replaced_snapshot: Vec<Finding> = Vec::new();
        let mut builder = ViewBuilder::new();
        let mut evidence = alarm_evidence(3);
        evidence.rate_quote = None;
        evidence.rate_failure =
            Some(crate::waste::wcloudwatch03::CloudWatchPriceFailure::CurrencyAbsent);
        assert_eq!(
            record_cloudwatch_observation(
                &mut log,
                CloudWatchObservation {
                    evidence,
                    ..observation(&key, 1, 3)
                },
            ),
            Ok(CloudWatchIntakeOutcome::NotAssessed(
                NotAssessedReason::PriceUnavailable(
                    crate::waste::wcloudwatch03::CloudWatchPriceFailure::CurrencyAbsent,
                )
            )),
        );
        assert_eq!(log.entries().len(), 1);

        let recovered = observation(&key, 2, 3);
        assert_eq!(
            turn(&mut log, &mut builder, &mut replaced_snapshot, recovered),
            Ok(CloudWatchIntakeOutcome::Published),
        );
        assert_eq!(log.entries().len(), 2);
    }

    #[test]
    fn insufficient_evidence_is_not_assessed_without_a_savings_amount() {
        let key = key();
        let mut log = FindingLog::new();
        let mut snapshot = Vec::new();
        let mut builder = ViewBuilder::new();
        let mut evidence = alarm_evidence(3);
        evidence.rate_quote = None;
        let unpriced = CloudWatchObservation {
            evidence,
            ..observation(&key, 1, 3)
        };
        assert_eq!(
            turn(&mut log, &mut builder, &mut snapshot, unpriced,),
            Ok(CloudWatchIntakeOutcome::NotAssessed(
                NotAssessedReason::MissingRate
            ))
        );
        assert_eq!(log.entries().len(), 1);
        assert_eq!(
            log.entries()
                .first()
                .map(|entry| entry.envelope().amount_basis()),
            Some(AmountBasis::Uncertain { usd_micros: 0 })
        );
        assert_eq!(
            log.entries()
                .first()
                .map(|entry| entry.envelope().reason_code()),
            Some(ReasonCode::None)
        );
        assert_eq!(
            builder
                .section("cloudwatch")
                .map(|section| section.findings().len()),
            Some(1)
        );
        assert_eq!(
            current_savings_recommendation(
                &builder,
                &unpriced,
                "cloudwatch",
                &mut String::new(),
                "USD",
                BillingPeriod::Monthly,
            ),
            Err(CloudWatchProjectionError::Intake(
                CloudWatchIntakeError::NotAssessed(NotAssessedReason::MissingRate),
            ))
        );
        let view = builder.finish();
        assert_eq!(view.sections().len(), 1);
        assert_eq!(view.historical_sections().len(), 0);
    }

    #[test]
    fn protection_exclusion_is_absent_not_a_zero_savings_finding() {
        let key = key();
        let mut log = FindingLog::new();
        let mut builder = ViewBuilder::new();
        let mut evidence = alarm_evidence(3);
        let mut priced_snapshot: Vec<Finding> = Vec::new();
        let mut protected_snapshot: Vec<Finding> = Vec::new();
        let mut recovery_snapshot: Vec<Finding> = Vec::new();
        let priced = observation(&key, 1, 3);
        assert_eq!(
            turn(&mut log, &mut builder, &mut priced_snapshot, priced),
            Ok(CloudWatchIntakeOutcome::Published)
        );
        evidence.protection = Some(true);
        let protected = CloudWatchObservation {
            evidence,
            ..observation(&key, 2, 3)
        };
        assert_eq!(
            turn(&mut log, &mut builder, &mut protected_snapshot, protected,),
            Ok(CloudWatchIntakeOutcome::NoMatch)
        );
        assert_eq!(log.entries().len(), 2);
        assert_ne!(
            log.entries()
                .first()
                .map(|entry| entry.envelope().amount_basis()),
            Some(AmountBasis::Absent)
        );
        assert_eq!(
            log.entries()
                .last()
                .map(|entry| entry.envelope().amount_basis()),
            Some(AmountBasis::Absent)
        );
        assert_eq!(cloudwatch_subject_findings(&log, &key).len(), 1);
        let recovery = observation(&key, 3, 1);
        assert_eq!(
            turn(&mut log, &mut builder, &mut recovery_snapshot, recovery),
            Ok(CloudWatchIntakeOutcome::Replaced)
        );
        let mut amount = String::new();
        let current = must(current_savings_recommendation(
            &builder,
            &recovery,
            "cloudwatch",
            &mut amount,
            "USD",
            BillingPeriod::Monthly,
        ));
        assert_eq!(current.amount().map(|amount| amount.as_str()), Some("10"));
        let view = builder.finish();
        assert_eq!(view.sections().len(), 1);
    }

    #[test]
    fn projection_never_falls_back_to_history() {
        let key = key();
        let mut log = FindingLog::new();
        let mut snapshot = Vec::new();
        let mut amount_buffer = String::new();
        let mut builder = ViewBuilder::new();
        let first = observation(&key, 1, 3);
        assert_eq!(
            turn(&mut log, &mut builder, &mut snapshot, first),
            Ok(CloudWatchIntakeOutcome::Published)
        );
        // Asking for a period the current section does not carry fails instead
        // of matching the historical finding the generic matcher would find.
        let stale = observation(&key, 9, 3);
        assert_eq!(
            current_savings_recommendation(
                &builder,
                &stale,
                "cloudwatch",
                &mut amount_buffer,
                "USD",
                BillingPeriod::Monthly,
            ),
            Err(CloudWatchProjectionError::FindingNotFound)
        );
    }

    #[test]
    fn usd_rendering_is_bounded_and_decimal() {
        assert_eq!(usd_string(0).as_deref(), Ok("0"));
        assert_eq!(usd_string(30_000_000).as_deref(), Ok("30"));
        assert_eq!(usd_string(12_500_000).as_deref(), Ok("12.5"));
        assert_eq!(usd_string(1).as_deref(), Ok("0.000001"));
        assert_eq!(usd_string(1_230_000).as_deref(), Ok("1.23"));
        assert_eq!(usd_string(u64::MAX).as_deref(), Ok("18446744073709.551615"));
    }

    #[test]
    fn rule_ids_map_per_check_and_are_stable() {
        assert_eq!(rule_id_for(CheckId::UnusedCustomMetrics), METRIC_RULE_ID);
        assert_eq!(rule_id_for(CheckId::OrphanedPaidAlarms), ALARM_RULE_ID);
        assert_eq!(METRIC_RULE_ID, b"wcloudwatch03.unused_custom_metrics");
        assert_eq!(ALARM_RULE_ID, b"wcloudwatch03.orphaned_paid_alarms");
    }

    #[test]
    fn conflicting_amounts_for_same_identity_are_rejected_atomically() {
        let key = key();
        let mut log = FindingLog::new();
        let mut priced_snapshot: Vec<Finding> = Vec::new();
        let mut amount_buffer = String::new();
        let mut builder = ViewBuilder::new();
        let priced = observation(&key, 1, 3);
        assert_eq!(
            turn(&mut log, &mut builder, &mut priced_snapshot, priced),
            Ok(CloudWatchIntakeOutcome::Published)
        );
        // Same identity, different classified amount: rejected before the
        // builder is touched, so the published section and its price survive.
        let conflicting = CloudWatchObservation {
            evidence: alarm_evidence(4),
            evidence_reference: EvidenceReference::from_bytes([13u8; 32]),
            ..observation(&key, 1, 3)
        };
        assert_eq!(
            record_cloudwatch_observation(&mut log, conflicting),
            Err(CloudWatchIntakeError::ConflictingObservation)
        );
        assert_eq!(
            log.entries().len(),
            1,
            "conflict rejects before any mutation"
        );
        let current = must(current_savings_recommendation(
            &builder,
            &priced,
            "cloudwatch",
            &mut amount_buffer,
            "USD",
            BillingPeriod::Monthly,
        ));
        assert_eq!(current.amount().map(|amount| amount.as_str()), Some("30"));
        let view = builder.finish();
        assert_eq!(view.sections().len(), 1);
        assert_eq!(view.historical_sections().len(), 0);
    }

    #[test]
    fn same_value_replay_is_idempotent() {
        let key = key();
        let mut log = FindingLog::new();
        let mut snapshot = Vec::new();
        let mut amount_buffer = String::new();
        let mut builder = ViewBuilder::new();
        let same = observation(&key, 1, 3);
        assert_eq!(
            turn(&mut log, &mut builder, &mut snapshot, same),
            Ok(CloudWatchIntakeOutcome::Published)
        );
        let replay = CloudWatchObservation {
            evidence_reference: EvidenceReference::from_bytes([14u8; 32]),
            ..observation(&key, 1, 3)
        };
        assert_eq!(
            record_cloudwatch_observation(&mut log, replay),
            Ok(CloudWatchIntakeOutcome::Duplicate)
        );
        assert_eq!(log.entries().len(), 1, "replay adds no second finding");
        let invalid_replay = CloudWatchObservation {
            evidence_source: b"",
            ..replay
        };
        assert!(matches!(
            record_cloudwatch_observation(&mut log, invalid_replay),
            Err(CloudWatchIntakeError::Fact(_))
        ));
        assert_eq!(
            log.entries().len(),
            1,
            "invalid replay cannot bypass validation"
        );
        let current = must(current_savings_recommendation(
            &builder,
            &same,
            "cloudwatch",
            &mut amount_buffer,
            "USD",
            BillingPeriod::Monthly,
        ));
        assert_eq!(current.amount().map(|amount| amount.as_str()), Some("30"));
        let view = builder.finish();
        assert_eq!(view.sections().len(), 1);
        assert_eq!(view.historical_sections().len(), 0);
    }

    #[test]
    fn both_ids_project_from_one_subject_section() {
        let account_key = must(cloudwatch_resource_key(
            "123456789012",
            "us-east-1",
            "AWS::CloudWatch::Alarm",
            "alarm-both",
        ));
        let mut log = FindingLog::new();
        let mut metric_snapshot = Vec::new();
        let mut alarm_snapshot = Vec::new();
        let mut metric_text = String::new();
        let mut alarm_text = String::new();
        let mut builder = ViewBuilder::new();
        let metric_obs = CloudWatchObservation {
            check: CheckId::UnusedCustomMetrics,
            evidence: CloudWatchEvidence {
                resource_kind: crate::waste::wcloudwatch03::ResourceKind::CustomMetric,
                namespace_class: crate::waste::wcloudwatch03::NamespaceClass::CustomNamespace,
                unused_metric_count: 40,
                datapoints: Some(0),
                metric_reads: Some(0),
                dashboard_references: Some(0),
                metric_queries: Some(0),
                dependency_references: Some(0),
                alarm_kind: None,
                alarm_metric_present: None,
                alarm_target_exists: None,
                required_notification: None,
                orphaned_alarm_count: None,
                lookback_days: Some(90),
                rate_quote: Some(
                    crate::waste::wcloudwatch03::CloudWatchRateQuote::test_fixture(
                        CheckId::UnusedCustomMetrics,
                        "us-east-1",
                        2_000_000,
                    ),
                ),
                rate_failure: None,
                protection: Some(false),
                retention_days: Some(1),
            },
            ..observation(&account_key, 1, 3)
        };
        let alarm_obs = observation(&account_key, 1, 3);
        assert_eq!(
            turn(&mut log, &mut builder, &mut metric_snapshot, metric_obs),
            Ok(CloudWatchIntakeOutcome::Published)
        );
        assert_eq!(
            turn(&mut log, &mut builder, &mut alarm_snapshot, alarm_obs),
            Ok(CloudWatchIntakeOutcome::Replaced)
        );
        assert_eq!(
            log.entries().len(),
            2,
            "one finding per rule ID and subject"
        );
        let recommendations = must(current_savings_recommendations(
            &builder,
            [metric_obs, alarm_obs],
            "cloudwatch",
            [&mut metric_text, &mut alarm_text],
            "USD",
            BillingPeriod::Monthly,
        ));
        assert_eq!(recommendations.len(), 2);
        let amounts: Vec<Option<&str>> = recommendations
            .iter()
            .map(|r| r.amount().map(|a| a.as_str()))
            .collect();
        assert_eq!(amounts, vec![Some("80"), Some("30")]);
        let view = builder.finish();
        assert_eq!(view.sections().len(), 1);
    }

    #[test]
    fn both_ids_projection_fails_closed_when_one_id_is_missing() {
        let key = key();
        let mut log = FindingLog::new();
        let mut snapshot = Vec::new();
        let mut metric_buffer = String::new();
        let mut alarm_buffer = String::new();
        let mut builder = ViewBuilder::new();
        let alarm_obs = observation(&key, 1, 3);
        assert_eq!(
            turn(&mut log, &mut builder, &mut snapshot, alarm_obs),
            Ok(CloudWatchIntakeOutcome::Published)
        );
        // The metric rule is not in the section: refusing the whole
        // projection is fail closed, never a partial single-ID result.
        let metric_obs = CloudWatchObservation {
            check: CheckId::UnusedCustomMetrics,
            evidence: CloudWatchEvidence {
                resource_kind: crate::waste::wcloudwatch03::ResourceKind::CustomMetric,
                namespace_class: crate::waste::wcloudwatch03::NamespaceClass::CustomNamespace,
                unused_metric_count: 40,
                datapoints: Some(0),
                metric_reads: Some(0),
                dashboard_references: Some(0),
                metric_queries: Some(0),
                dependency_references: Some(0),
                alarm_kind: None,
                alarm_metric_present: None,
                alarm_target_exists: None,
                required_notification: None,
                orphaned_alarm_count: None,
                lookback_days: Some(90),
                rate_quote: Some(
                    crate::waste::wcloudwatch03::CloudWatchRateQuote::test_fixture(
                        CheckId::UnusedCustomMetrics,
                        "us-east-1",
                        2_000_000,
                    ),
                ),
                rate_failure: None,
                protection: Some(false),
                retention_days: Some(1),
            },
            ..observation(&key, 1, 3)
        };
        assert_eq!(
            current_savings_recommendations(
                &builder,
                [metric_obs, alarm_obs],
                "cloudwatch",
                [&mut metric_buffer, &mut alarm_buffer],
                "USD",
                BillingPeriod::Monthly,
            ),
            Err(CloudWatchProjectionError::FindingNotFound)
        );
    }
}
