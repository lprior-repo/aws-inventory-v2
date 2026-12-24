use super::{
    Assessment, Currency, FixedAssessmentError, FixedAssessmentInput, Match, PriceDecision,
    Subject, assess_fixed, policy, production_component,
};
use crate::evidence::fact::{
    AmountBasis, CoverageClass, Eligibility, Envelope, EvidenceContext, EvidenceReference,
    FactError, Finding, ReasonCode,
};
use crate::evidence::view::{
    ResourceCoverageEvidence, ResourceDenominator, ScopeDenominator, SectionInput, SectionStatus,
    ViewBuilder, ViewError,
};
use crate::report::csv::savings::{
    BillingPeriod, MAX_SAVINGS_CSV_OUTPUT_BYTES, SAVINGS_CSV_HEADER, SavingsInputError,
    SavingsProjectionError, SavingsRecommendationInput, encode_savings_csv,
};
use crate::report::redaction::{RedactionError, RedactionPolicy, share_view};
use inventory_core::inventory::{AccountId, ResourceId, ResourceKey};
use thiserror::Error;

#[derive(Debug, Error)]
pub enum ReportError {
    #[error("fixed network assessment failed: {0}")]
    Assessment(#[from] FixedAssessmentError),
    #[error("finding construction failed: {0}")]
    Fact(#[from] FactError),
    #[error("assessment view construction failed: {0}")]
    View(#[from] ViewError),
    #[error("share-safe report construction failed: {0}")]
    Redaction(#[from] RedactionError),
    #[error("savings recommendation is invalid: {0}")]
    SavingsInput(#[from] SavingsInputError),
    #[error("savings CSV projection failed: {0}")]
    SavingsProjection(#[from] SavingsProjectionError),
    #[error("typed resource key does not match the assessed subject and policy")]
    SubjectMismatch,
    #[error("verified charge cannot be represented exactly as a daily USD amount")]
    AmountNotRepresentable,
    #[error("evidence interval end is not an unsigned period")]
    InvalidPeriod,
    #[error("constructed view omitted its finding")]
    MissingFinding,
}

fn currency_code(currency: Currency) -> &'static str {
    match currency {
        Currency::Usd => "USD",
        Currency::Eur => "EUR",
        Currency::Other => "OTHER",
    }
}

#[allow(clippy::arithmetic_side_effects)]
fn decimal_text(scaled: i128) -> String {
    let whole = scaled / super::money_scale_i128();
    let fraction = scaled % super::money_scale_i128();
    if fraction == 0 {
        return whole.to_string();
    }
    let mut text = format!("{whole}.{fraction:010}");
    while text.as_bytes().last() == Some(&b'0') {
        text.pop();
    }
    text
}

fn daily_amount(
    price: super::PriceComponent,
    lookback_hours: i64,
) -> Result<(String, u64), ReportError> {
    let total = price
        .amount_minor()
        .ok_or(ReportError::AmountNotRepresentable)?;
    let numerator = total
        .checked_mul(24)
        .ok_or(ReportError::AmountNotRepresentable)?;
    let hours = i128::from(lookback_hours);
    if hours <= 0 {
        return Err(ReportError::AmountNotRepresentable);
    }
    let daily = numerator
        .checked_div(hours)
        .filter(|daily| daily.checked_mul(hours) == Some(numerator))
        .ok_or(ReportError::AmountNotRepresentable)?;
    if daily < 0 || daily % 10_000 != 0 {
        return Err(ReportError::AmountNotRepresentable);
    }
    let micros = u64::try_from(daily / 10_000).map_err(|_| ReportError::AmountNotRepresentable)?;
    Ok((decimal_text(daily), micros))
}

fn subject_matches(subject: Subject<'_>, resource: &ResourceKey, id: super::CheckId) -> bool {
    subject.account == resource.account.as_str()
        && subject.region == resource.region.as_str()
        && subject.resource_id == resource.id.as_str()
        && resource.kind.as_str() == policy(id).kind.aws_kind()
}

fn evidence_source(
    input: &FixedAssessmentInput<'_, '_, '_>,
    priced: bool,
) -> Result<String, ReportError> {
    let mut hasher = blake3::Hasher::new();
    hasher.update(b"aws-inventory-network-evidence-v1");
    hasher.update(b"\0account\0");
    hasher.update(input.subject.account.as_bytes());
    hasher.update(b"\0region\0");
    hasher.update(input.subject.region.as_bytes());
    hasher.update(b"\0resource\0");
    hasher.update(input.subject.resource_id.as_bytes());
    if priced {
        let component = production_component(input.id);
        let spec = input
            .query
            .components
            .iter()
            .find(|spec| spec.component == component)
            .ok_or(FixedAssessmentError::MissingComponentCharge)?;
        hasher.update(b"\0price-region\0");
        hasher.update(input.query.region.as_str().as_bytes());
        hasher.update(b"\0service\0");
        hasher.update(spec.service_code.as_bytes());
        hasher.update(b"\0sku\0");
        hasher.update(spec.sku.as_bytes());
        hasher.update(b"\0dimension\0");
        hasher.update(spec.dimension_code.as_bytes());
    }
    Ok(format!("network-evidence://{}", hasher.finalize().to_hex()))
}

#[derive(Clone, Debug)]
pub struct FixedSavingsReport<'a> {
    pub assessment: Assessment<'a>,
    pub finding: Option<Finding>,
    pub csv: Option<String>,
}

struct Projection {
    finding: Finding,
    csv: String,
}

pub fn project_fixed_savings_with_assessment<'a>(
    input: FixedAssessmentInput<'a, '_, '_>,
    resource: &ResourceKey,
    evidence_reference: EvidenceReference,
    observed_at_ms: u64,
    cost_consent: bool,
) -> Result<FixedSavingsReport<'a>, ReportError> {
    if !subject_matches(input.subject, resource, input.id) {
        return Err(ReportError::SubjectMismatch);
    }
    let assessment = assess_fixed(input)?;
    let projection = project_assessment(
        input,
        assessment,
        resource,
        evidence_reference,
        observed_at_ms,
        cost_consent,
    )?;
    let (finding, csv) = match projection {
        Some(Projection { finding, csv }) => (Some(finding), Some(csv)),
        None => (None, None),
    };
    Ok(FixedSavingsReport {
        assessment,
        finding,
        csv,
    })
}

pub fn project_fixed_savings<'a>(
    input: FixedAssessmentInput<'a, '_, '_>,
    resource: &ResourceKey,
    evidence_reference: EvidenceReference,
    observed_at_ms: u64,
    cost_consent: bool,
) -> Result<Option<String>, ReportError> {
    Ok(project_fixed_savings_with_assessment(
        input,
        resource,
        evidence_reference,
        observed_at_ms,
        cost_consent,
    )?
    .csv)
}

fn project_assessment<'a>(
    input: FixedAssessmentInput<'a, '_, '_>,
    assessment: Assessment<'a>,
    resource: &ResourceKey,
    evidence_reference: EvidenceReference,
    observed_at_ms: u64,
    cost_consent: bool,
) -> Result<Option<Projection>, ReportError> {
    if matches!(assessment, Assessment::NoMatch { .. }) {
        return Ok(None);
    }
    let matched = matches!(assessment, Assessment::Match { .. });
    let priced = match assessment {
        Assessment::Match {
            matched:
                Match {
                    decision: PriceDecision::Priced(price),
                    ..
                },
            ..
        } => Some(price),
        _ => None,
    };
    let daily = priced
        .map(|price| daily_amount(price, policy(input.id).lookback_hours))
        .transpose()?;
    let source = evidence_source(&input, priced.is_some())?;
    let period = match assessment {
        Assessment::Match { matched, .. } if priced.is_some() => {
            matched
                .evidence
                .interval
                .end_hour
                .checked_sub(matched.evidence.interval.start_hour)
                .and_then(|hours| u64::try_from(hours).ok())
                .ok_or(ReportError::InvalidPeriod)?
        }
        _ => 0,
    };
    let scope = format!("aws/{}", input.subject.account);
    // A match has complete 30-day coverage; a missing quote leaves the amount
    // uncertain, not the coverage. Only an unknown assessment is an evidence gap.
    let (coverage, reason, basis) = match (daily.as_ref(), matched) {
        (Some((_, micros)), _) => (
            CoverageClass::Fresh,
            ReasonCode::None,
            AmountBasis::Gross {
                usd_micros: *micros,
            },
        ),
        (None, true) => (
            CoverageClass::Fresh,
            ReasonCode::None,
            AmountBasis::Uncertain { usd_micros: 0 },
        ),
        (None, false) => (
            CoverageClass::NoCoverage,
            ReasonCode::FieldAbsent,
            AmountBasis::Absent,
        ),
    };
    let envelope = Envelope::new(
        EvidenceContext::known(Eligibility::Eligible, scope.as_bytes())?,
        coverage,
        reason,
        observed_at_ms,
        1000,
        basis,
    )?;
    let finding = Finding::new(
        input.id.as_str().as_bytes(),
        b"1",
        input.subject.resource_id.as_bytes(),
        source.as_bytes(),
        evidence_reference,
        period,
        envelope,
    )?;
    let observed = input.observation.deployed == Some(true);
    let coverage = [ResourceCoverageEvidence::new(
        resource,
        Eligibility::Eligible,
        observed,
        source.as_bytes(),
    )];
    let observed_count = u32::from(observed);
    let mut builder = ViewBuilder::new();
    builder.add_section(SectionInput {
        id: input.id.as_str(),
        status: if daily.is_some() && observed {
            SectionStatus::Complete
        } else {
            SectionStatus::Partial
        },
        findings: &[&finding],
        eligible_resources: ResourceDenominator::Known {
            eligible: 1,
            observed: observed_count,
        },
        default_resources: ResourceDenominator::Known {
            eligible: 0,
            observed: 0,
        },
        resource_coverage: &coverage,
        expected_scopes: ScopeDenominator::Known { expected: 0 },
        scope_outcomes: &[],
        source_links: &[(resource, source.as_bytes())],
        scope_explanations: &[],
        observed_at_ms,
    })?;
    let view = builder.finish();
    let finding_view = view.findings().next().ok_or(ReportError::MissingFinding)?;
    let amount = daily.as_ref().map(|(amount, _)| amount.as_str());
    let recommendation = SavingsRecommendationInput::new(
        finding_view,
        amount,
        currency_code(policy(input.id).currency),
        BillingPeriod::Daily,
    )?;
    let accounts: [AccountId; 0] = [];
    let resources: [ResourceId; 0] = [];
    let contacts: [&str; 0] = [];
    let redaction = RedactionPolicy::new(&accounts, &resources, &contacts);
    let redaction = if cost_consent {
        redaction.with_cost_consent()
    } else {
        redaction
    };
    let safe = share_view(&view, &redaction)?;
    let csv = encode_savings_csv(&view, &safe, &[recommendation])?;
    Ok(Some(Projection { finding, csv }))
}

#[derive(Debug, Error)]
pub enum BatchReportError {
    #[error("network assessment batch has {actual} inputs, maximum is {max}")]
    TooManyInputs { actual: usize, max: usize },
    #[error("network assessment inputs and resource keys have different lengths")]
    LengthMismatch,
    #[error("network assessment batch contains conflicting evidence for one subject and ID")]
    ConflictingEvidence,
    #[error("unable to allocate network assessment report")]
    Allocation,
    #[error("network assessment report exceeds the savings CSV output limit")]
    OutputTooLarge,
    #[error(transparent)]
    Report(#[from] ReportError),
}

pub fn project_fixed_savings_batch<'a>(
    inputs: &[FixedAssessmentInput<'a, '_, '_>],
    resources: &[ResourceKey],
    evidence_reference: EvidenceReference,
    observed_at_ms: u64,
    cost_consent: bool,
) -> Result<String, BatchReportError> {
    const MAX_INPUTS: usize = 4096;
    if inputs.len() > MAX_INPUTS {
        return Err(BatchReportError::TooManyInputs {
            actual: inputs.len(),
            max: MAX_INPUTS,
        });
    }
    if inputs.len() != resources.len() {
        return Err(BatchReportError::LengthMismatch);
    }
    let mut total_len = SAVINGS_CSV_HEADER.len();
    let mut rows: Vec<(
        super::CheckId,
        Subject<'a>,
        super::Observation<'a>,
        Assessment<'a>,
        String,
    )> = Vec::new();
    rows.try_reserve_exact(inputs.len())
        .map_err(|_| BatchReportError::Allocation)?;
    for (input, resource) in inputs.iter().copied().zip(resources) {
        if !subject_matches(input.subject, resource, input.id) {
            return Err(ReportError::SubjectMismatch.into());
        }
        let assessment = assess_fixed(input).map_err(ReportError::from)?;
        let key = (input.id, input.subject);
        let report = project_assessment(
            input,
            assessment,
            resource,
            evidence_reference,
            observed_at_ms,
            cost_consent,
        )?;
        let mut row = report.map(|projection| projection.csv).unwrap_or_default();
        if !row.is_empty() {
            if !row.starts_with(SAVINGS_CSV_HEADER) {
                return Err(BatchReportError::OutputTooLarge);
            }
            row.drain(..SAVINGS_CSV_HEADER.len());
        }
        if let Some(existing) = rows
            .iter()
            .find(|(id, subject, _, _, _)| (*id, *subject) == key)
        {
            if existing.2 != input.observation || existing.3 != assessment || existing.4 != row {
                return Err(BatchReportError::ConflictingEvidence);
            }
            continue;
        }
        total_len = total_len
            .checked_add(row.len())
            .filter(|length| *length <= MAX_SAVINGS_CSV_OUTPUT_BYTES)
            .ok_or(BatchReportError::OutputTooLarge)?;
        rows.push((input.id, input.subject, input.observation, assessment, row));
    }
    rows.sort_by_key(|(id, subject, _, _, _)| (*id, *subject));
    let mut csv = String::new();
    csv.try_reserve_exact(total_len)
        .map_err(|_| BatchReportError::Allocation)?;
    csv.push_str(SAVINGS_CSV_HEADER);
    for (_, _, _, _, row) in rows {
        let next_len = csv
            .len()
            .checked_add(row.len())
            .filter(|length| *length <= MAX_SAVINGS_CSV_OUTPUT_BYTES)
            .ok_or(BatchReportError::OutputTooLarge)?;
        csv.try_reserve(next_len.saturating_sub(csv.len()))
            .map_err(|_| BatchReportError::Allocation)?;
        csv.push_str(&row);
    }
    Ok(csv)
}
