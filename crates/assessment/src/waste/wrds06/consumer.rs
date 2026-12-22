//! Current-only RDS savings projection backed by exact managed-database offers.
//! No finding, rate or resource identity is synthesized by this boundary.
use crate::evidence::fact::StableId;
use crate::evidence::view::{AssessmentView, FindingView};
use crate::ops::rds_cost::{RdsManagedDbEvidence, resolve_rds_managed_db};
use crate::prices::p01::{Currency, Unit};
use crate::prices::p02::{PriceIndex, PriceInstant};
use crate::prices::p07::{Deployment, ManagedDbQuery, price_managed_db};
use crate::report::csv::savings::{
    BillingPeriod, MAX_SAVINGS_CSV_OUTPUT_BYTES, MAX_SAVINGS_RECOMMENDATIONS, SAVINGS_CSV_HEADER,
    SavingsRecommendationInput, encode_savings_csv,
};
use crate::report::redaction::ShareSafeReport;
use sha2::Digest;

use super::{CheckId, ClassRates, Classification};

#[derive(Debug, PartialEq, Eq, thiserror::Error)]
pub enum SavingsProjectionError {
    #[error("finding is not bound to the current assessment")]
    NotCurrentFinding,
    #[error("finding rule or RDS resource kind does not match the selected check")]
    FindingRuleMismatch,
    #[error("finding provenance cannot be bound to a current RDS subject")]
    InvalidEvidenceBinding,
    #[error("savings projection has {actual} entries, max {max}")]
    TooManyRows { actual: usize, max: usize },
    #[error("conflicting duplicate evidence for the same RDS subject and check")]
    DuplicateBinding,
    #[error("savings CSV output size cannot be represented")]
    OutputTooLarge,
    #[error("classification cannot be projected as savings: {0:?}")]
    NotPriced(Classification),
    #[error("managed database quote requests are not bound to the same RDS workload")]
    InvalidPriceQuery,
    #[error("managed database quote is not an exact current USD instance-hour price")]
    Unpriced,
    #[error("savings amount cannot be represented")]
    AmountNotRepresentable,
    #[error(transparent)]
    Projection(#[from] crate::report::csv::savings::SavingsProjectionError),
}

/// RDS evidence bound to the finding's inventory identity, retained provenance,
/// and period; generic provenance does not authenticate usage measurements.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct BoundRdsEvidence {
    evidence: super::RdsEvidence,
    check: CheckId,
    stable_id: crate::evidence::fact::StableId,
    finding_period: u64,
    observed_at_ms: u64,
    price_binding_digest: Option<[u8; 32]>,
    deployed_resource_digest: [u8; 32],
    evidence_source_digest: [u8; 32],
    evidence_reference: crate::evidence::fact::EvidenceReference,
}

impl BoundRdsEvidence {
    pub fn from_finding(
        view: &AssessmentView<'_>,
        check: CheckId,
        finding: FindingView<'_>,
        _caller_evidence: super::RdsEvidence,
        _index: &PriceIndex,
        price_evidence: CheckPriceEvidence<'_>,
    ) -> Result<Self, SavingsProjectionError> {
        if ordinal(view, finding).is_none() {
            return Err(SavingsProjectionError::NotCurrentFinding);
        }
        let _queries = resolve_price_queries(check, finding, price_evidence)?;
        let entry = finding.finding();
        let provenance = entry.selected_provenance();
        let observed_at_ms = entry.envelope().observed_at_ms();
        let reference = provenance.evidence_reference();
        if entry.rule_id() != check.finding_rule_id()
            || finding.resource().kind.as_str() != "AWS::RDS::DBInstance"
            || entry.subject_key() != finding.resource().id.as_str().as_bytes()
        {
            return Err(SavingsProjectionError::FindingRuleMismatch);
        }
        if entry.period() == 0
            || observed_at_ms == 0
            || !evidence_scope_matches(provenance.observation().context().scope(), finding)
            || provenance.source().is_empty()
            || provenance.observation().context().eligibility()
                != crate::evidence::fact::Eligibility::Eligible
            || provenance.observation().coverage_class()
                != crate::evidence::fact::CoverageClass::Fresh
            || provenance.observation().observed_at_ms() != observed_at_ms
            || reference.as_bytes().iter().all(|byte| *byte == 0)
            || entry.provenance().iter().enumerate().any(|(index, prior)| {
                entry.provenance()[..index]
                    .iter()
                    .any(|seen| seen.evidence_reference() == prior.evidence_reference())
            })
            || !entry
                .provenance()
                .iter()
                .any(|retained| retained == provenance)
        {
            return Err(SavingsProjectionError::InvalidEvidenceBinding);
        }
        // Generic provenance lacks an authenticated RDS usage payload. Ignore
        // caller assertions, retain only policy identity, and make the missing
        // observation window explicit so no usage value can authorize savings.
        let evidence = super::RdsEvidence {
            lookback_hours: None,
            observed_running_hours: None,
            extended_support_observed: false,
            generation_class: super::GenerationClass::Unknown,
        };
        Ok(Self {
            evidence,
            check,
            stable_id: finding.stable_id(),
            finding_period: entry.period(),
            observed_at_ms,
            price_binding_digest: None,
            deployed_resource_digest: *finding.resource().digest().as_bytes(),
            evidence_source_digest: sha2::Sha256::digest(entry.evidence_source()).into(),
            evidence_reference: reference,
        })
    }

    /// Test-fixture binding for focused internal policy tests.
    #[cfg(test)]
    pub(super) fn bind(
        check: CheckId,
        finding: FindingView<'_>,
        evidence: super::RdsEvidence,
    ) -> Self {
        let provenance = finding.finding().selected_provenance();
        Self {
            evidence,
            check,
            stable_id: finding.stable_id(),
            finding_period: finding.finding().period(),
            observed_at_ms: finding.finding().envelope().observed_at_ms(),
            price_binding_digest: None,
            deployed_resource_digest: *finding.resource().digest().as_bytes(),
            evidence_source_digest: sha2::Sha256::digest(finding.finding().evidence_source())
                .into(),
            evidence_reference: provenance.evidence_reference(),
        }
    }
}

fn evidence_scope_matches(
    scope: crate::evidence::fact::ResourceScope,
    finding: FindingView<'_>,
) -> bool {
    let crate::evidence::fact::ResourceScope::Known(scope) = scope else {
        return false;
    };
    scope
        .as_bytes()
        .strip_prefix(b"aws/")
        .is_some_and(|account| account == finding.resource().account.as_str().as_bytes())
}

#[derive(Clone, Copy, Debug)]
pub struct CheckPriceEvidence<'a> {
    /// Ordinary instance offer used to verify the premium base context.
    pub base: Option<RdsManagedDbEvidence<'a>>,
    /// Premium component or currently paid previous-generation offer.
    pub adverse: RdsManagedDbEvidence<'a>,
    /// Current-generation comparison offer.
    pub current: Option<RdsManagedDbEvidence<'a>>,
}

fn resolve_price_evidence<'a>(
    finding: FindingView<'_>,
    evidence: RdsManagedDbEvidence<'a>,
) -> Result<ManagedDbQuery<'a>, SavingsProjectionError> {
    if evidence.resource != finding.resource() {
        return Err(SavingsProjectionError::InvalidPriceQuery);
    }
    resolve_rds_managed_db(evidence).map_err(|_| SavingsProjectionError::InvalidPriceQuery)
}

fn resolve_price_queries<'a>(
    check: CheckId,
    finding: FindingView<'_>,
    evidence: CheckPriceEvidence<'a>,
) -> Result<CheckPriceQueries<'a>, SavingsProjectionError> {
    let base = evidence
        .base
        .map(|binding| resolve_price_evidence(finding, binding))
        .transpose()?;
    let adverse = resolve_price_evidence(finding, evidence.adverse)?;
    let current = evidence
        .current
        .map(|binding| resolve_price_evidence(finding, binding))
        .transpose()?;
    match (check, base, current) {
        (CheckId::ExtendedSupportPremium, Some(base), None) => Ok(CheckPriceQueries {
            base,
            adverse,
            current: adverse,
        }),
        (CheckId::PreviousGenerationDelta, None, Some(current)) => Ok(CheckPriceQueries {
            base: adverse,
            adverse,
            current,
        }),
        _ => Err(SavingsProjectionError::InvalidPriceQuery),
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct CheckPriceQueries<'a> {
    /// Ordinary instance rate required to establish the base context of a
    /// premium finding. Used only for `ExtendedSupportPremium`.
    pub base: ManagedDbQuery<'a>,
    /// Extended-support premium component or previous-generation paid rate.
    pub adverse: ManagedDbQuery<'a>,
    /// Current-generation comparison rate. Used only for `PreviousGenerationDelta`.
    pub current: ManagedDbQuery<'a>,
}

/// One policy's result tied to the exact current finding identity.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct SavingsRowOutcome {
    pub check: CheckId,
    pub finding_id: StableId,
    pub classification: Classification,
}

/// Atomic CSV projection and typed outcomes for each unique accepted finding.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SavingsBatchOutcome {
    pub csv: String,
    pub rows: Vec<SavingsRowOutcome>,
}

fn ordinal(view: &AssessmentView<'_>, requested: FindingView<'_>) -> Option<u32> {
    let position = view.findings().position(|candidate| {
        candidate.stable_id() == requested.stable_id()
            && candidate.finding() == requested.finding()
            && candidate.resource() == requested.resource()
            && candidate.rank() == requested.rank()
            && candidate.finding().period() == requested.finding().period()
            && candidate
                .finding()
                .selected_provenance()
                .evidence_reference()
                == requested
                    .finding()
                    .selected_provenance()
                    .evidence_reference()
    })?;
    u32::try_from(position).ok()
}

fn observed_instant(finding: FindingView<'_>) -> Result<PriceInstant, SavingsProjectionError> {
    let seconds = i64::try_from(finding.finding().envelope().observed_at_ms() / 1_000)
        .map_err(|_| SavingsProjectionError::Unpriced)?;
    let observed = time::OffsetDateTime::from_unix_timestamp(seconds)
        .map_err(|_| SavingsProjectionError::Unpriced)?;
    let date = crate::prices::p01::PriceDate::new(
        u16::try_from(observed.year()).map_err(|_| SavingsProjectionError::Unpriced)?,
        u8::from(observed.month()),
        u8::try_from(observed.day()).map_err(|_| SavingsProjectionError::Unpriced)?,
    )
    .map_err(|_| SavingsProjectionError::Unpriced)?;
    Ok(PriceInstant::midnight(date))
}

fn kind_and_deployment(finding: FindingView<'_>, query: ManagedDbQuery<'_>) -> bool {
    finding.resource().kind.as_str() == "AWS::RDS::DBInstance"
        && matches!(
            query.deployment,
            Deployment::Instance | Deployment::MultiAzInstance
        )
}

fn same_workload(left: ManagedDbQuery<'_>, right: ManagedDbQuery<'_>) -> bool {
    left.engine == right.engine
        && left.deployment == right.deployment
        && left.region == right.region
        && left.cores == right.cores
        && left.support_start_seconds == right.support_start_seconds
        && left.support_end_seconds == right.support_end_seconds
        && left.at == right.at
}

fn hourly_micros(
    index: &PriceIndex,
    finding: FindingView<'_>,
    query: ManagedDbQuery<'_>,
    lookback_hours: i128,
) -> Result<i128, SavingsProjectionError> {
    if query.region != &finding.resource().region
        || !index
            .partition()
            .accepts_region(finding.resource().region.as_str())
        || index.region() != query.region
        || !kind_and_deployment(finding, query)
        || query.currency != Currency::USD
        || query.support_start_seconds < 0
    {
        return Err(SavingsProjectionError::InvalidPriceQuery);
    }
    let expected_seconds = lookback_hours
        .checked_mul(3_600)
        .and_then(|hours| i64::try_from(hours).ok())
        .and_then(|hours| query.support_start_seconds.checked_add(hours))
        .ok_or(SavingsProjectionError::Unpriced)?;
    if query.support_end_seconds != expected_seconds {
        return Err(SavingsProjectionError::InvalidPriceQuery);
    }
    let observed = observed_instant(finding)?.date();
    let quote_date = query.at.date();
    let quote_period = u64::from(quote_date.year()) * 100 + u64::from(quote_date.month());
    if quote_date > observed || quote_period != finding.finding().period() {
        return Err(SavingsProjectionError::InvalidPriceQuery);
    }
    let quote = price_managed_db(index, query).map_err(|_| SavingsProjectionError::Unpriced)?;
    let rate = quote
        .rate()
        .as_rate()
        .ok_or(SavingsProjectionError::Unpriced)?;
    let scaled = rate.amount().scaled_units();
    let basis_multiplier = match quote.hour_basis() {
        crate::prices::p07::HourBasis::Instance => 1i128,
        crate::prices::p07::HourBasis::Vcpu => i128::from(query.cores),
    };
    let per_instance_rate = super::flux_core::per_instance_rate_micros(scaled, basis_multiplier)
        .ok_or(SavingsProjectionError::Unpriced)?;
    let expected_usage_hours_scaled =
        super::flux_core::quote_usage_hours_scaled(lookback_hours, basis_multiplier)
            .ok_or(SavingsProjectionError::Unpriced)?;
    if !std::ptr::eq(quote.source(), index)
        || rate.unit() != Unit::Hours
        || rate.amount().currency() != Currency::USD
        || quote.usage_hours_scaled() != expected_usage_hours_scaled
        || quote.rate_date() > index.source_date()
        || index.source_sha256() == &[0; 32]
        || scaled <= 0
        || scaled % 10_000 != 0
        || !super::flux_core::quote_amount_matches(
            scaled,
            quote.usage_hours_scaled(),
            quote.amount().scaled_units(),
        )
    {
        return Err(SavingsProjectionError::Unpriced);
    }
    let effective = rate.rate_date();
    if effective > observed || index.source_date() > observed {
        return Err(SavingsProjectionError::Unpriced);
    }
    Ok(per_instance_rate)
}

fn price_binding_digest(
    check: CheckId,
    index: &PriceIndex,
    queries: CheckPriceQueries<'_>,
    rates: ClassRates,
) -> [u8; 32] {
    let mut digest = sha2::Sha256::new();
    digest.update(check.as_str().as_bytes());
    digest.update(index.source_sha256());
    for query in [queries.base, queries.adverse, queries.current] {
        digest.update(query.engine.indexed().as_bytes());
        digest.update(query.deployment.indexed().as_bytes());
        digest.update(query.region.as_str().as_bytes());
        digest.update(query.sku.as_bytes());
        digest.update(query.dimension_code.as_bytes());
        digest.update(query.cores.to_be_bytes());
        digest.update(query.support_start_seconds.to_be_bytes());
        digest.update(query.support_end_seconds.to_be_bytes());
        digest.update(query.at.date().year().to_be_bytes());
        digest.update(query.at.date().month().to_be_bytes());
        digest.update(query.at.date().day().to_be_bytes());
    }
    for rate in [
        rates.base_rate_per_hour,
        rates.premium_rate_per_hour,
        rates.previous_rate_per_hour,
        rates.current_rate_per_hour,
    ] {
        match rate {
            Some(value) => {
                digest.update([1]);
                digest.update(value.to_be_bytes());
            }
            None => digest.update([0]),
        }
    }
    digest.finalize().into()
}

fn amount_text(amount: i128) -> Result<String, SavingsProjectionError> {
    if amount <= 0 {
        return Err(SavingsProjectionError::AmountNotRepresentable);
    }
    let whole = amount / 1_000_000;
    let fraction = u64::try_from(amount % 1_000_000)
        .map_err(|_| SavingsProjectionError::AmountNotRepresentable)?;
    let mut digits = 1usize;
    let mut rest = whole / 10;
    while rest > 0 {
        digits = digits
            .checked_add(1)
            .ok_or(SavingsProjectionError::AmountNotRepresentable)?;
        rest /= 10;
    }
    let capacity = digits
        .checked_add(7)
        .filter(|size| *size <= crate::report::csv::savings::MAX_SAVINGS_AMOUNT_BYTES)
        .ok_or(SavingsProjectionError::AmountNotRepresentable)?;
    let mut text = String::new();
    text.try_reserve_exact(capacity)
        .map_err(|_| SavingsProjectionError::AmountNotRepresentable)?;
    use std::fmt::Write;
    write!(text, "{whole}.{fraction:06}")
        .map_err(|_| SavingsProjectionError::AmountNotRepresentable)?;
    Ok(text)
}

/// One caller-supplied projection binding. The finding and deployed evidence
/// stay attached to the selected check and exact price queries.
pub type SavingsProjectionRow<'a, 'view> = (
    CheckId,
    FindingView<'view>,
    BoundRdsEvidence,
    CheckPriceQueries<'a>,
    i128,
);

/// Resolve the active check's exact RDS price evidence, classify through the
/// production decision, and project only a current, cost-consented finding.
pub fn project_savings_row(
    check: CheckId,
    view: &AssessmentView<'_>,
    safe_report: &ShareSafeReport<'_>,
    finding: FindingView<'_>,
    evidence: BoundRdsEvidence,
    index: &PriceIndex,
    queries: CheckPriceQueries<'_>,
    threshold: i128,
) -> Result<String, SavingsProjectionError> {
    project_savings_row_outcome(
        check,
        view,
        safe_report,
        finding,
        evidence,
        index,
        queries,
        threshold,
    )
    .map(|(csv, _)| csv)
}

fn project_savings_row_outcome(
    check: CheckId,
    view: &AssessmentView<'_>,
    safe_report: &ShareSafeReport<'_>,
    finding: FindingView<'_>,
    evidence: BoundRdsEvidence,
    index: &PriceIndex,
    queries: CheckPriceQueries<'_>,
    threshold: i128,
) -> Result<(String, Classification), SavingsProjectionError> {
    let report_id = ordinal(view, finding).ok_or(SavingsProjectionError::NotCurrentFinding)?;
    let expected_digest = *finding.resource().digest().as_bytes();
    if evidence.deployed_resource_digest != expected_digest {
        return Err(SavingsProjectionError::FindingRuleMismatch);
    }
    let provenance = finding.finding().selected_provenance();
    let source_digest: [u8; 32] = sha2::Sha256::digest(finding.finding().evidence_source()).into();
    if evidence.check != check
        || evidence.stable_id != finding.stable_id()
        || evidence.finding_period != finding.finding().period()
        || evidence.observed_at_ms != finding.finding().envelope().observed_at_ms()
        || evidence.evidence_source_digest != source_digest
        || evidence.evidence_reference != provenance.evidence_reference()
    {
        return Err(SavingsProjectionError::FindingRuleMismatch);
    }
    let query_binding_matches = match check {
        CheckId::ExtendedSupportPremium => {
            same_workload(queries.base, queries.adverse)
                && queries.adverse.region == &finding.resource().region
        }
        CheckId::PreviousGenerationDelta => {
            same_workload(queries.adverse, queries.current)
                && queries.adverse.region == &finding.resource().region
        }
    };
    if !query_binding_matches {
        return Err(SavingsProjectionError::InvalidPriceQuery);
    }
    let price_binding = evidence.price_binding_digest;
    let evidence = evidence.evidence;
    if evidence
        .observed_running_hours
        .is_some_and(|hours| hours < 0 || hours > evidence.lookback_hours.unwrap_or(0))
        || evidence.lookback_hours.is_some_and(|hours| hours <= 0)
    {
        return Err(SavingsProjectionError::NotPriced(super::classify(
            check,
            evidence,
            ClassRates {
                base_rate_per_hour: None,
                premium_rate_per_hour: None,
                previous_rate_per_hour: None,
                current_rate_per_hour: None,
            },
            threshold,
        )));
    }
    if finding.resource().kind.as_str() != "AWS::RDS::DBInstance" {
        return Err(SavingsProjectionError::FindingRuleMismatch);
    }
    if finding.finding().rule_id() != check.finding_rule_id()
        || finding.finding().subject_key() != finding.resource().id.as_str().as_bytes()
    {
        return Err(SavingsProjectionError::FindingRuleMismatch);
    }
    let missing_quantity = super::classify(
        check,
        evidence,
        ClassRates {
            base_rate_per_hour: None,
            premium_rate_per_hour: None,
            previous_rate_per_hour: None,
            current_rate_per_hour: None,
        },
        threshold,
    );
    if matches!(
        missing_quantity,
        Classification::NotAssessed(
            super::NotAssessedReason::MissingLookbackHours
                | super::NotAssessedReason::MissingRunningHours
        )
    ) {
        if !safe_report.finding_matches(
            report_id,
            finding.finding(),
            finding.resource(),
            finding.rank(),
        ) {
            return Err(SavingsProjectionError::NotCurrentFinding);
        }
        let recommendation =
            SavingsRecommendationInput::new(finding, None, "USD", BillingPeriod::Monthly)
                .map_err(|_| SavingsProjectionError::AmountNotRepresentable)?;
        let csv = encode_savings_csv(view, safe_report, &[recommendation])?;
        return Ok((csv, missing_quantity));
    }
    let lookback = evidence.lookback_hours.ok_or_else(|| {
        SavingsProjectionError::NotPriced(Classification::NotAssessed(
            super::NotAssessedReason::MissingLookbackHours,
        ))
    })?;
    if lookback <= 0 {
        return Err(SavingsProjectionError::NotPriced(
            Classification::NotAssessed(if lookback < 0 {
                super::NotAssessedReason::InvalidQuantity
            } else {
                super::NotAssessedReason::InvalidInterval
            }),
        ));
    }
    let (base, adverse, current) = match check {
        CheckId::ExtendedSupportPremium => (
            Some(hourly_micros(index, finding, queries.base, lookback)?),
            Some(hourly_micros(index, finding, queries.adverse, lookback)?),
            None,
        ),
        CheckId::PreviousGenerationDelta => (
            None,
            Some(hourly_micros(index, finding, queries.adverse, lookback)?),
            Some(hourly_micros(index, finding, queries.current, lookback)?),
        ),
    };
    let rates = ClassRates {
        base_rate_per_hour: base,
        premium_rate_per_hour: adverse,
        previous_rate_per_hour: adverse,
        current_rate_per_hour: current,
    };
    if price_binding
        .is_some_and(|binding| binding != price_binding_digest(check, index, queries, rates))
    {
        return Err(SavingsProjectionError::FindingRuleMismatch);
    }
    let result = super::classify(check, evidence, rates, threshold);
    let Classification::Priced { monthly_savings } = result else {
        return Err(SavingsProjectionError::NotPriced(result));
    };
    if finding.resource().digest().as_bytes() != &expected_digest
        || !safe_report.finding_matches(
            report_id,
            finding.finding(),
            finding.resource(),
            finding.rank(),
        )
    {
        return Err(SavingsProjectionError::NotCurrentFinding);
    }
    let value = amount_text(monthly_savings)?;
    let recommendation = SavingsRecommendationInput::new(
        finding,
        Some(value.as_str()),
        "USD",
        BillingPeriod::Monthly,
    )
    .map_err(|_| SavingsProjectionError::AmountNotRepresentable)?;
    Ok((
        encode_savings_csv(view, safe_report, &[recommendation])?,
        result,
    ))
}

/// Project a batch atomically through the same public row boundary. Exact
/// duplicate evidence is idempotent (one row per subject and check); a
/// conflicting duplicate or invalid binding returns no partial CSV. Missing
/// quantities produce explicit unpriced CSV rows and typed classifications.
pub fn project_savings_batch<'a, 'view>(
    view: &AssessmentView<'view>,
    safe_report: &ShareSafeReport<'view>,
    rows: &[SavingsProjectionRow<'a, 'view>],
    index: &PriceIndex,
) -> Result<String, SavingsProjectionError> {
    project_savings_batch_outcome(view, safe_report, rows, index).map(|outcome| outcome.csv)
}

/// Project each unique row through the production CSV consumer and retain its
/// typed policy result, including identity-bound outcomes without quantities.
pub fn project_savings_batch_outcome<'a, 'view>(
    view: &AssessmentView<'view>,
    safe_report: &ShareSafeReport<'view>,
    rows: &[SavingsProjectionRow<'a, 'view>],
    index: &PriceIndex,
) -> Result<SavingsBatchOutcome, SavingsProjectionError> {
    if rows.len() > MAX_SAVINGS_RECOMMENDATIONS {
        return Err(SavingsProjectionError::TooManyRows {
            actual: rows.len(),
            max: MAX_SAVINGS_RECOMMENDATIONS,
        });
    }
    let mut seen: Vec<SavingsProjectionRow<'a, 'view>> = Vec::new();
    seen.try_reserve_exact(rows.len())
        .map_err(|_| SavingsProjectionError::AmountNotRepresentable)?;
    let mut outcomes = Vec::new();
    outcomes
        .try_reserve_exact(rows.len())
        .map_err(|_| SavingsProjectionError::AmountNotRepresentable)?;
    let mut csv = String::new();
    csv.try_reserve_exact(SAVINGS_CSV_HEADER.len())
        .map_err(|_| SavingsProjectionError::AmountNotRepresentable)?;
    csv.push_str(SAVINGS_CSV_HEADER);
    for &row in rows {
        let (check, finding, evidence, queries, threshold) = row;
        if seen.contains(&row) {
            project_savings_row_outcome(
                check,
                view,
                safe_report,
                finding,
                evidence,
                index,
                queries,
                threshold,
            )?;
            continue;
        }
        let duplicate = seen.iter().any(|previous| {
            previous.0 == check && previous.1.resource().digest() == finding.resource().digest()
        });
        let (document, classification) = project_savings_row_outcome(
            check,
            view,
            safe_report,
            finding,
            evidence,
            index,
            queries,
            threshold,
        )?;
        if duplicate {
            return Err(SavingsProjectionError::DuplicateBinding);
        }
        let body = document
            .strip_prefix(SAVINGS_CSV_HEADER)
            .ok_or(SavingsProjectionError::NotCurrentFinding)?;
        let next_len = csv
            .len()
            .checked_add(body.len())
            .filter(|length| *length <= MAX_SAVINGS_CSV_OUTPUT_BYTES)
            .ok_or(SavingsProjectionError::OutputTooLarge)?;
        let additional = next_len
            .checked_sub(csv.len())
            .ok_or(SavingsProjectionError::OutputTooLarge)?;
        csv.try_reserve(additional)
            .map_err(|_| SavingsProjectionError::AmountNotRepresentable)?;
        csv.push_str(body);
        outcomes.push(SavingsRowOutcome {
            check,
            finding_id: finding.stable_id(),
            classification,
        });
        seen.push(row);
    }
    Ok(SavingsBatchOutcome {
        csv,
        rows: outcomes,
    })
}

#[cfg(test)]
#[path = "consumer/tests.rs"]
mod tests;
