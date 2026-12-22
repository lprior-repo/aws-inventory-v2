#[cfg(inventory_verus)]
use vstd::prelude::*;
#[cfg(inventory_verus)]
use vstd::string::StringSliceAdditionalSpecFns;

#[cfg(not(any(inventory_verus, flux)))]
use crate::prices::p01::{DecimalScaled, Unit as PriceUnit};
#[cfg(not(any(inventory_verus, flux)))]
use crate::prices::p02::PriceIndex;
#[cfg(not(any(inventory_verus, flux)))]
use crate::prices::p06::{
    ComponentCharge, NetworkingComponent, NetworkingFixedQuery, NetworkingPriceError,
    NetworkingResource, price_networking_fixed,
};
#[cfg(not(any(inventory_verus, flux)))]
use crate::prices::quote::{ItemRateQuery, RateCandidate, resolve_item_rate};
#[cfg(not(any(inventory_verus, flux)))]
use inventory_core::record::{FieldId, ValueRef};
#[cfg(not(any(inventory_verus, flux)))]
use inventory_read::StoredResource;
#[cfg(not(any(inventory_verus, flux)))]
use thiserror::Error;

#[cfg(not(any(inventory_verus, flux)))]
mod report;
#[cfg(inventory_verus)]
pub mod spec;
#[cfg(inventory_verus)]
pub use spec::{
    amount_spec, bind_metrics_spec, combine_bytes_spec, continuous_coverage_spec, evaluate_spec,
    expected_component_spec, interval_quantity_spec, policy_spec, price_decision_spec,
    sample_bytes_spec, savings_spec,
};

#[cfg(not(any(inventory_verus, flux)))]
pub use report::{
    BatchReportError, FixedSavingsReport, ReportError, project_fixed_savings,
    project_fixed_savings_batch, project_fixed_savings_with_assessment,
};

#[cfg(inventory_verus)]
verus! {
    pub open spec fn money_scale() -> int {
        10_000_000_000
    }
    pub const MONEY_SCALE: i128 = 10_000_000_000;
}
#[cfg(not(inventory_verus))]
pub const MONEY_SCALE: i128 = 10_000_000_000;
#[cfg(inventory_verus)]
#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    result == money_scale()))]
pub(crate) fn money_scale_i128() -> i128 {
    MONEY_SCALE
}
#[cfg(not(inventory_verus))]
#[cfg_attr(flux, flux::sig(fn() -> i128[MONEY_SCALE]))]
pub const fn money_scale_i128() -> i128 {
    MONEY_SCALE
}

#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum CheckId {
    NatSustainedZeroTraffic,
    EndpointSustainedZeroTraffic,
}

impl CheckId {
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::NatSustainedZeroTraffic => "wnetwork02.nat_sustained_zero_traffic",
            Self::EndpointSustainedZeroTraffic => "wnetwork02.endpoint_sustained_zero_traffic",
        }
    }
}
#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum NetworkKind {
    NatGateway,
    VpcEndpoint,
    Other,
}

impl NetworkKind {
    pub const fn aws_kind(self) -> &'static str {
        match self {
            Self::NatGateway => "AWS::EC2::NatGateway",
            Self::VpcEndpoint => "AWS::EC2::VPCEndpoint",
            Self::Other => "other",
        }
    }
}
#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AwsSource {
    CloudWatch,
    Other,
}
#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Unit {
    Bytes,
    Hours,
    Other,
}
#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Currency {
    Usd,
    Eur,
    Other,
}
#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MetricNamespace {
    NatGateway,
    PrivateLinkEndpoints,
    Other,
}

impl MetricNamespace {
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::NatGateway => "AWS/NATGateway",
            Self::PrivateLinkEndpoints => "AWS/PrivateLinkEndpoints",
            Self::Other => "other",
        }
    }
}
#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MetricName {
    BytesInFromSource,
    BytesInFromDestination,
    BytesOutToSource,
    BytesOutToDestination,
    BytesProcessed,
    Other,
}
#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Statistic {
    Sum,
    Other,
}
#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DependencyScope {
    Complete,
    Partial,
}
#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Protection {
    None,
    Protected,
}
#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Retention {
    None,
    Retained,
}
#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PriceSource {
    AwsPriceList,
    Other,
}
#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PriceProvenance {
    IndexedAwsRate,
    IndexedAwsRateIdentity([u8; 32]),
    Other,
}
#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PriceComponentId {
    NatGatewayHours,
    VpcEndpointHours,
    Other,
}
#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Interval {
    pub start_hour: i64,
    pub end_hour: i64,
}
#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct MetricSample<'a> {
    pub namespace: Option<MetricNamespace>,
    pub name: Option<MetricName>,
    pub resource_id: Option<&'a str>,
    pub datapoint_count: Option<u64>,
    pub period_seconds: Option<u64>,
    pub observed_timestamps: Option<&'a [i64]>,
    pub source: Option<AwsSource>,
    pub unit: Option<Unit>,
    pub statistic: Option<Statistic>,
    pub interval: Option<Interval>,
    pub observed_bytes: Option<i128>,
}
#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MetricEvidence<'a> {
    Nat {
        bytes_in_from_source: Option<MetricSample<'a>>,
        bytes_in_from_destination: Option<MetricSample<'a>>,
        bytes_out_to_source: Option<MetricSample<'a>>,
        bytes_out_to_destination: Option<MetricSample<'a>>,
    },
    Endpoint {
        bytes_processed: Option<MetricSample<'a>>,
    },
}
#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Policy {
    pub id: CheckId,
    pub kind: NetworkKind,
    pub source: AwsSource,
    pub unit: Unit,
    pub namespace: MetricNamespace,
    pub threshold_bytes: i128,
    pub lookback_hours: i64,
    pub currency: Currency,
}
#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    result == spec::policy_spec(id)))]
pub fn policy(id: CheckId) -> Policy {
    match id {
        CheckId::NatSustainedZeroTraffic => Policy {
            id,
            kind: NetworkKind::NatGateway,
            source: AwsSource::CloudWatch,
            unit: Unit::Bytes,
            namespace: MetricNamespace::NatGateway,
            threshold_bytes: 0,
            lookback_hours: 14 * 24,
            currency: Currency::Usd,
        },
        CheckId::EndpointSustainedZeroTraffic => Policy {
            id,
            kind: NetworkKind::VpcEndpoint,
            source: AwsSource::CloudWatch,
            unit: Unit::Bytes,
            namespace: MetricNamespace::PrivateLinkEndpoints,
            threshold_bytes: 0,
            lookback_hours: 7 * 24,
            currency: Currency::Usd,
        },
    }
}

pub fn policies() -> [Policy; 2] {
    [
        policy(CheckId::NatSustainedZeroTraffic),
        policy(CheckId::EndpointSustainedZeroTraffic),
    ]
}

impl Policy {
    pub const fn exclusions(self) -> &'static str {
        match self.id {
            CheckId::NatSustainedZeroTraffic => {
                "protected or retained NAT gateways; incomplete dependency scope; non-CloudWatch or non-byte evidence"
            }
            CheckId::EndpointSustainedZeroTraffic => {
                "protected or retained VPC endpoints; incomplete dependency scope; non-CloudWatch or non-byte evidence"
            }
        }
    }

    pub const fn remediation(self) -> &'static str {
        match self.id {
            CheckId::NatSustainedZeroTraffic => {
                "review idle NAT removal only after dependency, protection and retention checks; never infer savings from this flag"
            }
            CheckId::EndpointSustainedZeroTraffic => {
                "review idle endpoint removal only after dependency, protection and retention checks; never infer savings from this flag"
            }
        }
    }
}
#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct EndpointZoneEvidence<'a> {
    pub subject: Subject<'a>,
    #[cfg(inventory_verus)]
    pub availability_zone_count: u32,
    #[cfg(not(inventory_verus))]
    pub(crate) availability_zone_count: u32,
}

#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct SubnetZone<'a> {
    pub subject: Subject<'a>,
    pub subnet_id: &'a str,
    pub availability_zone_id: &'a str,
}

#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum EndpointZoneEvidenceError {
    SubjectMismatch,
    MissingSubnetIds,
    InvalidSubnetIds,
    TooManySubnets,
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    result.is_ok() ==> result.unwrap().subject == subject,
    result.is_ok() ==> result.unwrap().availability_zone_count > 0,
    result.is_ok() && declared_subnet_ids.len() == 1 ==>
        result.unwrap().availability_zone_count == 1,
    result.is_ok() && declared_subnet_ids.len() == 1 ==>
        result.unwrap() == endpoint_zone_evidence_spec(subject, 1),
    declared_subnet_ids.len() == 1 && subnets.len() == 1
        && declared_subnet_ids[0] == subnets[0].subnet_id
        && declared_subnet_ids[0] != ""
        && subnets[0].subject == subject
        && subnets[0].subnet_id != ""
        && subnets[0].availability_zone_id != "" ==>
            result.is_ok(),
    declared_subnet_ids.len() == 1 && subnets.len() == 1
        && declared_subnet_ids[0] == subnets[0].subnet_id
        && declared_subnet_ids[0] != ""
        && subnets[0].subject == subject
        && subnets[0].availability_zone_id != "" ==>
            result == Ok(endpoint_zone_evidence_spec(subject, 1)),
    declared_subnet_ids.len() == 2 && subnets.len() == 2
        && declared_subnet_ids[0] != declared_subnet_ids[1]
        && declared_subnet_ids[0] == subnets[0].subnet_id
        && declared_subnet_ids[1] == subnets[1].subnet_id
        && subnets[0].subject == subject
        && subnets[1].subject == subject
        && declared_subnet_ids[0] != ""
        && declared_subnet_ids[1] != ""
        && subnets[0].subnet_id != ""
        && subnets[1].subnet_id != ""
        && subnets[0].availability_zone_id != ""
        && subnets[1].availability_zone_id != "" ==>
            result.is_ok(),
    declared_subnet_ids.len() == 2 && subnets.len() == 2
        && declared_subnet_ids[0] != declared_subnet_ids[1]
        && declared_subnet_ids[0] == subnets[0].subnet_id
        && declared_subnet_ids[1] == subnets[1].subnet_id
        && subnets[0].subject == subject
        && subnets[1].subject == subject
        && declared_subnet_ids[0] != ""
        && declared_subnet_ids[1] != ""
        && subnets[0].availability_zone_id != ""
        && subnets[1].availability_zone_id != ""
        && subnets[0].availability_zone_id != subnets[1].availability_zone_id ==>
            result == Ok(endpoint_zone_evidence_spec(subject, 2)),
    declared_subnet_ids.len() == 1 && subnets.len() == 1
        && declared_subnet_ids[0] == subnets[0].subnet_id
        && declared_subnet_ids[0] != ""
        && subnets[0].subject == subject
        && subnets[0].availability_zone_id != "" ==>
            result == Ok(endpoint_zone_evidence_spec(subject, 1)),
))]
pub(crate) fn endpoint_zone_evidence_from_subject<'a>(
    subject: Subject<'a>,
    declared_subnet_ids: &[&'a str],
    subnets: &[SubnetZone<'a>],
) -> Result<EndpointZoneEvidence<'a>, EndpointZoneEvidenceError> {
    if declared_subnet_ids.is_empty() || declared_subnet_ids.len() != subnets.len() {
        return Err(EndpointZoneEvidenceError::MissingSubnetIds);
    }
    const MAX_SUBNETS: usize = 32;
    if declared_subnet_ids.len() > MAX_SUBNETS {
        return Err(EndpointZoneEvidenceError::TooManySubnets);
    }
    if declared_subnet_ids.len() == 1 {
        let Some(subnet_id) = declared_subnet_ids.iter().next() else {
            return Err(EndpointZoneEvidenceError::MissingSubnetIds);
        };
        let Some(subnet) = subnets.iter().next() else {
            return Err(EndpointZoneEvidenceError::MissingSubnetIds);
        };
        if subnet.subject != subject
            || subnet.subnet_id != *subnet_id
            || subnet.availability_zone_id.is_empty()
        {
            return Err(EndpointZoneEvidenceError::InvalidSubnetIds);
        }
        return Ok(EndpointZoneEvidence {
            subject,
            availability_zone_count: 1,
        });
    }
    if declared_subnet_ids.len() == 2 {
        let mut declared = declared_subnet_ids.iter();
        let mut inventory = subnets.iter();
        let Some(first_id) = declared.next() else {
            return Err(EndpointZoneEvidenceError::MissingSubnetIds);
        };
        let Some(second_id) = declared.next() else {
            return Err(EndpointZoneEvidenceError::MissingSubnetIds);
        };
        let Some(first_subnet) = inventory.next() else {
            return Err(EndpointZoneEvidenceError::MissingSubnetIds);
        };
        let Some(second_subnet) = inventory.next() else {
            return Err(EndpointZoneEvidenceError::MissingSubnetIds);
        };
        let subnet_match = (first_subnet.subnet_id == *first_id
            && second_subnet.subnet_id == *second_id)
            || (first_subnet.subnet_id == *second_id && second_subnet.subnet_id == *first_id);
        if first_id == second_id
            || first_subnet.subject != subject
            || second_subnet.subject != subject
            || !subnet_match
            || first_subnet.availability_zone_id.is_empty()
            || second_subnet.availability_zone_id.is_empty()
        {
            return Err(EndpointZoneEvidenceError::InvalidSubnetIds);
        }
        let availability_zone_count =
            if first_subnet.availability_zone_id == second_subnet.availability_zone_id {
                1
            } else {
                2
            };
        return Ok(EndpointZoneEvidence {
            subject,
            availability_zone_count,
        });
    }
    let mut zone_ids = [None; MAX_SUBNETS];
    let mut zone_count = 0usize;
    #[cfg_attr(inventory_verus, verus_spec(
        invariant
            zone_count <= MAX_SUBNETS,
    ))]
    for (index, subnet_id) in declared_subnet_ids.iter().enumerate() {
        if declared_subnet_ids[..index].contains(subnet_id) {
            return Err(EndpointZoneEvidenceError::InvalidSubnetIds);
        }
        let mut found = None;
        for subnet in subnets {
            if subnet.subnet_id == *subnet_id {
                if subnet.subject != subject {
                    return Err(EndpointZoneEvidenceError::SubjectMismatch);
                }
                if found.is_some() {
                    return Err(EndpointZoneEvidenceError::InvalidSubnetIds);
                }
                found = Some(subnet.availability_zone_id);
            }
        }
        let Some(zone_id) = found else {
            return Err(EndpointZoneEvidenceError::InvalidSubnetIds);
        };
        if zone_id.is_empty() {
            return Err(EndpointZoneEvidenceError::InvalidSubnetIds);
        }
        if !zone_ids.contains(&Some(zone_id)) {
            if zone_count >= MAX_SUBNETS {
                return Err(EndpointZoneEvidenceError::TooManySubnets);
            }
            zone_ids[zone_count] = Some(zone_id);
            zone_count += 1;
        }
    }
    let availability_zone_count =
        u32::try_from(zone_count).map_err(|_| EndpointZoneEvidenceError::TooManySubnets)?;
    Ok(EndpointZoneEvidence {
        subject,
        availability_zone_count,
    })
}

#[cfg(inventory_verus)]
verus! {
    pub open spec fn endpoint_zone_evidence_spec<'a>(
        subject: Subject<'a>,
        availability_zone_count: u32,
    ) -> EndpointZoneEvidence<'a> {
        EndpointZoneEvidence { subject, availability_zone_count }
    }
}

#[cfg(not(any(inventory_verus, flux)))]
impl<'a> EndpointZoneEvidence<'a> {
    pub fn from_inventory(
        endpoint: &'a StoredResource,
        subject: Subject<'a>,
        subnet_ids_field: FieldId,
        subnets: &[&'a StoredResource],
        subnet_zone_field: FieldId,
    ) -> Result<Self, EndpointZoneEvidenceError> {
        if endpoint.key.account.as_str() != subject.account
            || endpoint.key.region.as_str() != subject.region
            || endpoint.key.id.as_str() != subject.resource_id
            || endpoint.key.kind.as_str() != NetworkKind::VpcEndpoint.aws_kind()
        {
            return Err(EndpointZoneEvidenceError::SubjectMismatch);
        }
        let Some(ValueRef::List(endpoint_subnets)) = endpoint
            .record
            .root()
            .get_field(subnet_ids_field)
            .map_err(|_| EndpointZoneEvidenceError::InvalidSubnetIds)?
        else {
            return Err(EndpointZoneEvidenceError::MissingSubnetIds);
        };
        const MAX_SUBNETS: usize = 32;
        let mut declared_subnet_ids = [""; MAX_SUBNETS];
        let mut subnet_count = 0usize;
        for item in endpoint_subnets
            .iter()
            .map_err(|_| EndpointZoneEvidenceError::InvalidSubnetIds)?
        {
            let ValueRef::Text(subnet_id) =
                item.map_err(|_| EndpointZoneEvidenceError::InvalidSubnetIds)?
            else {
                return Err(EndpointZoneEvidenceError::InvalidSubnetIds);
            };
            if !subnet_id.starts_with("subnet-")
                || !inventory_core::inventory::ResourceId::is_valid(subnet_id)
            {
                return Err(EndpointZoneEvidenceError::InvalidSubnetIds);
            }
            let Some(slot) = declared_subnet_ids.get_mut(subnet_count) else {
                return Err(EndpointZoneEvidenceError::TooManySubnets);
            };
            *slot = subnet_id;
            subnet_count += 1;
        }
        if subnet_count == 0 || subnet_count != subnets.len() {
            return Err(EndpointZoneEvidenceError::MissingSubnetIds);
        }
        let mut subnet_zones = [SubnetZone {
            subject,
            subnet_id: "",
            availability_zone_id: "",
        }; MAX_SUBNETS];
        for (index, subnet) in subnets.iter().enumerate() {
            if subnet.key.account.as_str() != subject.account
                || subnet.key.region.as_str() != subject.region
                || subnet.key.kind.as_str() != "AWS::EC2::Subnet"
            {
                return Err(EndpointZoneEvidenceError::InvalidSubnetIds);
            }
            let Some(ValueRef::Text(zone_id)) =
                subnet
                    .record
                    .root()
                    .get_field(subnet_zone_field)
                    .map_err(|_| EndpointZoneEvidenceError::InvalidSubnetIds)?
            else {
                return Err(EndpointZoneEvidenceError::InvalidSubnetIds);
            };
            if zone_id.is_empty() {
                return Err(EndpointZoneEvidenceError::InvalidSubnetIds);
            }
            subnet_zones[index] = SubnetZone {
                subject,
                subnet_id: subnet.key.id.as_str(),
                availability_zone_id: zone_id,
            };
        }
        endpoint_zone_evidence_from_subject(
            subject,
            &declared_subnet_ids[..subnet_count],
            &subnet_zones[..subnet_count],
        )
    }
}

#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Observation<'a> {
    pub kind: Option<NetworkKind>,
    pub deployed: Option<bool>,
    pub interval: Option<Interval>,
    pub metrics: Option<MetricEvidence<'a>>,
    pub dependency_scope: Option<DependencyScope>,
    pub protection: Option<Protection>,
    pub retention: Option<Retention>,
    pub endpoint_zones: Option<EndpointZoneEvidence<'a>>,
}
#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct PriceComponent {
    pub component: PriceComponentId,
    pub quantity: i128,
    pub rate_minor_per_hour: i128,
    pub currency: Currency,
    pub unit: Unit,
    pub interval: Interval,
    pub source: PriceSource,
    pub provenance: Option<PriceProvenance>,
}
#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Evidence<'a> {
    pub kind: NetworkKind,
    pub deployed: bool,
    pub source: AwsSource,
    pub unit: Unit,
    pub interval: Interval,
    pub subject: Subject<'a>,
    pub resource_id: &'a str,
    pub metrics: MetricEvidence<'a>,
    pub observed_bytes: i128,
    pub dependency_scope: DependencyScope,
}
#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum UnknownReason {
    MissingKind,
    MissingDeployment,
    MissingSource,
    MissingUnit,
    MissingInterval,
    MissingObservation,
    MissingMetrics,
    MissingMetricIdentity,
    MissingStatistic,
    MetricIdentityMismatch,
    MissingMetricResource,
    MetricResourceMismatch,
    MissingDatapointCoverage,
    IncompleteDatapointCoverage,
    MetricScopeMismatch,
    MissingDependencyScope,
    InvalidObservation,
    ObservationIntervalMismatch,
    IncompleteDependencyScope,
    MissingProtection,
    MissingRetention,
}
#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum NoMatchReason {
    IneligibleKind,
    NotDeployed,
    WrongSource,
    WrongUnit,
    ActiveTraffic,
}
#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum UnpricedReason {
    MissingPriceEvidence,
    PriceSkuAbsent,
    ComponentMismatch,
    UnprovenQuantity,
    WrongPriceUnit,
    PriceIntervalMismatch,
    WrongPriceSource,
    WrongPriceCurrency,
    MissingProvenance,
    InvalidAmount,
}
#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CleanupBlock {
    Protected,
    Retained,
}
#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PriceDecision {
    Priced(PriceComponent),
    Unpriced(UnpricedReason),
    CleanupBlocked(CleanupBlock),
}
#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Match<'a> {
    pub id: CheckId,
    pub evidence: Evidence<'a>,
    pub decision: PriceDecision,
}
#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Evaluation<'a> {
    Match(Match<'a>),
    NoMatch(NoMatchReason),
    Unknown(UnknownReason),
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(flux, flux::opts(check_overflow = "strict"))]
#[cfg_attr(flux, flux::sig(fn(rate: i128{rate >= 0}, quantity: i128{quantity >= 0 && (rate == 0 || quantity <= i128::MAX / rate)}) -> Option<i128[rate * quantity / MONEY_SCALE]>))]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    result == spec::amount_spec(rate, quantity)))]
fn derived_amount(rate: i128, quantity: i128) -> Option<i128> {
    #[cfg(inventory_verus)]
    proof! {
        reveal(spec::amount_spec);
    }
    if rate < 0 || quantity < 0 {
        return None;
    }
    let product = rate.checked_mul(quantity)?;
    if product < 0 || product % MONEY_SCALE != 0 {
        return None;
    }
    #[cfg(inventory_verus)]
    proof! {
        reveal(spec::amount_spec);
        assert(product as int == rate as int * quantity as int);
    }
    Some(product / MONEY_SCALE)
}

impl PriceComponent {
    #[cfg_attr(inventory_verus, verus_verify)]
    #[cfg_attr(inventory_verus, verus_spec(result => ensures
    result == spec::amount_spec(self.rate_minor_per_hour, self.quantity)))]
    pub fn amount_minor(self) -> Option<i128> {
        #[cfg(inventory_verus)]
        proof! {
            reveal(spec::amount_spec);
        }
        if self.rate_minor_per_hour < 0 || self.quantity < 0 {
            return None;
        }
        derived_amount(self.rate_minor_per_hour, self.quantity)
    }
}
#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    result == spec::interval_quantity_spec(interval)))]
pub(crate) fn interval_quantity(interval: Interval) -> Option<i128> {
    let hours = (interval.end_hour as i128).checked_sub(interval.start_hour as i128)?;
    hours.checked_mul(money_scale_i128())
}

impl<'a> Evaluation<'a> {
    #[cfg_attr(inventory_verus, verus_verify)]
    #[cfg_attr(inventory_verus, verus_spec(result => ensures
        result == spec::savings_spec(self)))]
    pub fn savings_minor(self) -> Option<i128> {
        match self {
            Self::Match(Match {
                decision: PriceDecision::Priced(price),
                ..
            }) => price.amount_minor(),
            _ => None,
        }
    }
}
#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    result == spec::expected_component_spec(id)))]
fn expected_component(id: CheckId) -> PriceComponentId {
    match id {
        CheckId::NatSustainedZeroTraffic => PriceComponentId::NatGatewayHours,
        CheckId::EndpointSustainedZeroTraffic => PriceComponentId::VpcEndpointHours,
    }
}
#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    result == spec::expected_billable_quantity_spec(id, observation, interval, subject)))]
pub(crate) fn expected_billable_quantity(
    id: CheckId,
    observation: Observation<'_>,
    interval: Interval,
    subject: Subject<'_>,
) -> Option<i128> {
    let interval_hours = interval_quantity(interval)?;
    match id {
        CheckId::NatSustainedZeroTraffic => Some(interval_hours),
        CheckId::EndpointSustainedZeroTraffic => {
            let Some(evidence) = observation.endpoint_zones else {
                #[cfg(inventory_verus)]
                proof! {
                    assert(spec::expected_billable_quantity_spec(
                        id,
                        observation,
                        interval,
                        subject,
                    ) == None);
                }
                return None;
            };
            if evidence.subject != subject {
                return None;
            }
            if evidence.availability_zone_count == 0 {
                return None;
            }
            interval_hours.checked_mul(evidence.availability_zone_count as i128)
        }
    }
}

#[cfg_attr(inventory_verus, verus_spec(result => ensures
    result == spec::price_decision_spec(id, evidence, observation, subject, price)))]
fn price_decision<'a>(
    id: CheckId,
    evidence: Evidence<'a>,
    observation: Observation<'a>,
    subject: Subject<'a>,
    price: Option<PriceComponent>,
) -> PriceDecision {
    #[cfg(inventory_verus)]
    proof! {
        reveal(spec::price_decision_spec);
        reveal(spec::policy_spec);
        reveal(spec::expected_billable_quantity_spec);
        reveal(spec::interval_quantity_spec);
        reveal(spec::amount_spec);
    }
    if observation.protection == Some(Protection::Protected) {
        return PriceDecision::CleanupBlocked(CleanupBlock::Protected);
    }
    if observation.retention == Some(Retention::Retained) {
        return PriceDecision::CleanupBlocked(CleanupBlock::Retained);
    }
    if evidence.subject != subject {
        return PriceDecision::Unpriced(UnpricedReason::UnprovenQuantity);
    }
    #[cfg(inventory_verus)]
    proof! {
        assert(evidence.subject == subject);
    }
    let Some(price) = price else {
        return PriceDecision::Unpriced(UnpricedReason::MissingPriceEvidence);
    };
    if price.component != expected_component(id) {
        return PriceDecision::Unpriced(UnpricedReason::ComponentMismatch);
    }
    let expected_quantity = expected_billable_quantity(id, observation, evidence.interval, subject);
    #[cfg(inventory_verus)]
    proof! {
        reveal(spec::policy_spec);
        reveal(spec::interval_quantity_spec);
        reveal(spec::expected_billable_quantity_spec);
    }
    if price.quantity <= 0 || Some(price.quantity) != expected_quantity {
        return PriceDecision::Unpriced(UnpricedReason::UnprovenQuantity);
    }
    #[cfg(inventory_verus)]
    proof! {
        assert(price.quantity == expected_quantity.unwrap());
    }
    if price.unit != Unit::Hours {
        return PriceDecision::Unpriced(UnpricedReason::WrongPriceUnit);
    }
    if price.interval != evidence.interval {
        return PriceDecision::Unpriced(UnpricedReason::PriceIntervalMismatch);
    }
    if price.source != PriceSource::AwsPriceList {
        return PriceDecision::Unpriced(UnpricedReason::WrongPriceSource);
    }
    if price.currency != policy(id).currency {
        return PriceDecision::Unpriced(UnpricedReason::WrongPriceCurrency);
    }
    if !matches!(
        price.provenance,
        Some(PriceProvenance::IndexedAwsRate) | Some(PriceProvenance::IndexedAwsRateIdentity(_))
    ) {
        return PriceDecision::Unpriced(UnpricedReason::MissingProvenance);
    }
    if price.amount_minor().is_none() {
        return PriceDecision::Unpriced(UnpricedReason::InvalidAmount);
    }
    #[cfg(inventory_verus)]
    proof! {
        reveal(spec::price_decision_spec);
        reveal(spec::amount_spec);
    }
    PriceDecision::Priced(price)
}

#[cfg_attr(flux, flux::sig(fn(observed: i128, threshold: i128) -> bool[observed > threshold]))]
#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures result == (observed > threshold)))]
pub(crate) fn active_traffic(observed: i128, threshold: i128) -> bool {
    observed > threshold
}
#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures result == (left@ == right@)))]
fn same_resource_id(left: &str, right: &str) -> bool {
    let left_bytes = left.as_bytes();
    let right_bytes = right.as_bytes();
    if left_bytes.len() != right_bytes.len() {
        #[cfg(inventory_verus)]
        proof! {
            vstd::utf8::encode_utf8_valid_utf8(left@);
            vstd::utf8::encode_utf8_valid_utf8(right@);
            assert(left.spec_bytes() != right.spec_bytes());
            assert(left@ != right@);
        }
        return false;
    }
    let mut index = 0usize;
    #[cfg_attr(inventory_verus, verus_spec(
        invariant
            index <= left_bytes.len(),
            left_bytes.len() == right_bytes.len(),
            forall|i: int| 0 <= i < index ==> left_bytes@[i] == right_bytes@[i],
            left_bytes@ =~= left.spec_bytes(),
            right_bytes@ =~= right.spec_bytes(),
        decreases left_bytes.len() - index,
    ))]
    while index < left_bytes.len() {
        if left_bytes.get(index) != right_bytes.get(index) {
            #[cfg(inventory_verus)]
            proof! {
                assert(left_bytes[index as int] != right_bytes[index as int]);
                assert(left_bytes@ != right_bytes@);
                assert(left.spec_bytes() != right.spec_bytes());
                assert(left@ != right@);
            }
            return false;
        }
        index = index.saturating_add(1);
    }
    #[cfg(inventory_verus)]
    proof! {
        vstd::utf8::encode_utf8_valid_utf8(left@);
        assert(left.spec_bytes() =~= right.spec_bytes());
        vstd::utf8::decode_utf8_encode_utf8(left.spec_bytes());
        assert(vstd::utf8::decode_utf8(vstd::utf8::encode_utf8(left@))
            == vstd::utf8::decode_utf8(vstd::utf8::encode_utf8(right@)));
        vstd::utf8::encode_utf8_decode_utf8(left@);
        vstd::utf8::encode_utf8_decode_utf8(right@);
        assert(left@ == right@);
    }
    true
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    result == spec::continuous_coverage_spec(
        datapoint_count, period_seconds, observed_timestamps, policy, interval)))]
pub(crate) fn continuous_coverage(
    datapoint_count: u64,
    period_seconds: u64,
    observed_timestamps: &[i64],
    policy: Policy,
    interval: Interval,
) -> bool {
    if period_seconds == 0
        || period_seconds > 3600
        || 3600 % period_seconds != 0
        || policy.lookback_hours <= 0
    {
        return false;
    }
    if i128::from(interval.end_hour).checked_sub(i128::from(interval.start_hour))
        != Some(i128::from(policy.lookback_hours))
    {
        return false;
    }
    let Ok(lookback_hours) = u64::try_from(policy.lookback_hours) else {
        return false;
    };
    let periods_per_hour = 3600 / period_seconds;
    let Some(expected_count) = lookback_hours.checked_mul(periods_per_hour) else {
        return false;
    };
    let Ok(timestamp_count) = u128::try_from(observed_timestamps.len()) else {
        return false;
    };
    if expected_count == 0
        || datapoint_count != expected_count
        || timestamp_count != u128::from(expected_count)
    {
        return false;
    }
    let Ok(expected_len) = usize::try_from(expected_count) else {
        return false;
    };
    if expected_len == 0 || observed_timestamps.len() != expected_len {
        return false;
    }
    let Some(&first_timestamp) = observed_timestamps.first() else {
        return false;
    };
    let Some(&last_timestamp) = observed_timestamps.last() else {
        return false;
    };
    let Some(start) = i128::from(interval.start_hour).checked_mul(3600) else {
        return false;
    };
    let Some(expected_last) = i128::from(interval.end_hour)
        .checked_mul(3600)
        .and_then(|end| end.checked_sub(i128::from(period_seconds)))
    else {
        return false;
    };
    if i128::from(first_timestamp) != start || i128::from(last_timestamp) != expected_last {
        return false;
    }
    let Some(pair_count) = observed_timestamps.len().checked_sub(1) else {
        return false;
    };
    #[cfg(inventory_verus)]
    proof! {
        assert(start as int == interval.start_hour as int * 3600);
        assert(expected_last as int == interval.end_hour as int * 3600 - period_seconds as int);
    }
    let mut index = 0usize;
    #[cfg_attr(inventory_verus, verus_spec(
        invariant
            index <= observed_timestamps.len(),
            observed_timestamps.len() == pair_count + 1,
            forall|i: int| 0 <= i && i < index ==>
                i + 1 < observed_timestamps.len() &&
                #[trigger] observed_timestamps@[i + 1] as int
                    - observed_timestamps@[i] as int
                    == period_seconds as int,
        decreases observed_timestamps.len() - index,
    ))]
    while index < pair_count {
        let Some(next_index) = index.checked_add(1) else {
            return false;
        };
        let (Some(left), Some(right)) = (
            observed_timestamps.get(index),
            observed_timestamps.get(next_index),
        ) else {
            return false;
        };
        if i128::from(*right).checked_sub(i128::from(*left)) != Some(i128::from(period_seconds)) {
            return false;
        }
        #[cfg(inventory_verus)]
        assert!(i128::from(*right) - i128::from(*left) == i128::from(period_seconds));
        #[cfg(inventory_verus)]
        proof! {
            assert(*right as int - *left as int == period_seconds as int);
        }
        #[cfg(inventory_verus)]
        assert!(next_index == index.checked_add(1).unwrap());
        index = next_index;
    }
    #[cfg(inventory_verus)]
    proof! {
        assert forall|i: int| 0 <= i && i + 1 < observed_timestamps.len() implies
            #[trigger] observed_timestamps@[i + 1] as int - observed_timestamps@[i] as int
                == period_seconds as int by {
            assert(i < index);
        };
    }
    true
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    result == spec::sample_bytes_spec(sample, subject, policy, interval, namespace, name)))]
fn sample_bytes<'a>(
    sample: MetricSample<'a>,
    subject: Subject<'a>,
    policy: Policy,
    interval: Interval,
    namespace: MetricNamespace,
    name: MetricName,
) -> Result<i128, Evaluation<'a>> {
    let Some(actual_namespace) = sample.namespace else {
        return Err(Evaluation::Unknown(UnknownReason::MissingMetricIdentity));
    };
    if actual_namespace != namespace {
        return Err(Evaluation::Unknown(UnknownReason::MetricIdentityMismatch));
    }
    let Some(actual_name) = sample.name else {
        return Err(Evaluation::Unknown(UnknownReason::MissingMetricIdentity));
    };
    if actual_name != name {
        return Err(Evaluation::Unknown(UnknownReason::MetricIdentityMismatch));
    }
    let Some(resource_id) = sample.resource_id else {
        return Err(Evaluation::Unknown(UnknownReason::MissingMetricResource));
    };
    if !same_resource_id(resource_id, subject.resource_id) {
        return Err(Evaluation::Unknown(UnknownReason::MetricResourceMismatch));
    }
    let Some(datapoint_count) = sample.datapoint_count else {
        return Err(Evaluation::Unknown(UnknownReason::MissingDatapointCoverage));
    };
    let Some(period_seconds) = sample.period_seconds else {
        return Err(Evaluation::Unknown(UnknownReason::MissingDatapointCoverage));
    };
    let Some(observed_timestamps) = sample.observed_timestamps else {
        return Err(Evaluation::Unknown(UnknownReason::MissingDatapointCoverage));
    };
    if !continuous_coverage(
        datapoint_count,
        period_seconds,
        observed_timestamps,
        policy,
        interval,
    ) {
        return Err(Evaluation::Unknown(
            UnknownReason::IncompleteDatapointCoverage,
        ));
    }
    let Some(source) = sample.source else {
        return Err(Evaluation::Unknown(UnknownReason::MissingSource));
    };
    if source != policy.source {
        return Err(Evaluation::NoMatch(NoMatchReason::WrongSource));
    }
    let Some(unit) = sample.unit else {
        return Err(Evaluation::Unknown(UnknownReason::MissingUnit));
    };
    if unit != policy.unit {
        return Err(Evaluation::NoMatch(NoMatchReason::WrongUnit));
    }
    let Some(statistic) = sample.statistic else {
        return Err(Evaluation::Unknown(UnknownReason::MissingStatistic));
    };
    if statistic != Statistic::Sum {
        return Err(Evaluation::Unknown(UnknownReason::MetricIdentityMismatch));
    }
    let Some(actual_interval) = sample.interval else {
        return Err(Evaluation::Unknown(UnknownReason::MissingInterval));
    };
    if actual_interval != interval {
        return Err(Evaluation::Unknown(
            UnknownReason::ObservationIntervalMismatch,
        ));
    }
    let Some(bytes) = sample.observed_bytes else {
        return Err(Evaluation::Unknown(UnknownReason::MissingObservation));
    };
    if bytes < 0 {
        return Err(Evaluation::Unknown(UnknownReason::InvalidObservation));
    }
    if active_traffic(bytes, policy.threshold_bytes) {
        return Err(Evaluation::NoMatch(NoMatchReason::ActiveTraffic));
    }
    Ok(bytes)
}
#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    result == spec::combine_bytes_spec(left, right)))]
fn combine_bytes<'a>(
    left: Result<i128, Evaluation<'a>>,
    right: Result<i128, Evaluation<'a>>,
) -> Result<i128, Evaluation<'a>> {
    match left {
        Err(error) => Err(error),
        Ok(left) => match right {
            Err(error) => Err(error),
            Ok(right) => Ok(if left > right { left } else { right }),
        },
    }
}
#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    result == spec::bind_metrics_spec(subject, policy, interval, metrics)))]
fn bind_metrics<'a>(
    subject: Subject<'a>,
    policy: Policy,
    interval: Interval,
    metrics: MetricEvidence<'a>,
) -> Result<i128, Evaluation<'a>> {
    match (policy.kind, metrics) {
        (
            NetworkKind::NatGateway,
            MetricEvidence::Nat {
                bytes_in_from_source,
                bytes_in_from_destination,
                bytes_out_to_source,
                bytes_out_to_destination,
            },
        ) => {
            let first = match bytes_in_from_source {
                None => Err(Evaluation::Unknown(UnknownReason::MissingObservation)),
                Some(sample) => sample_bytes(
                    sample,
                    subject,
                    policy,
                    interval,
                    MetricNamespace::NatGateway,
                    MetricName::BytesInFromSource,
                ),
            };
            let second = match bytes_in_from_destination {
                None => Err(Evaluation::Unknown(UnknownReason::MissingObservation)),
                Some(sample) => sample_bytes(
                    sample,
                    subject,
                    policy,
                    interval,
                    MetricNamespace::NatGateway,
                    MetricName::BytesInFromDestination,
                ),
            };
            let third = match bytes_out_to_source {
                None => Err(Evaluation::Unknown(UnknownReason::MissingObservation)),
                Some(sample) => sample_bytes(
                    sample,
                    subject,
                    policy,
                    interval,
                    MetricNamespace::NatGateway,
                    MetricName::BytesOutToSource,
                ),
            };
            let fourth = match bytes_out_to_destination {
                None => Err(Evaluation::Unknown(UnknownReason::MissingObservation)),
                Some(sample) => sample_bytes(
                    sample,
                    subject,
                    policy,
                    interval,
                    MetricNamespace::NatGateway,
                    MetricName::BytesOutToDestination,
                ),
            };
            combine_bytes(combine_bytes(combine_bytes(first, second), third), fourth)
        }
        (NetworkKind::VpcEndpoint, MetricEvidence::Endpoint { bytes_processed }) => {
            match bytes_processed {
                None => Err(Evaluation::Unknown(UnknownReason::MissingObservation)),
                Some(sample) => sample_bytes(
                    sample,
                    subject,
                    policy,
                    interval,
                    MetricNamespace::PrivateLinkEndpoints,
                    MetricName::BytesProcessed,
                ),
            }
        }
        _ => Err(Evaluation::Unknown(UnknownReason::MetricScopeMismatch)),
    }
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    result == spec::evaluate_spec(id, subject, observation, price)))]
pub fn evaluate<'a>(
    id: CheckId,
    subject: Subject<'a>,
    observation: Observation<'a>,
    price: Option<PriceComponent>,
) -> Evaluation<'a> {
    let policy = policy(id);
    let Some(kind) = observation.kind else {
        return Evaluation::Unknown(UnknownReason::MissingKind);
    };
    if kind != policy.kind {
        return Evaluation::NoMatch(NoMatchReason::IneligibleKind);
    }
    let Some(deployed) = observation.deployed else {
        return Evaluation::Unknown(UnknownReason::MissingDeployment);
    };
    if !deployed {
        return Evaluation::NoMatch(NoMatchReason::NotDeployed);
    }
    let Some(interval) = observation.interval else {
        return Evaluation::Unknown(UnknownReason::MissingInterval);
    };
    if interval.end_hour <= interval.start_hour {
        return Evaluation::Unknown(UnknownReason::InvalidObservation);
    }
    if interval_quantity(interval)
        != interval_quantity(Interval {
            start_hour: 0,
            end_hour: policy.lookback_hours,
        })
    {
        return Evaluation::Unknown(UnknownReason::ObservationIntervalMismatch);
    }
    let Some(metrics) = observation.metrics else {
        return Evaluation::Unknown(UnknownReason::MissingMetrics);
    };
    let observed_bytes = match bind_metrics(subject, policy, interval, metrics) {
        Ok(bytes) => bytes,
        Err(result) => return result,
    };
    let Some(dependency_scope) = observation.dependency_scope else {
        return Evaluation::Unknown(UnknownReason::MissingDependencyScope);
    };
    if dependency_scope != DependencyScope::Complete {
        return Evaluation::Unknown(UnknownReason::IncompleteDependencyScope);
    }
    match observation.protection {
        None => return Evaluation::Unknown(UnknownReason::MissingProtection),
        Some(_) => {}
    }
    match observation.retention {
        None => return Evaluation::Unknown(UnknownReason::MissingRetention),
        Some(_) => {}
    }
    let evidence = Evidence {
        kind,
        deployed,
        source: policy.source,
        unit: policy.unit,
        interval,
        subject,
        resource_id: subject.resource_id,
        metrics,
        observed_bytes,
        dependency_scope,
    };
    Evaluation::Match(Match {
        id,
        evidence,
        decision: price_decision(id, evidence, observation, subject, price),
    })
}

#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct Subject<'a> {
    pub account: &'a str,
    pub region: &'a str,
    pub resource_id: &'a str,
}

#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct AssessmentInput<'a> {
    pub id: CheckId,
    pub subject: Subject<'a>,
    pub observation: Observation<'a>,
    pub price: Option<PriceComponent>,
}

#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Assessment<'a> {
    Match {
        subject: Subject<'a>,
        matched: Match<'a>,
    },
    Unknown {
        subject: Subject<'a>,
        id: CheckId,
        reason: UnknownReason,
    },
    NoMatch {
        subject: Subject<'a>,
        id: CheckId,
        reason: NoMatchReason,
    },
}

#[cfg(inventory_verus)]
verus! {
    impl<'a> Assessment<'a> {
        pub open spec fn is_match(self) -> bool {
            matches!(self, Self::Match { .. })
        }

        pub open spec fn id(self) -> CheckId {
            match self {
                Self::Match { matched, .. } => matched.id,
                Self::Unknown { id, .. } => id,
                Self::NoMatch { id, .. } => id,
            }
        }
    }
}

#[cfg_attr(inventory_verus, verus_verify)]
impl<'a> Assessment<'a> {
    #[cfg_attr(inventory_verus, verus_spec(result => ensures
        result == spec::savings_assessment_spec(self)))]
    pub fn savings_minor(self) -> Option<i128> {
        match self {
            Self::Match { matched, .. } => matched.decision_savings(),
            _ => None,
        }
    }
}

#[cfg_attr(inventory_verus, verus_verify)]
impl<'a> Match<'a> {
    pub fn decision_savings(self) -> Option<i128> {
        match self.decision {
            PriceDecision::Priced(price) => price.amount_minor(),
            _ => None,
        }
    }
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    result == spec::assessment_spec(input)))]
pub fn assess<'a>(input: AssessmentInput<'a>) -> Assessment<'a> {
    match evaluate(input.id, input.subject, input.observation, input.price) {
        Evaluation::Match(matched) => Assessment::Match {
            subject: input.subject,
            matched,
        },
        Evaluation::Unknown(reason) => Assessment::Unknown {
            subject: input.subject,
            id: input.id,
            reason,
        },
        Evaluation::NoMatch(reason) => Assessment::NoMatch {
            subject: input.subject,
            id: input.id,
            reason,
        },
    }
}

#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BatchError {
    ConflictingEvidence,
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    ((inputs.len() == 3
        && inputs@[0].id == CheckId::NatSustainedZeroTraffic
        && inputs@[1].id == CheckId::EndpointSustainedZeroTraffic
        && inputs@[0].subject == inputs@[1].subject
        && inputs@[0] == inputs@[2]) ==>
            result.is_ok()
                && result.unwrap().len() == 2
                && result.unwrap()@[0].id() == CheckId::NatSustainedZeroTraffic
                && result.unwrap()@[1].id() == CheckId::EndpointSustainedZeroTraffic
                && result.unwrap()@[0] == spec::assessment_spec(inputs@[0])
                && result.unwrap()@[1] == spec::assessment_spec(inputs@[1]))
        && ((inputs.len() == 2
            && inputs@[0].id == inputs@[1].id
            && inputs@[0].subject == inputs@[1].subject
            && (inputs@[0].observation != inputs@[1].observation
                || inputs@[0].price != inputs@[1].price)) ==>
            result == Err(BatchError::ConflictingEvidence))))]
pub fn assess_batch<'a>(inputs: &[AssessmentInput<'a>]) -> Result<Vec<Assessment<'a>>, BatchError> {
    let mut unique: Vec<AssessmentInput<'a>> = Vec::new();
    #[cfg(inventory_verus)]
    proof! {
        assert(inputs.len() != 3 || inputs[0].id != CheckId::NatSustainedZeroTraffic
            || inputs[1].id != CheckId::EndpointSustainedZeroTraffic
            || inputs[0].subject != inputs[1].subject
            || inputs[0] != inputs[2]
            || (inputs[0].id == CheckId::NatSustainedZeroTraffic
                && inputs[1].id == CheckId::EndpointSustainedZeroTraffic
                && inputs[0].subject == inputs[1].subject
                && inputs[0] == inputs[2]));
    }
    #[cfg(inventory_verus)]
    proof! {
        if inputs.len() == 3
            && inputs[0].id == CheckId::NatSustainedZeroTraffic
            && inputs[1].id == CheckId::EndpointSustainedZeroTraffic
            && inputs[0].subject == inputs[1].subject
            && inputs[0] == inputs[2]
        {
            assert(unique@.len() == 0);
            assert(inputs@[0].id != inputs@[1].id);
        }
    }
    for input in inputs {
        if let Some(existing) = unique
            .iter_mut()
            .find(|existing| existing.id == input.id && existing.subject == input.subject)
        {
            if existing.observation != input.observation || existing.price != input.price {
                return Err(BatchError::ConflictingEvidence);
            }
        } else {
            unique.push(*input);
        }
    }
    let mut index = 0;
    #[cfg_attr(inventory_verus, verus_spec(
        invariant
            index <= unique.len(),
        decreases unique.len() - index,
    ))]
    while index < unique.len() {
        let mut candidate = index + 1;
        #[cfg_attr(inventory_verus, verus_spec(
            invariant
                index < unique.len(),
                candidate <= unique.len(),
            decreases unique.len() - candidate,
        ))]
        while candidate < unique.len() {
            if (unique[candidate].id, unique[candidate].subject)
                < (unique[index].id, unique[index].subject)
            {
                unique.swap(index, candidate);
            }
            candidate += 1;
        }
        index += 1;
    }
    Ok(unique.into_iter().map(assess).collect())
}

#[cfg(not(any(inventory_verus, flux)))]
fn production_component(id: CheckId) -> NetworkingComponent {
    match id {
        CheckId::NatSustainedZeroTraffic => NetworkingComponent::NatGateway,
        CheckId::EndpointSustainedZeroTraffic => NetworkingComponent::VpcEndpoint,
    }
}

#[cfg(not(any(inventory_verus, flux)))]
fn production_currency(currency: crate::prices::p01::Currency) -> Currency {
    match currency.code() {
        [b'U', b'S', b'D'] => Currency::Usd,
        [b'E', b'U', b'R'] => Currency::Eur,
        _ => Currency::Other,
    }
}

#[cfg(not(any(inventory_verus, flux)))]
fn selected_rate_identity(rate: &crate::prices::p02::IndexedRate) -> Option<[u8; 32]> {
    let mut hasher = blake3::Hasher::new();
    for identity_part in [
        rate.offer_term_code(),
        rate.dimension_code(),
        rate.identity(),
    ] {
        let identity_len = u64::try_from(identity_part.len()).ok()?;
        hasher.update(&identity_len.to_le_bytes());
        hasher.update(identity_part.as_bytes());
    }
    Some(*hasher.finalize().as_bytes())
}

#[cfg(not(any(inventory_verus, flux)))]
pub fn price_from_fixed(
    id: CheckId,
    interval: Interval,
    charge: ComponentCharge<'_>,
) -> Result<PriceComponent, UnpricedReason> {
    let ComponentCharge::Priced(charge) = charge else {
        return Err(UnpricedReason::MissingPriceEvidence);
    };
    if charge.component() != production_component(id) {
        return Err(UnpricedReason::ComponentMismatch);
    }
    if charge.rate().identity().is_empty() {
        return Err(UnpricedReason::MissingProvenance);
    }
    let rate = charge
        .rate()
        .as_rate()
        .ok_or(UnpricedReason::InvalidAmount)?;
    if rate.unit() != PriceUnit::Hours {
        return Err(UnpricedReason::WrongPriceUnit);
    }
    let currency = production_currency(rate.amount().currency());
    if currency != production_currency(charge.amount().currency()) {
        return Err(UnpricedReason::WrongPriceCurrency);
    }
    let quantity = charge.billed_hours().scaled_units();
    let rate_minor_per_hour = rate.amount().scaled_units();
    if derived_amount(rate_minor_per_hour, quantity) != Some(charge.amount().scaled_units()) {
        return Err(UnpricedReason::InvalidAmount);
    }
    let Some(rate_identity) = selected_rate_identity(charge.rate()) else {
        return Err(UnpricedReason::MissingProvenance);
    };
    Ok(PriceComponent {
        component: expected_component(id),
        quantity,
        rate_minor_per_hour,
        currency,
        unit: Unit::Hours,
        interval,
        source: PriceSource::AwsPriceList,
        provenance: Some(PriceProvenance::IndexedAwsRateIdentity(rate_identity)),
    })
}

#[cfg(not(any(inventory_verus, flux)))]
fn price_from_indexed_rate(
    id: CheckId,
    interval: Interval,
    rate: &crate::prices::p02::IndexedRate,
    quantity: DecimalScaled,
) -> Result<PriceComponent, UnpricedReason> {
    let scalar = rate.as_rate().ok_or(UnpricedReason::InvalidAmount)?;
    if scalar.unit() != PriceUnit::Hours {
        return Err(UnpricedReason::WrongPriceUnit);
    }
    let currency = production_currency(scalar.amount().currency());
    let rate_minor_per_hour = scalar.amount().scaled_units();
    let priced = crate::prices::p01::price_quantity(
        scalar,
        crate::prices::p01::UsageQuantity::new(PriceUnit::Hours, quantity)
            .map_err(|_| UnpricedReason::InvalidAmount)?,
    )
    .map_err(|_| UnpricedReason::InvalidAmount)?;
    if derived_amount(rate_minor_per_hour, quantity.scaled_units())
        != Some(priced.amount().scaled_units())
    {
        return Err(UnpricedReason::InvalidAmount);
    }
    let Some(rate_identity) = selected_rate_identity(rate) else {
        return Err(UnpricedReason::MissingProvenance);
    };
    Ok(PriceComponent {
        component: expected_component(id),
        quantity: quantity.scaled_units(),
        rate_minor_per_hour,
        currency,
        unit: Unit::Hours,
        interval,
        source: PriceSource::AwsPriceList,
        provenance: Some(PriceProvenance::IndexedAwsRateIdentity(rate_identity)),
    })
}

#[cfg(not(any(inventory_verus, flux)))]
#[derive(Clone, Copy, Debug, Eq, PartialEq, Error)]
pub enum FixedAssessmentError {
    #[error("fixed networking pricing failed: {0}")]
    Pricing(#[from] NetworkingPriceError),
    #[error("fixed networking quantity overflowed its scaled representation")]
    AmountOverflow,
    #[error("fixed networking price is not usable: {0:?}")]
    Unpriced(UnpricedReason),
    #[error("subject region does not match the price query region")]
    RegionMismatch,
    #[error("price query service does not match the checked resource")]
    ServiceMismatch,
    #[error("fixed networking pricing omitted the checked component")]
    MissingComponentCharge,
}

#[cfg(not(any(inventory_verus, flux)))]
#[derive(Clone, Copy, Debug)]
pub struct FixedAssessmentInput<'a, 'index, 'query> {
    pub id: CheckId,
    pub subject: Subject<'a>,
    pub observation: Observation<'a>,
    pub index: &'index PriceIndex,
    pub query: NetworkingFixedQuery<'query>,
}

#[cfg(not(any(inventory_verus, flux)))]
pub fn assess_fixed<'a>(
    input: FixedAssessmentInput<'a, '_, '_>,
) -> Result<Assessment<'a>, FixedAssessmentError> {
    let preliminary = evaluate(input.id, input.subject, input.observation, None);
    let mut matched = match preliminary {
        Evaluation::Match(matched)
            if matched.decision
                == (PriceDecision::Unpriced(UnpricedReason::MissingPriceEvidence)) =>
        {
            matched
        }
        _ => {
            return Ok(assess(AssessmentInput {
                id: input.id,
                subject: input.subject,
                observation: input.observation,
                price: None,
            }));
        }
    };
    if input.subject.region != input.query.region.as_str() {
        return Err(FixedAssessmentError::RegionMismatch);
    }
    let component = production_component(input.id);
    let expected_service = match input.id {
        CheckId::NatSustainedZeroTraffic => "AmazonNAT",
        CheckId::EndpointSustainedZeroTraffic => "AmazonVPC",
    };
    let mut specs = input
        .query
        .components
        .iter()
        .filter(|spec| spec.component == component);
    let Some(spec) = specs.next() else {
        return Err(FixedAssessmentError::ServiceMismatch);
    };
    if !specs.all(|spec| spec.service_code == expected_service)
        || spec.service_code != expected_service
    {
        return Err(FixedAssessmentError::ServiceMismatch);
    }
    let billable_hours = match input.id {
        CheckId::NatSustainedZeroTraffic => i128::from(policy(input.id).lookback_hours),
        CheckId::EndpointSustainedZeroTraffic => {
            let Some(zones) = input
                .observation
                .endpoint_zones
                .filter(|zones| zones.subject == input.subject)
                .map(|zones| zones.availability_zone_count)
                .filter(|zones| *zones > 0)
            else {
                matched.decision = PriceDecision::Unpriced(UnpricedReason::UnprovenQuantity);
                return Ok(Assessment::Match {
                    subject: input.subject,
                    matched,
                });
            };
            let Some(hours) =
                i128::from(policy(input.id).lookback_hours).checked_mul(i128::from(zones))
            else {
                return Err(FixedAssessmentError::AmountOverflow);
            };
            hours
        }
    };
    let Some(hour_amount) = billable_hours.checked_mul(money_scale_i128()) else {
        return Err(FixedAssessmentError::AmountOverflow);
    };
    let hours = DecimalScaled::from_scaled(hour_amount);
    let resource = NetworkingResource {
        component,
        hours,
        shared_address: None,
    };
    let candidate = [RateCandidate {
        sku: spec.sku,
        dimension_code: spec.dimension_code,
    }];
    let selected_rate = resolve_item_rate(
        input.index,
        ItemRateQuery {
            partition: input.query.partition,
            region: input.query.region,
            service_code: spec.service_code,
            dimensions: spec.dimensions,
            candidates: &candidate,
            term_attributes: spec.term_attributes,
            applicable_to: spec.applicable_to,
            term_type: spec.term_type,
            currency: input.query.currency,
            at: input.query.at,
            tier: 0,
        },
    )
    .ok();
    if let Some(resolved) = selected_rate {
        match resolved.rate().as_rate() {
            Some(rate)
                if rate.amount().currency() == input.query.currency
                    && rate.unit() != PriceUnit::Hours =>
            {
                matched.decision = PriceDecision::Unpriced(UnpricedReason::WrongPriceUnit);
                return Ok(Assessment::Match {
                    subject: input.subject,
                    matched,
                });
            }
            Some(_) => {}
            None => {
                matched.decision = PriceDecision::Unpriced(UnpricedReason::InvalidAmount);
                return Ok(Assessment::Match {
                    subject: input.subject,
                    matched,
                });
            }
        }
    }
    let priced = match price_networking_fixed(
        input.index,
        input.query,
        std::slice::from_ref(&resource),
        None,
        None,
    ) {
        Ok(priced) => priced,
        Err(NetworkingPriceError::UnsupportedFixedRate) => {
            let Some(resolved) = selected_rate else {
                return Err(NetworkingPriceError::UnsupportedFixedRate.into());
            };
            let price = price_from_indexed_rate(
                input.id,
                matched.evidence.interval,
                resolved.rate(),
                hours,
            )
            .map_err(FixedAssessmentError::Unpriced)?;
            return Ok(assess(AssessmentInput {
                id: input.id,
                subject: input.subject,
                observation: input.observation,
                price: Some(price),
            }));
        }
        Err(error) => return Err(error.into()),
    };
    let charge = priced
        .charges()
        .iter()
        .copied()
        .find(|charge| charge.component() == component)
        .ok_or(FixedAssessmentError::MissingComponentCharge)?;
    if let ComponentCharge::Unpriced { reason, .. } = charge {
        let unpriced = if reason == crate::prices::quote::UnpricedReason::SkuAbsent {
            UnpricedReason::PriceSkuAbsent
        } else {
            UnpricedReason::MissingPriceEvidence
        };
        let mut unmatched = matched;
        unmatched.decision = PriceDecision::Unpriced(unpriced);
        return Ok(Assessment::Match {
            subject: input.subject,
            matched: unmatched,
        });
    }
    let price = price_from_fixed(input.id, matched.evidence.interval, charge)
        .map_err(FixedAssessmentError::Unpriced)?;
    Ok(assess(AssessmentInput {
        id: input.id,
        subject: input.subject,
        observation: input.observation,
        price: Some(price),
    }))
}
