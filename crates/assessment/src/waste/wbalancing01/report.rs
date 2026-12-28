use super::core::{Assessment, Classification, Decision, MONEY_SCALE, Price, Pricing};
use super::identity::{IdentityError, current_finding, require_original};
use super::pricing::ScopedPrice;
use crate::evidence::fact::{
    AmountBasis, CoverageClass, Eligibility, Finding, FindingLog, ObservationKey, ReasonCode,
    ResourceScope,
};
use crate::evidence::view::{AssessmentView, FindingView};
use crate::report::csv::savings::{
    BillingPeriod, SavingsInputError, SavingsProjectionError, SavingsRecommendationInput,
    encode_savings_csv,
};
use crate::report::redaction::ShareSafeReport;

#[derive(Clone, Copy, Debug, Eq, PartialEq, thiserror::Error)]
pub enum SavingsReportError {
    #[error(transparent)]
    Identity(#[from] IdentityError),
    #[error("priced amount is negative")]
    NegativeAmount,
    #[error("finding envelope is not a fresh eligible gross USD amount")]
    InvalidFindingEnvelope,
    #[error("finding amount does not exactly match the priced total")]
    AmountMismatch,
    #[error("priced savings currency must be USD ASCII")]
    InvalidCurrency,
    #[error(transparent)]
    Input(#[from] SavingsInputError),
    #[error(transparent)]
    Projection(#[from] SavingsProjectionError),
}

pub fn encode_scoped_savings<'data>(
    view: &AssessmentView<'data>,
    log: &FindingLog,
    safe_report: &ShareSafeReport<'data>,
    classification: &Classification<ObservationKey>,
    priced: &ScopedPrice<'_, '_>,
    billing_period: BillingPeriod,
) -> Result<Option<String>, SavingsReportError> {
    let Classification::Match(assessment) = classification else {
        return Ok(None);
    };
    if assessment.decision != Decision::RemediationRecommended
        || assessment.pricing != Pricing::Priced(priced.price())
        || billing_period != BillingPeriod::Hourly
    {
        return Ok(None);
    }
    if assessment.id != priced.price().id
        || assessment.subject != assessment.evidence.subject
        || super::core::classify(assessment.evidence, Some(priced.price()))
            != Classification::Match(*assessment)
    {
        return Ok(None);
    }
    let prepared = prepare_scoped_recommendation(view, log, assessment, priced)?;
    let recommendation = SavingsRecommendationInput::new(
        prepared.finding,
        Some(&prepared.amount),
        &prepared.currency,
        billing_period,
    )?;
    encode_savings_csv(view, safe_report, &[recommendation])
        .map(Some)
        .map_err(SavingsReportError::from)
}

pub(super) struct PreparedRecommendation<'a> {
    pub finding: FindingView<'a>,
    pub amount: String,
    pub currency: String,
}

pub(super) fn prepare_scoped_recommendation<'data>(
    view: &AssessmentView<'data>,
    log: &FindingLog,
    assessment: &Assessment<ObservationKey>,
    priced: &ScopedPrice<'_, '_>,
) -> Result<PreparedRecommendation<'data>, SavingsReportError> {
    let finding = current_finding(view, log, assessment.subject)?;
    require_original(
        &finding,
        priced.original(),
        priced.resource(),
        assessment.id,
    )?;
    let (amount, currency) = amount_and_currency(finding.finding(), priced)?;
    Ok(PreparedRecommendation {
        finding,
        amount,
        currency,
    })
}

pub(super) fn validated_amount_minor(
    finding: &Finding,
    price: &Price<ObservationKey>,
) -> Result<i128, SavingsReportError> {
    let envelope = finding.envelope();
    let AmountBasis::Gross { usd_micros } = envelope.amount_basis() else {
        return Err(SavingsReportError::InvalidFindingEnvelope);
    };
    let context = envelope.context();
    if envelope.coverage_class() != CoverageClass::Fresh
        || envelope.reason_code() != ReasonCode::None
        || context.eligibility() != Eligibility::Eligible
        || !matches!(context.scope(), ResourceScope::Known(_))
    {
        return Err(SavingsReportError::InvalidFindingEnvelope);
    }
    let amount_minor = price.amount_minor;
    if amount_minor < 0 {
        return Err(SavingsReportError::NegativeAmount);
    }
    let expected_minor = i128::from(usd_micros)
        .checked_mul(MONEY_SCALE / 1_000_000)
        .ok_or(SavingsReportError::AmountMismatch)?;
    if expected_minor != amount_minor {
        return Err(SavingsReportError::AmountMismatch);
    }
    Ok(amount_minor)
}

pub(super) fn amount_and_currency(
    finding: &Finding,
    scoped: &ScopedPrice<'_, '_>,
) -> Result<(String, String), SavingsReportError> {
    let amount_minor = validated_amount_minor(finding, &scoped.price())?;
    let whole = amount_minor / MONEY_SCALE;
    let fraction = amount_minor % MONEY_SCALE;
    let mut amount = if fraction == 0 {
        whole.to_string()
    } else {
        format!("{whole}.{fraction:010}")
    };
    if fraction != 0 {
        while amount.ends_with('0') {
            amount.pop();
        }
        if amount.ends_with('.') {
            amount.pop();
        }
    }
    let currency_bytes = scoped.currency().code();
    let currency =
        std::str::from_utf8(&currency_bytes).map_err(|_| SavingsReportError::InvalidCurrency)?;
    if currency != "USD" {
        return Err(SavingsReportError::InvalidCurrency);
    }
    Ok((amount, currency.to_owned()))
}
