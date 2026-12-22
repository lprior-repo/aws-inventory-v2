use crate::prices::p01::{Currency, DecimalScaled};
use crate::prices::p02::{PriceIndex, PriceInstant};
use crate::prices::p06::{
    BytesRateSpec, ComponentRateSpec, NetworkingComponent, NetworkingFixedPrice,
    NetworkingFixedQuery, NetworkingPriceError, NetworkingResource, price_networking_fixed,
};
use inventory_core::inventory::ResourceKey;
use thiserror::Error;

/// Fixed hourly components that the inventory kind itself owns.
struct KindBinding {
    primary: NetworkingComponent,
    secondaries: &'static [NetworkingComponent],
}

const NAT_SECONDARIES: &[NetworkingComponent] = &[NetworkingComponent::PublicIpv4];
const LOAD_BALANCER_SECONDARIES: &[NetworkingComponent] = &[NetworkingComponent::PublicIpv4];

/// Bind an inventory kind to the networking components its resource can
/// legitimately claim. Public IPv4 charges stay legitimate for resources whose
/// own addresses produce them; unrelated components never bind.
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

/// Evidence a caller must supply from the inventory for one networking
/// estimate. Missing bytes stay `None` and surface as unknown variable
/// traffic; nothing is defaulted or invented.
#[derive(Clone, Copy, Debug)]
pub struct NetworkingEvidence<'a> {
    pub resource: &'a ResourceKey,
    pub resources: &'a [NetworkingResource<'a>],
    pub components: &'a [ComponentRateSpec<'a>; 4],
    pub bytes_spec: Option<BytesRateSpec<'a>>,
    pub variable_bytes: Option<i128>,
    /// What the inventory attests about address ownership for `resource`.
    /// Address text itself is never inspected; foreignness must come from
    /// complete inventory evidence, never from absence of a report.
    pub ownership: AddressOwnership<'a>,
    pub at: PriceInstant,
}

/// Explicitly distinguishes an inventory that never reported address
/// ownership from one that reported completely.
#[derive(Clone, Copy, Debug)]
pub enum AddressOwnership<'a> {
    /// The inventory carries no ownership report for this resource; address
    /// provenance is unknown and nothing can be proven foreign from it.
    Unattested,
    /// The inventory reports ownership completely: exactly these addresses
    /// belong to the resource, so any other shared address is proven foreign.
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
    validate_evidence(evidence)?;
    let bytes = evidence.variable_bytes.map(DecimalScaled::from_scaled);
    // Price in the index's own partition (the region check in rate
    // resolution keeps the resource inside it). AWS list prices are USD in
    // the partitions this index ingests, and the index carries no currency.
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

/// Fail closed on evidence this boundary cannot attribute to the inventory
/// resource. Validation runs before any rate resolution so an invalid claim can
/// never be priced.
fn validate_evidence(evidence: NetworkingEvidence<'_>) -> Result<(), NetworkingCostError> {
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

/// Secondary public-address claims must identify an address and the inventory
/// must attest that this resource owns it. Complete evidence can prove a claim
/// foreign; unattested evidence leaves ownership unverified; an absent address
/// identity cannot be attributed at all. Primary claims, including standalone
/// IPv4, are not subject to this secondary-claim check.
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
