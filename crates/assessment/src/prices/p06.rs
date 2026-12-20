use super::p01::{
    Currency, DecimalScaled, Money, PriceError, PricedAmount, Unit, UsageQuantity, price_quantity,
};
use super::p02::{IndexedRate, PriceIndex, PriceInstant};
use super::quote::{
    ItemRateError, ItemRateQuery, RateCandidate, UnpricedReason, resolve_item_rate,
};
use inventory_core::inventory::Region;
use inventory_fleet_core::Partition;
use std::collections::HashMap;
use thiserror::Error;

mod decision;

pub const MAX_NETWORKING_RESOURCES: usize = 10_000;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum NetworkingComponent {
    PublicIpv4,
    NatGateway,
    VpcEndpoint,
    LoadBalancer,
}

impl NetworkingComponent {
    pub const ALL: [Self; 4] = [
        Self::PublicIpv4,
        Self::NatGateway,
        Self::VpcEndpoint,
        Self::LoadBalancer,
    ];
}

#[derive(Clone, Copy, Debug)]
pub struct NetworkingResource<'a> {
    pub component: NetworkingComponent,
    pub hours: DecimalScaled,
    pub shared_address: Option<&'a str>,
}

#[derive(Clone, Copy, Debug)]
pub struct ComponentRateSpec<'a> {
    pub component: NetworkingComponent,
    pub sku: &'a str,
    pub service_code: &'a str,
    pub dimensions: &'a [(&'a str, &'a str)],
    pub dimension_code: &'a str,
    pub term_type: &'a str,
    pub term_attributes: &'a [(&'a str, &'a str)],
    pub applicable_to: &'a [&'a str],
}

#[derive(Clone, Copy, Debug)]
pub struct BytesRateSpec<'a> {
    pub sku: &'a str,
    pub service_code: &'a str,
    pub dimensions: &'a [(&'a str, &'a str)],
    pub dimension_code: &'a str,
    pub term_type: &'a str,
    pub term_attributes: &'a [(&'a str, &'a str)],
    pub applicable_to: &'a [&'a str],
}

#[derive(Clone, Copy, Debug)]
pub struct NetworkingFixedQuery<'a> {
    pub partition: Partition,
    pub region: &'a Region,
    pub currency: Currency,
    pub at: PriceInstant,
    pub components: [ComponentRateSpec<'a>; 4],
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Error)]
#[non_exhaustive]
pub enum NetworkingPriceError {
    #[error("component rate specs must cover each networking component exactly once")]
    InvalidComponentSpecs,
    #[error("a networking resource references a component with no rate spec")]
    MissingComponentSpec,
    #[error("shared address identity must not be empty")]
    InvalidAddress,
    #[error("too many networking resources were supplied")]
    TooManyResources,
    #[error("networking pricing allocation failed")]
    AllocationFailed,
    #[error("invalid networking quantity: {0}")]
    Quantity(#[from] PriceError),
    #[error("fixed rate resolution failed: {0}")]
    Resolution(ItemRateError),
    #[error("resolved fixed rate is not a scalar hourly charge")]
    UnsupportedFixedRate,
    #[error("variable bytes rate resolution failed: {0}")]
    BytesResolution(ItemRateError),
    #[error("resolved variable rate is not a scalar bytes charge")]
    UnsupportedBytesRate,
    #[error("variable bytes were supplied without a bytes rate spec")]
    MissingBytesSpec,
}

#[derive(Clone, Copy, Debug)]
pub struct PricedComponent<'index> {
    component: NetworkingComponent,
    rate: &'index IndexedRate,
    queried_at: PriceInstant,
    billed_hours: DecimalScaled,
    distinct_addresses: usize,
    amount: Money,
}

impl<'index> PricedComponent<'index> {
    pub const fn component(self) -> NetworkingComponent {
        self.component
    }

    pub const fn rate(self) -> &'index IndexedRate {
        self.rate
    }

    pub const fn queried_at(self) -> PriceInstant {
        self.queried_at
    }

    pub const fn billed_hours(self) -> DecimalScaled {
        self.billed_hours
    }

    pub const fn distinct_addresses(self) -> usize {
        self.distinct_addresses
    }

    pub const fn amount(self) -> Money {
        self.amount
    }
}

#[derive(Clone, Copy, Debug)]
pub enum ComponentCharge<'index> {
    Priced(PricedComponent<'index>),
    Unpriced {
        component: NetworkingComponent,
        reason: UnpricedReason,
    },
}

impl<'index> ComponentCharge<'index> {
    pub const fn component(self) -> NetworkingComponent {
        match self {
            Self::Priced(charge) => charge.component(),
            Self::Unpriced { component, .. } => component,
        }
    }

    pub const fn is_priced(self) -> bool {
        matches!(self, Self::Priced(_))
    }
}

#[derive(Clone, Copy, Debug)]
pub enum VariableTraffic {
    Unknown,
    Bytes {
        quantity: UsageQuantity,
        priced: PricedAmount,
    },
}

impl VariableTraffic {
    pub const fn is_unknown(self) -> bool {
        matches!(self, Self::Unknown)
    }
}

#[derive(Clone, Debug)]
pub struct NetworkingFixedPrice<'index> {
    source: &'index PriceIndex,
    charges: Vec<ComponentCharge<'index>>,
    fixed_total: Money,
    variable: VariableTraffic,
}

impl<'index> NetworkingFixedPrice<'index> {
    pub const fn source(&self) -> &'index PriceIndex {
        self.source
    }

    pub fn charges(&self) -> &[ComponentCharge<'index>] {
        &self.charges
    }

    pub const fn fixed_total(&self) -> Money {
        self.fixed_total
    }

    /// Every fixed component is priced with evidenced evidence. Variable traffic
    /// may still be unknown, so the fixed subtotal can be reported on its own.
    pub fn is_fixed_complete(&self) -> bool {
        self.charges.iter().all(|charge| charge.is_priced())
    }

    /// Overall completeness additionally requires classified variable traffic.
    /// Unknown traffic is never treated as zero bytes, so it cannot count as
    /// complete evidence about the whole networking bill.
    pub fn is_complete(&self) -> bool {
        self.charges.iter().all(|charge| charge.is_priced()) && !self.variable.is_unknown()
    }

    pub const fn variable(&self) -> VariableTraffic {
        self.variable
    }
}

pub fn price_networking_fixed<'index>(
    index: &'index PriceIndex,
    query: NetworkingFixedQuery<'_>,
    resources: &[NetworkingResource<'_>],
    bytes_spec: Option<BytesRateSpec<'_>>,
    variable_bytes: Option<DecimalScaled>,
) -> Result<NetworkingFixedPrice<'index>, NetworkingPriceError> {
    if resources.len() > MAX_NETWORKING_RESOURCES {
        return Err(NetworkingPriceError::TooManyResources);
    }
    validate_resources(resources)?;
    validate_component_specs(&query.components)?;
    let mut charges = Vec::new();
    charges
        .try_reserve_exact(NetworkingComponent::ALL.len())
        .map_err(|_| NetworkingPriceError::AllocationFailed)?;
    let mut fixed_total = Money::new(0, query.currency);
    for component in NetworkingComponent::ALL {
        let spec = component_spec(&query.components, component)?;
        match resolve_fixed_rate(index, &query, spec) {
            Ok(resolved) => {
                let charge =
                    price_component(resolved, resources, component, query.currency, query.at)?;
                fixed_total = fixed_total.checked_add(charge.amount())?;
                charges.push(ComponentCharge::Priced(charge));
            }
            Err(ItemRateError::Unpriced(reason)) => {
                charges.push(ComponentCharge::Unpriced { component, reason });
            }
            Err(error) => return Err(NetworkingPriceError::Resolution(error)),
        }
    }
    let variable = price_variable(index, &query, bytes_spec, variable_bytes)?;
    Ok(NetworkingFixedPrice {
        source: index,
        charges,
        fixed_total,
        variable,
    })
}

fn validate_component_specs(
    components: &[ComponentRateSpec<'_>],
) -> Result<(), NetworkingPriceError> {
    if components.len() != NetworkingComponent::ALL.len() {
        return Err(NetworkingPriceError::InvalidComponentSpecs);
    }
    for component in NetworkingComponent::ALL {
        if components
            .iter()
            .filter(|spec| spec.component == component)
            .count()
            != 1
        {
            return Err(NetworkingPriceError::InvalidComponentSpecs);
        }
    }
    Ok(())
}

fn validate_resources(resources: &[NetworkingResource<'_>]) -> Result<(), NetworkingPriceError> {
    for resource in resources {
        if resource.hours.scaled_units() < 0 {
            return Err(NetworkingPriceError::Quantity(PriceError::NegativeQuantity));
        }
        if resource.shared_address.is_some_and(str::is_empty) {
            return Err(NetworkingPriceError::InvalidAddress);
        }
    }
    Ok(())
}

fn component_spec<'spec>(
    components: &[ComponentRateSpec<'spec>],
    component: NetworkingComponent,
) -> Result<ComponentRateSpec<'spec>, NetworkingPriceError> {
    components
        .iter()
        .find(|spec| spec.component == component)
        .copied()
        .ok_or(NetworkingPriceError::MissingComponentSpec)
}

fn resolve_fixed_rate<'index, 'query>(
    index: &'index PriceIndex,
    query: &NetworkingFixedQuery<'query>,
    spec: ComponentRateSpec<'query>,
) -> Result<&'index IndexedRate, ItemRateError> {
    let candidates = [RateCandidate {
        sku: spec.sku,
        dimension_code: spec.dimension_code,
    }];
    resolve_item_rate(
        index,
        ItemRateQuery {
            partition: query.partition,
            region: query.region,
            service_code: spec.service_code,
            dimensions: spec.dimensions,
            candidates: &candidates,
            term_attributes: spec.term_attributes,
            applicable_to: spec.applicable_to,
            term_type: spec.term_type,
            currency: query.currency,
            at: query.at,
            tier: 0,
        },
    )
    .map(|resolved| resolved.rate())
}

fn price_component<'index>(
    rate: &'index IndexedRate,
    resources: &[NetworkingResource<'_>],
    component: NetworkingComponent,
    currency: Currency,
    queried_at: PriceInstant,
) -> Result<PricedComponent<'index>, NetworkingPriceError> {
    if rate.amount().currency() != currency {
        return Err(NetworkingPriceError::Quantity(PriceError::CurrencyMismatch));
    }
    let scalar = rate
        .as_rate()
        .ok_or(NetworkingPriceError::UnsupportedFixedRate)?;
    if scalar.unit() != Unit::Hours {
        return Err(NetworkingPriceError::UnsupportedFixedRate);
    }
    let mut shared_address_hours = HashMap::<&str, i128>::new();
    let mut billed_hours = 0_i128;
    for resource in resources
        .iter()
        .copied()
        .filter(|resource| resource.component == component)
    {
        let claim = resource.hours.scaled_units();
        let address = (component == NetworkingComponent::PublicIpv4)
            .then_some(resource.shared_address)
            .flatten();
        if let Some(address) = address {
            match shared_address_hours.get_mut(address) {
                Some(previous) => {
                    *previous = decision::billed_max(&[*previous, claim]);
                }
                None => {
                    shared_address_hours
                        .try_reserve(1)
                        .map_err(|_| NetworkingPriceError::AllocationFailed)?;
                    shared_address_hours.insert(address, claim);
                }
            }
        } else {
            billed_hours = decision::checked_total(billed_hours, claim)
                .map_err(|_| NetworkingPriceError::Quantity(PriceError::Overflow))?;
        }
    }
    for group_hours in shared_address_hours.values() {
        billed_hours = decision::checked_total(billed_hours, *group_hours)
            .map_err(|_| NetworkingPriceError::Quantity(PriceError::Overflow))?;
    }
    let distinct_addresses = shared_address_hours.len();
    let quantity = UsageQuantity::new(Unit::Hours, DecimalScaled::from_scaled(billed_hours))?;
    let priced = price_quantity(scalar, quantity)?;
    Ok(PricedComponent {
        component,
        rate,
        queried_at,
        billed_hours: DecimalScaled::from_scaled(billed_hours),
        distinct_addresses,
        amount: priced.amount(),
    })
}

fn price_variable(
    index: &PriceIndex,
    query: &NetworkingFixedQuery<'_>,
    bytes_spec: Option<BytesRateSpec<'_>>,
    variable_bytes: Option<DecimalScaled>,
) -> Result<VariableTraffic, NetworkingPriceError> {
    let bytes = match decision::traffic_evidence(variable_bytes.map(|bytes| bytes.scaled_units())) {
        decision::TrafficEvidence::Unknown => return Ok(VariableTraffic::Unknown),
        decision::TrafficEvidence::Bytes(bytes) => DecimalScaled::from_scaled(bytes),
    };
    let Some(spec) = bytes_spec else {
        return Err(NetworkingPriceError::MissingBytesSpec);
    };
    let quantity = UsageQuantity::new(Unit::Bytes, bytes)?;
    let candidates = [RateCandidate {
        sku: spec.sku,
        dimension_code: spec.dimension_code,
    }];
    let resolved = resolve_item_rate(
        index,
        ItemRateQuery {
            partition: query.partition,
            region: query.region,
            service_code: spec.service_code,
            dimensions: spec.dimensions,
            candidates: &candidates,
            term_attributes: spec.term_attributes,
            applicable_to: spec.applicable_to,
            term_type: spec.term_type,
            currency: query.currency,
            at: query.at,
            tier: 0,
        },
    )
    .map_err(NetworkingPriceError::BytesResolution)?;
    let scalar = resolved
        .rate()
        .as_rate()
        .ok_or(NetworkingPriceError::UnsupportedBytesRate)?;
    if scalar.unit() != Unit::Bytes {
        return Err(NetworkingPriceError::UnsupportedBytesRate);
    }
    let priced = price_quantity(scalar, quantity)?;
    if priced.amount().currency() != query.currency {
        return Err(NetworkingPriceError::Quantity(PriceError::CurrencyMismatch));
    }
    Ok(VariableTraffic::Bytes { quantity, priced })
}
