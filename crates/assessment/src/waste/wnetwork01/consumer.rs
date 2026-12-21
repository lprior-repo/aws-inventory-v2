use super::decision::{
    CheckId, CurrencyCode, Decision, Evidence, PriceEvidence, PriceObservation, Provenance, Source,
    Unit, UnknownReason, UnpricedReason, classify, price_instant_error,
};
use crate::evidence::view::{AssessmentView, FindingView};
use crate::ops::networking_cost::{
    NetworkingCostError, NetworkingEvidence, resolve_networking_price,
};
use crate::prices::p01::Currency;
use crate::prices::p02::{PriceIndex, PriceInstant};
use crate::prices::p06::{ComponentCharge, NetworkingComponent};
use crate::prices::quote::UnpricedReason as IndexedUnpricedReason;
use crate::report::csv::savings::{
    BillingPeriod, SavingsInputError, SavingsRecommendationInput, encode_savings_csv,
};
use crate::report::redaction::ShareSafeReport;
use inventory_core::inventory::ResourceKey;
use thiserror::Error;

pub const MAX_BATCH_INPUTS: usize = 1_024;

#[derive(Debug, Error)]
pub enum NetworkReportError {
    #[error(transparent)]
    Assessment(#[from] NetworkConsumerError),
    #[error("priced network result has no exact current finding in the report")]
    MissingCurrentFinding,
    #[error("priced network result has multiple matching current findings")]
    AmbiguousCurrentFinding,
    #[error("network savings amount cannot be represented in the CSV contract")]
    AmountNotRepresentable,
    #[error(transparent)]
    Input(#[from] SavingsInputError),
    #[error(transparent)]
    Projection(#[from] crate::report::csv::savings::SavingsProjectionError),
}

/// A bounded assessment batch and its current-only, share-safe savings CSV.
#[derive(Debug)]
pub struct NetworkSavingsReport {
    decisions: Vec<Decision>,
    savings_csv: String,
}

impl NetworkSavingsReport {
    pub fn decisions(&self) -> &[Decision] {
        &self.decisions
    }

    pub fn savings_csv(&self) -> &str {
        &self.savings_csv
    }
}

/// A deployed inventory observation plus the attestations for its price join.
/// `subject_id` is the caller's stable inventory subject token and must equal
/// the token in `evidence`. `subject_resource` must be the exact key used by
/// the pricing evidence, preventing same-kind cross-resource joins.
#[derive(Clone, Copy, Debug)]
pub struct DeployedNetwork<'a> {
    pub check: CheckId,
    pub subject_id: u64,
    pub subject_resource: &'a ResourceKey,
    pub evidence: Evidence,
    pub networking: NetworkingEvidence<'a>,
    pub price_source: Option<Source>,
    pub price_provenance: Option<Provenance>,
}

#[derive(Debug, Error)]
pub enum NetworkConsumerError {
    #[error("networking price resolution failed: {0}")]
    Pricing(#[from] NetworkingCostError),
    #[error("the real pricing boundary returned no charge for the requested component")]
    MissingCharge,
    #[error("conflicting evidence for subject {subject} and check {check:?}")]
    ConflictingEvidence { subject: u64, check: CheckId },
    #[error("network waste batch exceeds {MAX_BATCH_INPUTS} inputs")]
    TooManyInputs,
    #[error("network waste batch allocation failed")]
    Allocation,
}

fn instant_epoch_millis(instant: PriceInstant) -> Option<i64> {
    let date = instant.date();
    if instant.second_of_day() >= 86_400 {
        return None;
    }
    let midnight = time::Date::from_calendar_date(
        i32::from(date.year()),
        time::Month::try_from(date.month()).ok()?,
        date.day(),
    )
    .ok()?
    .midnight()
    .assume_utc()
    .unix_timestamp();
    let second = i64::from(instant.second_of_day());
    midnight
        .checked_mul(1_000)?
        .checked_add(second.checked_mul(1_000)?)
}

/// Stable subject token derived from the complete inventory resource identity.
/// The full digest remains separately attested in `Evidence::resource_identity`;
/// this compact token binds the public batch key to that exact resource.
pub fn stable_resource_subject_id(resource: &ResourceKey) -> u64 {
    resource
        .digest()
        .as_bytes()
        .iter()
        .take(8)
        .fold(0u64, |value, byte| (value << 8) | u64::from(*byte))
}

fn component_for(check: CheckId) -> NetworkingComponent {
    match check {
        CheckId::UnassociatedElasticIp => NetworkingComponent::PublicIpv4,
        CheckId::NatWithoutRouteReferences => NetworkingComponent::NatGateway,
    }
}

fn map_unpriced(reason: IndexedUnpricedReason) -> UnpricedReason {
    match reason {
        IndexedUnpricedReason::SkuAbsent => UnpricedReason::SkuAbsent,
        IndexedUnpricedReason::UnknownDimension => UnpricedReason::UnknownDimension,
        IndexedUnpricedReason::TermAbsent => UnpricedReason::TermAbsent,
        IndexedUnpricedReason::CurrencyAbsent => UnpricedReason::CurrencyAbsent,
        IndexedUnpricedReason::EffectiveDateAbsent => UnpricedReason::EffectiveDateAbsent,
        IndexedUnpricedReason::TierAbsent => UnpricedReason::TierAbsent,
        IndexedUnpricedReason::NoMatchingRate => UnpricedReason::NoMatchingRate,
        IndexedUnpricedReason::AmbiguousSku => UnpricedReason::AmbiguousSku,
        IndexedUnpricedReason::AmbiguousDimension => UnpricedReason::AmbiguousDimension,
        IndexedUnpricedReason::AmbiguousRate => UnpricedReason::AmbiguousRate,
        IndexedUnpricedReason::UnmatchedDimensions => UnpricedReason::UnmatchedDimensions,
        _ => UnpricedReason::NoMatchingRate,
    }
}

/// Consume the production networking resolver, then join its charge to the
/// pure policy core. No rate or amount is calculated in this crate slice.
pub fn assess_deployed(
    index: &PriceIndex,
    input: DeployedNetwork<'_>,
) -> Result<Decision, NetworkConsumerError> {
    if input.evidence.subject.is_none() {
        return Ok(Decision::Unknown {
            check: input.check,
            reason: UnknownReason::MissingSubject,
        });
    }
    let resource_identity = input.networking.resource.digest();
    if input.subject_id != stable_resource_subject_id(input.networking.resource)
        || input.evidence.subject != Some(input.subject_id)
        || input.subject_resource != input.networking.resource
        || input.evidence.resource_identity != Some(*resource_identity.as_bytes())
    {
        return Ok(Decision::Unknown {
            check: input.check,
            reason: UnknownReason::SubjectMismatch,
        });
    }
    // Reject incomplete or counterevidenced hygiene before consulting pricing;
    // an unavailable rate must never turn an unknown/adverse case into a match.
    let preflight = classify(input.check, input.evidence, PriceEvidence::Missing);
    match preflight {
        Decision::Unknown { .. } | Decision::NoMatch | Decision::Protected { .. } => {
            return Ok(preflight);
        }
        Decision::NotAssessed { .. }
        | Decision::BelowThreshold { .. }
        | Decision::Priced { .. } => {}
    }
    // The resolver's instant must be the exact observed interval end. Check
    // this before lookup so a valid rate at a forged time cannot publish.
    if let Some(decision) = price_instant_error(
        input.check,
        input.evidence.interval,
        input.evidence.observed_at_ms,
        instant_epoch_millis(input.networking.at),
    ) {
        return Ok(decision);
    }
    let component = component_for(input.check);
    let price = resolve_networking_price(index, input.networking)?;
    let charge = price
        .charges()
        .iter()
        .find(|charge| charge.component() == component)
        .copied()
        .ok_or(NetworkConsumerError::MissingCharge)?;
    let evidence = match charge {
        ComponentCharge::Priced(priced) => PriceEvidence::Priced(PriceObservation {
            check: input.check,
            subject: input.evidence.subject,
            interval: input.evidence.interval,
            quantity: Some(priced.billed_hours().scaled_units()),
            unit: Some(Unit::Hours),
            source: input.price_source,
            provenance: input.price_provenance,
            currency: if priced.amount().currency() == Currency::USD {
                CurrencyCode::Usd
            } else {
                CurrencyCode::Other
            },
            amount: priced.amount().scaled_units(),
        }),
        ComponentCharge::Unpriced { reason, .. } => PriceEvidence::Unpriced(map_unpriced(reason)),
    };
    Ok(classify(input.check, input.evidence, evidence))
}

fn amount_text(amount: i128) -> Result<String, NetworkReportError> {
    if amount <= 0 {
        return Err(NetworkReportError::AmountNotRepresentable);
    }
    let whole = amount / 10_000_000_000;
    let fraction = u64::try_from(amount % 10_000_000_000)
        .map_err(|_| NetworkReportError::AmountNotRepresentable)?;
    let mut digits = 1usize;
    let mut rest = whole / 10;
    while rest > 0 {
        digits = digits
            .checked_add(1)
            .ok_or(NetworkReportError::AmountNotRepresentable)?;
        rest /= 10;
    }
    let capacity = digits
        .checked_add(11)
        .ok_or(NetworkReportError::AmountNotRepresentable)?;
    let mut text = String::new();
    text.try_reserve_exact(capacity)
        .map_err(|_| NetworkReportError::AmountNotRepresentable)?;
    use std::fmt::Write;
    write!(text, "{whole}.{fraction:010}")
        .map_err(|_| NetworkReportError::AmountNotRepresentable)?;
    while text.ends_with('0') {
        text.pop();
    }
    if text.ends_with('.') {
        text.pop();
    }
    crate::report::csv::savings::SavingsAmount::new(&text)
        .map_err(|_| NetworkReportError::AmountNotRepresentable)?;
    Ok(text)
}

fn current_finding_for<'view, 'data: 'view>(
    view: &AssessmentView<'data>,
    safe_report: &ShareSafeReport<'data>,
    check: CheckId,
    interval: super::Interval,
    resource: &ResourceKey,
) -> Result<FindingView<'view>, NetworkReportError> {
    let observed_at_ms =
        u64::try_from(interval.end_ms).map_err(|_| NetworkReportError::MissingCurrentFinding)?;
    let mut matched = None;
    for (ordinal, finding) in view.findings().enumerate() {
        if finding.resource() != resource
            || finding.finding().rule_id() != super::stable_id(check).as_bytes()
            || finding.finding().subject_key() != resource.id.as_str().as_bytes()
            || finding.finding().envelope().observed_at_ms() != observed_at_ms
        {
            continue;
        }
        let report_local_id =
            u32::try_from(ordinal).map_err(|_| NetworkReportError::MissingCurrentFinding)?;
        if !safe_report.finding_matches(
            report_local_id,
            finding.finding(),
            finding.resource(),
            finding.rank(),
        ) {
            continue;
        }
        if matched.is_some() {
            return Err(NetworkReportError::AmbiguousCurrentFinding);
        }
        matched = Some(finding);
    }
    matched.ok_or(NetworkReportError::MissingCurrentFinding)
}

fn encode_prepared<'a, 'data: 'a>(
    inputs: &'a [DeployedNetwork<'_>],
    view: &'a AssessmentView<'data>,
    safe_report: &ShareSafeReport<'data>,
    prepared: &'a [(CheckId, u64, super::Interval, String)],
) -> Result<String, NetworkReportError> {
    let mut recommendations = Vec::new();
    recommendations
        .try_reserve_exact(prepared.len())
        .map_err(|_| NetworkReportError::AmountNotRepresentable)?;
    for (check, subject, interval, amount) in prepared {
        let input = inputs
            .iter()
            .find(|input| input.check == *check && input.subject_id == *subject)
            .ok_or(NetworkReportError::MissingCurrentFinding)?;
        let finding = current_finding_for(
            view,
            safe_report,
            *check,
            *interval,
            input.networking.resource,
        )?;
        recommendations.push(SavingsRecommendationInput::new(
            finding,
            Some(amount),
            "USD",
            BillingPeriod::Hourly,
        )?);
    }
    encode_savings_csv(view, safe_report, &recommendations).map_err(Into::into)
}

/// Evaluate deployed observations and route priced results through the
/// existing current-finding, redaction and savings-CSV projection boundary.
pub fn assess_report_batch<'view, 'data: 'view>(
    index: &PriceIndex,
    inputs: &[DeployedNetwork<'_>],
    view: &AssessmentView<'data>,
    safe_report: &ShareSafeReport<'data>,
) -> Result<NetworkSavingsReport, NetworkReportError> {
    let decisions = assess_batch(index, inputs)?;
    let mut prepared: Vec<(CheckId, u64, super::Interval, String)> = Vec::new();
    prepared
        .try_reserve_exact(decisions.len())
        .map_err(|_| NetworkReportError::AmountNotRepresentable)?;
    for decision in &decisions {
        let Decision::Priced {
            evidence,
            component,
        } = decision
        else {
            continue;
        };
        prepared.push((
            evidence.check,
            evidence.subject,
            evidence.interval,
            amount_text(component.amount)?,
        ));
    }
    let savings_csv = encode_prepared(inputs, view, safe_report, &prepared)?;
    Ok(NetworkSavingsReport {
        decisions,
        savings_csv,
    })
}

fn check_rank(check: CheckId) -> u8 {
    match check {
        CheckId::UnassociatedElasticIp => 0,
        CheckId::NatWithoutRouteReferences => 1,
    }
}

/// Evaluate a bounded batch without double counting. Exact observable
/// duplicates collapse; conflicting observations fail the whole batch rather
/// than publishing an order-dependent winner. NoMatch rows are omitted only
/// after conflict detection, so an active counterexample cannot leave a stale
/// positive from an earlier row.
pub fn assess_batch(
    index: &PriceIndex,
    inputs: &[DeployedNetwork<'_>],
) -> Result<Vec<Decision>, NetworkConsumerError> {
    if inputs.len() > MAX_BATCH_INPUTS {
        return Err(NetworkConsumerError::TooManyInputs);
    }
    let mut keyed: Vec<(u64, CheckId, Decision)> = Vec::new();
    keyed
        .try_reserve_exact(inputs.len())
        .map_err(|_| NetworkConsumerError::Allocation)?;
    for input in inputs {
        let decision = assess_deployed(index, *input)?;
        let key = (input.subject_id, input.check);
        if let Some(existing) = keyed
            .iter_mut()
            .find(|(subject, check, _)| (*subject, *check) == key)
        {
            if existing.2 != decision {
                return Err(NetworkConsumerError::ConflictingEvidence {
                    subject: key.0,
                    check: key.1,
                });
            }
            continue;
        }
        keyed.push((key.0, key.1, decision));
    }
    keyed.sort_by_key(|(subject, check, _)| (*subject, check_rank(*check)));
    Ok(keyed
        .into_iter()
        .filter(|(_, _, decision)| !matches!(decision, Decision::NoMatch))
        .map(|(_, _, decision)| decision)
        .collect())
}
