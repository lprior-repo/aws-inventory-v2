use super::{
    Assessment, Currency, FixedAssessmentError, FixedAssessmentInput, PriceDecision, Subject,
    assess_fixed, policy, production_component,
};
use crate::evidence::fact::{
    AmountBasis, CoverageClass, Eligibility, Envelope, EvidenceContext, EvidenceReference,
    FactError, Finding, ReasonCode,
};
use crate::evidence::view::{
    AssessmentView, ResourceCoverageEvidence, ResourceDenominator, ScopeDenominator, SectionInput,
    SectionStatus, ViewBuilder, ViewError,
};
use crate::report::csv::savings::{
    BillingPeriod, SavingsInputError, SavingsProjectionError, SavingsRecommendationInput,
    encode_savings_csv,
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
    #[error("verified charge cannot be represented exactly as a monthly USD amount")]
    AmountNotRepresentable,
    #[error("priced savings currency must be USD")]
    CurrencyMismatch,
    #[error("evidence interval end is not an unsigned period")]
    InvalidPeriod,
    #[error("constructed view omitted its finding")]
    MissingFinding,
}

const MONTH_HOURS: i128 = 730;

fn currency_code(currency: Currency) -> &'static str {
    match currency {
        Currency::Usd => "USD",
        Currency::Eur => "EUR",
        Currency::Other => "OTHER",
    }
}

fn decimal_text(scaled: i128) -> String {
    let whole = scaled / super::MONEY_SCALE;
    let fraction = scaled % super::MONEY_SCALE;
    if fraction == 0 {
        return whole.to_string();
    }
    let mut text = format!("{whole}.{fraction:010}");
    let trimmed = text.trim_end_matches('0').len();
    text.truncate(trimmed);
    text
}

fn monthly_amount(price: &super::PriceComponent) -> Result<(String, u64), ReportError> {
    let total = price
        .amount_minor()
        .ok_or(ReportError::AmountNotRepresentable)?;
    let numerator = total
        .checked_mul(MONTH_HOURS)
        .ok_or(ReportError::AmountNotRepresentable)?;
    let hours = i128::from(price.interval.end_hour)
        .checked_sub(i128::from(price.interval.start_hour))
        .ok_or(ReportError::AmountNotRepresentable)?;
    let Some(remainder) = numerator.checked_rem(hours) else {
        return Err(ReportError::AmountNotRepresentable);
    };
    if hours <= 0 || remainder != 0 {
        return Err(ReportError::AmountNotRepresentable);
    }
    let Some(monthly) = numerator.checked_div(hours) else {
        return Err(ReportError::AmountNotRepresentable);
    };
    if monthly < 0 || monthly % 10_000 != 0 {
        return Err(ReportError::AmountNotRepresentable);
    }
    let micros =
        u64::try_from(monthly / 10_000).map_err(|_| ReportError::AmountNotRepresentable)?;
    Ok((decimal_text(monthly), micros))
}

fn subject_matches(subject: &Subject<'_>, resource: &ResourceKey, id: super::CheckId) -> bool {
    subject.account == resource.account.as_str()
        && subject.region == resource.region.as_str()
        && subject.resource_id == resource.id.as_str()
        && resource.kind.as_str() == policy(id).kind.aws_kind()
}

fn evidence_source(
    input: &FixedAssessmentInput<'_, '_, '_>,
    priced: bool,
) -> Result<String, ReportError> {
    let subject = input.subject;
    let metric = format!(
        "cloudwatch://{}/{}/{}",
        subject.account, subject.region, subject.resource_id
    );
    if !priced {
        return Ok(metric);
    }
    let component = production_component(input.id);
    let spec = input
        .query
        .components
        .iter()
        .find(|spec| spec.component == component)
        .ok_or(FixedAssessmentError::MissingComponentCharge)?;
    Ok(format!(
        "{metric};aws-price-list://{}/{}/{}/{}",
        input.query.region.as_str(),
        spec.service_code,
        spec.sku,
        spec.dimension_code
    ))
}

struct FixedFinding {
    finding: Finding,
    source: String,
    monthly: Option<(String, u64)>,
}

fn fixed_finding(
    input: &FixedAssessmentInput<'_, '_, '_>,
    assessment: &Assessment<'_>,
    evidence_reference: EvidenceReference,
    observed_at_ms: u64,
) -> Result<FixedFinding, ReportError> {
    let priced = match assessment {
        Assessment::Match { matched, .. } => match matched.decision {
            PriceDecision::Priced(price) => Some(price),
            _ => None,
        },
        Assessment::Unknown { .. } | Assessment::NoMatch { .. } => None,
    };
    let monthly = priced.map(|price| monthly_amount(&price)).transpose()?;
    let source = evidence_source(input, priced.is_some())?;
    let period = match assessment {
        Assessment::Match { matched, .. } => u64::try_from(matched.evidence.interval.end_hour)
            .map_err(|_| ReportError::InvalidPeriod)?,
        Assessment::Unknown { .. } | Assessment::NoMatch { .. } => 0,
    };
    let scope = format!("aws/{}", input.subject.account);
    let basis = match monthly {
        Some((_, micros)) => AmountBasis::Gross { usd_micros: micros },
        None => AmountBasis::Absent,
    };
    let envelope = Envelope::new(&crate::evidence::fact::EnvelopeInput {
        context: EvidenceContext::known(Eligibility::Eligible, scope.as_bytes())?,
        coverage_class: if monthly.is_some() {
            CoverageClass::Fresh
        } else {
            CoverageClass::NoCoverage
        },
        reason_code: if monthly.is_some() {
            ReasonCode::None
        } else {
            ReasonCode::FieldAbsent
        },
        observed_at_ms,
        confidence_permille: 1000,
        amount_basis: basis,
    })?;
    let finding = Finding::new(&crate::evidence::fact::FindingInput {
        rule_id: input.id.as_str().as_bytes(),
        rule_version: b"1",
        subject_key: input.subject.resource_id.as_bytes(),
        evidence_source: source.as_bytes(),
        evidence_reference,
        period,
        envelope,
    })?;
    Ok(FixedFinding {
        finding,
        source,
        monthly,
    })
}

fn recommendation<'a>(
    view: &AssessmentView<'a>,
    input: &FixedAssessmentInput<'_, '_, '_>,
    monthly: Option<&'a (String, u64)>,
) -> Result<SavingsRecommendationInput<'a>, ReportError> {
    let finding = view.findings().next().ok_or(ReportError::MissingFinding)?;
    let amount = monthly.map(|(amount, _)| amount.as_str());
    check_priced_currency(amount, currency_code(policy(input.id).currency))?;
    Ok(SavingsRecommendationInput::new(
        finding,
        amount,
        currency_code(policy(input.id).currency),
        BillingPeriod::Monthly,
    )?)
}

fn check_priced_currency(amount: Option<&str>, currency: &str) -> Result<(), ReportError> {
    if amount.is_some() {
        require_usd_currency(currency)?;
    }
    Ok(())
}

fn require_usd_currency(currency: &str) -> Result<(), ReportError> {
    if currency != "USD" {
        return Err(ReportError::CurrencyMismatch);
    }
    Ok(())
}

fn encode_fixed_report(
    input: &FixedAssessmentInput<'_, '_, '_>,
    resource: &ResourceKey,
    projected: &FixedFinding,
    observed_at_ms: u64,
    cost_consent: bool,
) -> Result<String, ReportError> {
    let observed = input.observation.deployed == Some(true);
    let coverage = [ResourceCoverageEvidence::new(
        resource,
        Eligibility::Eligible,
        observed,
        projected.source.as_bytes(),
    )];
    let observed_count = u32::from(observed);
    let mut builder = ViewBuilder::new();
    builder.add_section(SectionInput {
        id: input.id.as_str(),
        status: if projected.monthly.is_some() && observed {
            SectionStatus::Complete
        } else {
            SectionStatus::Partial
        },
        findings: &[&projected.finding],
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
        source_links: &[(resource, projected.source.as_bytes())],
        scope_explanations: &[],
        observed_at_ms,
    })?;
    let view = builder.finish();
    let recommendation = recommendation(&view, input, projected.monthly.as_ref())?;
    let accounts: [AccountId; 0] = [];
    let resources: [ResourceId; 0] = [];
    let contacts: [&str; 0] = [];
    let redaction = RedactionPolicy::new(&accounts, &resources, &contacts);
    let inner_redaction = if cost_consent {
        redaction.with_cost_consent()
    } else {
        redaction
    };
    let safe = share_view(&view, &inner_redaction)?;
    Ok(encode_savings_csv(&view, &safe, &[recommendation])?)
}

/// Projects the real fixed-price assessment through the production finding,
/// view, redaction and savings APIs. `None` means the resource did not match;
/// unknown or unpriced matches produce an explicit unknown-coverage row.
pub fn project_fixed_savings<'a>(
    input: FixedAssessmentInput<'a, '_, '_>,
    resource: &ResourceKey,
    evidence_reference: EvidenceReference,
    observed_at_ms: u64,
    cost_consent: bool,
) -> Result<Option<String>, ReportError> {
    if !subject_matches(&input.subject, resource, input.id) {
        return Err(ReportError::SubjectMismatch);
    }
    let assessment = assess_fixed(input)?;
    if matches!(assessment, Assessment::NoMatch { .. }) {
        return Ok(None);
    }
    let projected = fixed_finding(&input, &assessment, evidence_reference, observed_at_ms)?;
    Ok(Some(encode_fixed_report(
        &input,
        resource,
        &projected,
        observed_at_ms,
        cost_consent,
    )?))
}

#[cfg(test)]
mod tests {
    use super::super::{
        Currency, Interval, PriceComponent, PriceComponentId, PriceProvenance, PriceSource, Unit,
    };
    use super::*;

    fn daily_price() -> PriceComponent {
        PriceComponent {
            component: PriceComponentId::NatGatewayHours,
            quantity: 24 * super::super::MONEY_SCALE,
            rate_minor_per_hour: 10 * super::super::MONEY_SCALE,
            currency: Currency::Usd,
            unit: Unit::Hours,
            interval: Interval {
                start_hour: 0,
                end_hour: 24,
            },
            source: PriceSource::AwsPriceList,
            provenance: Some(PriceProvenance::IndexedAwsRate),
        }
    }

    #[test]
    fn daily_amount_is_converted_to_monthly() {
        let (amount, micros) = monthly_amount(&daily_price()).expect("daily price converts");
        assert_eq!(amount, "7300");
        assert_eq!(micros, 7_300_000_000);
    }

    #[test]
    fn priced_non_usd_is_rejected() {
        assert!(matches!(
            check_priced_currency(Some("7300"), "EUR"),
            Err(ReportError::CurrencyMismatch)
        ));
        assert!(check_priced_currency(Some("7300"), "USD").is_ok());
    }

    #[test]
    fn unpriced_row_with_non_usd_currency_is_unchanged() {
        assert!(check_priced_currency(None, "EUR").is_ok());
        assert!(check_priced_currency(None, "OTHER").is_ok());
    }
}
