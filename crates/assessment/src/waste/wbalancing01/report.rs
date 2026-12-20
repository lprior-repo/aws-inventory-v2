use super::core::{Classification, Decision, MONEY_SCALE, Pricing};
use super::identity::{IdentityError, current_finding, require_original};
use super::pricing::ScopedPrice;
use crate::evidence::fact::{FindingLog, ObservationKey};
use crate::evidence::view::AssessmentView;
use crate::report::csv::savings::{
    BillingPeriod, SavingsInputError, SavingsProjectionError, SavingsRecommendationInput,
    encode_savings_csv,
};
use crate::report::redaction::ShareSafeReport;

#[derive(Clone, Copy, Debug, Eq, PartialEq, thiserror::Error)]
pub enum SavingsReportError {
    #[error(transparent)]
    Identity(#[from] IdentityError),
    #[error("priced hourly rate is negative")]
    NegativeAmount,
    #[error("priced currency is not valid ASCII")]
    InvalidCurrency,
    #[error(transparent)]
    Input(#[from] SavingsInputError),
    #[error(transparent)]
    Projection(#[from] SavingsProjectionError),
}

/// Publish only a current recommendation whose original observation, current
/// view, finding log, complete evidence and resource all agree. CSV contains
/// the normalized hourly rate; unsupported periods and adverse evidence emit
/// no CSV, so replaced or stale evidence cannot leak an earlier amount.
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
    let current = current_finding(view, log, assessment.subject)?;
    require_original(
        &current,
        priced.original(),
        priced.resource(),
        assessment.id,
    )?;
    let finding = current.into_finding();

    let amount_minor = priced.price().rate_minor_per_scaled_hour;
    if amount_minor < 0 {
        return Err(SavingsReportError::NegativeAmount);
    }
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
    let currency_bytes = priced.currency().code();
    let currency = std::str::from_utf8(&currency_bytes)
        .map_err(|_| SavingsReportError::InvalidCurrency)?;
    let recommendation = SavingsRecommendationInput::new(
        finding,
        Some(&amount),
        currency,
        billing_period,
    )?;
    encode_savings_csv(view, safe_report, &[recommendation])
        .map(Some)
        .map_err(SavingsReportError::from)
}
