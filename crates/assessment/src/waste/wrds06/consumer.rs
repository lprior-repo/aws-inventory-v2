//! Current-only RDS savings projection backed by exact managed-database offers.
//! No finding, rate or resource identity is synthesized by this boundary.
use crate::evidence::view::{AssessmentView, FindingView};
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

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct BoundRdsEvidence {
    evidence: super::RdsEvidence,
    deployed_resource_digest: [u8; 32],
    evidence_source_digest: [u8; 32],
    evidence_reference: crate::evidence::fact::EvidenceReference,
}

impl BoundRdsEvidence {
    /// Bind an observation to the selected finding's source and reference.
    /// Evidence is immutable after binding, preventing measurements from being
    /// replaced while retaining the original finding identity. Binding uses the
    /// actual selected provenance and source, not caller-provided labels.
    pub fn bind(finding: FindingView<'_>, evidence: super::RdsEvidence) -> Self {
        let provenance = finding.finding().selected_provenance();
        Self {
            evidence,
            deployed_resource_digest: *finding.resource().digest().as_bytes(),
            evidence_source_digest: sha2::Sha256::digest(finding.finding().evidence_source())
                .into(),
            evidence_reference: provenance.evidence_reference(),
        }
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
        .and_then(|hours| query.support_start_seconds.checked_add(hours))
        .ok_or(SavingsProjectionError::Unpriced)?;
    if query.support_end_seconds != expected_seconds {
        return Err(SavingsProjectionError::InvalidPriceQuery);
    }
    let observed = observed_instant(finding)?.date();
    if query.at.date() > observed {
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
    let per_instance_rate = scaled
        .checked_mul(basis_multiplier)
        .ok_or(SavingsProjectionError::Unpriced)?;
    let expected_usage_hours_scaled = lookback_hours
        .checked_mul(10_000_000_000)
        .and_then(|hours| hours.checked_mul(basis_multiplier))
        .ok_or(SavingsProjectionError::Unpriced)?;
    if !std::ptr::eq(quote.source(), index)
        || rate.unit() != Unit::Hours
        || rate.amount().currency() != Currency::USD
        || quote.usage_hours_scaled() != expected_usage_hours_scaled
        || quote.rate_date() > index.source_date()
        || index.source_sha256() == &[0; 32]
        || scaled <= 0
        || scaled % 10_000 != 0
        || scaled
            .checked_mul(quote.usage_hours_scaled())
            .and_then(|value| (value % 10_000_000_000 == 0).then_some(value / 10_000_000_000))
            != Some(quote.amount().scaled_units())
    {
        return Err(SavingsProjectionError::Unpriced);
    }
    let effective = rate.rate_date();
    if effective > observed || index.source_date() > observed {
        return Err(SavingsProjectionError::Unpriced);
    }
    if per_instance_rate % 10_000 != 0 {
        return Err(SavingsProjectionError::Unpriced);
    }
    Ok(per_instance_rate / 10_000)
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
    let report_id = ordinal(view, finding).ok_or(SavingsProjectionError::NotCurrentFinding)?;
    let expected_digest = *finding.resource().digest().as_bytes();
    if evidence.deployed_resource_digest != expected_digest {
        return Err(SavingsProjectionError::FindingRuleMismatch);
    }
    let provenance = finding.finding().selected_provenance();
    let source_digest: [u8; 32] = sha2::Sha256::digest(finding.finding().evidence_source()).into();
    if evidence.evidence_source_digest != source_digest
        || evidence.evidence_reference != provenance.evidence_reference()
    {
        return Err(SavingsProjectionError::FindingRuleMismatch);
    }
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
        CheckId::ExtendedSupportPremium => {
            if !same_workload(queries.base, queries.adverse)
                || queries.adverse.region != &finding.resource().region
            {
                return Err(SavingsProjectionError::InvalidPriceQuery);
            }
            (
                Some(hourly_micros(index, finding, queries.base, lookback)?),
                Some(hourly_micros(index, finding, queries.adverse, lookback)?),
                None,
            )
        }
        CheckId::PreviousGenerationDelta => {
            if !same_workload(queries.adverse, queries.current)
                || queries.adverse.region != &finding.resource().region
            {
                return Err(SavingsProjectionError::InvalidPriceQuery);
            }
            (
                None,
                Some(hourly_micros(index, finding, queries.adverse, lookback)?),
                Some(hourly_micros(index, finding, queries.current, lookback)?),
            )
        }
    };
    let rates = ClassRates {
        base_rate_per_hour: base,
        premium_rate_per_hour: adverse,
        previous_rate_per_hour: adverse,
        current_rate_per_hour: current,
    };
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
    encode_savings_csv(view, safe_report, &[recommendation]).map_err(Into::into)
}

/// Project a batch atomically through the same public row boundary. Exact
/// duplicate evidence is idempotent (one row per subject and check); a
/// conflicting duplicate or any adverse row returns no partial CSV.
pub fn project_savings_batch<'a, 'view>(
    view: &AssessmentView<'view>,
    safe_report: &ShareSafeReport<'view>,
    rows: &[SavingsProjectionRow<'a, 'view>],
    index: &PriceIndex,
) -> Result<String, SavingsProjectionError> {
    if rows.len() > MAX_SAVINGS_RECOMMENDATIONS {
        return Err(SavingsProjectionError::TooManyRows {
            actual: rows.len(),
            max: MAX_SAVINGS_RECOMMENDATIONS,
        });
    }
    let mut seen: Vec<SavingsProjectionRow<'a, 'view>> = Vec::new();
    seen.try_reserve_exact(rows.len())
        .map_err(|_| SavingsProjectionError::AmountNotRepresentable)?;
    let mut csv = String::new();
    csv.try_reserve_exact(SAVINGS_CSV_HEADER.len())
        .map_err(|_| SavingsProjectionError::AmountNotRepresentable)?;
    csv.push_str(SAVINGS_CSV_HEADER);
    for &row in rows {
        let (check, finding, evidence, queries, threshold) = row;
        let duplicate = seen.iter().any(|previous| {
            previous.0 == check && previous.1.resource().digest() == finding.resource().digest()
        });
        if duplicate && seen.contains(&row) {
            continue;
        }
        let document = project_savings_row(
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
        seen.push(row);
    }
    Ok(csv)
}

#[cfg(test)]
mod tests;
