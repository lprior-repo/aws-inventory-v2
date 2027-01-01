use crate::prices::p01::{Currency, DecimalScaled};
use crate::prices::p02::{PriceIndex, PriceInstant};
use crate::prices::p06::{
    BytesRateSpec, ComponentRateSpec, NetworkingComponent, NetworkingFixedPrice,
    NetworkingFixedQuery, NetworkingPriceError, NetworkingResource, price_networking_fixed,
};
use inventory_core::inventory::ResourceKey;
use thiserror::Error;

struct KindBinding {
    primary: NetworkingComponent,
    secondaries: &'static [NetworkingComponent],
}

const NAT_SECONDARIES: &[NetworkingComponent] = &[NetworkingComponent::PublicIpv4];
const LOAD_BALANCER_SECONDARIES: &[NetworkingComponent] = &[NetworkingComponent::PublicIpv4];

fn kind_binding(kind: &str) -> Option<KindBinding> {
    match kind {
        "AWS::EC2::NatGateway" => Some(KindBinding {
            primary: NetworkingComponent::NatGateway,
            secondaries: NAT_SECONDARIES,
        }),
        "AWS::EC2::EIP" => Some(KindBinding {
            primary: NetworkingComponent::PublicIpv4,
            secondaries: &[],
        }),
        "AWS::EC2::VPCEndpoint" => Some(KindBinding {
            primary: NetworkingComponent::VpcEndpoint,
            secondaries: &[],
        }),
        "AWS::ElasticLoadBalancingV2::LoadBalancer" => Some(KindBinding {
            primary: NetworkingComponent::LoadBalancer,
            secondaries: LOAD_BALANCER_SECONDARIES,
        }),
        _ => None,
    }
}

#[derive(Clone, Copy, Debug)]
pub struct NetworkingEvidence<'a> {
    pub resource: &'a ResourceKey,
    pub resources: &'a [NetworkingResource<'a>],
    pub components: &'a [ComponentRateSpec<'a>; 4],
    pub bytes_spec: Option<BytesRateSpec<'a>>,
    pub variable_bytes: Option<i128>,
    pub ownership: AddressOwnership<'a>,
    pub at: PriceInstant,
}

#[derive(Clone, Copy, Debug)]
pub enum AddressOwnership<'a> {
    Unattested,
    Complete { owned: &'a [&'a str] },
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Error)]
#[non_exhaustive]
pub enum NetworkingCostError {
    #[error("inventory resource kind is not supported for networking cost")]
    UnsupportedResourceKind,
    #[error("networking evidence carries no resources")]
    EmptyEvidence,
    #[error("networking evidence claims a component the inventory resource cannot own")]
    ForeignResourceClaim,
    #[error("networking evidence omits the primary component of its inventory kind")]
    MissingPrimaryComponent,
    #[error("inventory does not attest ownership of a shared address on this resource")]
    UnverifiedOwnership,
    #[error("secondary shared address claim has no address identity")]
    UnidentifiedAddress,
    #[error("networking hours are negative")]
    NegativeHours,
    #[error("shared address identity is empty")]
    InvalidAddress,
    #[error("variable bytes are negative")]
    NegativeBytes,
    #[error("networking price resolution failed: {0}")]
    Price(#[from] NetworkingPriceError),
}

pub fn resolve_networking_price<'index>(
    index: &'index PriceIndex,
    evidence: NetworkingEvidence<'_>,
) -> Result<NetworkingFixedPrice<'index>, NetworkingCostError> {
    validate_evidence(&evidence)?;
    let bytes = evidence.variable_bytes.map(DecimalScaled::from_scaled);
    let query = NetworkingFixedQuery {
        partition: index.partition(),
        region: &evidence.resource.region,
        currency: Currency::USD,
        at: evidence.at,
        components: *evidence.components,
    };
    price_networking_fixed(index, query, evidence.resources, evidence.bytes_spec, bytes)
        .map_err(NetworkingCostError::Price)
}

fn validate_evidence(evidence: &NetworkingEvidence<'_>) -> Result<(), NetworkingCostError> {
    let binding = kind_binding(evidence.resource.kind.as_str())
        .ok_or(NetworkingCostError::UnsupportedResourceKind)?;
    if evidence.resources.is_empty() {
        return Err(NetworkingCostError::EmptyEvidence);
    }
    if evidence.variable_bytes.is_some_and(|bytes| bytes < 0) {
        return Err(NetworkingCostError::NegativeBytes);
    }
    let mut primary_claimed = false;
    for resource in evidence.resources {
        if resource.hours.scaled_units() < 0 {
            return Err(NetworkingCostError::NegativeHours);
        }
        if resource.shared_address.is_some_and(str::is_empty) {
            return Err(NetworkingCostError::InvalidAddress);
        }
        if resource.component == binding.primary {
            primary_claimed = true;
            continue;
        }
        if !binding.secondaries.contains(&resource.component) {
            return Err(NetworkingCostError::ForeignResourceClaim);
        }
        validate_secondary(resource, evidence.ownership)?;
    }
    if !primary_claimed {
        return Err(NetworkingCostError::MissingPrimaryComponent);
    }
    Ok(())
}

fn validate_secondary(
    resource: &NetworkingResource<'_>,
    ownership: AddressOwnership<'_>,
) -> Result<(), NetworkingCostError> {
    let Some(address) = resource.shared_address else {
        return Err(NetworkingCostError::UnidentifiedAddress);
    };
    match ownership {
        AddressOwnership::Complete { owned } if owned.contains(&address) => Ok(()),
        AddressOwnership::Complete { .. } => Err(NetworkingCostError::ForeignResourceClaim),
        AddressOwnership::Unattested => Err(NetworkingCostError::UnverifiedOwnership),
    }
}
