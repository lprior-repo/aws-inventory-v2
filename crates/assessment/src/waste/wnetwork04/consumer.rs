use super::decision::{
    CheckId, CoreDecision, CoreGuidance, CoreInput, CoreInterval, EvidenceState, NetworkKind,
    Policy, PriceState, Protection, ProtectionBlock, QuantityState, ScopeState, evaluate_core,
    guidance, policy, savings_amount,
};
#[cfg(not(inventory_verus))]
use crate::evidence::view::ScopeOutcomeEvidence;
#[cfg(not(inventory_verus))]
use crate::maps::vpc::{
    MAX_ROUTE_ROWS, RouteCollection, RouteFactStatus, RouteTableFields, VpcRoute,
};
#[cfg(not(inventory_verus))]
use inventory_core::inventory::{Observation, ResourceKey, ScopeOutcome};
#[cfg(not(inventory_verus))]
use inventory_core::record::{FieldId, ValueRef};

#[cfg(not(inventory_verus))]
#[path = "consumer/batch.rs"]
mod batch;
#[cfg(not(inventory_verus))]
#[path = "consumer/price.rs"]
mod price;
#[cfg(not(inventory_verus))]
#[path = "consumer/report.rs"]
mod report;
#[path = "consumer/signal.rs"]
#[cfg(not(inventory_verus))]
mod signal;
#[cfg(not(inventory_verus))]
pub use batch::evaluate;
#[cfg(not(inventory_verus))]
pub use report::{ReportProjectionError, evaluate_savings_batch};
#[cfg(not(inventory_verus))]
use signal::{core_signal, effective_signal, related_path_valid};

pub const MAX_BATCH_EVIDENCE: usize = 4096;

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct RelatedResources<'a> {
    pub firewall_id: Option<&'a str>,
    pub vpc_endpoint_id: Option<&'a str>,
    pub listener_id: Option<&'a str>,
    pub endpoint_group_id: Option<&'a str>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct Subject<'a> {
    pub account: &'a str,
    pub region: &'a str,
    pub resource_id: &'a str,
    pub kind: NetworkKind,
    pub related: RelatedResources<'a>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct Interval {
    pub start_ms: i64,
    pub end_ms: i64,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AttachmentState {
    Unattached,
    Attached,
    Unknown,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AcceleratorState {
    Unused,
    Active,
    Reserved,
    Unknown,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Signal {
    Firewall(AttachmentState),
    Accelerator(AcceleratorState),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ObservationRejection {
    MissingSource,
    InvalidSource,
    MissingScope,
    InvalidProvenance,
    InvalidInterval,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct AcceleratorTrafficEvidence {
    pub traffic_observed: bool,
    pub standby_or_burst_reserve: Option<bool>,
}

impl AcceleratorTrafficEvidence {
    pub(crate) const fn from_validated(
        traffic_observed: bool,
        standby_or_burst_reserve: Option<bool>,
    ) -> Self {
        Self {
            traffic_observed,
            standby_or_burst_reserve,
        }
    }

    #[must_use]
    pub const fn state(&self) -> AcceleratorState {
        if self.traffic_observed {
            AcceleratorState::Active
        } else {
            match self.standby_or_burst_reserve {
                None => AcceleratorState::Unknown,
                Some(true) => AcceleratorState::Reserved,
                Some(false) => AcceleratorState::Unused,
            }
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct BoundObservation<'a> {
    check_id: CheckId,
    kind: NetworkKind,
    account: &'a str,
    region: &'a str,
    resource_id: &'a str,
    related: RelatedResources<'a>,
    interval: Interval,
    source_mask: u8,
    scope: ScopeState,
    provenance: [u8; 32],
    provenance_valid: bool,
    observed_attachment: Option<AttachmentState>,
    accelerator_traffic: Option<AcceleratorTrafficEvidence>,
}

impl<'a> BoundObservation<'a> {
    #[cfg(not(inventory_verus))]
    #[must_use]
    pub fn matches_identity(&self, check_id: CheckId, subject: Subject<'a>) -> bool {
        self.check_id.eq(&check_id)
            && self.kind == subject.kind
            && self.account.eq(subject.account)
            && self.region.eq(subject.region)
            && self.resource_id.eq(subject.resource_id)
            && self.related.eq(&subject.related)
    }

    #[must_use]
    pub const fn interval(&self) -> Interval {
        self.interval
    }

    #[must_use]
    pub const fn source_mask(&self) -> u8 {
        self.source_mask
    }

    #[must_use]
    pub const fn is_provenance_valid(&self) -> bool {
        self.provenance_valid
    }

    #[must_use]
    pub const fn evidence_interval(&self) -> Interval {
        self.interval
    }

    #[must_use]
    pub const fn scope(&self) -> ScopeState {
        self.scope
    }

    #[must_use]
    pub const fn provenance(&self) -> [u8; 32] {
        self.provenance
    }

    fn matches_interval(&self, interval: Interval) -> bool {
        self.interval.start_ms == interval.start_ms && self.interval.end_ms == interval.end_ms
    }
}

impl BoundObservation<'_> {
    #[must_use]
    pub const fn observed_attachment(&self) -> Option<AttachmentState> {
        self.observed_attachment
    }

    #[must_use]
    pub const fn provenance_is_valid(&self) -> bool {
        self.provenance_valid
    }

    #[must_use]
    pub const fn accelerator_state(&self) -> AcceleratorState {
        match self.accelerator_traffic {
            Some(traffic) => traffic.state(),
            None => AcceleratorState::Unknown,
        }
    }
}

#[cfg(not(inventory_verus))]
#[derive(Clone, Copy)]
pub struct ObservationRecordFields {
    pub association_fields: Option<(FieldId, FieldId)>,
    pub accelerator_arn_field: Option<FieldId>,
    pub listener_arn_field: Option<FieldId>,
    pub route_table_fields: Option<RouteTableFields>,
}

#[cfg(not(inventory_verus))]
#[derive(Clone, Copy)]
struct ObservationRecordInput<'records, 'traffic, 'data> {
    records: &'records [Observation],
    fields: &'records ObservationRecordFields,
    accelerator_traffic: Option<&'traffic AcceleratorTraffic<'data>>,
}

#[cfg(not(inventory_verus))]
pub const TRAFFIC_DAYS: usize = 30;

#[cfg(not(inventory_verus))]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TrafficMetric {
    NewFlowCount,
    ActiveFlowCount,
    ProcessedBytesIn,
    ProcessedBytesOut,
}

#[cfg(not(inventory_verus))]
impl TrafficMetric {
    const fn index(self) -> u32 {
        match self {
            Self::NewFlowCount => 0,
            Self::ActiveFlowCount => 1,
            Self::ProcessedBytesIn => 2,
            Self::ProcessedBytesOut => 3,
        }
    }
}

#[cfg(not(inventory_verus))]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TrafficDimension {
    Accelerator,
    Listener,
    EndpointGroup,
}

#[cfg(not(inventory_verus))]
impl TrafficDimension {
    const fn index(self) -> u32 {
        match self {
            Self::Accelerator => 0,
            Self::Listener => 1,
            Self::EndpointGroup => 2,
        }
    }
}

#[cfg(not(inventory_verus))]
#[derive(Clone, Copy)]
pub struct TrafficSeries {
    pub metric: TrafficMetric,
    pub dimension: TrafficDimension,
    pub daily_sums: [Option<u64>; TRAFFIC_DAYS],
}

#[cfg(not(inventory_verus))]
#[derive(Clone, Copy)]
pub struct AcceleratorTraffic<'a> {
    pub accelerator_id: &'a str,
    pub interval: Interval,
    pub series: &'a [TrafficSeries],
    pub standby_or_burst_reserve: Option<bool>,
}

#[cfg(not(inventory_verus))]
fn accelerator_traffic_evidence(
    traffic: &AcceleratorTraffic<'_>,
) -> Option<AcceleratorTrafficEvidence> {
    const ALL_SERIES: u32 = 0x0fff;
    let mut seen = 0u32;
    let mut observed = false;
    for series in traffic.series {
        let slot = series
            .metric
            .index()
            .checked_mul(3)?
            .checked_add(series.dimension.index())?;
        let bit = 1u32.checked_shl(slot)?;
        if seen & bit != 0 {
            return None;
        }
        seen |= bit;
        for day in &series.daily_sums {
            let sum = (*day)?;
            observed |= sum > 0;
        }
    }
    if seen != ALL_SERIES {
        return None;
    }
    Some(AcceleratorTrafficEvidence::from_validated(
        observed,
        traffic.standby_or_burst_reserve,
    ))
}

#[cfg(not(inventory_verus))]
const TRAFFIC_METRICS: [TrafficMetric; 4] = [
    TrafficMetric::NewFlowCount,
    TrafficMetric::ActiveFlowCount,
    TrafficMetric::ProcessedBytesIn,
    TrafficMetric::ProcessedBytesOut,
];

#[cfg(not(inventory_verus))]
const TRAFFIC_DIMENSIONS: [TrafficDimension; 3] = [
    TrafficDimension::Accelerator,
    TrafficDimension::Listener,
    TrafficDimension::EndpointGroup,
];

#[cfg(not(inventory_verus))]
fn hash_accelerator_traffic(
    hasher: &mut blake3::Hasher,
    traffic: &AcceleratorTraffic<'_>,
    evidence: AcceleratorTrafficEvidence,
) {
    hash_bytes(hasher, b"accelerator-traffic\0");
    hasher.update(&[u8::from(evidence.traffic_observed)]);
    hasher.update(&[match evidence.standby_or_burst_reserve {
        None => 0,
        Some(false) => 1,
        Some(true) => 2,
    }]);
    for metric in TRAFFIC_METRICS {
        for dimension in TRAFFIC_DIMENSIONS {
            hash_accelerator_series(hasher, traffic, metric, dimension);
        }
    }
}

#[cfg(not(inventory_verus))]
fn hash_traffic_series(hasher: &mut blake3::Hasher, series: &TrafficSeries) {
    hasher.update(&series.metric.index().to_le_bytes());
    hasher.update(&series.dimension.index().to_le_bytes());
    for day in &series.daily_sums {
        hasher.update(&[u8::from(day.is_some())]);
        let Some(sum) = day else { continue };
        hasher.update(&sum.to_le_bytes());
    }
}

#[cfg(not(inventory_verus))]
fn hash_accelerator_series(
    hasher: &mut blake3::Hasher,
    traffic: &AcceleratorTraffic<'_>,
    metric: TrafficMetric,
    dimension: TrafficDimension,
) {
    for series in traffic
        .series
        .iter()
        .filter(|series| series.metric == metric && series.dimension == dimension)
    {
        hash_traffic_series(hasher, series);
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ObservationEvidence<'a> {
    MissingProvenance,
    Rejected(ObservationRejection),
    Bound(BoundObservation<'a>),
}

#[cfg(not(inventory_verus))]
fn hash_bytes(hasher: &mut blake3::Hasher, bytes: &[u8]) {
    let Ok(len) = u64::try_from(bytes.len()) else {
        return;
    };
    hasher.update(&len.to_le_bytes());
    hasher.update(bytes);
}

#[cfg(not(inventory_verus))]
fn hash_optional(hasher: &mut blake3::Hasher, value: Option<&str>) {
    hasher.update(&[u8::from(value.is_some())]);
    if let Some(present_value) = value {
        hash_bytes(hasher, present_value.as_bytes());
    }
}

#[derive(Clone, Copy)]
enum ParentIdentity {
    Subject,
    Firewall,
    VpcEndpoint,
    Listener,
    Regional,
}

#[cfg(not(inventory_verus))]
#[derive(Clone, Copy)]
struct SourceSpec {
    bit: u8,
    service: &'static str,
    kind: &'static str,
    parent: ParentIdentity,
}

#[cfg(not(inventory_verus))]
fn records_have_complete_endpoint_group_scopes(
    subject: &Subject<'_>,
    resolved_records: &[Observation],
    fields: &ObservationRecordFields,
    scopes: &[ScopeOutcomeEvidence<'_>],
) -> Option<()> {
    let resolved_accelerator_arn_field = fields.accelerator_arn_field?;
    let resolved_listener_arn_field = fields.listener_arn_field?;
    let mut listener_count = 0usize;
    let mut subject_listener_present = false;

    for listener in resolved_records.iter().filter(|record| {
        let key = record.key();
        key.account.as_str() == subject.account
            && key.region.as_str() == subject.region
            && key.kind.as_str() == "AWS::GlobalAccelerator::Listener"
    }) {
        let accelerator_arn = association_text(listener, resolved_accelerator_arn_field)?;
        if accelerator_arn != subject.resource_id {
            continue;
        }
        listener_count = listener_count.checked_add(1)?;
        let listener_id = listener.key().id.as_str();
        subject_listener_present |= subject.related.listener_id == Some(listener_id);
        ObservationEvidence::validate_listener_scope(subject, listener_id, scopes)?;
    }

    let child_scope_count = scopes
        .iter()
        .filter(|evidence| evidence.scope().operation().as_str() == "ListEndpointGroups")
        .count();
    if child_scope_count != listener_count
        || subject.related.listener_id.is_some() && !subject_listener_present
    {
        return None;
    }

    ObservationEvidence::validate_endpoint_groups(
        subject,
        resolved_records,
        resolved_accelerator_arn_field,
        resolved_listener_arn_field,
    )
}

#[cfg(not(inventory_verus))]
fn source_spec(check_id: CheckId, service: &str, operation: &str) -> Option<SourceSpec> {
    Some(match (check_id, service, operation) {
        (CheckId::FirewallEndpoint, "network-firewall", "ListFirewalls") => SourceSpec {
            bit: 1,
            service: "network-firewall",
            kind: "AWS::NetworkFirewall::Firewall",
            parent: ParentIdentity::Firewall,
        },
        (CheckId::FirewallEndpoint, "network-firewall", "ListVpcEndpointAssociations") => {
            SourceSpec {
                bit: 2,
                service: "network-firewall",
                kind: "AWS::NetworkFirewall::VpcEndpointAssociation",
                parent: ParentIdentity::Subject,
            }
        }
        (CheckId::FirewallEndpoint, "ec2", "DescribeVpcEndpoints") => SourceSpec {
            bit: 4,
            service: "ec2",
            kind: "AWS::EC2::VPCEndpoint",
            parent: ParentIdentity::VpcEndpoint,
        },
        (CheckId::FirewallEndpoint, "ec2", "DescribeRouteTables") => SourceSpec {
            bit: 8,
            service: "ec2",
            kind: "AWS::EC2::RouteTable",
            parent: ParentIdentity::Regional,
        },
        (CheckId::Accelerator, "global-accelerator", "ListAccelerators") => SourceSpec {
            bit: 1,
            service: "global-accelerator",
            kind: "AWS::GlobalAccelerator::Accelerator",
            parent: ParentIdentity::Subject,
        },
        (CheckId::Accelerator, "global-accelerator", "DescribeAccelerator") => SourceSpec {
            bit: 2,
            service: "global-accelerator",
            kind: "AWS::GlobalAccelerator::Accelerator",
            parent: ParentIdentity::Subject,
        },
        (CheckId::Accelerator, "global-accelerator", "ListListeners") => SourceSpec {
            bit: 4,
            service: "global-accelerator",
            kind: "AWS::GlobalAccelerator::Accelerator",
            parent: ParentIdentity::Subject,
        },
        (CheckId::Accelerator, "global-accelerator", "ListEndpointGroups") => SourceSpec {
            bit: 8,
            service: "global-accelerator",
            kind: "AWS::GlobalAccelerator::Listener",
            parent: ParentIdentity::Listener,
        },
        _ => return None,
    })
}

#[cfg(not(inventory_verus))]
fn association_text(record: &Observation, field: FieldId) -> Option<&str> {
    let Ok(Some(value)) = record.record().root().get_field(field) else {
        return None;
    };
    match value {
        ValueRef::Text(text) => Some(text),
        ValueRef::Null
        | ValueRef::Bool(_)
        | ValueRef::Int(_)
        | ValueRef::Float(_)
        | ValueRef::Bytes(_)
        | ValueRef::Time(_)
        | ValueRef::List(_)
        | ValueRef::Map(_) => None,
    }
}

#[cfg(not(inventory_verus))]
fn firewall_attachment_from_records(
    subject: &Subject<'_>,
    scope: ScopeState,
    records: &[Observation],
    fields: &ObservationRecordFields,
) -> Option<AttachmentState> {
    let (firewall_arn_field, vpc_endpoint_id_field) = fields.association_fields?;
    if scope != ScopeState::Complete {
        return None;
    }
    let firewall_id = subject.related.firewall_id?;
    let endpoint_id = subject.related.vpc_endpoint_id?;
    let mut endpoint_count = 0usize;
    let mut associated = false;
    let firewall_suffix = format!(":firewall/{firewall_id}");
    for record in records {
        let key = record.key();
        if key.account.as_str() != subject.account || key.region.as_str() != subject.region {
            continue;
        }
        match key.kind.as_str() {
            "AWS::EC2::VPCEndpoint" if key.id.as_str() == endpoint_id => {
                endpoint_count = endpoint_count.checked_add(1)?;
            }
            "AWS::NetworkFirewall::VpcEndpointAssociation" => {
                let firewall_arn = association_text(record, firewall_arn_field)?;
                let association_endpoint = association_text(record, vpc_endpoint_id_field)?;
                associated |= association_endpoint == endpoint_id
                    && (firewall_arn == firewall_id
                        || firewall_arn.ends_with(firewall_suffix.as_str()));
            }
            _ => {}
        }
    }
    if endpoint_count != 1 {
        return None;
    }
    if associated {
        return Some(AttachmentState::Attached);
    }
    route_attachment(
        subject,
        records,
        fields.route_table_fields.as_ref(),
        endpoint_id,
    )
}

#[cfg(not(inventory_verus))]
fn route_attachment(
    subject: &Subject<'_>,
    records: &[Observation],
    fields: Option<&RouteTableFields>,
    endpoint_id: &str,
) -> Option<AttachmentState> {
    let mut route_tables = records
        .iter()
        .filter(|record| {
            let key = record.key();
            key.account.as_str() == subject.account
                && key.region.as_str() == subject.region
                && key.kind.as_str() == "AWS::EC2::RouteTable"
        })
        .peekable();
    if route_tables.peek().is_none() {
        return Some(AttachmentState::Unattached);
    }
    let resolved_fields = fields?;
    let mut row_budget = MAX_ROUTE_ROWS;
    let mut referenced = false;
    let mut excluded = false;
    for route_table in route_tables {
        let vpc_id = resolved_fields.route_table_vpc_id(route_table).ok()??;
        let (_, routes, status) = resolved_fields.parse(route_table, vpc_id, &mut row_budget);
        if routes != RouteCollection::Present {
            return None;
        }
        let RouteFactStatus::Observed {
            routes: next_routes,
            ..
        } = status
        else {
            return None;
        };
        let (next_referenced, next_excluded) = classify_routes(next_routes.iter(), endpoint_id);
        referenced |= next_referenced;
        excluded |= next_excluded;
    }
    Some(if referenced {
        AttachmentState::Attached
    } else if excluded {
        AttachmentState::Unknown
    } else {
        AttachmentState::Unattached
    })
}

#[cfg(not(inventory_verus))]
fn classify_routes<'a>(
    routes: impl Iterator<Item = &'a VpcRoute<'a>>,
    endpoint_id: &str,
) -> (bool, bool) {
    let mut referenced = false;
    let mut excluded = false;
    for route in routes {
        if route.target_kind != "gateway" || route.target_id != endpoint_id {
            continue;
        }
        if matches!(route.destination, "0.0.0.0/0" | "::/0") || route.state != Some("active") {
            excluded = true;
        } else {
            referenced = true;
        }
    }
    (referenced, excluded)
}

fn parent_id<'a>(subject: &Subject<'a>, parent: ParentIdentity) -> Option<&'a str> {
    match parent {
        ParentIdentity::Subject => Some(subject.resource_id),
        ParentIdentity::Firewall => subject.related.firewall_id,
        ParentIdentity::VpcEndpoint => subject.related.vpc_endpoint_id,
        ParentIdentity::Listener => subject.related.listener_id,
        ParentIdentity::Regional => None,
    }
}

#[cfg(not(inventory_verus))]
fn parent_is_valid(subject: &Subject<'_>, spec: &SourceSpec, parent: Option<&ResourceKey>) -> bool {
    if matches!(spec.parent, ParentIdentity::Regional) {
        return parent.is_none();
    }
    let (Some(present_parent), Some(expected_id)) = (parent, parent_id(subject, spec.parent))
    else {
        return false;
    };
    present_parent.account.as_str() == subject.account
        && present_parent.region.as_str() == subject.region
        && present_parent.kind.as_str() == spec.kind
        && present_parent.id.as_str() == expected_id
}

pub const CLOUDWATCH_TRAFFIC_BIT: u8 = 16;

#[must_use]
pub const fn required_source_mask(check_id: CheckId) -> u8 {
    match check_id {
        CheckId::FirewallEndpoint => 15,
        CheckId::Accelerator => 15 | CLOUDWATCH_TRAFFIC_BIT,
    }
}

const fn scope_source_mask_for_subject(check_id: CheckId, subject: &Subject<'_>) -> u8 {
    match check_id {
        CheckId::Accelerator if subject.related.listener_id.is_none() => 7,
        CheckId::Accelerator | CheckId::FirewallEndpoint => 15,
    }
}

#[must_use]
pub const fn required_source_mask_for_subject(check_id: CheckId, subject: Subject<'_>) -> u8 {
    let scope = scope_source_mask_for_subject(check_id, &subject);
    match check_id {
        CheckId::Accelerator => scope | CLOUDWATCH_TRAFFIC_BIT,
        CheckId::FirewallEndpoint => scope,
    }
}

fn expected_source_mask(check_id: CheckId, subject: Option<&Subject<'_>>) -> u8 {
    match subject {
        Some(present_subject) => required_source_mask_for_subject(check_id, *present_subject),
        None => required_source_mask(check_id),
    }
}

fn sources_for_subject(check_id: CheckId, subject: &Subject<'_>) -> &'static [&'static str] {
    match check_id {
        CheckId::Accelerator if subject.related.listener_id.is_none() => &[
            "global-accelerator:ListAccelerators",
            "global-accelerator:DescribeAccelerator",
            "global-accelerator:ListListeners",
            "cloudwatch:GetMetricData",
        ],
        CheckId::FirewallEndpoint | CheckId::Accelerator => policy(check_id).sources(),
    }
}

#[must_use]
pub fn valid_absolute_interval(policy: Policy, interval: Interval) -> bool {
    interval.start_ms >= 0
        && interval.end_ms > interval.start_ms
        && i128::from(interval.end_ms).checked_sub(i128::from(interval.start_ms))
            == Some(i128::from(policy.lookback_ms))
}

#[cfg(not(inventory_verus))]
impl<'a> ObservationEvidence<'a> {
    #[must_use]
    pub fn from_scopes(
        check_id: CheckId,
        subject: Subject<'a>,
        interval: Interval,
        scopes: &[ScopeOutcomeEvidence<'_>],
    ) -> Self {
        Self::from_scopes_inner(check_id, &subject, interval, scopes, None)
    }

    #[must_use]
    pub fn from_scopes_with_records(
        check_id: CheckId,
        subject: Subject<'a>,
        interval: Interval,
        scopes: &[ScopeOutcomeEvidence<'_>],
        records: &[Observation],
        record_fields: ObservationRecordFields,
        accelerator_traffic: Option<AcceleratorTraffic<'_>>,
    ) -> Self {
        let input = ObservationRecordInput {
            records,
            fields: &record_fields,
            accelerator_traffic: accelerator_traffic.as_ref(),
        };
        Self::from_scopes_inner(check_id, &subject, interval, scopes, Some(&input))
    }

    fn validate_endpoint_groups(
        subject: &Subject<'_>,
        resolved_records: &[Observation],
        resolved_accelerator_arn_field: FieldId,
        resolved_listener_arn_field: FieldId,
    ) -> Option<()> {
        let mut subject_endpoint_group_present = false;
        for endpoint_group in resolved_records.iter().filter(|record| {
            let key = record.key();
            key.account.as_str() == subject.account
                && key.region.as_str() == subject.region
                && key.kind.as_str() == "AWS::GlobalAccelerator::EndpointGroup"
        }) {
            let listener_arn = association_text(endpoint_group, resolved_listener_arn_field)?;
            let mut belongs_to_accelerator = false;
            let mut listener_record_present = false;
            for listener in resolved_records.iter().filter(|record| {
                let key = record.key();
                key.account.as_str() == subject.account
                    && key.region.as_str() == subject.region
                    && key.kind.as_str() == "AWS::GlobalAccelerator::Listener"
                    && key.id.as_str() == listener_arn
            }) {
                listener_record_present = true;
                let accelerator_arn = association_text(listener, resolved_accelerator_arn_field)?;
                belongs_to_accelerator |= accelerator_arn == subject.resource_id;
            }
            if !listener_record_present {
                return None;
            }
            if belongs_to_accelerator
                && subject
                    .related
                    .listener_id
                    .is_none_or(|listener_id| listener_id == listener_arn)
            {
                subject_endpoint_group_present |=
                    subject.related.endpoint_group_id == Some(endpoint_group.key().id.as_str());
            }
        }
        if subject.related.endpoint_group_id.is_some() && !subject_endpoint_group_present {
            return None;
        }
        Some(())
    }

    fn validate_listener_scope(
        subject: &Subject<'_>,
        listener_id: &str,
        scopes: &[ScopeOutcomeEvidence<'_>],
    ) -> Option<()> {
        let mut matching_scope = None;
        let mut matching_count = 0usize;
        for evidence in scopes {
            let scope = evidence.scope();
            if scope.operation().as_str() == "ListEndpointGroups"
                && scope.service().as_str() == "global-accelerator"
                && scope.parent().is_some_and(|parent| {
                    parent.account.as_str() == subject.account
                        && parent.region.as_str() == subject.region
                        && parent.kind.as_str() == "AWS::GlobalAccelerator::Listener"
                        && parent.id.as_str() == listener_id
                })
            {
                matching_scope = Some(evidence);
                matching_count = matching_count.saturating_add(1);
            }
        }
        if matching_count != 1 {
            return None;
        }
        let evidence = matching_scope?;
        let scope = evidence.scope();
        let context = scope.context()?;
        if scope.account().as_str() != subject.account
            || scope.region().as_str() != subject.region
            || scope.service().as_str() != "global-accelerator"
            || scope.parent().is_none_or(|parent| {
                parent.account.as_str() != subject.account
                    || parent.region.as_str() != subject.region
                    || parent.kind.as_str() != "AWS::GlobalAccelerator::Listener"
                    || parent.id.as_str() != listener_id
            })
            || evidence.outcome() != ScopeOutcome::Complete
            || evidence.evidence_source() != context.as_bytes()
        {
            return None;
        }
        Some(())
    }

    fn validate_traffic<'r, 'data>(
        subject: &Subject<'_>,
        interval: Interval,
        scopes: &[ScopeOutcomeEvidence<'_>],
        scope_state: ScopeState,
        inputs: Option<&ObservationRecordInput<'_, 'r, 'data>>,
    ) -> Result<(&'r AcceleratorTraffic<'data>, AcceleratorTrafficEvidence), ObservationRejection>
    {
        let input = inputs.ok_or(ObservationRejection::MissingScope)?;
        let (records, fields, sample) = (input.records, input.fields, input.accelerator_traffic);
        records_have_complete_endpoint_group_scopes(subject, records, fields, scopes)
            .ok_or(ObservationRejection::MissingScope)?;
        let traffic = sample.ok_or(ObservationRejection::MissingScope)?;
        if traffic.accelerator_id != subject.resource_id || traffic.interval != interval {
            return Err(ObservationRejection::InvalidSource);
        }
        let evidence =
            accelerator_traffic_evidence(traffic).ok_or(ObservationRejection::MissingScope)?;
        if scope_state != ScopeState::Complete {
            return Err(ObservationRejection::MissingScope);
        }
        Ok((traffic, evidence))
    }

    fn from_scopes_inner(
        check_id: CheckId,
        subject: &Subject<'a>,
        interval: Interval,
        scopes: &[ScopeOutcomeEvidence<'_>],
        inputs: Option<&ObservationRecordInput<'_, '_, '_>>,
    ) -> Self {
        let policy = policy(check_id);
        if !valid_absolute_interval(policy, interval) {
            return Self::Rejected(ObservationRejection::InvalidInterval);
        }
        if !related_path_valid(check_id, subject) {
            return Self::Rejected(ObservationRejection::InvalidSource);
        }
        let required_sources = sources_for_subject(check_id, subject);
        let (scope_state, evidence_by_bit) = match Self::validate_scopes(check_id, subject, scopes)
        {
            Ok(validated) => validated,
            Err(reason) => return Self::Rejected(reason),
        };
        let (accelerator_traffic, observed_attachment) = match check_id {
            CheckId::Accelerator => {
                match Self::validate_traffic(subject, interval, scopes, scope_state, inputs) {
                    Ok(traffic) => (Some(traffic), None),
                    Err(reason) => return Self::Rejected(reason),
                }
            }
            CheckId::FirewallEndpoint => (
                None,
                inputs.and_then(|input| {
                    firewall_attachment_from_records(
                        subject,
                        scope_state,
                        input.records,
                        input.fields,
                    )
                }),
            ),
        };
        let mut hasher = Self::observation_hasher(
            check_id,
            subject,
            interval,
            accelerator_traffic,
            observed_attachment,
        );
        if let Err(reason) = Self::hash_sources(
            &mut hasher,
            check_id,
            required_sources,
            scopes,
            &evidence_by_bit,
        ) {
            return Self::Rejected(reason);
        }
        Self::Bound(BoundObservation {
            check_id,
            kind: subject.kind,
            account: subject.account,
            region: subject.region,
            resource_id: subject.resource_id,
            related: subject.related,
            interval,
            source_mask: required_source_mask_for_subject(check_id, *subject),
            scope: scope_state,
            provenance: *hasher.finalize().as_bytes(),
            provenance_valid: true,
            observed_attachment,
            accelerator_traffic: accelerator_traffic.map(|(_, evidence)| evidence),
        })
    }

    fn observation_hasher(
        check_id: CheckId,
        subject: &Subject<'_>,
        interval: Interval,
        accelerator_traffic: Option<(&AcceleratorTraffic<'_>, AcceleratorTrafficEvidence)>,
        observed_attachment: Option<AttachmentState>,
    ) -> blake3::Hasher {
        let mut hasher = blake3::Hasher::new();
        hash_bytes(&mut hasher, b"aws-inventory-v2/wnetwork04/observation/v9\0");
        hash_bytes(&mut hasher, check_id.stable_id().as_bytes());
        hash_bytes(&mut hasher, subject.account.as_bytes());
        hash_bytes(&mut hasher, subject.region.as_bytes());
        hash_bytes(&mut hasher, subject.kind.aws_kind().as_bytes());
        hash_bytes(&mut hasher, subject.resource_id.as_bytes());
        match accelerator_traffic {
            Some((matched_traffic, evidence)) => {
                hash_accelerator_traffic(&mut hasher, matched_traffic, evidence)
            }
            None => hash_bytes(&mut hasher, b"accelerator-traffic-missing\0"),
        }
        hash_optional(&mut hasher, subject.related.firewall_id);
        hash_optional(&mut hasher, subject.related.vpc_endpoint_id);
        hash_optional(&mut hasher, subject.related.listener_id);
        hash_optional(&mut hasher, subject.related.endpoint_group_id);
        hasher.update(&interval.start_ms.to_le_bytes());
        hasher.update(&interval.end_ms.to_le_bytes());
        if let Some(attachment) = observed_attachment {
            hash_bytes(
                &mut hasher,
                match attachment {
                    AttachmentState::Unattached => b"attachment:unattached",
                    AttachmentState::Attached => b"attachment:attached",
                    AttachmentState::Unknown => b"attachment:unknown",
                },
            );
        }
        hasher
    }

    fn validate_scopes(
        check_id: CheckId,
        subject: &Subject<'_>,
        scopes: &[ScopeOutcomeEvidence<'_>],
    ) -> Result<(ScopeState, [Option<usize>; 8]), ObservationRejection> {
        let expected = scope_source_mask_for_subject(check_id, subject);
        let mut seen = 0u8;
        let mut scope_state = ScopeState::Complete;
        let mut evidence_by_bit = [None; 8];
        for (index, evidence) in scopes.iter().enumerate() {
            let scope = evidence.scope();
            let Some(spec) = source_spec(
                check_id,
                scope.service().as_str(),
                scope.operation().as_str(),
            ) else {
                return Err(ObservationRejection::InvalidSource);
            };
            if scope.account().as_str() != subject.account
                || scope.region().as_str() != subject.region
                || scope.service().as_str() != spec.service
            {
                return Err(ObservationRejection::InvalidSource);
            }
            if !parent_is_valid(subject, &spec, scope.parent()) {
                return Err(ObservationRejection::InvalidSource);
            }
            if expected & spec.bit == 0 || seen & spec.bit != 0 {
                return Err(ObservationRejection::InvalidSource);
            }
            let Some(context) = scope.context() else {
                return Err(ObservationRejection::InvalidProvenance);
            };
            if evidence.evidence_source().len() != 32
                || evidence.evidence_source() != context.as_bytes()
            {
                return Err(ObservationRejection::InvalidProvenance);
            }
            let bit = usize::try_from(spec.bit.trailing_zeros())
                .map_err(|_| ObservationRejection::InvalidSource)?;
            let Some(slot) = evidence_by_bit.get_mut(bit) else {
                return Err(ObservationRejection::InvalidSource);
            };
            *slot = Some(index);
            scope_state = match evidence.outcome() {
                ScopeOutcome::Complete => scope_state,
                ScopeOutcome::Partial if scope_state == ScopeState::Complete => ScopeState::Partial,
                ScopeOutcome::Partial => scope_state,
                ScopeOutcome::Inaccessible
                | ScopeOutcome::Unsupported
                | ScopeOutcome::Failed
                | ScopeOutcome::Unobserved => ScopeState::Unknown,
            };
            seen |= spec.bit;
        }
        if seen != expected {
            return Err(ObservationRejection::MissingSource);
        }
        Ok((scope_state, evidence_by_bit))
    }

    fn hash_sources(
        hasher: &mut blake3::Hasher,
        check_id: CheckId,
        required_sources: &[&str],
        scopes: &[ScopeOutcomeEvidence<'_>],
        evidence_by_bit: &[Option<usize>; 8],
    ) -> Result<(), ObservationRejection> {
        for source in required_sources {
            let Some((service, operation)) = source.split_once(':') else {
                return Err(ObservationRejection::InvalidSource);
            };
            if (service, operation) == ("cloudwatch", "GetMetricData") {
                continue;
            }
            let spec = source_spec(check_id, service, operation)
                .ok_or(ObservationRejection::MissingSource)?;
            let bit = usize::try_from(spec.bit.trailing_zeros())
                .map_err(|_| ObservationRejection::MissingSource)?;
            let evidence = evidence_by_bit
                .get(bit)
                .copied()
                .flatten()
                .and_then(|index| scopes.get(index))
                .ok_or(ObservationRejection::MissingSource)?;
            let scope = evidence.scope();
            let parent = scope.parent();
            hash_bytes(hasher, scope.service().as_str().as_bytes());
            hash_bytes(hasher, scope.operation().as_str().as_bytes());
            match parent {
                Some(present_parent) => {
                    hash_bytes(hasher, b"parent\0");
                    hash_bytes(hasher, present_parent.account.as_str().as_bytes());
                    hash_bytes(hasher, present_parent.region.as_str().as_bytes());
                    hash_bytes(hasher, present_parent.kind.as_str().as_bytes());
                    hash_bytes(hasher, present_parent.id.as_str().as_bytes());
                }
                None => hash_bytes(hasher, b"no-parent\0"),
            }
            hash_bytes(hasher, evidence.outcome().as_str().as_bytes());
            hash_bytes(hasher, evidence.evidence_source());
        }
        Ok(())
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PriceRejection {
    InvalidUnit,
    InvalidPrice,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct BoundPrice<'a> {
    check_id: CheckId,
    kind: NetworkKind,
    account: &'a str,
    region: &'a str,
    resource_id: &'a str,
    interval: Interval,
    amount: i128,
    quantity_scaled: i128,
    rate_scaled: i128,
    rate_date_key: i32,
    effective_start_ms: i64,
    effective_end_ms: Option<i64>,
    source_sha256: [u8; 32],
    source_row: usize,
    unit_valid: bool,
    amount_valid: bool,
}

impl<'a> BoundPrice<'a> {
    #[cfg(not(inventory_verus))]
    #[must_use]
    pub fn matches_identity(&self, check_id: CheckId, subject: Subject<'a>) -> bool {
        self.check_id.eq(&check_id)
            && self.kind == subject.kind
            && self.account.eq(subject.account)
            && self.region.eq(subject.region)
            && self.resource_id.eq(subject.resource_id)
    }

    #[must_use]
    pub const fn amount(&self) -> i128 {
        self.amount
    }

    #[must_use]
    pub const fn quantity_scaled(&self) -> i128 {
        self.quantity_scaled
    }

    #[must_use]
    pub const fn rate_scaled(&self) -> i128 {
        self.rate_scaled
    }

    #[must_use]
    pub const fn rate_date_key(&self) -> i32 {
        self.rate_date_key
    }

    #[must_use]
    pub const fn effective_start_ms(&self) -> i64 {
        self.effective_start_ms
    }

    #[must_use]
    pub const fn effective_end_ms(&self) -> Option<i64> {
        self.effective_end_ms
    }

    #[must_use]
    pub const fn source_sha256(&self) -> &[u8; 32] {
        &self.source_sha256
    }

    #[must_use]
    pub const fn source_row(&self) -> usize {
        self.source_row
    }

    #[cfg(not(inventory_verus))]
    fn matches_interval(&self, interval: Interval) -> bool {
        self.interval.start_ms == interval.start_ms && self.interval.end_ms == interval.end_ms
    }

    fn rate_covers(&self, interval: Interval) -> bool {
        self.effective_start_ms <= interval.start_ms
            && match self.effective_end_ms {
                Some(end) => interval.end_ms <= end,
                None => true,
            }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PriceEvidence<'a> {
    MissingQuantity,
    MissingPrice,
    Rejected(PriceRejection),
    Bound(BoundPrice<'a>),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct NetworkEvidence<'a> {
    pub check_id: CheckId,
    pub subject: Option<Subject<'a>>,
    pub signal: Option<Signal>,
    pub observation: Option<ObservationEvidence<'a>>,
    pub interval: Option<Interval>,
    pub protection: Option<Protection>,
    pub price: Option<PriceEvidence<'a>>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct PricedComponent<'a> {
    check_id: CheckId,
    subject: Subject<'a>,
    interval: Interval,
    price: BoundPrice<'a>,
}

impl<'a> PricedComponent<'a> {
    #[must_use]
    pub const fn check_id(&self) -> CheckId {
        self.check_id
    }

    #[must_use]
    pub const fn amount(&self) -> i128 {
        self.price.amount
    }

    #[must_use]
    pub const fn quantity_scaled(&self) -> i128 {
        self.price.quantity_scaled
    }

    #[must_use]
    pub const fn rate_scaled(&self) -> i128 {
        self.price.rate_scaled
    }

    #[must_use]
    pub const fn rate_date_key(&self) -> i32 {
        self.price.rate_date_key
    }

    #[must_use]
    pub const fn effective_start_ms(&self) -> i64 {
        self.price.effective_start_ms
    }

    #[must_use]
    pub const fn effective_end_ms(&self) -> Option<i64> {
        self.price.effective_end_ms
    }

    #[must_use]
    pub const fn source_sha256(&self) -> &[u8; 32] {
        &self.price.source_sha256
    }

    #[must_use]
    pub const fn source_row(&self) -> usize {
        self.price.source_row
    }

    #[must_use]
    pub const fn subject(&self) -> Subject<'a> {
        self.subject
    }

    #[must_use]
    pub const fn interval(&self) -> Interval {
        self.interval
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CleanupGuidance<'a> {
    Allowed(&'a str),
    Blocked(ProtectionBlock),
    Withheld,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Assessment<'a> {
    check_id: CheckId,
    subject: Option<Subject<'a>>,
    signal: Option<Signal>,
    interval: Option<Interval>,
    observation: Option<ObservationEvidence<'a>>,
    protection: Option<Protection>,
    price: Option<PriceEvidence<'a>>,
    decision: CoreDecision,
    cleanup_guidance: CleanupGuidance<'a>,
    evaluation: CoreInput,
}

impl<'a> Assessment<'a> {
    #[cfg(not(inventory_verus))]
    #[must_use]
    pub const fn check_id(&self) -> CheckId {
        self.check_id
    }

    #[must_use]
    pub const fn stable_id(&self) -> &'static str {
        self.check_id.stable_id()
    }

    #[must_use]
    pub const fn subject(&self) -> Option<Subject<'a>> {
        self.subject
    }

    #[must_use]
    pub const fn signal(&self) -> Option<Signal> {
        self.signal
    }

    #[must_use]
    pub const fn interval(&self) -> Option<Interval> {
        self.interval
    }

    #[cfg(not(inventory_verus))]
    #[must_use]
    pub const fn decision(&self) -> CoreDecision {
        self.decision
    }

    #[cfg(not(inventory_verus))]
    #[must_use]
    pub const fn decision_ref(&self) -> CoreDecision {
        self.decision
    }

    #[must_use]
    pub const fn cleanup_guidance(&self) -> CleanupGuidance<'a> {
        self.cleanup_guidance
    }

    #[must_use]
    pub fn sources(&self) -> &'static [&'static str] {
        let expected = expected_source_mask(self.check_id, self.subject.as_ref());
        match self.observation {
            Some(ObservationEvidence::Bound(observation))
                if observation.source_mask == expected =>
            {
                match self.subject {
                    Some(subject) => sources_for_subject(self.check_id, &subject),
                    None => policy(self.check_id).sources(),
                }
            }
            _ => &[],
        }
    }

    #[cfg(not(inventory_verus))]
    #[must_use]
    pub fn provenance(&self) -> Option<[u8; 32]> {
        match self.observation {
            Some(ObservationEvidence::Bound(observation)) if observation.provenance_valid => {
                Some(observation.provenance())
            }
            _ => None,
        }
    }

    #[cfg(not(inventory_verus))]
    #[must_use]
    pub fn component(&self) -> Option<PricedComponent<'a>> {
        let amount = match self.decision {
            CoreDecision::Priced { amount } | CoreDecision::BelowThreshold { amount } => amount,
            CoreDecision::CredibleZero => 0,
            CoreDecision::NoMatch(_) | CoreDecision::NotAssessed(_) => return None,
        };
        match (self.subject, self.interval, self.price) {
            (Some(subject), Some(interval), Some(PriceEvidence::Bound(price)))
                if price.amount == amount
                    && price.matches_identity(self.check_id, subject)
                    && price.matches_interval(interval)
                    && price.rate_covers(interval)
                    && price.unit_valid
                    && price.amount_valid =>
            {
                Some(PricedComponent {
                    check_id: self.check_id,
                    subject,
                    interval,
                    price,
                })
            }
            _ => None,
        }
    }

    #[cfg(not(inventory_verus))]
    #[must_use]
    pub fn savings(&self) -> Option<i128> {
        match (savings_amount(self.decision), self.component()) {
            (Some(amount), Some(component)) if component.amount() == amount => Some(amount),
            _ => None,
        }
    }
}

#[cfg_attr(not(inventory_verus), derive(thiserror::Error))]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BatchError<'a> {
    #[cfg_attr(
        not(inventory_verus),
        error("network evidence batch exceeds the consumer limit")
    )]
    TooManyEvidence,
    #[cfg_attr(
        not(inventory_verus),
        error("network evidence batch contains conflicting subject evidence")
    )]
    ConflictingEvidence {
        check_id: CheckId,
        subject: Option<Subject<'a>>,
    },
    #[cfg_attr(
        not(inventory_verus),
        error("network evidence batch allocation failed")
    )]
    AllocationFailed,
}

#[must_use]
pub const fn policy_for_kind(kind: NetworkKind) -> Option<Policy> {
    match kind {
        NetworkKind::FirewallEndpoint => Some(super::decision::FIREWALL_POLICY),
        NetworkKind::Accelerator => Some(super::decision::ACCELERATOR_POLICY),
        NetworkKind::Other => None,
    }
}

#[cfg(not(inventory_verus))]
fn observation_states(
    evidence: &NetworkEvidence<'_>,
) -> (EvidenceState, EvidenceState, Option<ScopeState>) {
    let check_id = evidence.check_id;
    let subject = evidence.subject.as_ref();
    let observation = evidence.observation.as_ref();
    match observation {
        None => (EvidenceState::Missing, EvidenceState::Missing, None),
        Some(ObservationEvidence::MissingProvenance) => (
            EvidenceState::Valid,
            EvidenceState::Missing,
            Some(ScopeState::Complete),
        ),
        Some(ObservationEvidence::Rejected(reason)) => match reason {
            ObservationRejection::MissingSource => {
                (EvidenceState::Missing, EvidenceState::Missing, None)
            }
            ObservationRejection::InvalidSource => {
                (EvidenceState::Invalid, EvidenceState::Missing, None)
            }
            ObservationRejection::MissingScope => {
                (EvidenceState::Valid, EvidenceState::Valid, None)
            }
            ObservationRejection::InvalidProvenance => (
                EvidenceState::Valid,
                EvidenceState::Invalid,
                Some(ScopeState::Complete),
            ),
            ObservationRejection::InvalidInterval => (
                EvidenceState::Valid,
                EvidenceState::Valid,
                Some(ScopeState::Complete),
            ),
        },
        Some(ObservationEvidence::Bound(bound_observation)) => {
            bound_states(check_id, subject, bound_observation)
        }
    }
}

#[cfg(not(inventory_verus))]
fn bound_states(
    check_id: CheckId,
    subject: Option<&Subject<'_>>,
    bound_observation: &BoundObservation<'_>,
) -> (EvidenceState, EvidenceState, Option<ScopeState>) {
    let related_valid = match subject {
        Some(present_subject) => related_path_valid(check_id, present_subject),
        None => false,
    };
    let source = if related_valid
        && bound_observation.source_mask == expected_source_mask(check_id, subject)
    {
        EvidenceState::Valid
    } else {
        EvidenceState::Invalid
    };
    let provenance = if bound_observation.is_provenance_valid() {
        match subject {
            Some(matched_subject)
                if bound_observation.matches_identity(check_id, *matched_subject) =>
            {
                EvidenceState::Valid
            }
            _ => EvidenceState::Invalid,
        }
    } else {
        EvidenceState::Invalid
    };
    (source, provenance, Some(bound_observation.scope()))
}

#[cfg(not(inventory_verus))]
fn core_interval(evidence: &NetworkEvidence<'_>) -> Option<CoreInterval> {
    let policy = policy(evidence.check_id);
    let resolved_interval = evidence.interval?;
    let observation = evidence.observation.as_ref();
    let price = evidence.price.as_ref();
    let observation_mismatch = match observation {
        Some(ObservationEvidence::Bound(bound_observation)) => {
            !bound_observation.matches_interval(resolved_interval)
        }
        Some(ObservationEvidence::Rejected(ObservationRejection::InvalidInterval)) => true,
        _ => false,
    };
    let price_mismatch = match price {
        Some(PriceEvidence::Bound(bound_price)) => !bound_price.matches_interval(resolved_interval),
        _ => false,
    };
    if !valid_absolute_interval(policy, resolved_interval) || observation_mismatch || price_mismatch
    {
        Some(CoreInterval {
            start_ms: 0,
            end_ms: 0,
        })
    } else {
        Some(CoreInterval {
            start_ms: resolved_interval.start_ms,
            end_ms: resolved_interval.end_ms,
        })
    }
}

#[cfg(not(inventory_verus))]
fn price_states(evidence: &NetworkEvidence<'_>) -> (QuantityState, PriceState, Option<i128>) {
    let check_id = evidence.check_id;
    let subject = evidence.subject.as_ref();
    let interval = evidence.interval;
    let price = evidence.price.as_ref();
    match price {
        None | Some(PriceEvidence::MissingPrice) => {
            (QuantityState::Valid, PriceState::Missing, None)
        }
        Some(PriceEvidence::MissingQuantity) => (QuantityState::Missing, PriceState::Missing, None),
        Some(PriceEvidence::Rejected(PriceRejection::InvalidUnit)) => {
            (QuantityState::InvalidUnit, PriceState::Invalid, None)
        }
        Some(PriceEvidence::Rejected(PriceRejection::InvalidPrice)) => {
            (QuantityState::Valid, PriceState::Invalid, None)
        }
        Some(PriceEvidence::Bound(bound_price)) => {
            if !bound_price.unit_valid {
                return (
                    QuantityState::InvalidUnit,
                    PriceState::Invalid,
                    Some(bound_price.amount),
                );
            }
            let identity = match subject {
                Some(present_subject) => bound_price.matches_identity(check_id, *present_subject),
                None => false,
            };
            let interval_matches = match interval {
                Some(present_interval) => {
                    bound_price.matches_interval(present_interval)
                        && bound_price.rate_covers(present_interval)
                }
                None => false,
            };
            let valid = identity
                && interval_matches
                && bound_price.amount_valid
                && bound_price.amount >= 0
                && bound_price.quantity_scaled >= 0
                && bound_price.rate_scaled >= 0;
            (
                QuantityState::Valid,
                if valid {
                    PriceState::Valid
                } else {
                    PriceState::Invalid
                },
                Some(bound_price.amount),
            )
        }
    }
}

#[cfg(not(inventory_verus))]
fn evaluated_signal(evidence: &NetworkEvidence<'_>) -> Option<Signal> {
    let (source, provenance, scope) = observation_states(evidence);
    effective_signal(evidence, source, provenance, scope)
}

#[cfg(not(inventory_verus))]
pub fn make_core_input<'a>(evidence: &NetworkEvidence<'a>) -> CoreInput {
    let (source, provenance, scope) = observation_states(evidence);
    let signal = effective_signal(evidence, source, provenance, scope);
    let (quantity, price, amount) = price_states(evidence);
    CoreInput {
        subject_present: match evidence.subject {
            Some(subject) => {
                !subject.account.is_empty()
                    && !subject.region.is_empty()
                    && !subject.resource_id.is_empty()
            }
            None => false,
        },
        kind: match evidence.subject {
            Some(subject) => subject.kind,
            None => NetworkKind::Other,
        },
        signal: signal.map(core_signal),
        source,
        provenance,
        interval: core_interval(evidence),
        scope,
        protection: evidence.protection,
        quantity,
        price,
        amount,
    }
}

#[cfg(not(inventory_verus))]
fn assessment_with_decision<'a>(
    evidence: &NetworkEvidence<'a>,
    evaluation: &CoreInput,
    decision: &CoreDecision,
) -> Assessment<'a> {
    let policy = policy(evidence.check_id);
    let cleanup_guidance = match (decision, evidence.protection) {
        (CoreDecision::Priced { .. }, Some(protection)) => match guidance(protection) {
            CoreGuidance::Allowed => CleanupGuidance::Allowed(policy.remediation()),
            CoreGuidance::Protected => CleanupGuidance::Blocked(ProtectionBlock::Protected),
            CoreGuidance::Retained => CleanupGuidance::Blocked(ProtectionBlock::Retained),
            CoreGuidance::Unknown => CleanupGuidance::Blocked(ProtectionBlock::Unknown),
        },
        _ => CleanupGuidance::Withheld,
    };
    Assessment {
        check_id: evidence.check_id,
        subject: evidence.subject,
        signal: evaluated_signal(evidence),
        interval: evidence.interval,
        observation: evidence.observation,
        protection: evidence.protection,
        price: evidence.price,
        decision: *decision,
        cleanup_guidance,
        evaluation: *evaluation,
    }
}

#[cfg(not(inventory_verus))]
#[must_use]
pub fn assess<'a>(evidence: &NetworkEvidence<'a>) -> Assessment<'a> {
    let policy = policy(evidence.check_id);
    let input = make_core_input(evidence);
    let decision = evaluate_core(policy, input);
    assessment_with_decision(evidence, &input, &decision)
}
