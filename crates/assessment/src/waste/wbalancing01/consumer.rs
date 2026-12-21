use super::core::{
    Assessment, Batch, BatchError, CheckId, Decision, Item, MAX_OBSERVATIONS, MAX_PRICES,
    Observation, Price, Pricing, assess_batch,
};
use super::identity::{IdentityError, current_finding, require_original};
use super::pricing::{PricingAdapterError, ScopedPrice, proven_price};
use super::producer::{
    DeployedBalancerEvidence, ProducerError, observation_from_deployed_evidence,
};
use super::report::{SavingsReportError, encode_scoped_savings};
use crate::evidence::fact::{FindingLog, ObservationKey};
use crate::evidence::view::AssessmentView;
use crate::ops::networking_cost::NetworkingEvidence;
use crate::prices::p02::PriceIndex;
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

/// One policy's deployed input to the Balancing batch assessment boundary.
#[derive(Clone, Copy, Debug)]
pub struct DeployedPolicyInput<'finding, 'evidence> {
    pub id: CheckId,
    pub finding: &'finding crate::evidence::fact::Finding,
    pub resource: &'finding inventory_core::inventory::ResourceKey,
    pub evidence: &'finding DeployedBalancerEvidence<'evidence>,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq, thiserror::Error)]
pub enum DeployedAssessmentError {
    #[error("deployed policy inputs exceed the supported observation limit")]
    TooManyObservations,
    #[error(transparent)]
    Producer(#[from] ProducerError),
    #[error(transparent)]
    Batch(#[from] BatchError),
}

#[derive(Clone, Copy, Debug, Eq, PartialEq, thiserror::Error)]
pub enum DeployedSavingsError {
    #[error(transparent)]
    Producer(#[from] ProducerError),
    #[error(transparent)]
    Pricing(#[from] PricingAdapterError),
    #[error(transparent)]
    Report(#[from] SavingsReportError),
}

/// Produce a savings row from one deployed policy snapshot through pricing,
/// current-view validation and report serialization. Incomplete policy evidence
/// returns no row before any price is resolved.
pub fn encode_deployed_scoped_savings<'data, 'index, 'spec>(
    input: DeployedPolicyInput<'_, '_>,
    view: &AssessmentView<'data>,
    log: &FindingLog,
    index: &'index PriceIndex,
    price_evidence: NetworkingEvidence<'spec>,
    safe_report: &ShareSafeReport<'data>,
    billing_period: BillingPeriod,
) -> Result<Option<String>, DeployedSavingsError> {
    let observation = observation_from_deployed_evidence(
        input.id,
        input.finding,
        input.resource,
        input.evidence,
    )?;
    encode_observation_scoped_savings(
        &observation,
        input.finding,
        input.resource,
        view,
        log,
        index,
        price_evidence,
        safe_report,
        billing_period,
    )
}

/// Join an observed policy result to a scoped production price and the current
/// report. This is the shared production consumer after evidence production.
pub fn encode_observation_scoped_savings<'data, 'index, 'spec>(
    observation: &Observation<ObservationKey>,
    original: &crate::evidence::fact::Finding,
    resource: &inventory_core::inventory::ResourceKey,
    view: &AssessmentView<'data>,
    log: &FindingLog,
    index: &'index PriceIndex,
    price_evidence: NetworkingEvidence<'spec>,
    safe_report: &ShareSafeReport<'data>,
    billing_period: BillingPeriod,
) -> Result<Option<String>, DeployedSavingsError> {
    let preliminary = super::core::classify(*observation, None);
    let super::core::Classification::Match(_) = preliminary else {
        return Ok(None);
    };
    let scoped = proven_price(
        observation,
        original,
        resource,
        view,
        log,
        index,
        price_evidence,
    )?;
    let classification = super::core::classify(*observation, Some(scoped.price()));
    Ok(encode_scoped_savings(
        view,
        log,
        safe_report,
        &classification,
        &scoped,
        billing_period,
    )?)
}

/// Build the actual policy batch from complete deployed snapshots and join it
/// to price candidates. Missing evidence remains unknown via `assess_batch`.
pub fn assess_deployed_batch(
    inputs: &[DeployedPolicyInput<'_, '_>],
    prices: &[Price<ObservationKey>],
) -> Result<Batch<ObservationKey>, DeployedAssessmentError> {
    if inputs.len() > MAX_OBSERVATIONS {
        return Err(DeployedAssessmentError::TooManyObservations);
    }
    let mut observations: Vec<Observation<ObservationKey>> = Vec::new();
    observations
        .try_reserve_exact(inputs.len())
        .map_err(|_| DeployedAssessmentError::TooManyObservations)?;
    for input in inputs {
        observations.push(observation_from_deployed_evidence(
            input.id,
            input.finding,
            input.resource,
            input.evidence,
        )?);
    }
    Ok(assess_batch(&observations, prices)?)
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
