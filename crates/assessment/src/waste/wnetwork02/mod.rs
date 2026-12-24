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
            Self::NatSustainedZeroTraffic => "network.nat_zero_traffic",
            Self::EndpointSustainedZeroTraffic => "network.endpoint_zero_traffic",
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
    Count,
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
    ActiveConnectionCount,
    BytesProcessed,
    RequestCount,
    Other,
}
#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Statistic {
    Sum,
    Average,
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
    pub account: Option<&'a str>,
    pub region: Option<&'a str>,
    pub resource_id: Option<&'a str>,
    pub datapoint_count: Option<u64>,
    pub period_seconds: Option<u64>,

    pub observed_timestamps: Option<&'a [i64]>,
    pub source: Option<AwsSource>,
    pub unit: Option<Unit>,
    pub statistic: Option<Statistic>,
    pub interval: Option<Interval>,
    pub observed_value: Option<i128>,
}
#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MetricEvidence<'a> {
    Nat {
        bytes_in_from_source: Option<MetricSample<'a>>,
        bytes_in_from_destination: Option<MetricSample<'a>>,
        bytes_out_to_source: Option<MetricSample<'a>>,
        bytes_out_to_destination: Option<MetricSample<'a>>,
        active_connection_count: Option<MetricSample<'a>>,
    },
    Endpoint {
        bytes_processed: Option<MetricSample<'a>>,
        request_count: Option<MetricSample<'a>>,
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
            lookback_hours: 30 * 24,
            currency: Currency::Usd,
        },
        CheckId::EndpointSustainedZeroTraffic => Policy {
            id,
            kind: NetworkKind::VpcEndpoint,
            source: AwsSource::CloudWatch,
            unit: Unit::Bytes,
            namespace: MetricNamespace::PrivateLinkEndpoints,
            threshold_bytes: 0,
            lookback_hours: 30 * 24,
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
                "route or disaster-recovery need; protected or retained NAT gateways; incomplete dependency scope; non-CloudWatch evidence"
            }
            CheckId::EndpointSustainedZeroTraffic => {
                "shared, private-DNS, standby or routed VPC endpoints; incomplete dependency scope; protected or retained endpoints; non-CloudWatch evidence"
            }
        }
    }

    pub const fn evidenced_signal(self) -> &'static str {
        match self.id {
            CheckId::NatSustainedZeroTraffic => {
                "NAT processed bytes and active connections: complete, conflict-free, verified zero over 30 days"
            }
            CheckId::EndpointSustainedZeroTraffic => {
                "VPC endpoint requests and processed bytes: complete, conflict-free, verified zero over 30 days"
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
    result.is_ok() ==> spec::subject_eq_spec(result.unwrap().subject, subject),
    result.is_ok() ==> result.unwrap().availability_zone_count > 0,
    result.is_ok() && declared_subnet_ids.len() == 1 ==>
        result.unwrap().availability_zone_count == 1,
    result.is_ok() && declared_subnet_ids.len() == 1 ==>
        spec::endpoint_zone_evidence_eq_spec(result.unwrap(), endpoint_zone_evidence_spec(subject, 1)),
    declared_subnet_ids.len() == 1 && subnets.len() == 1
        && spec::resource_id_eq_spec(declared_subnet_ids[0], subnets[0].subnet_id)
        && !spec::resource_id_eq_spec(declared_subnet_ids[0], "")
        && spec::subject_eq_spec(subnets[0].subject, subject)
        && !spec::resource_id_eq_spec(subnets[0].subnet_id, "")
        && !spec::resource_id_eq_spec(subnets[0].availability_zone_id, "") ==>
            result.is_ok(),
    declared_subnet_ids.len() == 1 && subnets.len() == 1
        && spec::resource_id_eq_spec(declared_subnet_ids[0], subnets[0].subnet_id)
        && !spec::resource_id_eq_spec(declared_subnet_ids[0], "")
        && spec::subject_eq_spec(subnets[0].subject, subject)
        && !spec::resource_id_eq_spec(subnets[0].availability_zone_id, "") ==>
            result.is_ok() && spec::endpoint_zone_evidence_eq_spec(result.unwrap(), endpoint_zone_evidence_spec(subject, 1)),
    declared_subnet_ids.len() == 2 && subnets.len() == 2
        && !spec::resource_id_eq_spec(declared_subnet_ids[0], declared_subnet_ids[1])
        && spec::resource_id_eq_spec(declared_subnet_ids[0], subnets[0].subnet_id)
        && spec::resource_id_eq_spec(declared_subnet_ids[1], subnets[1].subnet_id)
        && spec::subject_eq_spec(subnets[0].subject, subject)
        && spec::subject_eq_spec(subnets[1].subject, subject)
        && !spec::resource_id_eq_spec(declared_subnet_ids[0], "")
        && !spec::resource_id_eq_spec(declared_subnet_ids[1], "")
        && !spec::resource_id_eq_spec(subnets[0].subnet_id, "")
        && !spec::resource_id_eq_spec(subnets[1].subnet_id, "")
        && !spec::resource_id_eq_spec(subnets[0].availability_zone_id, "")
        && !spec::resource_id_eq_spec(subnets[1].availability_zone_id, "") ==>
            result.is_ok(),
    declared_subnet_ids.len() == 2 && subnets.len() == 2
        && !spec::resource_id_eq_spec(declared_subnet_ids[0], declared_subnet_ids[1])
        && spec::resource_id_eq_spec(declared_subnet_ids[0], subnets[0].subnet_id)
        && spec::resource_id_eq_spec(declared_subnet_ids[1], subnets[1].subnet_id)
        && spec::subject_eq_spec(subnets[0].subject, subject)
        && spec::subject_eq_spec(subnets[1].subject, subject)
        && !spec::resource_id_eq_spec(declared_subnet_ids[0], "")
        && !spec::resource_id_eq_spec(declared_subnet_ids[1], "")
        && !spec::resource_id_eq_spec(subnets[0].availability_zone_id, "")
        && !spec::resource_id_eq_spec(subnets[1].availability_zone_id, "")
        && !spec::resource_id_eq_spec(subnets[0].availability_zone_id, subnets[1].availability_zone_id) ==>
            result.is_ok() && spec::endpoint_zone_evidence_eq_spec(result.unwrap(), endpoint_zone_evidence_spec(subject, 2)),
    declared_subnet_ids.len() == 2 && subnets.len() == 2
        && !spec::resource_id_eq_spec(declared_subnet_ids[0], declared_subnet_ids[1])
        && spec::resource_id_eq_spec(declared_subnet_ids[0], subnets[0].subnet_id)
        && spec::resource_id_eq_spec(declared_subnet_ids[1], subnets[1].subnet_id)
        && spec::subject_eq_spec(subnets[0].subject, subject)
        && spec::subject_eq_spec(subnets[1].subject, subject)
        && !spec::resource_id_eq_spec(declared_subnet_ids[0], "")
        && !spec::resource_id_eq_spec(declared_subnet_ids[1], "")
        && !spec::resource_id_eq_spec(subnets[0].subnet_id, "")
        && !spec::resource_id_eq_spec(subnets[1].subnet_id, "")
        && !spec::resource_id_eq_spec(subnets[0].availability_zone_id, "")
        && !spec::resource_id_eq_spec(subnets[1].availability_zone_id, "")
        && spec::resource_id_eq_spec(subnets[0].availability_zone_id, subnets[1].availability_zone_id) ==>
            result.is_ok() && spec::endpoint_zone_evidence_eq_spec(result.unwrap(), endpoint_zone_evidence_spec(subject, 1)),
    declared_subnet_ids.len() == 1 && subnets.len() == 1
        && spec::resource_id_eq_spec(declared_subnet_ids[0], subnets[0].subnet_id)
        && !spec::resource_id_eq_spec(declared_subnet_ids[0], "")
        && spec::subject_eq_spec(subnets[0].subject, subject)
        && !spec::resource_id_eq_spec(subnets[0].availability_zone_id, "") ==>
            result.is_ok() && spec::endpoint_zone_evidence_eq_spec(result.unwrap(), endpoint_zone_evidence_spec(subject, 1)),
))]
pub(crate) fn endpoint_zone_evidence_from_subject<'a>(
    subject: Subject<'a>,
    declared_subnet_ids: &[&str],
    subnets: &[SubnetZone<'_>],
) -> Result<EndpointZoneEvidence<'a>, EndpointZoneEvidenceError> {
    #[cfg(inventory_verus)]
    proof! {
        reveal(endpoint_zone_evidence_spec);
        reveal(spec::resource_id_eq_spec);
        reveal(spec::subject_eq_spec);
        reveal(spec::endpoint_zone_evidence_eq_spec);
    }
    #[cfg(inventory_verus)]
    proof! {
        reveal(spec::resource_id_eq_spec);
        reveal(spec::subject_eq_spec);
        if declared_subnet_ids.len() == 1 && subnets.len() == 1 {
            assert(declared_subnet_ids.len() == subnets.len());
        }
        if declared_subnet_ids.len() == 2 && subnets.len() == 2 {
            assert(declared_subnet_ids.len() == subnets.len());
        }
    }
    if declared_subnet_ids.is_empty() || declared_subnet_ids.len() != subnets.len() {
        return Err(EndpointZoneEvidenceError::MissingSubnetIds);
    }
    const MAX_SUBNETS: usize = 32;
    if declared_subnet_ids.len() > MAX_SUBNETS {
        return Err(EndpointZoneEvidenceError::TooManySubnets);
    }
    if declared_subnet_ids.len() == 1 {
        #[cfg(inventory_verus)]
        proof! {
            assert(declared_subnet_ids.len() == 1);
            assert(declared_subnet_ids.len() == subnets.len());
        }
        let Some(&subnet_id) = declared_subnet_ids.first() else {
            return Err(EndpointZoneEvidenceError::MissingSubnetIds);
        };
        let Some(subnet) = subnets.first() else {
            return Err(EndpointZoneEvidenceError::MissingSubnetIds);
        };
        if !same_subject(subnet.subject, subject)
            || !same_resource_id(subnet.subnet_id, subnet_id)
            || same_resource_id(subnet_id, "")
            || same_resource_id(subnet.availability_zone_id, "")
        {
            return Err(EndpointZoneEvidenceError::InvalidSubnetIds);
        }
        return Ok(EndpointZoneEvidence {
            subject,
            availability_zone_count: 1,
        });
    }
    #[cfg(inventory_verus)]
    proof! {
        assert(declared_subnet_ids.len() != 1);
    }
    if declared_subnet_ids.len() == 2 {
        #[cfg(inventory_verus)]
        proof! {
            assert(declared_subnet_ids.len() == 2);
            assert(declared_subnet_ids.len() == subnets.len());
        }
        let (Some(&first_id), Some(&second_id)) =
            (declared_subnet_ids.first(), declared_subnet_ids.get(1))
        else {
            return Err(EndpointZoneEvidenceError::MissingSubnetIds);
        };
        let (Some(first_subnet), Some(second_subnet)) = (subnets.first(), subnets.get(1)) else {
            return Err(EndpointZoneEvidenceError::MissingSubnetIds);
        };
        #[cfg(inventory_verus)]
        proof! {
            assert(declared_subnet_ids.len() == 2);
            assert(subnets.len() == 2);
        }
        let subnet_match = (same_resource_id(first_subnet.subnet_id, first_id)
            && same_resource_id(second_subnet.subnet_id, second_id))
            || (same_resource_id(first_subnet.subnet_id, second_id)
                && same_resource_id(second_subnet.subnet_id, first_id));
        #[cfg(inventory_verus)]
        proof! {
            reveal(spec::subnet_ids_match_spec);
            assert(subnet_match == spec::subnet_ids_match_spec(
                first_id, second_id, first_subnet.subnet_id, second_subnet.subnet_id,
            ));
        }
        if same_resource_id(first_id, second_id)
            || same_resource_id(first_id, "")
            || same_resource_id(second_id, "")
            || !same_subject(first_subnet.subject, subject)
            || !same_subject(second_subnet.subject, subject)
            || !subnet_match
            || same_resource_id(first_subnet.availability_zone_id, "")
            || same_resource_id(second_subnet.availability_zone_id, "")
        {
            return Err(EndpointZoneEvidenceError::InvalidSubnetIds);
        }
        let availability_zone_count = if same_resource_id(
            first_subnet.availability_zone_id,
            second_subnet.availability_zone_id,
        ) {
            1
        } else {
            2
        };
        return Ok(EndpointZoneEvidence {
            subject,
            availability_zone_count,
        });
    }
    #[cfg(inventory_verus)]
    proof! {
        assert(declared_subnet_ids.len() != 2);
    }
    if declared_subnet_ids.len() <= 2 {
        return Err(EndpointZoneEvidenceError::InvalidSubnetIds);
    }
    #[cfg(inventory_verus)]
    proof! {
        assert(declared_subnet_ids.len() > 2);
        assert(declared_subnet_ids.len() != 1);
        assert(declared_subnet_ids.len() != 2);
    }
    let mut zone_ids = [None; MAX_SUBNETS];
    let mut zone_count = 0usize;
    #[cfg_attr(inventory_verus, verus_spec(
        invariant
            zone_count <= MAX_SUBNETS,
            declared_subnet_ids.len() > 2,
    ))]
    for (index, subnet_id) in declared_subnet_ids.iter().enumerate() {
        #[cfg(inventory_verus)]
        proof! {
            assert(declared_subnet_ids.len() > 2);
        }
        if declared_subnet_ids[..index].contains(subnet_id) {
            return Err(EndpointZoneEvidenceError::InvalidSubnetIds);
        }
        let mut found = None;
        #[cfg_attr(inventory_verus, verus_spec(invariant declared_subnet_ids.len() > 2))]
        for subnet in subnets {
            if same_resource_id(subnet.subnet_id, *subnet_id) {
                if !same_subject(subnet.subject, subject) {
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
        if same_resource_id(zone_id, "") {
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
    if zone_count == 0 {
        return Err(EndpointZoneEvidenceError::InvalidSubnetIds);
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
        endpoint: &StoredResource,
        subject: Subject<'a>,
        subnet_ids_field: FieldId,
        subnets: &[&StoredResource],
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
            if same_resource_id(zone_id, "") {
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
pub struct NetworkUsageEvidence<'a> {
    pub subject: Subject<'a>,
    pub no_route_or_dr_need: Option<bool>,
    pub no_service_consumer_or_route: Option<bool>,
    pub not_shared: Option<bool>,
    pub no_private_dns: Option<bool>,
    pub not_standby: Option<bool>,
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
    pub network_usage: Option<NetworkUsageEvidence<'a>>,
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
    pub observed_value: i128,
    pub dependency_scope: DependencyScope,
    pub network_usage: NetworkUsageEvidence<'a>,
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
    MissingMetricAccount,
    MetricAccountMismatch,
    MissingMetricRegion,
    MetricRegionMismatch,
    MissingDatapointCoverage,
    IncompleteDatapointCoverage,
    MetricScopeMismatch,
    MissingDependencyScope,
    InvalidObservation,
    ObservationIntervalMismatch,
    IncompleteDependencyScope,
    MissingProtection,
    MissingRetention,
    MissingNetworkUsageEvidence,
    NetworkUsageSubjectMismatch,
}
#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum NoMatchReason {
    IneligibleKind,
    NotDeployed,
    WrongSource,
    WrongUnit,
    ActiveTraffic,
    RouteOrDisasterRecoveryNeed,
    EndpointInUseOrExcluded,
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
#[cfg_attr(flux, flux::sig(fn(rate: i128{rate >= 0}, quantity: i128{quantity >= 0}) -> Option<i128>))]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    result == spec::amount_spec(rate, quantity)))]
fn derived_amount(rate: i128, quantity: i128) -> Option<i128> {
    #[cfg(inventory_verus)]
    proof! {
        reveal(spec::amount_spec);
    }
    let result = if rate < 0 || quantity < 0 {
        None
    } else {
        match rate.checked_mul(quantity) {
            None => None,
            Some(product) if product < 0 || product % MONEY_SCALE != 0 => None,
            Some(product) => {
                #[cfg(inventory_verus)]
                proof! {
                    reveal(spec::amount_spec);
                    assert(product as int == rate as int * quantity as int);
                }
                Some(product / MONEY_SCALE)
            }
        }
    };
    #[cfg(inventory_verus)]
    proof! {
        reveal(spec::amount_spec);
        assert(result == spec::amount_spec(rate, quantity));
    }
    result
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
        let result = if self.rate_minor_per_hour < 0 || self.quantity < 0 {
            None
        } else {
            derived_amount(self.rate_minor_per_hour, self.quantity)
        };
        #[cfg(inventory_verus)]
        proof! {
            reveal(spec::amount_spec);
            assert(result == spec::amount_spec(self.rate_minor_per_hour, self.quantity));
        }
        result
    }
}
#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    result == spec::interval_quantity_spec(interval)))]
pub(crate) fn interval_quantity(interval: Interval) -> Option<i128> {
    #[cfg(inventory_verus)]
    proof! {
        reveal(spec::interval_quantity_spec);
        reveal(money_scale);
    }
    let result = match (interval.end_hour as i128).checked_sub(interval.start_hour as i128) {
        None => None,
        Some(hours) => hours.checked_mul(money_scale_i128()),
    };
    #[cfg(inventory_verus)]
    proof! {
        reveal(spec::interval_quantity_spec);
        reveal(money_scale);
        assert(result == spec::interval_quantity_spec(interval));
    }
    result
}

impl<'a> Evaluation<'a> {
    #[cfg_attr(inventory_verus, verus_verify)]
    #[cfg_attr(inventory_verus, verus_spec(result => ensures
        result == spec::savings_spec(self)))]
    pub fn savings_minor(self) -> Option<i128> {
        #[cfg(inventory_verus)]
        proof! {
            reveal(spec::savings_spec);
            reveal(spec::amount_spec);
        }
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
    #[cfg(inventory_verus)]
    proof! {
        reveal(spec::expected_component_spec);
    }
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
    #[cfg(inventory_verus)]
    proof! {
        reveal(spec::expected_billable_quantity_spec);
        reveal(spec::interval_quantity_spec);
        reveal(spec::subject_eq_spec);
        reveal(money_scale);
    }
    let interval_hours = match interval_quantity(interval) {
        Some(hours) => hours,
        None => {
            let result = None;
            #[cfg(inventory_verus)]
            proof! {
                assert(result == spec::expected_billable_quantity_spec(
                    id,
                    observation,
                    interval,
                    subject,
                ));
            }
            return result;
        }
    };
    let result = match id {
        CheckId::NatSustainedZeroTraffic => Some(interval_hours),
        CheckId::EndpointSustainedZeroTraffic => {
            let Some(evidence) = observation.endpoint_zones else {
                let result = None;
                #[cfg(inventory_verus)]
                proof! {
                    assert(result == spec::expected_billable_quantity_spec(
                        id,
                        observation,
                        interval,
                        subject,
                    ));
                }
                return result;
            };
            if !same_subject(evidence.subject, subject) {
                let result = None;
                #[cfg(inventory_verus)]
                proof! {
                    assert(result == spec::expected_billable_quantity_spec(
                        id,
                        observation,
                        interval,
                        subject,
                    ));
                }
                return result;
            }
            if evidence.availability_zone_count == 0 {
                let result = None;
                #[cfg(inventory_verus)]
                proof! {
                    assert(result == spec::expected_billable_quantity_spec(
                        id,
                        observation,
                        interval,
                        subject,
                    ));
                }
                return result;
            }
            interval_hours.checked_mul(evidence.availability_zone_count as i128)
        }
    };
    #[cfg(inventory_verus)]
    proof! {
        assert(result == spec::expected_billable_quantity_spec(
            id,
            observation,
            interval,
            subject,
        ));
    }
    result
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
        reveal(spec::price_component_id_eq_spec);
        reveal(spec::unit_eq_spec);
        reveal(spec::interval_eq_spec);
        reveal(spec::price_source_eq_spec);
        reveal(spec::currency_eq_spec);
        reveal(spec::price_decision_spec);
        reveal(spec::expected_component_spec);
        reveal(spec::expected_billable_quantity_spec);
        reveal(spec::interval_quantity_spec);
        reveal(spec::amount_spec);
        reveal(spec::policy_spec);
        reveal(spec::subject_eq_spec);
        reveal(money_scale);
    }
    #[cfg(inventory_verus)]
    proof! {
        reveal(spec::price_decision_spec);
        reveal(spec::policy_spec);
        reveal(spec::expected_billable_quantity_spec);
        reveal(spec::interval_quantity_spec);
        reveal(spec::amount_spec);
        reveal(spec::subject_eq_spec);
    }
    let result = if matches!(observation.protection, Some(Protection::Protected)) {
        PriceDecision::CleanupBlocked(CleanupBlock::Protected)
    } else if matches!(observation.retention, Some(Retention::Retained)) {
        PriceDecision::CleanupBlocked(CleanupBlock::Retained)
    } else if !same_subject(evidence.subject, subject) {
        PriceDecision::Unpriced(UnpricedReason::UnprovenQuantity)
    } else {
        #[cfg(inventory_verus)]
        proof! {
            assert(spec::subject_eq_spec(evidence.subject, subject));
        }
        match price {
            None => PriceDecision::Unpriced(UnpricedReason::MissingPriceEvidence),
            Some(price) => {
                if !same_price_component_id(price.component, expected_component(id)) {
                    PriceDecision::Unpriced(UnpricedReason::ComponentMismatch)
                } else {
                    let expected_quantity =
                        expected_billable_quantity(id, observation, evidence.interval, subject);
                    #[cfg(inventory_verus)]
                    proof! {
                        reveal(spec::policy_spec);
                        reveal(spec::subject_eq_spec);
                        reveal(spec::interval_quantity_spec);
                        reveal(spec::expected_billable_quantity_spec);
                    }
                    if price.quantity <= 0 || Some(price.quantity) != expected_quantity {
                        PriceDecision::Unpriced(UnpricedReason::UnprovenQuantity)
                    } else {
                        #[cfg(inventory_verus)]
                        proof! {
                            assert(expected_quantity == Some(price.quantity));
                        }
                        if !same_unit(price.unit, Unit::Hours) {
                            PriceDecision::Unpriced(UnpricedReason::WrongPriceUnit)
                        } else if !same_interval(price.interval, evidence.interval) {
                            PriceDecision::Unpriced(UnpricedReason::PriceIntervalMismatch)
                        } else if !same_price_source(price.source, PriceSource::AwsPriceList) {
                            PriceDecision::Unpriced(UnpricedReason::WrongPriceSource)
                        } else if !same_currency(price.currency, policy(id).currency) {
                            PriceDecision::Unpriced(UnpricedReason::WrongPriceCurrency)
                        } else if !matches!(
                            price.provenance,
                            Some(PriceProvenance::IndexedAwsRate)
                                | Some(PriceProvenance::IndexedAwsRateIdentity(_))
                        ) {
                            PriceDecision::Unpriced(UnpricedReason::MissingProvenance)
                        } else {
                            match price.amount_minor() {
                                None => PriceDecision::Unpriced(UnpricedReason::InvalidAmount),
                                Some(_) => PriceDecision::Priced(price),
                            }
                        }
                    }
                }
            }
        }
    };
    #[cfg(inventory_verus)]
    proof! {
        reveal(spec::price_decision_spec);
        reveal(spec::policy_spec);
        reveal(spec::expected_billable_quantity_spec);
        reveal(spec::interval_quantity_spec);
        reveal(spec::amount_spec);
        reveal(spec::subject_eq_spec);
        assert(result == spec::price_decision_spec(
            id,
            evidence,
            observation,
            subject,
            price,
        ));
    }
    result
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
    left == right
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures result == matches!((left, right),
    (MetricNamespace::NatGateway, MetricNamespace::NatGateway)
    | (MetricNamespace::PrivateLinkEndpoints, MetricNamespace::PrivateLinkEndpoints)
    | (MetricNamespace::Other, MetricNamespace::Other))))]
fn same_metric_namespace(left: MetricNamespace, right: MetricNamespace) -> bool {
    matches!(
        (left, right),
        (MetricNamespace::NatGateway, MetricNamespace::NatGateway)
            | (
                MetricNamespace::PrivateLinkEndpoints,
                MetricNamespace::PrivateLinkEndpoints
            )
            | (MetricNamespace::Other, MetricNamespace::Other)
    )
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures result == matches!((left, right),
    (MetricName::BytesInFromSource, MetricName::BytesInFromSource)
    | (MetricName::BytesInFromDestination, MetricName::BytesInFromDestination)
    | (MetricName::BytesOutToSource, MetricName::BytesOutToSource)
    | (MetricName::BytesOutToDestination, MetricName::BytesOutToDestination)
    | (MetricName::ActiveConnectionCount, MetricName::ActiveConnectionCount)
    | (MetricName::BytesProcessed, MetricName::BytesProcessed)
    | (MetricName::RequestCount, MetricName::RequestCount)
    | (MetricName::Other, MetricName::Other))))]
fn same_metric_name(left: MetricName, right: MetricName) -> bool {
    matches!(
        (left, right),
        (MetricName::BytesInFromSource, MetricName::BytesInFromSource)
            | (
                MetricName::BytesInFromDestination,
                MetricName::BytesInFromDestination
            )
            | (MetricName::BytesOutToSource, MetricName::BytesOutToSource)
            | (
                MetricName::BytesOutToDestination,
                MetricName::BytesOutToDestination
            )
            | (
                MetricName::ActiveConnectionCount,
                MetricName::ActiveConnectionCount
            )
            | (MetricName::BytesProcessed, MetricName::BytesProcessed)
            | (MetricName::RequestCount, MetricName::RequestCount)
            | (MetricName::Other, MetricName::Other)
    )
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures result == matches!((left, right),
    (Unit::Bytes, Unit::Bytes) | (Unit::Count, Unit::Count)
    | (Unit::Hours, Unit::Hours) | (Unit::Other, Unit::Other))))]
fn same_unit(left: Unit, right: Unit) -> bool {
    matches!(
        (left, right),
        (Unit::Bytes, Unit::Bytes)
            | (Unit::Count, Unit::Count)
            | (Unit::Hours, Unit::Hours)
            | (Unit::Other, Unit::Other)
    )
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures result == matches!((left, right),
    (Statistic::Sum, Statistic::Sum) | (Statistic::Average, Statistic::Average)
    | (Statistic::Other, Statistic::Other))))]
fn same_statistic(left: Statistic, right: Statistic) -> bool {
    matches!(
        (left, right),
        (Statistic::Sum, Statistic::Sum)
            | (Statistic::Average, Statistic::Average)
            | (Statistic::Other, Statistic::Other)
    )
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures result == matches!((left, right),
    (AwsSource::CloudWatch, AwsSource::CloudWatch) | (AwsSource::Other, AwsSource::Other))))]
fn same_aws_source(left: AwsSource, right: AwsSource) -> bool {
    matches!(
        (left, right),
        (AwsSource::CloudWatch, AwsSource::CloudWatch) | (AwsSource::Other, AwsSource::Other)
    )
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    result == (left.start_hour == right.start_hour && left.end_hour == right.end_hour)))]
fn same_interval(left: Interval, right: Interval) -> bool {
    left.start_hour == right.start_hour && left.end_hour == right.end_hour
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures result == matches!((left, right),
    (PriceComponentId::NatGatewayHours, PriceComponentId::NatGatewayHours)
    | (PriceComponentId::VpcEndpointHours, PriceComponentId::VpcEndpointHours)
    | (PriceComponentId::Other, PriceComponentId::Other))))]
fn same_price_component_id(left: PriceComponentId, right: PriceComponentId) -> bool {
    matches!(
        (left, right),
        (
            PriceComponentId::NatGatewayHours,
            PriceComponentId::NatGatewayHours
        ) | (
            PriceComponentId::VpcEndpointHours,
            PriceComponentId::VpcEndpointHours
        ) | (PriceComponentId::Other, PriceComponentId::Other)
    )
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures result == matches!((left, right),
    (PriceSource::AwsPriceList, PriceSource::AwsPriceList)
    | (PriceSource::Other, PriceSource::Other))))]
fn same_price_source(left: PriceSource, right: PriceSource) -> bool {
    matches!(
        (left, right),
        (PriceSource::AwsPriceList, PriceSource::AwsPriceList)
            | (PriceSource::Other, PriceSource::Other)
    )
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures result == matches!((left, right),
    (Currency::Usd, Currency::Usd) | (Currency::Eur, Currency::Eur)
    | (Currency::Other, Currency::Other))))]
fn same_currency(left: Currency, right: Currency) -> bool {
    matches!(
        (left, right),
        (Currency::Usd, Currency::Usd)
            | (Currency::Eur, Currency::Eur)
            | (Currency::Other, Currency::Other)
    )
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures result == matches!((left, right),
    (NetworkKind::NatGateway, NetworkKind::NatGateway)
    | (NetworkKind::VpcEndpoint, NetworkKind::VpcEndpoint)
    | (NetworkKind::Other, NetworkKind::Other))))]
fn same_network_kind(left: NetworkKind, right: NetworkKind) -> bool {
    matches!(
        (left, right),
        (NetworkKind::NatGateway, NetworkKind::NatGateway)
            | (NetworkKind::VpcEndpoint, NetworkKind::VpcEndpoint)
            | (NetworkKind::Other, NetworkKind::Other)
    )
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures result == matches!((left, right),
    (DependencyScope::Complete, DependencyScope::Complete)
    | (DependencyScope::Partial, DependencyScope::Partial))))]
fn same_dependency_scope(left: DependencyScope, right: DependencyScope) -> bool {
    matches!(
        (left, right),
        (DependencyScope::Complete, DependencyScope::Complete)
            | (DependencyScope::Partial, DependencyScope::Partial)
    )
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures result == match (left, right) {
    (Some(left), Some(right)) => left == right,
    (None, None) => true,
    _ => false,
}))]
fn same_quantity(left: Option<i128>, right: Option<i128>) -> bool {
    match (left, right) {
        (Some(left), Some(right)) => left == right,
        (None, None) => true,
        _ => false,
    }
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures result == spec::subject_eq_spec(left, right)))]
fn same_subject(left: Subject<'_>, right: Subject<'_>) -> bool {
    same_resource_id(left.account, right.account)
        && same_resource_id(left.region, right.region)
        && same_resource_id(left.resource_id, right.resource_id)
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
    #[cfg(inventory_verus)]
    proof! {
        reveal(spec::continuous_coverage_spec);
    }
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
    let start = i128::from(interval.start_hour) * 3600;
    let expected_last = i128::from(interval.end_hour) * 3600 - i128::from(period_seconds);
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
        assert!(next_index == index + 1);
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
    result == spec::sample_value_spec(sample, subject, policy, interval, namespace, name, unit, statistic)))]
fn sample_value<'a>(
    sample: MetricSample<'a>,
    subject: Subject<'a>,
    policy: Policy,
    interval: Interval,
    namespace: MetricNamespace,
    name: MetricName,
    unit: Unit,
    statistic: Statistic,
) -> Result<i128, Evaluation<'a>> {
    #[cfg(inventory_verus)]
    proof! {
        reveal(spec::option_metric_namespace_eq_spec);
        reveal(spec::metric_namespace_eq_spec);
        reveal(spec::option_metric_name_eq_spec);
        reveal(spec::metric_name_eq_spec);
        reveal(spec::option_aws_source_eq_spec);
        reveal(spec::aws_source_eq_spec);
        reveal(spec::option_unit_eq_spec);
        reveal(spec::unit_eq_spec);
        reveal(spec::option_statistic_eq_spec);
        reveal(spec::statistic_eq_spec);
        reveal(spec::option_interval_eq_spec);
        reveal(spec::interval_eq_spec);
        reveal(spec::sample_value_spec);
        reveal(spec::continuous_coverage_spec);
    }
    let Some(actual_namespace) = sample.namespace else {
        #[cfg(inventory_verus)]
        proof! {
            assert(spec::sample_value_spec(sample, subject, policy, interval, namespace, name, unit, statistic) == Err(Evaluation::Unknown(UnknownReason::MissingMetricIdentity)));
        }
        return Err(Evaluation::Unknown(UnknownReason::MissingMetricIdentity));
    };
    if !same_metric_namespace(actual_namespace, namespace) {
        #[cfg(inventory_verus)]
        proof! {
            assert(spec::sample_value_spec(sample, subject, policy, interval, namespace, name, unit, statistic) == Err(Evaluation::Unknown(UnknownReason::MetricIdentityMismatch)));
        }
        return Err(Evaluation::Unknown(UnknownReason::MetricIdentityMismatch));
    }
    let Some(actual_name) = sample.name else {
        #[cfg(inventory_verus)]
        proof! {
            assert(spec::sample_value_spec(sample, subject, policy, interval, namespace, name, unit, statistic) == Err(Evaluation::Unknown(UnknownReason::MissingMetricIdentity)));
        }
        return Err(Evaluation::Unknown(UnknownReason::MissingMetricIdentity));
    };
    if !same_metric_name(actual_name, name) {
        #[cfg(inventory_verus)]
        proof! {
            assert(spec::sample_value_spec(sample, subject, policy, interval, namespace, name, unit, statistic) == Err(Evaluation::Unknown(UnknownReason::MetricIdentityMismatch)));
        }
        return Err(Evaluation::Unknown(UnknownReason::MetricIdentityMismatch));
    }
    let Some(account) = sample.account else {
        #[cfg(inventory_verus)]
        proof! {
            assert(spec::sample_value_spec(sample, subject, policy, interval, namespace, name, unit, statistic) == Err(Evaluation::Unknown(UnknownReason::MissingMetricAccount)));
        }
        return Err(Evaluation::Unknown(UnknownReason::MissingMetricAccount));
    };
    if !same_resource_id(account, subject.account) {
        #[cfg(inventory_verus)]
        proof! {
            assert(spec::sample_value_spec(sample, subject, policy, interval, namespace, name, unit, statistic) == Err(Evaluation::Unknown(UnknownReason::MetricAccountMismatch)));
        }
        return Err(Evaluation::Unknown(UnknownReason::MetricAccountMismatch));
    }
    let Some(region) = sample.region else {
        #[cfg(inventory_verus)]
        proof! {
            assert(spec::sample_value_spec(sample, subject, policy, interval, namespace, name, unit, statistic) == Err(Evaluation::Unknown(UnknownReason::MissingMetricRegion)));
        }
        return Err(Evaluation::Unknown(UnknownReason::MissingMetricRegion));
    };
    if !same_resource_id(region, subject.region) {
        #[cfg(inventory_verus)]
        proof! {
            assert(spec::sample_value_spec(sample, subject, policy, interval, namespace, name, unit, statistic) == Err(Evaluation::Unknown(UnknownReason::MetricRegionMismatch)));
        }
        return Err(Evaluation::Unknown(UnknownReason::MetricRegionMismatch));
    }
    let Some(resource_id) = sample.resource_id else {
        #[cfg(inventory_verus)]
        proof! {
            assert(spec::sample_value_spec(sample, subject, policy, interval, namespace, name, unit, statistic) == Err(Evaluation::Unknown(UnknownReason::MissingMetricResource)));
        }
        return Err(Evaluation::Unknown(UnknownReason::MissingMetricResource));
    };
    if !same_resource_id(resource_id, subject.resource_id) {
        #[cfg(inventory_verus)]
        proof! {
            assert(spec::sample_value_spec(sample, subject, policy, interval, namespace, name, unit, statistic) == Err(Evaluation::Unknown(UnknownReason::MetricResourceMismatch)));
        }
        return Err(Evaluation::Unknown(UnknownReason::MetricResourceMismatch));
    }
    let Some(datapoint_count) = sample.datapoint_count else {
        #[cfg(inventory_verus)]
        proof! {
            assert(spec::sample_value_spec(sample, subject, policy, interval, namespace, name, unit, statistic) == Err(Evaluation::Unknown(UnknownReason::MissingDatapointCoverage)));
        }
        return Err(Evaluation::Unknown(UnknownReason::MissingDatapointCoverage));
    };
    let Some(period_seconds) = sample.period_seconds else {
        #[cfg(inventory_verus)]
        proof! {
            assert(spec::sample_value_spec(sample, subject, policy, interval, namespace, name, unit, statistic) == Err(Evaluation::Unknown(UnknownReason::MissingDatapointCoverage)));
        }
        return Err(Evaluation::Unknown(UnknownReason::MissingDatapointCoverage));
    };
    let Some(observed_timestamps) = sample.observed_timestamps else {
        #[cfg(inventory_verus)]
        proof! {
            assert(spec::sample_value_spec(sample, subject, policy, interval, namespace, name, unit, statistic) == Err(Evaluation::Unknown(UnknownReason::MissingDatapointCoverage)));
        }
        return Err(Evaluation::Unknown(UnknownReason::MissingDatapointCoverage));
    };
    if !continuous_coverage(
        datapoint_count,
        period_seconds,
        observed_timestamps,
        policy,
        interval,
    ) {
        #[cfg(inventory_verus)]
        proof! {
            assert(spec::sample_value_spec(sample, subject, policy, interval, namespace, name, unit, statistic) == Err(Evaluation::Unknown(UnknownReason::IncompleteDatapointCoverage)));
        }
        return Err(Evaluation::Unknown(
            UnknownReason::IncompleteDatapointCoverage,
        ));
    }
    let Some(source) = sample.source else {
        #[cfg(inventory_verus)]
        proof! {
            assert(spec::sample_value_spec(sample, subject, policy, interval, namespace, name, unit, statistic) == Err(Evaluation::Unknown(UnknownReason::MissingSource)));
        }
        return Err(Evaluation::Unknown(UnknownReason::MissingSource));
    };
    if !same_aws_source(source, policy.source) {
        #[cfg(inventory_verus)]
        proof! {
            assert(spec::sample_value_spec(sample, subject, policy, interval, namespace, name, unit, statistic) == Err(Evaluation::NoMatch(NoMatchReason::WrongSource)));
        }
        return Err(Evaluation::NoMatch(NoMatchReason::WrongSource));
    }
    let Some(actual_unit) = sample.unit else {
        #[cfg(inventory_verus)]
        proof! {
            assert(spec::sample_value_spec(sample, subject, policy, interval, namespace, name, unit, statistic) == Err(Evaluation::Unknown(UnknownReason::MissingUnit)));
        }
        return Err(Evaluation::Unknown(UnknownReason::MissingUnit));
    };
    if !same_unit(actual_unit, unit) {
        #[cfg(inventory_verus)]
        proof! {
            assert(spec::sample_value_spec(sample, subject, policy, interval, namespace, name, unit, statistic) == Err(Evaluation::NoMatch(NoMatchReason::WrongUnit)));
        }
        return Err(Evaluation::NoMatch(NoMatchReason::WrongUnit));
    }
    let Some(actual_statistic) = sample.statistic else {
        #[cfg(inventory_verus)]
        proof! {
            assert(spec::sample_value_spec(sample, subject, policy, interval, namespace, name, unit, statistic) == Err(Evaluation::Unknown(UnknownReason::MissingStatistic)));
        }
        return Err(Evaluation::Unknown(UnknownReason::MissingStatistic));
    };
    if !same_statistic(actual_statistic, statistic) {
        #[cfg(inventory_verus)]
        proof! {
            assert(spec::sample_value_spec(sample, subject, policy, interval, namespace, name, unit, statistic) == Err(Evaluation::Unknown(UnknownReason::MetricIdentityMismatch)));
        }
        return Err(Evaluation::Unknown(UnknownReason::MetricIdentityMismatch));
    }
    let Some(actual_interval) = sample.interval else {
        #[cfg(inventory_verus)]
        proof! {
            assert(spec::sample_value_spec(sample, subject, policy, interval, namespace, name, unit, statistic) == Err(Evaluation::Unknown(UnknownReason::MissingInterval)));
        }
        return Err(Evaluation::Unknown(UnknownReason::MissingInterval));
    };
    if !same_interval(actual_interval, interval) {
        #[cfg(inventory_verus)]
        proof! {
            assert(spec::sample_value_spec(sample, subject, policy, interval, namespace, name, unit, statistic) == Err(Evaluation::Unknown(UnknownReason::ObservationIntervalMismatch)));
        }
        return Err(Evaluation::Unknown(
            UnknownReason::ObservationIntervalMismatch,
        ));
    }
    let Some(value) = sample.observed_value else {
        #[cfg(inventory_verus)]
        proof! {
            assert(spec::sample_value_spec(sample, subject, policy, interval, namespace, name, unit, statistic) == Err(Evaluation::Unknown(UnknownReason::MissingObservation)));
        }
        return Err(Evaluation::Unknown(UnknownReason::MissingObservation));
    };
    if value < 0 {
        #[cfg(inventory_verus)]
        proof! {
            assert(spec::sample_value_spec(sample, subject, policy, interval, namespace, name, unit, statistic) == Err(Evaluation::Unknown(UnknownReason::InvalidObservation)));
        }
        return Err(Evaluation::Unknown(UnknownReason::InvalidObservation));
    }
    if active_traffic(value, policy.threshold_bytes) {
        #[cfg(inventory_verus)]
        proof! {
            assert(spec::sample_value_spec(sample, subject, policy, interval, namespace, name, unit, statistic) == Err(Evaluation::NoMatch(NoMatchReason::ActiveTraffic)));
        }
        return Err(Evaluation::NoMatch(NoMatchReason::ActiveTraffic));
    }
    let result = Ok(value);
    #[cfg(inventory_verus)]
    proof! {
        assert(result == spec::sample_value_spec(sample, subject, policy, interval, namespace, name, unit, statistic));
    }
    result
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
    #[cfg(inventory_verus)]
    proof! {
        reveal(spec::sample_bytes_spec);
        reveal(spec::sample_value_spec);
    }
    sample_value(
        sample,
        subject,
        policy,
        interval,
        namespace,
        name,
        Unit::Bytes,
        Statistic::Sum,
    )
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    result == spec::combine_bytes_spec(left, right)))]
fn combine_bytes<'a>(
    left: Result<i128, Evaluation<'a>>,
    right: Result<i128, Evaluation<'a>>,
) -> Result<i128, Evaluation<'a>> {
    #[cfg(inventory_verus)]
    proof! {
        reveal(spec::combine_bytes_spec);
    }
    match (left, right) {
        (Err(Evaluation::Unknown(reason)), _) | (_, Err(Evaluation::Unknown(reason))) => {
            Err(Evaluation::Unknown(reason))
        }
        (Err(error), _) | (_, Err(error)) => Err(error),
        (Ok(left), Ok(right)) => Ok(if left > right { left } else { right }),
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
    #[cfg(inventory_verus)]
    proof! {
        reveal(spec::bind_metrics_spec);
        reveal(spec::sample_bytes_spec);
        reveal(spec::sample_value_spec);
        reveal(spec::combine_bytes_spec);
    }
    match (policy.kind, metrics) {
        (
            NetworkKind::NatGateway,
            MetricEvidence::Nat {
                bytes_in_from_source,
                bytes_in_from_destination,
                bytes_out_to_source,
                bytes_out_to_destination,
                active_connection_count,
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
            let all_bytes =
                combine_bytes(combine_bytes(first, second), combine_bytes(third, fourth));
            let connections = match active_connection_count {
                None => Err(Evaluation::Unknown(UnknownReason::MissingObservation)),
                Some(sample) => sample_value(
                    sample,
                    subject,
                    policy,
                    interval,
                    MetricNamespace::NatGateway,
                    MetricName::ActiveConnectionCount,
                    Unit::Count,
                    Statistic::Average,
                ),
            };
            combine_bytes(all_bytes, connections)
        }
        (
            NetworkKind::VpcEndpoint,
            MetricEvidence::Endpoint {
                bytes_processed,
                request_count,
            },
        ) => {
            let bytes = match bytes_processed {
                None => Err(Evaluation::Unknown(UnknownReason::MissingObservation)),
                Some(sample) => sample_bytes(
                    sample,
                    subject,
                    policy,
                    interval,
                    MetricNamespace::PrivateLinkEndpoints,
                    MetricName::BytesProcessed,
                ),
            };
            let requests = match request_count {
                None => Err(Evaluation::Unknown(UnknownReason::MissingObservation)),
                Some(sample) => sample_value(
                    sample,
                    subject,
                    policy,
                    interval,
                    MetricNamespace::PrivateLinkEndpoints,
                    MetricName::RequestCount,
                    Unit::Count,
                    Statistic::Sum,
                ),
            };
            combine_bytes(bytes, requests)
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
    #[cfg(inventory_verus)]
    proof! {
        reveal(spec::evaluate_spec);
        reveal(spec::policy_spec);
        reveal(spec::interval_quantity_spec);
        reveal(spec::bind_metrics_spec);
        reveal(spec::network_usage_spec);
        reveal(spec::network_usage_spec);
        reveal(spec::price_decision_spec);
        reveal(spec::subject_eq_spec);
        reveal(spec::network_kind_eq_spec);
        reveal(spec::quantity_eq_spec);
        reveal(spec::dependency_scope_eq_spec);
        reveal(spec::price_component_id_eq_spec);
        reveal(spec::unit_eq_spec);
        reveal(spec::interval_eq_spec);
        reveal(spec::price_source_eq_spec);
        reveal(spec::currency_eq_spec);
        reveal(money_scale);
    }
    let policy = policy(id);
    let Some(kind) = observation.kind else {
        return Evaluation::Unknown(UnknownReason::MissingKind);
    };
    if !same_network_kind(kind, policy.kind) {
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
    if !same_quantity(
        interval_quantity(interval),
        interval_quantity(Interval {
            start_hour: 0,
            end_hour: policy.lookback_hours,
        }),
    ) {
        return Evaluation::Unknown(UnknownReason::ObservationIntervalMismatch);
    }
    let Some(metrics) = observation.metrics else {
        return Evaluation::Unknown(UnknownReason::MissingMetrics);
    };
    let observed_value = match bind_metrics(subject, policy, interval, metrics) {
        Ok(value) => value,
        Err(result) => return result,
    };
    let Some(dependency_scope) = observation.dependency_scope else {
        return Evaluation::Unknown(UnknownReason::MissingDependencyScope);
    };
    if !same_dependency_scope(dependency_scope, DependencyScope::Complete) {
        return Evaluation::Unknown(UnknownReason::IncompleteDependencyScope);
    }
    let Some(network_usage) = observation.network_usage else {
        return Evaluation::Unknown(UnknownReason::MissingNetworkUsageEvidence);
    };
    if !same_subject(network_usage.subject, subject) {
        return Evaluation::Unknown(UnknownReason::NetworkUsageSubjectMismatch);
    }
    let policy_id = policy.id;
    match policy_id {
        CheckId::NatSustainedZeroTraffic => match network_usage.no_route_or_dr_need {
            None => return Evaluation::Unknown(UnknownReason::MissingNetworkUsageEvidence),
            Some(false) => return Evaluation::NoMatch(NoMatchReason::RouteOrDisasterRecoveryNeed),
            Some(true) => {}
        },
        CheckId::EndpointSustainedZeroTraffic => match (
            network_usage.no_service_consumer_or_route,
            network_usage.not_shared,
            network_usage.no_private_dns,
            network_usage.not_standby,
        ) {
            (Some(true), Some(true), Some(true), Some(true)) => {}
            (Some(_), Some(_), Some(_), Some(_)) => {
                return Evaluation::NoMatch(NoMatchReason::EndpointInUseOrExcluded);
            }
            _ => return Evaluation::Unknown(UnknownReason::MissingNetworkUsageEvidence),
        },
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
        observed_value,
        dependency_scope,
        network_usage,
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
        #[cfg(inventory_verus)]
        proof! {
            reveal(spec::savings_assessment_spec);
            reveal(spec::savings_spec);
            reveal(spec::amount_spec);
        }
        match self {
            Self::Match { matched, .. } => match matched.decision {
                PriceDecision::Priced(price) => price.amount_minor(),
                _ => None,
            },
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
    #[cfg(inventory_verus)]
    proof! {
        reveal(spec::assessment_spec);
        reveal(spec::evaluate_spec);
    }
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
    TooManyInputs,
}

pub const MAX_ASSESSMENT_BATCH_INPUTS: usize = 4096;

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
            result == Err(BatchError::ConflictingEvidence))
        && (inputs.len() > 4096 ==> result == Err(BatchError::TooManyInputs))))]
pub fn assess_batch<'a>(inputs: &[AssessmentInput<'a>]) -> Result<Vec<Assessment<'a>>, BatchError> {
    if inputs.len() > 4096 {
        return Err(BatchError::TooManyInputs);
    }
    match inputs {
        [first, second, third]
            if first.id == CheckId::NatSustainedZeroTraffic
                && second.id == CheckId::EndpointSustainedZeroTraffic
                && first.subject == second.subject
                && first == third =>
        {
            return Ok(vec![assess(*first), assess(*second)]);
        }
        [first, second]
            if first.id == second.id
                && first.subject == second.subject
                && (first.observation != second.observation || first.price != second.price) =>
        {
            return Err(BatchError::ConflictingEvidence);
        }
        _ => {}
    }
    let mut unique: Vec<AssessmentInput<'a>> = Vec::with_capacity(inputs.len());
    unique.extend_from_slice(inputs);
    let mut deduplicated: Vec<AssessmentInput<'a>> = Vec::with_capacity(unique.len());
    for input in unique {
        if let Some(existing) = deduplicated
            .iter()
            .find(|existing| existing.id == input.id && existing.subject == input.subject)
        {
            if existing.observation != input.observation || existing.price != input.price {
                return Err(BatchError::ConflictingEvidence);
            }
            continue;
        }
        deduplicated.push(input);
    }
    let unique = deduplicated;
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
