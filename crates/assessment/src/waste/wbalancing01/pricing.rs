use super::core::{Observation, Price, PriceSource, PriceUnit};
use super::identity::{IdentityError, current_finding, require_original};
use crate::evidence::fact::{Finding, FindingLog, ObservationKey};
use crate::evidence::view::AssessmentView;
use crate::ops::networking_cost::{
    NetworkingCostError, NetworkingEvidence, resolve_networking_price,
};
use crate::prices::p01::{Currency, DecimalScaled, Unit};
use crate::prices::p02::{IndexedRate, PriceIndex};
use crate::prices::p06::{ComponentCharge, ComponentRateSpec, NetworkingComponent};
use inventory_core::inventory::ResourceKey;

#[derive(Clone, Copy, Debug, Eq, PartialEq, thiserror::Error)]
pub enum PricingAdapterError {
    #[error("resolved load-balancer rate is not a scalar hourly charge")]
    UnsupportedUnit,
    #[error("load-balancer component has no priced rate")]
    MissingLoadBalancerRate,
    #[error("load-balancer component has no scoped rate spec")]
    MissingLoadBalancerSpec,
    #[error("observed pricing evidence has no complete interval")]
    MissingInterval,
    #[error("observed pricing evidence has no provenance")]
    MissingProvenance,
    #[error(transparent)]
    Identity(#[from] IdentityError),
    #[error(transparent)]
    Networking(#[from] NetworkingCostError),
}

#[derive(Clone, Copy, Debug)]
pub struct ScopedPrice<'index, 'spec> {
    price: Price<ObservationKey>,
    original: Finding,
    resource: &'spec ResourceKey,
    index: &'index PriceIndex,
    rate: &'index IndexedRate,
    spec: ComponentRateSpec<'spec>,
    billed_quantity: DecimalScaled,
    currency: Currency,
}

impl<'index, 'spec> ScopedPrice<'index, 'spec> {
    pub const fn price(&self) -> Price<ObservationKey> {
        self.price
    }

    pub(super) const fn original(&self) -> &Finding {
        &self.original
    }

    pub const fn resource(&self) -> &'spec ResourceKey {
        self.resource
    }

    pub fn period(&self) -> u64 {
        self.original.period()
    }

    pub const fn index(&self) -> &'index PriceIndex {
        self.index
    }

    pub const fn rate(&self) -> &'index IndexedRate {
        self.rate
    }

    pub const fn spec(&self) -> ComponentRateSpec<'spec> {
        self.spec
    }

    pub const fn billed_quantity(&self) -> DecimalScaled {
        self.billed_quantity
    }

    pub const fn currency(&self) -> Currency {
        self.currency
    }
}

pub fn proven_price<'index, 'spec>(
    observation: &Observation<ObservationKey>,
    original: &Finding,
    original_resource: &ResourceKey,
    view: &AssessmentView<'_>,
    log: &FindingLog,
    index: &'index PriceIndex,
    evidence: NetworkingEvidence<'spec>,
) -> Result<ScopedPrice<'index, 'spec>, PricingAdapterError> {
    if original.observation_key().stable_id() != observation.subject.stable_id() {
        return Err(IdentityError::SubjectMismatch.into());
    }
    if original.period() != observation.subject.period() {
        return Err(IdentityError::PeriodMismatch.into());
    }
    if original_resource != evidence.resource
        || original.subject_key() != original_resource.id.as_str().as_bytes()
    {
        return Err(IdentityError::ResourceMismatch.into());
    }
    let current = current_finding(view, log, observation.subject)?;
    require_original(&current, original, original_resource, observation.id)?;
    let interval = observation
        .interval
        .ok_or(PricingAdapterError::MissingInterval)?;
    let provenance = observation
        .provenance
        .ok_or(PricingAdapterError::MissingProvenance)?;
    let resolved = resolve_networking_price(index, evidence)?;
    let charge = resolved
        .charges()
        .iter()
        .copied()
        .find(|charge| charge.component() == NetworkingComponent::LoadBalancer)
        .ok_or(PricingAdapterError::MissingLoadBalancerRate)?;
    let ComponentCharge::Priced(component) = charge else {
        return Err(PricingAdapterError::MissingLoadBalancerRate);
    };
    let spec = evidence
        .components
        .iter()
        .copied()
        .find(|spec| spec.component == NetworkingComponent::LoadBalancer)
        .ok_or(PricingAdapterError::MissingLoadBalancerSpec)?;
    let offer = index
        .sku(spec.sku, spec.dimensions)
        .ok_or(PricingAdapterError::MissingLoadBalancerRate)?;
    let mut matching_rates = offer.rates_at_instant(evidence.at).filter(|rate| {
        rate.dimension_code() == spec.dimension_code
            && rate.term_type() == spec.term_type
            && rate.as_rate().is_some()
    });
    if !matching_rates
        .next()
        .is_some_and(|rate| std::ptr::eq(rate, component.rate()))
        || matching_rates.next().is_some()
    {
        return Err(PricingAdapterError::MissingLoadBalancerRate);
    }
    let rate = component.rate();
    let scalar = rate.as_rate().ok_or(PricingAdapterError::UnsupportedUnit)?;
    if scalar.unit() != Unit::Hours {
        return Err(PricingAdapterError::UnsupportedUnit);
    }
    let billed_quantity = component.billed_hours();
    let amount = component.amount();
    let currency = scalar.amount().currency();
    Ok(ScopedPrice {
        price: Price {
            id: observation.id,
            subject: observation.subject,
            interval,
            unit: PriceUnit::LoadBalancerHours,
            source: PriceSource::AwsPriceList,
            provenance: Some(provenance),
            quantity_scaled: billed_quantity.scaled_units(),
            rate_minor_per_scaled_hour: scalar.amount().scaled_units(),
            amount_minor: amount.scaled_units(),
        },
        original: *original,
        resource: evidence.resource,
        index: resolved.source(),
        rate,
        spec,
        billed_quantity,
        currency,
    })
}
