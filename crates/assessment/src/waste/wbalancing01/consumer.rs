use super::core::{Assessment, Batch, Decision, Item, MAX_OBSERVATIONS, MAX_PRICES, Pricing};
use super::identity::{IdentityError, current_finding, require_original};
use super::pricing::ScopedPrice;
use super::report::SavingsReportError;
use crate::evidence::fact::{FindingLog, ObservationKey};
use crate::evidence::view::AssessmentView;
use crate::report::csv::savings::{
    BillingPeriod, SavingsInputError, SavingsProjectionError, SavingsRecommendationInput,
    encode_savings_csv,
};
use crate::report::redaction::ShareSafeReport;
use std::vec::Vec;

#[derive(Clone, Copy, Debug, Eq, PartialEq, thiserror::Error)]
pub enum BatchSavingsError {
    #[error("batch exceeds the supported observation limit")]
    TooManyObservations,
    #[error("scoped prices exceed the supported price limit")]
    TooManyPrices,
    #[error("a remediation recommendation has no corresponding scoped price")]
    MissingScopedPrice,
    #[error("a remediation recommendation has ambiguous scoped prices")]
    AmbiguousScopedPrice,
    #[error("batch assessment does not match the supplied production evidence")]
    InvalidBatchAssessment,
    #[error("unable to allocate batch savings projection")]
    Allocation,
    #[error(transparent)]
    Identity(#[from] IdentityError),
    #[error(transparent)]
    Report(#[from] SavingsReportError),
    #[error(transparent)]
    Input(#[from] SavingsInputError),
    #[error(transparent)]
    Projection(#[from] SavingsProjectionError),
}

struct PreparedRecommendation<'a> {
    finding: crate::evidence::view::FindingView<'a>,
    amount: String,
    currency: String,
}

/// Project all batch recommendations through the current finding/view/report
/// boundary. Every published row must match exactly one independently scoped
/// production price; adverse and protected items cannot inherit prior rows.
pub fn encode_batch_scoped_savings<'data>(
    batch: &Batch<ObservationKey>,
    scoped_prices: &[ScopedPrice<'_, '_>],
    view: &AssessmentView<'data>,
    log: &FindingLog,
    safe_report: &ShareSafeReport<'data>,
    billing_period: BillingPeriod,
) -> Result<Option<String>, BatchSavingsError> {
    if batch.items.len() > MAX_OBSERVATIONS {
        return Err(BatchSavingsError::TooManyObservations);
    }
    if scoped_prices.len() > MAX_PRICES {
        return Err(BatchSavingsError::TooManyPrices);
    }
    if billing_period != BillingPeriod::Hourly {
        return Ok(None);
    }

    let mut prepared = Vec::new();
    prepared
        .try_reserve_exact(batch.items.len())
        .map_err(|_| BatchSavingsError::Allocation)?;
    for item in &batch.items {
        let Item::Assessed(
            assessment @ Assessment {
                id,
                subject,
                evidence,
                pricing: Pricing::Priced(price),
                decision: Decision::RemediationRecommended,
            },
        ) = item
        else {
            continue;
        };
        let mut matches = scoped_prices
            .iter()
            .filter(|scoped| scoped.price() == *price);
        let scoped = matches
            .next()
            .ok_or(BatchSavingsError::MissingScopedPrice)?;
        if super::core::classify(*evidence, Some(*price))
            != super::core::Classification::Match(*assessment)
        {
            return Err(BatchSavingsError::InvalidBatchAssessment);
        }
        if matches.next().is_some() {
            return Err(BatchSavingsError::AmbiguousScopedPrice);
        }
        let current = current_finding(view, log, *subject)?;
        require_original(&current, scoped.original(), scoped.resource(), *id)?;
        if evidence.subject != *subject || evidence.id != *id {
            return Err(IdentityError::SubjectMismatch.into());
        }
        let amount_minor = scoped.price().rate_minor_per_scaled_hour;
        if amount_minor < 0 {
            return Err(BatchSavingsError::Report(
                SavingsReportError::NegativeAmount,
            ));
        }
        let whole = amount_minor / super::core::MONEY_SCALE;
        let fraction = amount_minor % super::core::MONEY_SCALE;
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
        let currency = std::str::from_utf8(&currency_bytes)
            .map_err(|_| SavingsReportError::InvalidCurrency)?
            .to_owned();
        prepared.push(PreparedRecommendation {
            finding: current.into_finding(),
            amount,
            currency,
        });
    }
    if prepared.is_empty() {
        return Ok(None);
    }

    let mut recommendations = Vec::new();
    recommendations
        .try_reserve_exact(prepared.len())
        .map_err(|_| BatchSavingsError::Allocation)?;
    for row in &prepared {
        recommendations.push(SavingsRecommendationInput::new(
            row.finding,
            Some(&row.amount),
            &row.currency,
            billing_period,
        )?);
    }
    encode_savings_csv(view, safe_report, &recommendations)
        .map(Some)
        .map_err(SavingsReportError::from)
        .map_err(BatchSavingsError::from)
}
