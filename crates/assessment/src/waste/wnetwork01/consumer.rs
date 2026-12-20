use super::decision::{
    CheckId, CurrencyCode, Decision, Evidence, PriceEvidence, PriceObservation, Provenance, Source,
    Unit, UnknownReason, UnpricedReason, classify, price_instant_error,
};
use crate::ops::networking_cost::{
    NetworkingCostError, NetworkingEvidence, resolve_networking_price,
};
use crate::prices::p01::Currency;
use crate::prices::p02::{PriceIndex, PriceInstant};
use crate::prices::p06::{ComponentCharge, NetworkingComponent};
use crate::prices::quote::UnpricedReason as IndexedUnpricedReason;
use thiserror::Error;

pub const MAX_BATCH_INPUTS: usize = 1_024;

/// A deployed inventory observation plus the attestations for its price join.
/// `subject_id` is the caller's stable inventory subject token; it must equal
/// the token in `evidence`, and the real resource key is checked by the
/// networking cost boundary.
#[derive(Clone, Copy, Debug)]
pub struct DeployedNetwork<'a> {
    pub check: CheckId,
    pub subject_id: u64,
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
    if input.evidence.subject != Some(input.subject_id) {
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
