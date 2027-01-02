#[cfg(inventory_verus)]
use vstd::{prelude::*, string::StringSliceAdditionalSpecFns};

#[cfg(not(any(inventory_verus, flux)))]
use crate::{
    prices::{
        p01::Currency,
        p02::{IndexedRate, PriceInstant},
        p06::{NetworkingComponent, NetworkingFixedQuery, PricedComponent},
    },
    snapshot::snap::SnapshotManifest,
};
#[cfg(not(any(inventory_verus, flux)))]
use inventory_core::{
    inventory::{Observation, ResourceId},
    record::{FieldId, RecordError, ValueRef},
};
#[cfg(not(any(inventory_verus, flux)))]
use inventory_fleet_core::Partition;
#[cfg(not(any(inventory_verus, flux)))]
use inventory_read::StoredResource;

#[cfg_attr(inventory_verus, verus_verify)]
pub const HOUR_MS: u64 = 3_600_000;
#[cfg_attr(inventory_verus, verus_verify)]
pub const LOOKBACK_HOURS: u64 = 720;
#[cfg_attr(inventory_verus, verus_verify)]
pub const LOOKBACK_MS: u64 = 2_592_000_000;
#[cfg_attr(inventory_verus, verus_verify)]
pub const MIN_SAVINGS_MICRO_USD: u64 = 1_000_000;

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, derive(Structural))]
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum PolicyId {
    UnassociatedIpamAllocationCost,
    OrphanedInterfaceEndpoint,
}

impl PolicyId {
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::UnassociatedIpamAllocationCost => "network.unassociated_ipam_allocation_cost",
            Self::OrphanedInterfaceEndpoint => "network.orphaned_interface_endpoint",
        }
    }

    #[must_use]
    pub const fn rank(self) -> u8 {
        match self {
            Self::UnassociatedIpamAllocationCost => 0,
            Self::OrphanedInterfaceEndpoint => 1,
        }
    }
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, derive(Structural))]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum NetworkKind {
    IpamPoolAllocation,
    VpcEndpoint,
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, derive(Structural))]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AwsSource {
    Ec2DescribeIpamPoolAllocations,
    Ec2DescribeVpcEndpoints,
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, derive(Structural))]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Unit {
    Address,
    Endpoint,
    Byte,
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, derive(Structural))]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Provenance {
    AllocationCidr,
    EndpointInventory,
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, derive(Structural))]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum PriceSource {
    AwsPricing,
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, derive(Structural))]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum EndpointType {
    Interface,
    Gateway,
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, derive(Structural))]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum EndpointState {
    Available,
    Pending,
    Deleted,
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, derive(Structural))]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Remediation {
    ReviewAndReleaseIpamAllocation,
    ReviewAndDeleteOrphanedEndpoint,
}

impl Remediation {
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::ReviewAndReleaseIpamAllocation => {
                "validate ownership, then release or intentionally associate the allocation"
            }
            Self::ReviewAndDeleteOrphanedEndpoint => {
                "validate that no consumers remain, then delete the orphaned endpoint"
            }
        }
    }
}

#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct PolicySpec {
    pub id: PolicyId,
    pub kind: NetworkKind,
    pub source: AwsSource,
    pub unit: Unit,
    pub provenance: Provenance,
    pub signal: &'static str,
    pub threshold: &'static str,
    pub lookback_ms: u64,
    pub exclusions: &'static str,
    pub remediation: Remediation,
    pub exact_quantity: Option<u64>,
}

#[cfg_attr(inventory_verus, verus_verify)]
pub const IPAM_POLICY: PolicySpec = PolicySpec {
    id: PolicyId::UnassociatedIpamAllocationCost,
    kind: NetworkKind::IpamPoolAllocation,
    source: AwsSource::Ec2DescribeIpamPoolAllocations,
    unit: Unit::Address,
    provenance: Provenance::AllocationCidr,
    signal: "DescribeIpamPoolAllocations.ResourceId is explicitly null",
    threshold: "quantity >= 1 address and interval savings >= 1000000 micro-USD",
    lookback_ms: LOOKBACK_MS,
    exclusions: "associated resource, active counterexample, protection, retention, incomplete scope",
    remediation: Remediation::ReviewAndReleaseIpamAllocation,
    exact_quantity: None,
};

#[cfg_attr(inventory_verus, verus_verify)]
pub const ENDPOINT_POLICY: PolicySpec = PolicySpec {
    id: PolicyId::OrphanedInterfaceEndpoint,
    kind: NetworkKind::VpcEndpoint,
    source: AwsSource::Ec2DescribeVpcEndpoints,
    unit: Unit::Endpoint,
    provenance: Provenance::EndpointInventory,
    signal: "Interface endpoint is available and DescribeNetworkInterfaces scope reports zero ENIs",
    threshold: "quantity == 1 endpoint and interval savings >= 1000000 micro-USD",
    lookback_ms: LOOKBACK_MS,
    exclusions: "any ENI, active counterexample, non-interface/non-available state, protection, retention, incomplete scope",
    remediation: Remediation::ReviewAndDeleteOrphanedEndpoint,
    exact_quantity: Some(1),
};

#[cfg_attr(inventory_verus, verus_verify)]
pub const POLICIES: [PolicySpec; 2] = [IPAM_POLICY, ENDPOINT_POLICY];

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures *result == policy_spec_spec(id),))]
#[must_use]
pub const fn policy_spec(id: PolicyId) -> &'static PolicySpec {
    match id {
        PolicyId::UnassociatedIpamAllocationCost => &IPAM_POLICY,
        PolicyId::OrphanedInterfaceEndpoint => &ENDPOINT_POLICY,
    }
}

#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Interval {
    pub start_ms: u64,
    pub end_ms: u64,
    pub as_of_ms: u64,
}

#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ProvenQuantity<'a> {
    pub(crate) subject: &'a str,
    pub(crate) value: u64,
    pub(crate) unit: Unit,
    pub(crate) source: AwsSource,
    pub(crate) provenance: Provenance,
}

impl<'a> ProvenQuantity<'a> {
    #[must_use]
    pub const fn subject(self) -> &'a str {
        self.subject
    }

    #[must_use]
    pub const fn value(self) -> u64 {
        self.value
    }

    #[must_use]
    pub const fn unit(self) -> Unit {
        self.unit
    }

    #[must_use]
    pub const fn source(self) -> AwsSource {
        self.source
    }

    #[must_use]
    pub const fn provenance(self) -> Provenance {
        self.provenance
    }
}

#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct PriceQuote {
    pub(crate) unit: Unit,
    pub(crate) micro_usd_per_unit_hour: u64,
    pub(crate) source: PriceSource,
    pub(crate) queried_at_ms: u64,
    pub(crate) effective_start_ms: u64,
    pub(crate) effective_end_ms: Option<u64>,
    pub(crate) partition_code: u8,
    pub(crate) region_bytes: [u8; 64],
    pub(crate) region_len: u8,
}

#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct EndpointPriceComponents {
    pub eni_hourly: Option<PriceQuote>,
    pub data_processing: Option<PriceQuote>,
}

impl EndpointPriceComponents {
    #[must_use]
    pub const fn hourly(eni_hourly: Option<PriceQuote>) -> Self {
        Self {
            eni_hourly,
            data_processing: None,
        }
    }
}

impl PriceQuote {
    #[must_use]
    pub const fn unit(self) -> Unit {
        self.unit
    }

    #[must_use]
    pub const fn micro_usd_per_unit_hour(self) -> u64 {
        self.micro_usd_per_unit_hour
    }

    #[must_use]
    pub const fn queried_at_ms(self) -> u64 {
        self.queried_at_ms
    }

    #[must_use]
    pub const fn effective_start_ms(self) -> u64 {
        self.effective_start_ms
    }

    #[must_use]
    pub const fn effective_end_ms(self) -> Option<u64> {
        self.effective_end_ms
    }
}

#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Signal<'a> {
    IpamAllocation {
        resource_id: Option<Option<&'a str>>,
    },
    InterfaceEndpoint {
        endpoint_type: Option<EndpointType>,
        state: Option<EndpointState>,
        network_interface_count: Option<u64>,
    },
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, derive(Structural))]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ScopeCompleteness {
    Complete,
    Partial,
    Missing,
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, derive(Structural))]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum InventoryScope {
    Complete,
    Incomplete,
}

#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct NetworkScopeEvidence<'a> {
    pub account: &'a str,
    pub region: &'a str,
    pub subject: &'a str,
    pub vpc_id: &'a str,
    pub interval: Interval,
    pub routes: ScopeCompleteness,
    pub dns: ScopeCompleteness,
    pub service_consumers: ScopeCompleteness,
    pub evidence_reference: [u8; 32],
    pub routes_consumer: bool,
    pub dns_consumer: bool,
    pub service_consumer: bool,
    pub shared: bool,
    pub private_dns_enabled: bool,
    pub data_bytes: Option<u64>,
}
#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct NetworkObservation<'a> {
    pub(crate) id: PolicyId,
    pub(crate) subject: Option<&'a str>,
    pub(crate) resource_identity: Option<(&'a str, &'a str, &'a str)>,
    pub(crate) kind: Option<NetworkKind>,
    pub(crate) source: Option<AwsSource>,
    pub(crate) interval: Option<Interval>,
    pub(crate) inventory_scope: Option<InventoryScope>,
    pub(crate) endpoint_scope: Option<NetworkScopeEvidence<'a>>,
    pub(crate) signal: Option<Signal<'a>>,
    pub(crate) quantity: Option<ProvenQuantity<'a>>,
    pub(crate) prices: EndpointPriceComponents,
    pub(crate) protected: bool,
    pub(crate) retention_blocks_cleanup: bool,
    pub(crate) active_counterexample: bool,
}

#[cfg(not(any(inventory_verus, flux)))]
#[derive(Clone, Copy, Debug, thiserror::Error)]
#[non_exhaustive]
pub enum EvidenceError {
    #[error("inventory record decoding failed: {0}")]
    InventoryRecord(#[from] RecordError),
    #[error("inventory observation kind does not match the requested network evidence")]
    WrongInventoryKind,
    #[error("native inventory region does not belong to the snapshot partition")]
    InventoryScopeMismatch,
    #[error("IPAM allocation CIDR field is absent")]
    MissingCidrField,
    #[error("IPAM allocation CIDR is not a canonical network CIDR")]
    InvalidCidr,
    #[error("IPAM allocation contains more addresses than the policy quantity supports")]
    AddressQuantityOverflow,
    #[error("native inventory time bounds are inconsistent")]
    InvalidTimeBounds,
    #[error("native inventory observation is outside the policy lookback")]
    ObservationOutsideLookback,
    #[error("native inventory does not prove a complete orphan hour")]
    OrphanDurationNotProven,
    #[error("native evidence fields do not match the requested policy")]
    FieldPolicyMismatch,
    #[error("native inventory field {0} has an unsupported shape")]
    InvalidNativeField(&'static str),
    #[error("native VPC endpoint type is unsupported")]
    UnsupportedEndpointType,
    #[error("native VPC endpoint state is unsupported")]
    UnsupportedEndpointState,
    #[error("native VPC endpoint ENI count overflows the policy quantity")]
    NetworkInterfaceCountOverflow,
    #[error("resolved AWS price is not a scalar hourly USD rate")]
    UnsupportedRate,
    #[error("resolved AWS price currency is not USD")]
    UnsupportedCurrency,
    #[error("AWS price cannot be represented exactly as nonnegative micro-USD per unit hour")]
    InvalidPriceAmount,
    #[error("p06 does not price IPAM allocations as networking components")]
    UnsupportedComponent,
    #[error("p06 priced component does not match the requested policy")]
    ComponentMismatch,
    #[error("price unit does not match quantity evidence")]
    PriceUnitMismatch,
    #[error("price query or effective interval does not cover the observation interval")]
    PriceIntervalNotCovered,
    #[error("resolved AWS price does not belong to this partition and region")]
    PriceScopeMismatch,
    #[error("resolved AWS price rate does not belong to the supplied p06 index")]
    RateIndexMismatch,
    #[error("price timestamp is outside the supported Unix epoch range")]
    InvalidPriceInstant,
}

#[cfg(not(any(inventory_verus, flux)))]
fn price_instant_ms(instant: PriceInstant) -> Option<u64> {
    let date = instant.date();
    let second = instant.second_of_day();
    if second >= 86_400 {
        return None;
    }
    let inner_date = time::Date::from_calendar_date(
        i32::from(date.year()),
        time::Month::try_from(date.month()).ok()?,
        date.day(),
    )
    .ok()?;
    let midnight = inner_date.midnight().assume_utc().unix_timestamp();
    let converted_second = i64::from(second);
    let milliseconds = midnight
        .checked_mul(1_000)?
        .checked_add(converted_second.checked_mul(1_000)?)?;
    u64::try_from(milliseconds).ok()
}

#[cfg(not(any(inventory_verus, flux)))]
impl<'a> ProvenQuantity<'a> {
    pub fn from_ipam_allocation(
        observation: &'a Observation,
        cidr_field: FieldId,
    ) -> Result<Self, EvidenceError> {
        let subject = inventory_subject(observation, NetworkKind::IpamPoolAllocation)?;
        let cidr = match observation.record().root().get_field(cidr_field)? {
            Some(ValueRef::Text(cidr)) => cidr,
            Some(_) => return Err(EvidenceError::InvalidCidr),
            None => return Err(EvidenceError::MissingCidrField),
        };
        let value = allocation_addresses(cidr)?;
        Ok(Self::from_observed_subject(
            PolicyId::UnassociatedIpamAllocationCost,
            subject,
            value,
        ))
    }

    pub fn from_vpc_endpoint(observation: &'a Observation) -> Result<Self, EvidenceError> {
        let subject = inventory_subject(observation, NetworkKind::VpcEndpoint)?;
        Ok(Self::from_observed_subject(
            PolicyId::OrphanedInterfaceEndpoint,
            subject,
            1,
        ))
    }

    fn from_observed_subject(id: PolicyId, subject: &'a str, value: u64) -> Self {
        let spec = policy_spec(id);
        Self {
            subject,
            value,
            unit: spec.unit,
            source: spec.source,
            provenance: spec.provenance,
        }
    }
}

#[cfg(not(any(inventory_verus, flux)))]
fn inventory_subject(observation: &Observation, kind: NetworkKind) -> Result<&str, EvidenceError> {
    let expected = match kind {
        NetworkKind::IpamPoolAllocation => "AWS::EC2::IPAMAllocation",
        NetworkKind::VpcEndpoint => "AWS::EC2::VPCEndpoint",
    };
    if observation.key().kind.as_str() != expected {
        return Err(EvidenceError::WrongInventoryKind);
    }
    Ok(observation.key().id.as_str())
}

#[cfg(not(any(inventory_verus, flux)))]
fn allocation_addresses(cidr: &str) -> Result<u64, EvidenceError> {
    let (address, prefix) = cidr.split_once('/').ok_or(EvidenceError::InvalidCidr)?;
    if prefix.is_empty() || !prefix.bytes().all(|byte| byte.is_ascii_digit()) {
        return Err(EvidenceError::InvalidCidr);
    }
    let inner_prefix = prefix
        .parse::<u8>()
        .map_err(|_| EvidenceError::InvalidCidr)?;
    let inner_address = address
        .parse::<std::net::IpAddr>()
        .map_err(|_| EvidenceError::InvalidCidr)?;
    let (bits, network) = match inner_address {
        std::net::IpAddr::V4(v4_address) => (32, u128::from(u32::from(v4_address))),
        std::net::IpAddr::V6(v6_address) => (128, u128::from(v6_address)),
    };
    if inner_prefix > bits {
        return Err(EvidenceError::InvalidCidr);
    }
    let prefix_bits = bits
        .checked_sub(inner_prefix)
        .ok_or(EvidenceError::InvalidCidr)?;
    let host_bits = u32::from(prefix_bits);
    let mask_shift = 128_u32
        .checked_sub(host_bits)
        .ok_or(EvidenceError::InvalidCidr)?;
    let host_mask = if host_bits == 0 {
        0
    } else {
        u128::MAX
            .checked_shr(mask_shift)
            .ok_or(EvidenceError::InvalidCidr)?
    };
    if network & host_mask != 0 {
        return Err(EvidenceError::InvalidCidr);
    }
    if host_bits >= 64 {
        return Err(EvidenceError::AddressQuantityOverflow);
    }
    1_u64
        .checked_shl(host_bits)
        .ok_or(EvidenceError::AddressQuantityOverflow)
}

#[cfg(not(any(inventory_verus, flux)))]
impl PriceQuote {
    pub fn from_p06(
        id: PolicyId,
        charge: PricedComponent<'_>,
        index: &crate::prices::p02::PriceIndex,
        query: NetworkingFixedQuery<'_>,
    ) -> Result<Self, EvidenceError> {
        let component = match id {
            PolicyId::UnassociatedIpamAllocationCost => {
                return Err(EvidenceError::UnsupportedComponent);
            }
            PolicyId::OrphanedInterfaceEndpoint => NetworkingComponent::VpcEndpoint,
        };
        if charge.component() != component {
            return Err(EvidenceError::ComponentMismatch);
        }
        if query.partition != index.partition()
            || query.region != index.region()
            || !query.partition.accepts_region(query.region.as_str())
            || index.region().as_str().len() > 64
        {
            return Err(EvidenceError::PriceScopeMismatch);
        }
        if !index.products().iter().any(|product| {
            product
                .rates()
                .iter()
                .any(|rate| std::ptr::eq(rate, charge.rate()))
        }) {
            return Err(EvidenceError::RateIndexMismatch);
        }
        let effective = charge.rate().effective_interval();
        if !effective.contains_instant(query.at) {
            return Err(EvidenceError::PriceIntervalNotCovered);
        }
        let queried_at_ms = price_instant_ms(query.at).ok_or(EvidenceError::InvalidPriceInstant)?;
        let region_bytes =
            price_region_bytes(index.region().as_str()).ok_or(EvidenceError::PriceScopeMismatch)?;
        let effective_start_ms =
            price_instant_ms(effective.starts_at()).ok_or(EvidenceError::InvalidPriceInstant)?;
        let effective_end_ms = effective
            .ends_at()
            .map(|end| price_instant_ms(end).ok_or(EvidenceError::InvalidPriceInstant))
            .transpose()?;
        let quote = Self::from_indexed_rate(
            policy_spec(id).unit,
            charge.rate(),
            PriceQuoteScope {
                queried_at_ms,
                effective_start_ms,
                effective_end_ms,
                partition_code: price_partition_code(index.partition()),
                region_bytes,
                region_len: u8::try_from(index.region().as_str().len())
                    .map_err(|_| EvidenceError::PriceScopeMismatch)?,
            },
        )?;
        if queried_at_ms < effective_start_ms
            || effective_end_ms.is_some_and(|end| queried_at_ms >= end)
        {
            return Err(EvidenceError::PriceIntervalNotCovered);
        }
        Ok(quote)
    }

    fn from_indexed_rate(
        unit: Unit,
        rate: &IndexedRate,
        scope: PriceQuoteScope,
    ) -> Result<Self, EvidenceError> {
        let scalar = rate.as_rate().ok_or(EvidenceError::UnsupportedRate)?;
        if scalar.unit() != crate::prices::p01::Unit::Hours {
            return Err(EvidenceError::UnsupportedRate);
        }
        let amount = scalar.amount();
        if amount.currency() != Currency::USD {
            return Err(EvidenceError::UnsupportedCurrency);
        }
        const P01_UNITS_PER_MICRO_USD: i128 = 10_000;
        let scaled = amount.scaled_units();
        if scaled < 0 || scaled % P01_UNITS_PER_MICRO_USD != 0 {
            return Err(EvidenceError::InvalidPriceAmount);
        }
        let micro_usd = u64::try_from(scaled / P01_UNITS_PER_MICRO_USD)
            .map_err(|_| EvidenceError::InvalidPriceAmount)?;
        Ok(Self {
            unit,
            micro_usd_per_unit_hour: micro_usd,
            source: PriceSource::AwsPricing,
            queried_at_ms: scope.queried_at_ms,
            effective_start_ms: scope.effective_start_ms,
            effective_end_ms: scope.effective_end_ms,
            partition_code: scope.partition_code,
            region_bytes: scope.region_bytes,
            region_len: scope.region_len,
        })
    }
}

#[cfg(not(any(inventory_verus, flux)))]
struct PriceQuoteScope {
    queried_at_ms: u64,
    effective_start_ms: u64,
    effective_end_ms: Option<u64>,
    partition_code: u8,
    region_bytes: [u8; 64],
    region_len: u8,
}

#[cfg(not(any(inventory_verus, flux)))]
fn price_partition_code(partition: Partition) -> u8 {
    match partition {
        Partition::Aws => 0,
        Partition::AwsCn => 1,
        Partition::AwsUsGov => 2,
    }
}

#[cfg(not(any(inventory_verus, flux)))]
fn price_region_bytes(region: &str) -> Option<[u8; 64]> {
    let mut bytes = [0; 64];
    bytes
        .get_mut(..region.len())?
        .copy_from_slice(region.as_bytes());
    Some(bytes)
}

#[cfg(not(any(inventory_verus, flux)))]
fn price_scope_matches(
    price: &PriceQuote,
    partition: Partition,
    region: &inventory_core::inventory::Region,
) -> bool {
    let region_bytes = region.as_str().as_bytes();
    price.partition_code == price_partition_code(partition)
        && usize::from(price.region_len) == region_bytes.len()
        && price.region_bytes.get(..region_bytes.len()) == Some(region_bytes)
}

#[cfg(not(any(inventory_verus, flux)))]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct NetworkAssessmentOptions<'a> {
    pub inventory_scope: Option<inventory_core::inventory::ScopeOutcome>,
    pub endpoint_scope: Option<NetworkScopeEvidence<'a>>,
    pub prices: EndpointPriceComponents,
    pub protected: bool,
    pub retention_blocks_cleanup: bool,
    pub active_counterexample: bool,
}

#[cfg(not(any(inventory_verus, flux)))]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum NetworkEvidenceFields {
    IpamAllocation {
        resource_id: FieldId,
        cidr: FieldId,
    },
    InterfaceEndpoint {
        endpoint_type: FieldId,
        state: FieldId,
        network_interface_ids: FieldId,
    },
}

#[cfg(not(any(inventory_verus, flux)))]
impl<'a> NetworkObservation<'a> {
    fn inventory_interval(
        id: PolicyId,
        resource: &StoredResource,
        snapshot: &SnapshotManifest<'_, '_>,
        options: &NetworkAssessmentOptions<'_>,
    ) -> Result<Interval, EvidenceError> {
        let expected_kind = match id {
            PolicyId::UnassociatedIpamAllocationCost => "AWS::EC2::IPAMAllocation",
            PolicyId::OrphanedInterfaceEndpoint => "AWS::EC2::VPCEndpoint",
        };
        if resource.key.kind.as_str() != expected_kind {
            return Err(EvidenceError::WrongInventoryKind);
        }
        if !inventory_core::inventory::Region::is_valid(resource.key.region.as_str())
            || !snapshot
                .identity
                .partition
                .accepts_region(resource.key.region.as_str())
        {
            return Err(EvidenceError::InventoryScopeMismatch);
        }
        let interval = native_interval(id, resource, snapshot)?;
        if id == PolicyId::UnassociatedIpamAllocationCost
            && (options.prices.eni_hourly.is_some() || options.prices.data_processing.is_some())
        {
            return Err(EvidenceError::UnsupportedComponent);
        }
        for quote in [options.prices.eni_hourly, options.prices.data_processing]
            .into_iter()
            .flatten()
        {
            if !price_scope_matches(&quote, snapshot.identity.partition, &resource.key.region) {
                return Err(EvidenceError::PriceScopeMismatch);
            }
            if !price_covers_interval(quote, interval) {
                return Err(EvidenceError::PriceIntervalNotCovered);
            }
        }
        Ok(interval)
    }

    fn inventory_signal(
        id: PolicyId,
        resource: &'a StoredResource,
        fields: NetworkEvidenceFields,
    ) -> Result<(Signal<'a>, Option<ProvenQuantity<'a>>), EvidenceError> {
        let (signal, quantity) = match (id, fields) {
            (
                PolicyId::UnassociatedIpamAllocationCost,
                NetworkEvidenceFields::IpamAllocation { resource_id, cidr },
            ) => native_ipam_evidence(resource, resource_id, cidr)?,
            (
                PolicyId::OrphanedInterfaceEndpoint,
                NetworkEvidenceFields::InterfaceEndpoint {
                    endpoint_type,
                    state,
                    network_interface_ids,
                },
            ) => {
                let (signal, quantity) = native_endpoint_evidence(
                    resource,
                    endpoint_type,
                    state,
                    network_interface_ids,
                )?;
                (signal, Some(quantity))
            }
            _ => return Err(EvidenceError::FieldPolicyMismatch),
        };
        Ok((signal, quantity))
    }

    pub fn from_inventory(
        id: PolicyId,
        resource: &'a StoredResource,
        snapshot: &SnapshotManifest<'_, '_>,
        fields: NetworkEvidenceFields,
        options: NetworkAssessmentOptions<'a>,
    ) -> Result<Self, EvidenceError> {
        let spec = policy_spec(id);
        let interval = Self::inventory_interval(id, resource, snapshot, &options)?;
        let (signal, quantity) = Self::inventory_signal(id, resource, fields)?;
        if options
            .prices
            .eni_hourly
            .is_some_and(|price| price.unit != Unit::Endpoint)
            || options
                .prices
                .data_processing
                .is_some_and(|price| price.unit != Unit::Byte)
        {
            return Err(EvidenceError::PriceUnitMismatch);
        }
        Ok(Self {
            id,
            subject: Some(resource.key.id.as_str()),
            resource_identity: Some((
                resource.key.account.as_str(),
                resource.key.region.as_str(),
                resource.key.id.as_str(),
            )),
            kind: Some(spec.kind),
            source: Some(spec.source),
            interval: Some(interval),
            inventory_scope: options.inventory_scope.map(|scope| match scope {
                inventory_core::inventory::ScopeOutcome::Complete => InventoryScope::Complete,
                inventory_core::inventory::ScopeOutcome::Partial
                | inventory_core::inventory::ScopeOutcome::Inaccessible
                | inventory_core::inventory::ScopeOutcome::Unsupported
                | inventory_core::inventory::ScopeOutcome::Failed
                | inventory_core::inventory::ScopeOutcome::Unobserved => InventoryScope::Incomplete,
            }),
            endpoint_scope: options.endpoint_scope,
            signal: Some(signal),
            quantity,
            prices: options.prices,
            protected: options.protected,
            retention_blocks_cleanup: options.retention_blocks_cleanup,
            active_counterexample: options.active_counterexample,
        })
    }
}

#[cfg(not(any(inventory_verus, flux)))]
fn native_interval(
    id: PolicyId,
    resource: &StoredResource,
    snapshot: &SnapshotManifest<'_, '_>,
) -> Result<Interval, EvidenceError> {
    if resource.first_seen_ms < 0
        || resource.last_changed_ms < 0
        || snapshot.finished_at_ms < 0
        || resource.first_seen_ms > resource.last_changed_ms
        || resource.last_changed_ms > snapshot.finished_at_ms
    {
        return Err(EvidenceError::InvalidTimeBounds);
    }
    let end_ms =
        u64::try_from(snapshot.finished_at_ms).map_err(|_| EvidenceError::InvalidTimeBounds)?;
    let changed_ms =
        u64::try_from(resource.last_changed_ms).map_err(|_| EvidenceError::InvalidTimeBounds)?;
    let proven_ms = end_ms
        .checked_sub(changed_ms)
        .ok_or(EvidenceError::InvalidTimeBounds)?;
    match id {
        PolicyId::UnassociatedIpamAllocationCost => {
            if proven_ms <= LOOKBACK_MS {
                return Err(EvidenceError::OrphanDurationNotProven);
            }
        }
        PolicyId::OrphanedInterfaceEndpoint => {
            if proven_ms > LOOKBACK_MS {
                return Err(EvidenceError::ObservationOutsideLookback);
            }
        }
    }
    let hours = proven_ms
        .checked_div(HOUR_MS)
        .ok_or(EvidenceError::InvalidTimeBounds)?;
    if hours == 0 {
        return Err(EvidenceError::OrphanDurationNotProven);
    }
    let duration_ms = hours
        .checked_mul(HOUR_MS)
        .ok_or(EvidenceError::InvalidTimeBounds)?;
    let start_ms = end_ms
        .checked_sub(duration_ms)
        .ok_or(EvidenceError::InvalidTimeBounds)?;
    Ok(Interval {
        start_ms,
        end_ms,
        as_of_ms: end_ms,
    })
}

#[cfg(not(any(inventory_verus, flux)))]
fn native_ipam_evidence<'a>(
    resource: &'a StoredResource,
    resource_id_field: FieldId,
    cidr_field: FieldId,
) -> Result<(Signal<'a>, Option<ProvenQuantity<'a>>), EvidenceError> {
    let root = resource.record.root();
    let resource_id = match root.get_field(resource_id_field)? {
        None => None,
        Some(ValueRef::Null) => Some(None),
        Some(ValueRef::Text(value)) if !value.is_empty() => Some(Some(value)),
        Some(ValueRef::Text(_)) => {
            return Err(EvidenceError::InvalidNativeField("IPAM ResourceId"));
        }
        Some(_) => return Err(EvidenceError::InvalidNativeField("IPAM ResourceId")),
    };
    let quantity = match root.get_field(cidr_field)? {
        Some(ValueRef::Text(cidr)) => Some(ProvenQuantity::from_observed_subject(
            PolicyId::UnassociatedIpamAllocationCost,
            resource.key.id.as_str(),
            allocation_addresses(cidr)?,
        )),
        Some(ValueRef::Null) | None => None,
        Some(_) => return Err(EvidenceError::InvalidCidr),
    };
    Ok((Signal::IpamAllocation { resource_id }, quantity))
}

#[cfg(not(any(inventory_verus, flux)))]
fn native_endpoint_evidence<'a>(
    resource: &'a StoredResource,
    endpoint_type_field: FieldId,
    state_field: FieldId,
    network_interface_ids_field: FieldId,
) -> Result<(Signal<'a>, ProvenQuantity<'a>), EvidenceError> {
    let root = resource.record.root();
    let endpoint_type = match root.get_field(endpoint_type_field)? {
        None | Some(ValueRef::Null) => None,
        Some(ValueRef::Text(value)) if value.eq_ignore_ascii_case("interface") => {
            Some(EndpointType::Interface)
        }
        Some(ValueRef::Text(value)) if value.eq_ignore_ascii_case("gateway") => {
            Some(EndpointType::Gateway)
        }
        Some(ValueRef::Text(_)) => return Err(EvidenceError::UnsupportedEndpointType),
        Some(_) => return Err(EvidenceError::InvalidNativeField("VpcEndpointType")),
    };
    let state = match root.get_field(state_field)? {
        None | Some(ValueRef::Null) => None,
        Some(ValueRef::Text("available")) => Some(EndpointState::Available),
        Some(ValueRef::Text("pending")) => Some(EndpointState::Pending),
        Some(ValueRef::Text("deleted")) => Some(EndpointState::Deleted),
        Some(ValueRef::Text(_)) => return Err(EvidenceError::UnsupportedEndpointState),
        Some(_) => return Err(EvidenceError::InvalidNativeField("State")),
    };
    let network_interface_count = match root.get_field(network_interface_ids_field)? {
        None | Some(ValueRef::Null) => None,
        Some(ValueRef::List(list)) => {
            let mut count = 0_u64;
            for item in list.try_iter()? {
                let ValueRef::Text(id) = item? else {
                    return Err(EvidenceError::InvalidNativeField("NetworkInterfaceIds"));
                };
                if !id.starts_with("eni-") || !ResourceId::is_valid(id) {
                    return Err(EvidenceError::InvalidNativeField("NetworkInterfaceIds"));
                }
                count = count
                    .checked_add(1)
                    .ok_or(EvidenceError::NetworkInterfaceCountOverflow)?;
            }
            Some(count)
        }
        Some(_) => return Err(EvidenceError::InvalidNativeField("NetworkInterfaceIds")),
    };
    let quantity = ProvenQuantity::from_observed_subject(
        PolicyId::OrphanedInterfaceEndpoint,
        resource.key.id.as_str(),
        1,
    );
    Ok((
        Signal::InterfaceEndpoint {
            endpoint_type,
            state,
            network_interface_count,
        },
        quantity,
    ))
}

#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Evidence<'a> {
    pub subject: &'a str,
    pub resource_identity: Option<(&'a str, &'a str, &'a str)>,
    pub kind: NetworkKind,
    pub source: AwsSource,
    pub interval: Interval,
    pub hours: u64,
    pub quantity: ProvenQuantity<'a>,
    pub prices: EndpointPriceComponents,
    pub signal: Signal<'a>,
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, derive(Structural))]
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum UnknownReason {
    MissingSubject,
    MissingKind,
    MissingSource,
    MissingInterval,
    InvalidInterval,
    ObservationOutsideLookback,
    IncompleteDependencyScope,
    MissingEndpointScope,
    EndpointScopeIdentityMismatch,
    EndpointScopeIntervalMismatch,
    EndpointScopeTooShort,
    InvalidEndpointScopeEvidence,
    MissingRouteEvidence,
    PartialRouteEvidence,
    MissingDnsEvidence,
    PartialDnsEvidence,
    MissingServiceConsumerEvidence,
    PartialServiceConsumerEvidence,
    MissingSignal,
    MissingSignalField,
    MissingQuantity,
    QuantitySubjectMismatch,
    QuantityProvenanceMismatch,
    InvalidPrice,
    MissingEniHourlyPrice,
    MissingDataProcessingPrice,
    MissingDataBytes,
    MissingScopeEvidenceReference,
    AmountOverflow,
    ConflictingEvidence,
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, derive(Structural))]
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum NoMatchReason {
    WrongKind,
    WrongSource,
    WrongSignal,
    ActiveCounterexample,
    EndpointNotInterface,
    EndpointNotAvailable,
    EndpointConsumerPresent,
    BelowQuantityThreshold,
    BelowSavingsThreshold,
    BelowDurationThreshold,
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, derive(Structural))]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum UnpricedReason {
    MissingPrice,
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, derive(Structural))]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ExclusionReason {
    Protected,
    Retention,
    SharedEndpoint,
    PrivateDnsUse,
}

#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CostDecision {
    Priced { amount_micro_usd: u64 },
    CredibleZero,
    Unpriced { reason: UnpricedReason },
    Excluded { reason: ExclusionReason },
}

#[allow(clippy::large_enum_variant)]
#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Assessment<'a> {
    Match {
        id: PolicyId,
        evidence: Evidence<'a>,
        decision: CostDecision,
        remediation: Option<Remediation>,
    },
    Unknown {
        id: PolicyId,
        reason: UnknownReason,
    },
    NoMatch {
        id: PolicyId,
        reason: NoMatchReason,
    },
}

impl<'a> Assessment<'a> {
    #[must_use]
    pub const fn id(&self) -> PolicyId {
        match self {
            Self::Match { id, .. } | Self::Unknown { id, .. } | Self::NoMatch { id, .. } => *id,
        }
    }

    #[must_use]
    pub fn subject(&self) -> Option<&'a str> {
        match self {
            Self::Match { evidence, .. } => Some(evidence.subject),
            Self::Unknown { .. } | Self::NoMatch { .. } => None,
        }
    }

    #[must_use]
    pub const fn amount_micro_usd(&self) -> Option<u64> {
        match self {
            Self::Match {
                decision: CostDecision::Priced { amount_micro_usd },
                ..
            } => Some(*amount_micro_usd),
            Self::Match {
                decision: CostDecision::CredibleZero,
                ..
            } => Some(0),
            Self::Match { .. } | Self::Unknown { .. } | Self::NoMatch { .. } => None,
        }
    }

    #[must_use]
    pub fn is_priced(&self) -> bool {
        matches!(
            self,
            Self::Match {
                decision: CostDecision::Priced { .. },
                ..
            }
        )
    }
}

#[cfg(inventory_verus)]
verus! {
    pub open spec fn zero_digest_spec(digest: [u8; 32]) -> bool {
        forall|index: int| 0 <= index < 32 ==> digest[index] == 0
    }

    pub open spec fn interval_hours_spec(interval: Interval) -> Option<u64> {
        let duration = interval.end_ms as int - interval.start_ms as int;
        let age = interval.as_of_ms as int - interval.end_ms as int;
        if duration <= 0 || duration % (HOUR_MS as int) != 0
            || duration / (HOUR_MS as int) > (LOOKBACK_HOURS as int)
            || age < 0 || age > (LOOKBACK_MS as int) {
            None
        } else {
            Some((duration / (HOUR_MS as int)) as u64)
        }
    }

    pub closed spec fn price_covers_interval_spec(price: PriceQuote, interval: Interval) -> bool {
        price.effective_start_ms <= price.queried_at_ms
            && price.queried_at_ms <= interval.start_ms
            && match price.effective_end_ms {
                Some(end) => price.queried_at_ms < end && interval.end_ms <= end,
                None => true,
            }
    }

    pub closed spec fn endpoint_scope_reason_spec(
        observation: NetworkObservation<'static>,
        subject: &'static str,
        interval: Interval,
    ) -> Option<UnknownReason> {
        match observation.endpoint_scope {
            None => Some(UnknownReason::MissingEndpointScope),
            Some(scope) => match observation.resource_identity {
                None => Some(UnknownReason::InvalidEndpointScopeEvidence),
                Some((account, region, identity_subject)) => {
                if account@ != scope.account@
                    || region@ != scope.region@
                    || identity_subject@ != scope.subject@
                    || subject@ != scope.subject@ {
                    Some(UnknownReason::EndpointScopeIdentityMismatch)
                } else if scope.vpc_id@.len() == 0 {
                    Some(UnknownReason::InvalidEndpointScopeEvidence)
                } else if zero_digest_spec(scope.evidence_reference) {
                    Some(UnknownReason::MissingScopeEvidenceReference)
                } else if scope.interval.start_ms > interval.start_ms
                    || scope.interval.end_ms < interval.end_ms {
                    Some(UnknownReason::EndpointScopeIntervalMismatch)
                } else if (scope.interval.end_ms as int - scope.interval.start_ms as int)
                    < LOOKBACK_MS as int {
                    Some(UnknownReason::EndpointScopeTooShort)
                } else if scope.routes != ScopeCompleteness::Complete {
                    Some(match scope.routes {
                        ScopeCompleteness::Missing => UnknownReason::MissingRouteEvidence,
                        ScopeCompleteness::Partial => UnknownReason::PartialRouteEvidence,
                        ScopeCompleteness::Complete => UnknownReason::InvalidEndpointScopeEvidence,
                    })
                } else if scope.dns != ScopeCompleteness::Complete {
                    Some(match scope.dns {
                        ScopeCompleteness::Missing => UnknownReason::MissingDnsEvidence,
                        ScopeCompleteness::Partial => UnknownReason::PartialDnsEvidence,
                        ScopeCompleteness::Complete => UnknownReason::InvalidEndpointScopeEvidence,
                    })
                } else if scope.service_consumers != ScopeCompleteness::Complete {
                    Some(match scope.service_consumers {
                        ScopeCompleteness::Missing => UnknownReason::MissingServiceConsumerEvidence,
                        ScopeCompleteness::Partial => UnknownReason::PartialServiceConsumerEvidence,
                        ScopeCompleteness::Complete => UnknownReason::InvalidEndpointScopeEvidence,
                    })
                } else {
                    None
                }
                }
            },
        }
    }

    pub closed spec fn endpoint_priced_amount_spec(
        observation: NetworkObservation<'static>,
        hours: u64,
    ) -> Result<Option<u64>, UnknownReason> {
        match endpoint_hourly_spec(observation, hours) {
            Err(reason) => Err(reason),
            Ok(hourly) => match endpoint_data_spec(observation) {
                Err(reason) => Err(reason),
                Ok(data) => match hourly {
                    None => Ok(None),
                    Some(hourly) => {
                        let data = match data {
                            Some(data) => data,
                            None => 0,
                        };
                        match hourly.checked_add(data) {
                            Some(amount) => Ok(Some(amount)),
                            None => Err(UnknownReason::AmountOverflow),
                        }
                    }
                },
            },
        }
    }

    pub closed spec fn endpoint_hourly_spec(
        observation: NetworkObservation<'static>,
        hours: u64,
    ) -> Result<Option<u64>, UnknownReason> {
        let interval = observation.interval.unwrap();
        match observation.prices.eni_hourly {
            None => Ok(None),
            Some(price) => {
                if price.unit != Unit::Endpoint || !price_covers_interval_spec(price, interval) {
                    Err(UnknownReason::InvalidPrice)
                } else {
                    match priced_amount_spec(
                        observation.quantity.unwrap().value,
                        hours,
                        price.micro_usd_per_unit_hour,
                    ) {
                        Some(amount) => Ok(Some(amount)),
                        None => Err(UnknownReason::AmountOverflow),
                    }
                }
            }
        }
    }

    pub closed spec fn endpoint_data_spec(
        observation: NetworkObservation<'static>,
    ) -> Result<Option<u64>, UnknownReason> {
        let interval = observation.interval.unwrap();
        match observation.prices.data_processing {
            None => Ok(None),
            Some(price) => {
                if price.unit != Unit::Byte || !price_covers_interval_spec(price, interval) {
                    Err(UnknownReason::InvalidPrice)
                } else {
                    match observation.endpoint_scope {
                        None => Err(UnknownReason::MissingEndpointScope),
                        Some(scope) => match scope.data_bytes {
                            None => Err(UnknownReason::MissingDataBytes),
                            Some(bytes) => match priced_amount_spec(
                                bytes,
                                1,
                                price.micro_usd_per_unit_hour,
                            ) {
                                Some(amount) => Ok(Some(amount)),
                                None => Err(UnknownReason::AmountOverflow),
                            },
                        },
                    }
                }
            }
        }
    }

    pub open spec fn priced_amount_spec(quantity: u64, hours: u64, price: u64) -> Option<u64> {
        let unit_hours = quantity as int * hours as int;
        let amount = unit_hours * price as int;
        if unit_hours >= 0 && unit_hours <= u64::MAX as int && amount >= 0 && amount <= u64::MAX as int {
            Some(amount as u64)
        } else {
            None
        }
    }

    pub open spec fn threshold_met_spec(amount: u64) -> bool {
        amount >= MIN_SAVINGS_MICRO_USD
    }

    pub open spec fn policy_spec_spec(id: PolicyId) -> PolicySpec {
        match id {
            PolicyId::UnassociatedIpamAllocationCost => PolicySpec {
                id,
                kind: NetworkKind::IpamPoolAllocation,
                source: AwsSource::Ec2DescribeIpamPoolAllocations,
                unit: Unit::Address,
                provenance: Provenance::AllocationCidr,
                signal: "DescribeIpamPoolAllocations.ResourceId is explicitly null",
                threshold: "quantity >= 1 address and interval savings >= 1000000 micro-USD",
                lookback_ms: LOOKBACK_MS,
                exclusions: "associated resource, active counterexample, protection, retention, incomplete scope",
                remediation: Remediation::ReviewAndReleaseIpamAllocation,
                exact_quantity: None,
            },
            PolicyId::OrphanedInterfaceEndpoint => PolicySpec {
                id,
                kind: NetworkKind::VpcEndpoint,
                source: AwsSource::Ec2DescribeVpcEndpoints,
                unit: Unit::Endpoint,
                provenance: Provenance::EndpointInventory,
                signal: "Interface endpoint is available and DescribeNetworkInterfaces scope reports zero ENIs",
                threshold: "quantity == 1 endpoint and interval savings >= 1000000 micro-USD",
                lookback_ms: LOOKBACK_MS,
                exclusions: "any ENI, active counterexample, non-interface/non-available state, protection, retention, incomplete scope",
                remediation: Remediation::ReviewAndDeleteOrphanedEndpoint,
                exact_quantity: Some(1),
            },
        }
    }

    pub open spec fn interval_failure_spec(interval: Interval) -> UnknownReason {
        let duration = interval.end_ms as int - interval.start_ms as int;
        let age = interval.as_of_ms as int - interval.end_ms as int;
        if duration <= 0 || duration % (HOUR_MS as int) != 0
            || duration / (HOUR_MS as int) > (LOOKBACK_HOURS as int)
            || age < 0 {
            UnknownReason::InvalidInterval
        } else if age > (LOOKBACK_MS as int) {
            UnknownReason::ObservationOutsideLookback
        } else {
            UnknownReason::InvalidInterval
        }
    }

    pub open spec fn interval_hours_detailed_spec(
        interval: Interval,
    ) -> Result<u64, UnknownReason> {
        match interval_hours_spec(interval) {
            Some(hours) => Ok(hours),
            None => Err(interval_failure_spec(interval)),
        }
    }

    pub open spec fn ipam_interval_hours_spec(interval: Interval) -> Option<u64> {
        let duration = interval.end_ms as int - interval.start_ms as int;
        let age = interval.as_of_ms as int - interval.end_ms as int;
        if duration <= 0 || duration % (HOUR_MS as int) != 0
            || age < 0 || age > (LOOKBACK_MS as int) {
            None
        } else {
            Some((duration / (HOUR_MS as int)) as u64)
        }
    }

    pub open spec fn ipam_interval_failure_spec(interval: Interval) -> UnknownReason {
        let duration = interval.end_ms as int - interval.start_ms as int;
        let age = interval.as_of_ms as int - interval.end_ms as int;
        if duration <= 0 || duration % (HOUR_MS as int) != 0 || age < 0 {
            UnknownReason::InvalidInterval
        } else if age > (LOOKBACK_MS as int) {
            UnknownReason::ObservationOutsideLookback
        } else {
            UnknownReason::InvalidInterval
        }
    }

    pub open spec fn ipam_interval_hours_detailed_spec(
        interval: Interval,
    ) -> Result<u64, UnknownReason> {
        match ipam_interval_hours_spec(interval) {
            Some(hours) => Ok(hours),
            None => Err(ipam_interval_failure_spec(interval)),
        }
    }

    pub closed spec fn assess_spec<'a>(observation: NetworkObservation<'a>) -> Assessment<'a> {
        let id = observation.id;
        match observation.subject {
            None => Assessment::Unknown { id, reason: UnknownReason::MissingSubject },
            Some(subject) => if subject@.len() == 0 {
                Assessment::Unknown { id, reason: UnknownReason::MissingSubject }
            } else {
                match observation.kind {
                    None => Assessment::Unknown { id, reason: UnknownReason::MissingKind },
                    Some(kind) => match observation.source {
                        None => Assessment::Unknown { id, reason: UnknownReason::MissingSource },
                        Some(source) => match observation.interval {
                            None => Assessment::Unknown { id, reason: UnknownReason::MissingInterval },
                            Some(interval) => assess_interval_spec(
                                observation, subject, kind, source, interval,
                            ),
                        },
                    },
                }
            },
        }
    }

    pub(super) open spec fn ipam_assessment_input(
        subject: &'static str,
        account: &'static str,
        region: &'static str,
    ) -> NetworkObservation<'static> {
        NetworkObservation {
            id: PolicyId::UnassociatedIpamAllocationCost,
            subject: Some(subject),
            resource_identity: Some((account, region, subject)),
            kind: Some(NetworkKind::IpamPoolAllocation),
            source: Some(AwsSource::Ec2DescribeIpamPoolAllocations),
            interval: Some(Interval {
                start_ms: 1_700_000_000_000,
                end_ms: 1_702_595_600_000,
                as_of_ms: 1_702_595_600_000,
            }),
            inventory_scope: Some(InventoryScope::Complete),
            endpoint_scope: None,
            signal: Some(Signal::IpamAllocation { resource_id: Some(None) }),
            quantity: Some(ProvenQuantity {
                subject,
                value: 256,
                unit: Unit::Address,
                source: AwsSource::Ec2DescribeIpamPoolAllocations,
                provenance: Provenance::AllocationCidr,
            }),
            prices: EndpointPriceComponents { eni_hourly: None, data_processing: None },
            protected: false,
            retention_blocks_cleanup: false,
            active_counterexample: false,
        }
    }

    pub(super) open spec fn ipam_assessment_expected(
        subject: &'static str,
        account: &'static str,
        region: &'static str,
    ) -> Assessment<'static> {
        Assessment::Match {
            id: PolicyId::UnassociatedIpamAllocationCost,
            evidence: Evidence {
                subject,
                resource_identity: Some((account, region, subject)),
                kind: NetworkKind::IpamPoolAllocation,
                source: AwsSource::Ec2DescribeIpamPoolAllocations,
                interval: Interval {
                    start_ms: 1_700_000_000_000,
                    end_ms: 1_702_595_600_000,
                    as_of_ms: 1_702_595_600_000,
                },
                hours: 721,
                quantity: ProvenQuantity {
                    subject,
                    value: 256,
                    unit: Unit::Address,
                    source: AwsSource::Ec2DescribeIpamPoolAllocations,
                    provenance: Provenance::AllocationCidr,
                },
                prices: EndpointPriceComponents { eni_hourly: None, data_processing: None },
                signal: Signal::IpamAllocation { resource_id: Some(None) },
            },
            decision: CostDecision::Unpriced { reason: UnpricedReason::MissingPrice },
            remediation: Some(Remediation::ReviewAndReleaseIpamAllocation),
        }
    }

    pub(super) proof fn prove_ipam_assessment(
        observation: NetworkObservation<'static>,
        subject: &'static str,
        account: &'static str,
        region: &'static str,
    )
        requires
            subject@.len() > 0,
            observation == ipam_assessment_input(subject, account, region),
        ensures
            assess_spec(observation) == ipam_assessment_expected(subject, account, region),
    {
        reveal(assess_spec);
        reveal(ipam_assessment_input);
        reveal(ipam_assessment_expected);
        reveal(assess_interval_spec);
        reveal(assess_proven_spec);
        reveal(assess_signal_spec);
        reveal(assess_quantity_spec);
        reveal(assess_pricing_spec);
        reveal(interval_hours_detailed_spec);
        reveal(interval_hours_spec);
        reveal(ipam_interval_hours_detailed_spec);
        reveal(ipam_interval_hours_spec);
        reveal(policy_spec_spec);
        reveal(threshold_met_spec);
        assert(assess_spec(observation) == ipam_assessment_expected(subject, account, region));
    }

    pub(super) open spec fn ipam_missing_kind_assessment_input(
        subject: &'static str,
        account: &'static str,
        region: &'static str,
    ) -> NetworkObservation<'static> {
        NetworkObservation {
            kind: None,
            ..ipam_assessment_input(subject, account, region)
        }
    }

    pub(super) proof fn prove_ipam_missing_kind_assessment(
        observation: NetworkObservation<'static>,
        subject: &'static str,
        account: &'static str,
        region: &'static str,
    )
        requires
            subject@.len() > 0,
            observation == ipam_missing_kind_assessment_input(subject, account, region),
        ensures
            assess_spec(observation) == (Assessment::Unknown {
                id: PolicyId::UnassociatedIpamAllocationCost,
                reason: UnknownReason::MissingKind,
            }),
    {
        reveal(assess_spec);
        reveal(ipam_missing_kind_assessment_input);
        reveal(ipam_assessment_input);
    }

    pub(super) open spec fn ipam_conflict_assessment_input(
        subject: &'static str,
        account: &'static str,
        region: &'static str,
    ) -> NetworkObservation<'static> {
        NetworkObservation {
            inventory_scope: Some(InventoryScope::Incomplete),
            ..ipam_assessment_input(subject, account, region)
        }
    }

    pub(super) proof fn prove_ipam_conflict_assessment(
        observation: NetworkObservation<'static>,
        subject: &'static str,
        account: &'static str,
        region: &'static str,
    )
        requires
            subject@.len() > 0,
            observation == ipam_conflict_assessment_input(subject, account, region),
        ensures
            assess_spec(observation) == (Assessment::Unknown {
                id: PolicyId::UnassociatedIpamAllocationCost,
                reason: UnknownReason::IncompleteDependencyScope,
            }),
    {
        reveal(assess_spec);
        reveal(ipam_conflict_assessment_input);
        reveal(ipam_assessment_input);
        reveal(assess_interval_spec);
        reveal(interval_hours_detailed_spec);
        reveal(interval_hours_spec);
    }

    pub(super) open spec fn endpoint_missing_interval_assessment_input(
        subject: &'static str,
        account: &'static str,
        region: &'static str,
        vpc_id: &'static str,
    ) -> NetworkObservation<'static> {
        NetworkObservation {
            interval: None,
            ..endpoint_supplied_quote_assessment_input(subject, account, region, vpc_id)
        }
    }

    pub(super) proof fn prove_endpoint_missing_interval_assessment(
        observation: NetworkObservation<'static>,
        subject: &'static str,
        account: &'static str,
        region: &'static str,
        vpc_id: &'static str,
    )
        requires
            subject@.len() > 0,
            observation == endpoint_missing_interval_assessment_input(subject, account, region, vpc_id),
        ensures
            assess_spec(observation) == (Assessment::Unknown {
                id: PolicyId::OrphanedInterfaceEndpoint,
                reason: UnknownReason::MissingInterval,
            }),
    {
        reveal(assess_spec);
        reveal(endpoint_missing_interval_assessment_input);
        reveal(endpoint_supplied_quote_assessment_input);
    }

    pub(super) open spec fn endpoint_incomplete_scope_assessment_input(
        subject: &'static str,
        account: &'static str,
        region: &'static str,
        vpc_id: &'static str,
    ) -> NetworkObservation<'static> {
        NetworkObservation {
            inventory_scope: Some(InventoryScope::Incomplete),
            ..endpoint_supplied_quote_assessment_input(subject, account, region, vpc_id)
        }
    }

    pub(super) proof fn prove_endpoint_incomplete_scope_assessment(
        observation: NetworkObservation<'static>,
        subject: &'static str,
        account: &'static str,
        region: &'static str,
        vpc_id: &'static str,
    )
        requires
            subject@.len() > 0,
            observation == endpoint_incomplete_scope_assessment_input(subject, account, region, vpc_id),
        ensures
            assess_spec(observation) == (Assessment::Unknown {
                id: PolicyId::OrphanedInterfaceEndpoint,
                reason: UnknownReason::IncompleteDependencyScope,
            }),
    {
        reveal(assess_spec);
        reveal(endpoint_incomplete_scope_assessment_input);
        reveal(endpoint_supplied_quote_assessment_input);
        reveal(assess_interval_spec);
        reveal(interval_hours_detailed_spec);
        reveal(interval_hours_spec);
    }

    pub(super) open spec fn endpoint_active_assessment_input(
        subject: &'static str,
        account: &'static str,
        region: &'static str,
        vpc_id: &'static str,
    ) -> NetworkObservation<'static> {
        NetworkObservation {
            active_counterexample: true,
            ..endpoint_supplied_quote_assessment_input(subject, account, region, vpc_id)
        }
    }

    pub(super) proof fn prove_endpoint_active_assessment(
        observation: NetworkObservation<'static>,
        subject: &'static str,
        account: &'static str,
        region: &'static str,
        vpc_id: &'static str,
    )
        requires
            subject@.len() > 0,
            vpc_id@.len() > 0,
            observation == endpoint_active_assessment_input(subject, account, region, vpc_id),
        ensures
            assess_spec(observation) == (Assessment::NoMatch {
                id: PolicyId::OrphanedInterfaceEndpoint,
                reason: NoMatchReason::ActiveCounterexample,
            }),
    {
        reveal(assess_spec);
        reveal(endpoint_active_assessment_input);
        reveal(endpoint_supplied_quote_assessment_input);
        reveal(assess_interval_spec);
        reveal(interval_hours_detailed_spec);
        reveal(interval_hours_spec);
        reveal(assess_proven_spec);
        reveal(assess_signal_spec);
        reveal(assess_quantity_spec);
        reveal(assess_pricing_spec);
        reveal(endpoint_scope_reason_spec);
        reveal(price_covers_interval_spec);
        reveal(threshold_met_spec);
        reveal(policy_spec_spec);
        reveal(zero_digest_spec);
        assert(subject@.len() > 0);
        assert(observation.subject == Some(subject));
        assert(observation.interval is Some);
        assert(observation.kind == Some(NetworkKind::VpcEndpoint));
        assert(observation.source == Some(AwsSource::Ec2DescribeVpcEndpoints));
        reveal(assess_proven_spec);
        assert(assess_interval_spec(observation, subject, NetworkKind::VpcEndpoint, AwsSource::Ec2DescribeVpcEndpoints, observation.interval.unwrap()) == (Assessment::NoMatch {
            id: PolicyId::OrphanedInterfaceEndpoint,
            reason: NoMatchReason::ActiveCounterexample,
        }));
        assert(assess_spec(observation) == (Assessment::NoMatch {
            id: PolicyId::OrphanedInterfaceEndpoint,
            reason: NoMatchReason::ActiveCounterexample,
        }));
    }

    pub(super) open spec fn ipam_missing_interval_assessment_input(
        subject: &'static str,
        account: &'static str,
        region: &'static str,
    ) -> NetworkObservation<'static> {
        NetworkObservation {
            interval: None,
            ..ipam_assessment_input(subject, account, region)
        }
    }

    pub(super) proof fn prove_ipam_missing_interval_assessment(
        observation: NetworkObservation<'static>,
        subject: &'static str,
        account: &'static str,
        region: &'static str,
    )
        requires
            subject@.len() > 0,
            observation == ipam_missing_interval_assessment_input(subject, account, region),
        ensures
            assess_spec(observation) == (Assessment::Unknown {
                id: PolicyId::UnassociatedIpamAllocationCost,
                reason: UnknownReason::MissingInterval,
            }),
    {
        reveal(assess_spec);
        reveal(ipam_missing_interval_assessment_input);
        reveal(ipam_assessment_input);
    }

    pub(super) open spec fn endpoint_supplied_quote_assessment_input(
        subject: &'static str,
        account: &'static str,
        region: &'static str,
        vpc_id: &'static str,
    ) -> NetworkObservation<'static> {
        NetworkObservation {
            id: PolicyId::OrphanedInterfaceEndpoint,
            subject: Some(subject),
            resource_identity: Some((account, region, subject)),
            kind: Some(NetworkKind::VpcEndpoint),
            source: Some(AwsSource::Ec2DescribeVpcEndpoints),
            interval: Some(Interval {
                start_ms: 1_700_000_000_000,
                end_ms: 1_700_003_600_000,
                as_of_ms: 1_700_003_600_000,
            }),
        inventory_scope: Some(InventoryScope::Complete),
        endpoint_scope: Some(NetworkScopeEvidence {
            account,
            region,
            subject,
            vpc_id,
            interval: Interval { start_ms: 1_697_408_000_000, end_ms: 1_700_003_600_000, as_of_ms: 1_700_003_600_000 },
            routes: ScopeCompleteness::Complete,
            dns: ScopeCompleteness::Complete,
            service_consumers: ScopeCompleteness::Complete,
            evidence_reference: [1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1, 1],
            routes_consumer: false,
            dns_consumer: false,
            service_consumer: false,
            shared: false,
            private_dns_enabled: false,
            data_bytes: Some(0),
        }),
        signal: Some(Signal::InterfaceEndpoint {
                endpoint_type: Some(EndpointType::Interface),
                state: Some(EndpointState::Available),
                network_interface_count: Some(0),
            }),
            quantity: Some(ProvenQuantity {
                subject,
                value: 1,
                unit: Unit::Endpoint,
                source: AwsSource::Ec2DescribeVpcEndpoints,
                provenance: Provenance::EndpointInventory,
            }),
            prices: EndpointPriceComponents {
                eni_hourly: Some(PriceQuote {
                    unit: Unit::Endpoint,
                    micro_usd_per_unit_hour: 1_000_000,
                    source: PriceSource::AwsPricing,
                    queried_at_ms: 0,
                    effective_start_ms: 0,
                    effective_end_ms: None,
                    partition_code: 0,
                    region_bytes: [117, 115, 45, 101, 97, 115, 116, 45, 49, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0],
                    region_len: 9,
                }),
                data_processing: None,
            },
            protected: false,
            retention_blocks_cleanup: false,
            active_counterexample: false,
        }
    }

    pub(super) open spec fn endpoint_supplied_quote_assessment_expected(
        subject: &'static str,
        account: &'static str,
        region: &'static str,
        vpc_id: &'static str,
    ) -> Assessment<'static> {
        Assessment::Match {
            id: PolicyId::OrphanedInterfaceEndpoint,
            evidence: Evidence {
                subject,
                resource_identity: Some((account, region, subject)),
                kind: NetworkKind::VpcEndpoint,
                source: AwsSource::Ec2DescribeVpcEndpoints,
                interval: Interval {
                    start_ms: 1_700_000_000_000,
                    end_ms: 1_700_003_600_000,
                    as_of_ms: 1_700_003_600_000,
                },
                hours: 1,
                quantity: ProvenQuantity {
                    subject,
                    value: 1,
                    unit: Unit::Endpoint,
                    source: AwsSource::Ec2DescribeVpcEndpoints,
                    provenance: Provenance::EndpointInventory,
                },
                prices: EndpointPriceComponents {
                    eni_hourly: Some(PriceQuote {
                    unit: Unit::Endpoint,
                    micro_usd_per_unit_hour: 1_000_000,
                    source: PriceSource::AwsPricing,
                    queried_at_ms: 0,
                    effective_start_ms: 0,
                    effective_end_ms: None,
                    partition_code: 0,
                    region_bytes: [117, 115, 45, 101, 97, 115, 116, 45, 49, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0],
                    region_len: 9,
                    }),
                data_processing: None,
            },
            signal: Signal::InterfaceEndpoint {
                    endpoint_type: Some(EndpointType::Interface),
                    state: Some(EndpointState::Available),
                    network_interface_count: Some(0),
                },
            },
            decision: CostDecision::Priced { amount_micro_usd: 1_000_000 },
            remediation: Some(Remediation::ReviewAndDeleteOrphanedEndpoint),
        }
    }

    pub(super) proof fn prove_endpoint_supplied_quote_assessment(
        observation: NetworkObservation<'static>,
        subject: &'static str,
        account: &'static str,
        region: &'static str,
        vpc_id: &'static str,
    )
        requires
            subject@.len() > 0,
            vpc_id@.len() > 0,
            observation == endpoint_supplied_quote_assessment_input(subject, account, region, vpc_id),
        ensures
            assess_spec(observation) == endpoint_supplied_quote_assessment_expected(subject, account, region, vpc_id),
    {
        reveal(assess_spec);
        reveal(endpoint_supplied_quote_assessment_input);
        reveal(endpoint_supplied_quote_assessment_expected);
        reveal(policy_spec_spec);
        reveal(assess_interval_spec);
        reveal(interval_hours_detailed_spec);
        reveal(interval_hours_spec);
        reveal(assess_proven_spec);
        reveal(assess_signal_spec);
        reveal(assess_quantity_spec);
        reveal(assess_pricing_spec);
        reveal(priced_amount_spec);
        reveal(price_covers_interval_spec);
        reveal(threshold_met_spec);
        reveal(endpoint_hourly_spec);
        reveal(endpoint_data_spec);
        reveal(endpoint_priced_amount_spec);
        reveal(endpoint_scope_reason_spec);
        reveal(zero_digest_spec);
    }

    pub(crate) open spec fn assess_interval_spec<'a>(
        observation: NetworkObservation<'a>,
        subject: &'a str,
        kind: NetworkKind,
        source: AwsSource,
        interval: Interval,
    ) -> Assessment<'a> {
        let id = observation.id;
        let interval_result = match id {
            PolicyId::UnassociatedIpamAllocationCost => ipam_interval_hours_detailed_spec(interval),
            PolicyId::OrphanedInterfaceEndpoint => interval_hours_detailed_spec(interval),
        };
        match interval_result {
            Err(reason) => Assessment::Unknown { id, reason },
            Ok(hours) => match observation.inventory_scope {
                None => Assessment::Unknown {
                    id,
                    reason: UnknownReason::IncompleteDependencyScope,
                },
                Some(InventoryScope::Complete)
                    if id == PolicyId::OrphanedInterfaceEndpoint => match endpoint_scope_reason_spec(observation, subject, interval) {
                        Some(reason) => Assessment::Unknown { id, reason },
                        None => match observation.endpoint_scope {
                            Some(scope) if scope.routes_consumer || scope.dns_consumer || scope.service_consumer => {
                                Assessment::NoMatch { id, reason: NoMatchReason::EndpointConsumerPresent }
                            }
                            _ => match observation.signal {
                                None => Assessment::Unknown { id, reason: UnknownReason::MissingSignal },
                                Some(signal) => match observation.quantity {
                                    None => Assessment::Unknown { id, reason: UnknownReason::MissingQuantity },
                                    Some(quantity) => assess_proven_spec(
                                        observation, subject, kind, source, interval, hours, signal, quantity,
                                    ),
                                },
                            },
                        },
                    },
                Some(InventoryScope::Complete) => match observation.signal {
                    None => Assessment::Unknown { id, reason: UnknownReason::MissingSignal },
                    Some(signal) => match observation.quantity {
                        None => Assessment::Unknown { id, reason: UnknownReason::MissingQuantity },
                        Some(quantity) => assess_proven_spec(
                            observation, subject, kind, source, interval, hours, signal, quantity,
                        ),
                    },
                },
                Some(_) => Assessment::Unknown {
                    id,
                    reason: UnknownReason::IncompleteDependencyScope,
                },
            },
        }
    }

    pub(crate) open spec fn assess_proven_spec<'a>(
        observation: NetworkObservation<'a>,
        subject: &'a str,
        kind: NetworkKind,
        source: AwsSource,
        interval: Interval,
        hours: u64,
        signal: Signal<'a>,
        quantity: ProvenQuantity<'a>,
    ) -> Assessment<'a> {
        let id = observation.id;
        let spec = policy_spec_spec(id);
        if kind != spec.kind {
            Assessment::NoMatch { id, reason: NoMatchReason::WrongKind }
        } else if source != spec.source {
            Assessment::NoMatch { id, reason: NoMatchReason::WrongSource }
        } else if quantity.subject@ != subject@ {
            Assessment::Unknown { id, reason: UnknownReason::QuantitySubjectMismatch }
        } else if quantity.unit != spec.unit
            || quantity.source != spec.source
            || quantity.provenance != spec.provenance {
            Assessment::Unknown { id, reason: UnknownReason::QuantityProvenanceMismatch }
        } else if observation.active_counterexample {
            Assessment::NoMatch { id, reason: NoMatchReason::ActiveCounterexample }
        } else {
            assess_signal_spec(
                observation, subject, kind, source, interval, hours, signal, quantity,
            )
        }
    }

    pub(crate) open spec fn assess_signal_spec<'a>(
        observation: NetworkObservation<'a>,
        subject: &'a str,
        kind: NetworkKind,
        source: AwsSource,
        interval: Interval,
        hours: u64,
        signal: Signal<'a>,
        quantity: ProvenQuantity<'a>,
    ) -> Assessment<'a> {
        let id = observation.id;
        match (id, signal) {
            (PolicyId::UnassociatedIpamAllocationCost, Signal::IpamAllocation { resource_id }) => {
                match resource_id {
                    None => Assessment::Unknown { id, reason: UnknownReason::MissingSignalField },
                    Some(Some(_)) => Assessment::NoMatch {
                        id,
                        reason: NoMatchReason::ActiveCounterexample,
                    },
                    Some(None) => if hours <= (LOOKBACK_HOURS as u64) {
                        Assessment::NoMatch { id, reason: NoMatchReason::BelowDurationThreshold }
                    } else {
                        assess_quantity_spec(
                            observation, subject, kind, source, interval, hours, signal, quantity,
                        )
                    },
                }
            }
            (PolicyId::OrphanedInterfaceEndpoint, Signal::InterfaceEndpoint {
                endpoint_type,
                state,
                network_interface_count,
            }) => {
                match (endpoint_type, state, network_interface_count) {
                    (Some(endpoint_type), Some(state), Some(count)) => {
                        if endpoint_type != EndpointType::Interface {
                            Assessment::NoMatch { id, reason: NoMatchReason::EndpointNotInterface }
                        } else if state != EndpointState::Available {
                            Assessment::NoMatch { id, reason: NoMatchReason::EndpointNotAvailable }
                        } else if count != 0 {
                            Assessment::NoMatch {
                                id,
                                reason: NoMatchReason::ActiveCounterexample,
                            }
                        } else {
                            assess_quantity_spec(
                                observation, subject, kind, source, interval, hours, signal, quantity,
                            )
                        }
                    }
                    _ => Assessment::Unknown { id, reason: UnknownReason::MissingSignalField },
                }
            }
            _ => Assessment::NoMatch { id, reason: NoMatchReason::WrongSignal },
        }
    }

    pub(crate) open spec fn assess_quantity_spec<'a>(
        observation: NetworkObservation<'a>,
        subject: &'a str,
        kind: NetworkKind,
        source: AwsSource,
        interval: Interval,
        hours: u64,
        signal: Signal<'a>,
        quantity: ProvenQuantity<'a>,
    ) -> Assessment<'a> {
        let id = observation.id;
        let spec = policy_spec_spec(id);
        let below_quantity_threshold = quantity.value < 1
            || match spec.exact_quantity {
                Some(expected) => quantity.value != expected,
                None => false,
            };
        if below_quantity_threshold {
            Assessment::NoMatch { id, reason: NoMatchReason::BelowQuantityThreshold }
        } else {
            assess_pricing_spec(observation, subject, kind, source, interval, hours, signal, quantity)
        }
    }

    pub(crate) open spec fn assess_pricing_spec<'a>(
        observation: NetworkObservation<'a>,
        subject: &'a str,
        kind: NetworkKind,
        source: AwsSource,
        interval: Interval,
        hours: u64,
        signal: Signal<'a>,
        quantity: ProvenQuantity<'a>,
    ) -> Assessment<'a> {
        let id = observation.id;
        let spec = policy_spec_spec(id);
        let evidence = Evidence {
            subject,
            resource_identity: observation.resource_identity,
            kind,
            source,
            interval,
            hours,
            quantity,
            prices: observation.prices,
            signal,
        };
        if id == PolicyId::OrphanedInterfaceEndpoint
            && match observation.endpoint_scope {
                Some(scope) => scope.shared,
                None => false,
            }
        {
            Assessment::Match {
                id,
                evidence,
                decision: CostDecision::Excluded {
                    reason: ExclusionReason::SharedEndpoint,
                },
                remediation: None,
            }
        } else if id == PolicyId::OrphanedInterfaceEndpoint
            && match observation.endpoint_scope {
                Some(scope) => scope.private_dns_enabled,
                None => false,
            }
        {
            Assessment::Match {
                id,
                evidence,
                decision: CostDecision::Excluded {
                    reason: ExclusionReason::PrivateDnsUse,
                },
                remediation: None,
            }
        } else if observation.protected {
            Assessment::Match {
                id,
                evidence,
                decision: CostDecision::Excluded { reason: ExclusionReason::Protected },
                remediation: None,
            }
        } else if observation.retention_blocks_cleanup {
            Assessment::Match {
                id,
                evidence,
                decision: CostDecision::Excluded { reason: ExclusionReason::Retention },
                remediation: None,
            }
        } else if observation.id == PolicyId::UnassociatedIpamAllocationCost {
            Assessment::Match {
                id,
                evidence,
                decision: CostDecision::Unpriced { reason: UnpricedReason::MissingPrice },
                remediation: Some(spec.remediation),
            }
        } else {
            match endpoint_priced_amount_spec(observation, hours) {
                Err(reason) => Assessment::Unknown { id, reason },
                Ok(None) => Assessment::Match {
                    id,
                    evidence,
                    decision: CostDecision::Unpriced { reason: UnpricedReason::MissingPrice },
                    remediation: Some(spec.remediation),
                },
                Ok(Some(0)) => Assessment::Match {
                    id,
                    evidence,
                    decision: CostDecision::CredibleZero,
                    remediation: None,
                },
                Ok(Some(amount)) if !threshold_met_spec(amount) => Assessment::NoMatch {
                    id,
                    reason: NoMatchReason::BelowSavingsThreshold,
                },
                Ok(Some(amount)) => Assessment::Match {
                    id,
                    evidence,
                    decision: CostDecision::Priced { amount_micro_usd: amount },
                    remediation: Some(spec.remediation),
                },
            }
        }
    }
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verifier::when_used_as_spec(interval_hours_spec))]
#[cfg_attr(inventory_verus, verus_spec(result => ensures result == interval_hours_spec(interval),))]
#[must_use]
pub fn interval_hours(interval: Interval) -> Option<u64> {
    interval_hours_detailed(interval).ok()
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(
    inventory_verus,
    verifier::when_used_as_spec(price_covers_interval_spec)
)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures result == price_covers_interval_spec(price, interval),))]
#[must_use]
pub fn price_covers_interval(price: PriceQuote, interval: Interval) -> bool {
    price.effective_start_ms <= price.queried_at_ms
        && price.queried_at_ms <= interval.start_ms
        && match price.effective_end_ms {
            Some(end) => price.queried_at_ms < end && interval.end_ms <= end,
            None => true,
        }
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures result == interval_hours_detailed_spec(interval),))]
pub fn interval_hours_detailed(interval: Interval) -> Result<u64, UnknownReason> {
    let Some(duration) = interval.end_ms.checked_sub(interval.start_ms) else {
        return Err(UnknownReason::InvalidInterval);
    };
    if duration == 0 || duration % HOUR_MS != 0 {
        return Err(UnknownReason::InvalidInterval);
    }
    let hours = duration / HOUR_MS;
    if hours == 0 || hours > LOOKBACK_HOURS || interval.end_ms > interval.as_of_ms {
        return Err(UnknownReason::InvalidInterval);
    }
    let Some(age) = interval.as_of_ms.checked_sub(interval.end_ms) else {
        return Err(UnknownReason::InvalidInterval);
    };
    if age > LOOKBACK_MS {
        return Err(UnknownReason::ObservationOutsideLookback);
    }
    Ok(hours)
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures result == ipam_interval_hours_detailed_spec(interval),))]
pub fn ipam_interval_hours_detailed(interval: Interval) -> Result<u64, UnknownReason> {
    let Some(duration) = interval.end_ms.checked_sub(interval.start_ms) else {
        return Err(UnknownReason::InvalidInterval);
    };
    if duration == 0 || duration % HOUR_MS != 0 {
        return Err(UnknownReason::InvalidInterval);
    }
    let hours = duration / HOUR_MS;
    if hours == 0 || interval.end_ms > interval.as_of_ms {
        return Err(UnknownReason::InvalidInterval);
    }
    let Some(age) = interval.as_of_ms.checked_sub(interval.end_ms) else {
        return Err(UnknownReason::InvalidInterval);
    };
    if age > LOOKBACK_MS {
        return Err(UnknownReason::ObservationOutsideLookback);
    }
    Ok(hours)
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => requires
    observation.endpoint_scope == Some(*scope),
    observation.subject is Some,
    observation.subject.unwrap()@.len() > 0,
    ensures
        match result {
            Ok(()) => endpoint_scope_reason_spec(*observation, observation.subject.unwrap(), *interval) is None,
            Err(reason) => endpoint_scope_reason_spec(*observation, observation.subject.unwrap(), *interval) == Some(reason),
        },
))]
fn validate_endpoint_scope(
    observation: &NetworkObservation<'_>,
    interval: &Interval,
    scope: &NetworkScopeEvidence<'_>,
) -> Result<(), UnknownReason> {
    let Some((account, region, endpoint)) = observation.resource_identity else {
        return Err(UnknownReason::InvalidEndpointScopeEvidence);
    };
    if scope.account != account || scope.region != region || scope.subject != endpoint {
        return Err(UnknownReason::EndpointScopeIdentityMismatch);
    }
    let Some(subject) = observation.subject else {
        return Err(UnknownReason::MissingSubject);
    };
    if scope.subject != subject {
        return Err(UnknownReason::EndpointScopeIdentityMismatch);
    }
    if scope.vpc_id.is_empty() {
        return Err(UnknownReason::InvalidEndpointScopeEvidence);
    }
    if is_zero_digest(&scope.evidence_reference) {
        return Err(UnknownReason::MissingScopeEvidenceReference);
    }
    if scope.interval.end_ms < interval.end_ms || scope.interval.start_ms > interval.start_ms {
        return Err(UnknownReason::EndpointScopeIntervalMismatch);
    }
    let duration = scope
        .interval
        .end_ms
        .saturating_sub(scope.interval.start_ms);
    if duration < LOOKBACK_MS {
        return Err(UnknownReason::EndpointScopeTooShort);
    }
    if scope.routes != ScopeCompleteness::Complete {
        return Err(match scope.routes {
            ScopeCompleteness::Missing => UnknownReason::MissingRouteEvidence,
            ScopeCompleteness::Partial => UnknownReason::PartialRouteEvidence,
            ScopeCompleteness::Complete => UnknownReason::InvalidEndpointScopeEvidence,
        });
    }
    if scope.dns != ScopeCompleteness::Complete {
        return Err(match scope.dns {
            ScopeCompleteness::Missing => UnknownReason::MissingDnsEvidence,
            ScopeCompleteness::Partial => UnknownReason::PartialDnsEvidence,
            ScopeCompleteness::Complete => UnknownReason::InvalidEndpointScopeEvidence,
        });
    }
    if scope.service_consumers != ScopeCompleteness::Complete {
        return Err(match scope.service_consumers {
            ScopeCompleteness::Missing => UnknownReason::MissingServiceConsumerEvidence,
            ScopeCompleteness::Partial => UnknownReason::PartialServiceConsumerEvidence,
            ScopeCompleteness::Complete => UnknownReason::InvalidEndpointScopeEvidence,
        });
    }
    Ok(())
}

#[allow(clippy::indexing_slicing, clippy::arithmetic_side_effects)]
#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures result == zero_digest_spec(*digest)))]
fn is_zero_digest(digest: &[u8; 32]) -> bool {
    #[cfg(not(inventory_verus))]
    {
        digest == &[0; 32]
    }
    #[cfg(inventory_verus)]
    {
        let mut index: usize = 0;
        #[cfg_attr(inventory_verus, verus_spec(
            invariant
                0 <= index <= 32,
                forall|k: int| 0 <= k < index ==> digest@[k] == 0,
            decreases 32 - index,
        ))]
        while index < 32 {
            proof! {
                assert(index < 32);
            }
            if digest[index] != 0 {
                return false;
            }
            index += 1;
        }
        true
    }
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verifier::when_used_as_spec(priced_amount_spec))]
#[cfg_attr(inventory_verus, verus_spec(result => ensures result == priced_amount_spec(quantity, hours, price),))]
#[must_use]
pub fn priced_amount(quantity: u64, hours: u64, price: u64) -> Option<u64> {
    let unit_hours = quantity.checked_mul(hours)?;
    let amount = unit_hours.checked_mul(price)?;
    Some(amount)
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verifier::when_used_as_spec(threshold_met_spec))]
#[cfg_attr(inventory_verus, verus_spec(result => ensures result == threshold_met_spec(amount),))]
#[cfg_attr(flux, flux::sig(fn(amount: u64) -> bool[amount >= 1000000]))]
#[must_use]
pub fn threshold_met(amount: u64) -> bool {
    amount >= MIN_SAVINGS_MICRO_USD
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verifier::when_used_as_spec(assess_spec))]
#[cfg_attr(inventory_verus, verus_spec(result => ensures result == assess_spec(observation),))]
#[must_use]
pub fn assess<'a>(observation: NetworkObservation<'a>) -> Assessment<'a> {
    let id = observation.id;
    let spec = policy_spec(id);
    let Some(subject) = observation.subject else {
        return Assessment::Unknown {
            id,
            reason: UnknownReason::MissingSubject,
        };
    };
    if subject.is_empty() {
        return Assessment::Unknown {
            id,
            reason: UnknownReason::MissingSubject,
        };
    }
    let Some(kind) = observation.kind else {
        return Assessment::Unknown {
            id,
            reason: UnknownReason::MissingKind,
        };
    };
    let Some(source) = observation.source else {
        return Assessment::Unknown {
            id,
            reason: UnknownReason::MissingSource,
        };
    };
    let Some(interval) = observation.interval else {
        return Assessment::Unknown {
            id,
            reason: UnknownReason::MissingInterval,
        };
    };
    let hours = match match id {
        PolicyId::UnassociatedIpamAllocationCost => ipam_interval_hours_detailed(interval),
        PolicyId::OrphanedInterfaceEndpoint => interval_hours_detailed(interval),
    } {
        Ok(hours) => hours,
        Err(reason) => return Assessment::Unknown { id, reason },
    };
    let Some(inventory_scope) = observation.inventory_scope else {
        return Assessment::Unknown {
            id,
            reason: UnknownReason::IncompleteDependencyScope,
        };
    };
    match inventory_scope {
        InventoryScope::Complete => {}
        InventoryScope::Incomplete => {
            return Assessment::Unknown {
                id,
                reason: UnknownReason::IncompleteDependencyScope,
            };
        }
    }
    #[cfg(inventory_verus)]
    proof! {
        reveal(assess_spec);
        reveal(assess_interval_spec);
        reveal(interval_hours_detailed_spec);
        reveal(interval_hours_spec);
        reveal(ipam_interval_hours_detailed_spec);
        reveal(ipam_interval_hours_spec);
        reveal(endpoint_scope_reason_spec);
        reveal(zero_digest_spec);
        reveal(policy_spec_spec);
    }
    match id {
        PolicyId::OrphanedInterfaceEndpoint => {
            let Some(scope) = observation.endpoint_scope else {
                return Assessment::Unknown {
                    id,
                    reason: UnknownReason::MissingEndpointScope,
                };
            };
            if let Err(reason) = validate_endpoint_scope(&observation, &interval, &scope) {
                #[cfg(inventory_verus)]
                proof! {
                    assert(assess_spec(observation) == (Assessment::Unknown { id, reason }));
                }
                return Assessment::Unknown { id, reason };
            }
            if scope.routes_consumer || scope.dns_consumer || scope.service_consumer {
                return Assessment::NoMatch {
                    id,
                    reason: NoMatchReason::EndpointConsumerPresent,
                };
            }
        }
        PolicyId::UnassociatedIpamAllocationCost => {}
    }
    let Some(signal) = observation.signal else {
        return Assessment::Unknown {
            id,
            reason: UnknownReason::MissingSignal,
        };
    };
    let Some(quantity) = observation.quantity else {
        return Assessment::Unknown {
            id,
            reason: UnknownReason::MissingQuantity,
        };
    };
    if kind != spec.kind {
        return Assessment::NoMatch {
            id,
            reason: NoMatchReason::WrongKind,
        };
    }
    if source != spec.source {
        return Assessment::NoMatch {
            id,
            reason: NoMatchReason::WrongSource,
        };
    }
    if quantity.subject != subject {
        return Assessment::Unknown {
            id,
            reason: UnknownReason::QuantitySubjectMismatch,
        };
    }
    if quantity.unit != spec.unit
        || quantity.source != spec.source
        || quantity.provenance != spec.provenance
    {
        return Assessment::Unknown {
            id,
            reason: UnknownReason::QuantityProvenanceMismatch,
        };
    }
    if observation.active_counterexample {
        return Assessment::NoMatch {
            id,
            reason: NoMatchReason::ActiveCounterexample,
        };
    }

    match (id, signal) {
        (PolicyId::UnassociatedIpamAllocationCost, Signal::IpamAllocation { resource_id }) => {
            match resource_id {
                None => {
                    return Assessment::Unknown {
                        id,
                        reason: UnknownReason::MissingSignalField,
                    };
                }
                Some(Some(_)) => {
                    return Assessment::NoMatch {
                        id,
                        reason: NoMatchReason::ActiveCounterexample,
                    };
                }
                Some(None) => {
                    if hours <= LOOKBACK_HOURS {
                        return Assessment::NoMatch {
                            id,
                            reason: NoMatchReason::BelowDurationThreshold,
                        };
                    }
                }
            }
        }
        (
            PolicyId::OrphanedInterfaceEndpoint,
            Signal::InterfaceEndpoint {
                endpoint_type,
                state,
                network_interface_count,
            },
        ) => {
            let (Some(present_endpoint_type), Some(present_state), Some(count)) =
                (endpoint_type, state, network_interface_count)
            else {
                return Assessment::Unknown {
                    id,
                    reason: UnknownReason::MissingSignalField,
                };
            };
            if present_endpoint_type != EndpointType::Interface {
                return Assessment::NoMatch {
                    id,
                    reason: NoMatchReason::EndpointNotInterface,
                };
            }
            if present_state != EndpointState::Available {
                return Assessment::NoMatch {
                    id,
                    reason: NoMatchReason::EndpointNotAvailable,
                };
            }
            if count != 0 {
                return Assessment::NoMatch {
                    id,
                    reason: NoMatchReason::ActiveCounterexample,
                };
            }
        }
        _ => {
            return Assessment::NoMatch {
                id,
                reason: NoMatchReason::WrongSignal,
            };
        }
    }

    let below_quantity_threshold = quantity.value < 1
        || match spec.exact_quantity {
            Some(expected) => quantity.value != expected,
            None => false,
        };
    if below_quantity_threshold {
        return Assessment::NoMatch {
            id,
            reason: NoMatchReason::BelowQuantityThreshold,
        };
    }

    let evidence = Evidence {
        subject,
        resource_identity: observation.resource_identity,
        kind,
        source,
        interval,
        hours,
        quantity,
        prices: observation.prices,
        signal,
    };
    if id == PolicyId::OrphanedInterfaceEndpoint
        && match observation.endpoint_scope {
            Some(scope) => scope.shared,
            None => false,
        }
    {
        return Assessment::Match {
            id,
            evidence,
            decision: CostDecision::Excluded {
                reason: ExclusionReason::SharedEndpoint,
            },
            remediation: None,
        };
    }
    if id == PolicyId::OrphanedInterfaceEndpoint
        && match observation.endpoint_scope {
            Some(scope) => scope.private_dns_enabled,
            None => false,
        }
    {
        return Assessment::Match {
            id,
            evidence,
            decision: CostDecision::Excluded {
                reason: ExclusionReason::PrivateDnsUse,
            },
            remediation: None,
        };
    }
    if observation.protected {
        return Assessment::Match {
            id,
            evidence,
            decision: CostDecision::Excluded {
                reason: ExclusionReason::Protected,
            },
            remediation: None,
        };
    }
    if observation.retention_blocks_cleanup {
        return Assessment::Match {
            id,
            evidence,
            decision: CostDecision::Excluded {
                reason: ExclusionReason::Retention,
            },
            remediation: None,
        };
    }
    if id == PolicyId::UnassociatedIpamAllocationCost {
        return Assessment::Match {
            id,
            evidence,
            decision: CostDecision::Unpriced {
                reason: UnpricedReason::MissingPrice,
            },
            remediation: Some(spec.remediation),
        };
    }
    let hourly = match observation.prices.eni_hourly {
        Some(price) if price.unit != Unit::Endpoint || !price_covers_interval(price, interval) => {
            return Assessment::Unknown {
                id,
                reason: UnknownReason::InvalidPrice,
            };
        }
        Some(price) => match priced_amount(quantity.value, hours, price.micro_usd_per_unit_hour) {
            Some(amount) => Some(amount),
            None => {
                return Assessment::Unknown {
                    id,
                    reason: UnknownReason::AmountOverflow,
                };
            }
        },
        None => None,
    };
    let data = match observation.prices.data_processing {
        Some(price) if price.unit != Unit::Byte || !price_covers_interval(price, interval) => {
            return Assessment::Unknown {
                id,
                reason: UnknownReason::InvalidPrice,
            };
        }
        Some(price) => {
            let Some(scope) = observation.endpoint_scope else {
                return Assessment::Unknown {
                    id,
                    reason: UnknownReason::MissingEndpointScope,
                };
            };
            let Some(bytes) = scope.data_bytes else {
                return Assessment::Unknown {
                    id,
                    reason: UnknownReason::MissingDataBytes,
                };
            };
            match priced_amount(bytes, 1, price.micro_usd_per_unit_hour) {
                Some(amount) => Some(amount),
                None => {
                    return Assessment::Unknown {
                        id,
                        reason: UnknownReason::AmountOverflow,
                    };
                }
            }
        }
        None => None,
    };
    let Some(present_hourly) = hourly else {
        return Assessment::Match {
            id,
            evidence,
            decision: CostDecision::Unpriced {
                reason: UnpricedReason::MissingPrice,
            },
            remediation: Some(spec.remediation),
        };
    };
    let amount = match data {
        Some(present_data) => present_hourly.checked_add(present_data),
        None => Some(present_hourly),
    };
    let inner_amount = match amount {
        Some(present_amount) => present_amount,
        None => {
            return Assessment::Unknown {
                id,
                reason: UnknownReason::AmountOverflow,
            };
        }
    };
    if inner_amount == 0 {
        return Assessment::Match {
            id,
            evidence,
            decision: CostDecision::CredibleZero,
            remediation: None,
        };
    }
    if !threshold_met(inner_amount) {
        return Assessment::NoMatch {
            id,
            reason: NoMatchReason::BelowSavingsThreshold,
        };
    }
    Assessment::Match {
        id,
        evidence,
        decision: CostDecision::Priced {
            amount_micro_usd: inner_amount,
        },
        remediation: Some(spec.remediation),
    }
}

#[cfg(all(not(flux), not(inventory_verus)))]
#[path = "wnetwork05/consumer.rs"]
mod consumer;
#[cfg(all(not(flux), not(inventory_verus)))]
pub use consumer::consume;
#[cfg(all(not(flux), not(inventory_verus)))]
pub use consumer::{NetworkInventoryInput, NetworkInventoryReportError, assess_inventory_report};
#[cfg(all(not(flux), not(inventory_verus)))]
pub use consumer::{NetworkReport, NetworkReportError, assess_report};

#[cfg(test)]
mod tests;
