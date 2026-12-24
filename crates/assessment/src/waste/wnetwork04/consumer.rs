#![cfg_attr(inventory_verus, feature(proc_macro_hygiene))]

#[cfg(inventory_verus)]
use vstd::prelude::*;
#[cfg(inventory_verus)]
use vstd::string::StringSliceAdditionalSpecFns;

use super::decision::{
    CheckId, CoreDecision, CoreGuidance, CoreInput, CoreInterval, EvidenceState, NetworkKind,
    Policy, PriceState, Protection, ProtectionBlock, QuantityState, ScopeState, evaluate_core,
    guidance, policy, savings_amount,
};
#[cfg(inventory_verus)]
use super::decision::{CoreSignal, SignalState};
#[cfg(not(inventory_verus))]
use crate::evidence::view::ScopeOutcomeEvidence;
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
mod signal;
#[cfg(not(inventory_verus))]
pub use batch::evaluate;
#[cfg(not(inventory_verus))]
pub use report::{ReportProjectionError, evaluate_savings_batch};
use signal::{core_signal, effective_signal, related_path_valid};

pub const MAX_BATCH_EVIDENCE: usize = 4096;

#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct RelatedResources<'a> {
    pub firewall_id: Option<&'a str>,
    pub vpc_endpoint_id: Option<&'a str>,
    pub listener_id: Option<&'a str>,
    pub endpoint_group_id: Option<&'a str>,
}

#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct Subject<'a> {
    pub account: &'a str,
    pub region: &'a str,
    pub resource_id: &'a str,
    pub kind: NetworkKind,
    pub related: RelatedResources<'a>,
}

#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct Interval {
    pub start_ms: i64,
    pub end_ms: i64,
}

#[cfg(inventory_verus)]
verus! {

closed spec fn optional_resource_id_spec(left: Option<&str>, right: Option<&str>) -> bool {
    match (left, right) {
        (None, None) => true,
        (Some(left), Some(right)) => left@ == right@,
        _ => false,
    }
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures result == optional_resource_id_spec(left, right)))]
fn same_optional_resource_id(left: Option<&str>, right: Option<&str>) -> bool {
    #[cfg(inventory_verus)]
    proof! { reveal(optional_resource_id_spec); }
    match (left, right) {
        (None, None) => true,
        (Some(left), Some(right)) => same_resource_id(left, right),
        _ => false,
    }
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures result == (left@ == right@)))]
fn same_resource_id(left: &str, right: &str) -> bool {
    left == right
}

closed spec fn related_resources_identity_spec(
    left: RelatedResources,
    right: RelatedResources,
) -> bool {
    optional_resource_id_spec(left.firewall_id, right.firewall_id)
        && optional_resource_id_spec(left.vpc_endpoint_id, right.vpc_endpoint_id)
        && optional_resource_id_spec(left.listener_id, right.listener_id)
        && optional_resource_id_spec(left.endpoint_group_id, right.endpoint_group_id)
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures result == related_resources_identity_spec(left, right)))]
fn same_related_resources(left: RelatedResources<'_>, right: RelatedResources<'_>) -> bool {
    let firewall_matches = same_optional_resource_id(left.firewall_id, right.firewall_id);
    let endpoint_matches = same_optional_resource_id(left.vpc_endpoint_id, right.vpc_endpoint_id);
    let listener_matches = same_optional_resource_id(left.listener_id, right.listener_id);
    let group_matches = same_optional_resource_id(left.endpoint_group_id, right.endpoint_group_id);
    let result = firewall_matches && endpoint_matches && listener_matches && group_matches;
    #[cfg(inventory_verus)]
    proof! {
        reveal(related_resources_identity_spec);
        reveal(optional_resource_id_spec);
        assert(firewall_matches == optional_resource_id_spec(left.firewall_id, right.firewall_id));
        assert(endpoint_matches == optional_resource_id_spec(left.vpc_endpoint_id, right.vpc_endpoint_id));
        assert(listener_matches == optional_resource_id_spec(left.listener_id, right.listener_id));
        assert(group_matches == optional_resource_id_spec(left.endpoint_group_id, right.endpoint_group_id));
        assert(result == related_resources_identity_spec(left, right));
    }
    result
}

}

#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AttachmentState {
    Unattached,
    Attached,
    Unknown,
}

#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AcceleratorState {
    Unused,
    Active,
    Unknown,
}

#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Signal {
    Firewall(AttachmentState),
    Accelerator(AcceleratorState),
}

#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ObservationRejection {
    MissingSource,
    InvalidSource,
    MissingScope,
    InvalidProvenance,
    InvalidInterval,
}

#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct EndpointGroupInventoryEvidence {
    listeners: usize,
    complete_endpoint_group_scopes: usize,
    endpoint_groups: usize,
}

#[cfg(inventory_verus)]
verus! {

impl EndpointGroupInventoryEvidence {
    pub closed spec fn complete_spec(&self) -> bool {
        self.listeners == self.complete_endpoint_group_scopes
    }

    pub closed spec fn empty_spec(&self) -> bool {
        self.complete_spec() && self.listeners == 0 && self.endpoint_groups == 0
    }

    pub closed spec fn has_listeners_spec(&self) -> bool {
        self.complete_spec() && self.listeners > 0
    }

    pub closed spec fn has_items_spec(&self) -> bool {
        self.complete_spec() && self.endpoint_groups > 0
    }
}

}
#[cfg_attr(inventory_verus, verus_verify)]
impl EndpointGroupInventoryEvidence {
    #[cfg_attr(inventory_verus, verus_spec(result =>
        requires listeners == complete_endpoint_group_scopes,
        ensures result.empty_spec() == (listeners == 0 && endpoint_groups == 0),
    ))]
    pub(crate) const fn from_validated_counts(
        listeners: usize,
        complete_endpoint_group_scopes: usize,
        endpoint_groups: usize,
    ) -> Self {
        let result = Self {
            listeners,
            complete_endpoint_group_scopes,
            endpoint_groups,
        };
        #[cfg(inventory_verus)]
        proof! {
            reveal(EndpointGroupInventoryEvidence::complete_spec);
            reveal(EndpointGroupInventoryEvidence::empty_spec);
            assert(result.empty_spec() == (listeners == 0 && endpoint_groups == 0));
        }
        result
    }

    #[cfg_attr(inventory_verus, verus_spec(result => ensures result == self.complete_spec()))]
    pub const fn is_complete(&self) -> bool {
        self.listeners == self.complete_endpoint_group_scopes
    }

    #[cfg_attr(inventory_verus, verus_spec(result => ensures result == self.empty_spec()))]
    pub const fn is_empty(&self) -> bool {
        self.is_complete() && self.listeners == 0 && self.endpoint_groups == 0
    }

    #[cfg_attr(inventory_verus, verus_spec(result => ensures result == self.has_listeners_spec()))]
    pub const fn has_listeners(&self) -> bool {
        self.is_complete() && self.listeners > 0
    }

    #[cfg_attr(inventory_verus, verus_spec(result => ensures result == self.has_items_spec()))]
    pub const fn has_items(&self) -> bool {
        self.is_complete() && self.endpoint_groups > 0
    }
}

#[cfg_attr(inventory_verus, verus_verify)]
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
    endpoint_group_inventory: Option<EndpointGroupInventoryEvidence>,
}

#[cfg(inventory_verus)]
verus! {

impl<'a> BoundObservation<'a> {

    pub closed spec fn interval_spec(&self) -> Interval {
        self.interval
    }

    pub closed spec fn source_mask_spec(&self) -> u8 {
        self.source_mask
    }

    pub closed spec fn scope_spec(&self) -> ScopeState {
        self.scope
    }

    pub closed spec fn provenance_valid_spec(&self) -> bool {
        self.provenance_valid
    }

    pub closed spec fn observed_attachment_spec(&self) -> Option<AttachmentState> {
        self.observed_attachment
    }

    pub closed spec fn endpoint_inventory_spec(&self) -> Option<EndpointGroupInventoryEvidence> {
        self.endpoint_group_inventory
    }

    pub closed spec fn endpoint_inventory_empty_spec(&self) -> bool {
        match self.endpoint_group_inventory {
            Some(inventory) => inventory.empty_spec(),
            None => false,
        }
    }

    pub closed spec fn endpoint_inventory_has_listeners_spec(&self) -> bool {
        match self.endpoint_group_inventory {
            Some(inventory) => inventory.has_listeners_spec(),
            None => false,
        }
    }

    pub closed spec fn endpoint_inventory_has_items_spec(&self) -> bool {
        match self.endpoint_group_inventory {
            Some(inventory) => inventory.has_items_spec(),
            None => false,
        }
    }

    pub closed spec fn identity_spec(&self, check_id: CheckId, subject: Subject<'a>) -> bool {
        self.check_id == check_id && self.kind == subject.kind && self.account@ == subject.account@
            && self.region@ == subject.region@ && self.resource_id@ == subject.resource_id@
            && related_resources_identity_spec(self.related, subject.related)
        }

}

}
#[cfg_attr(inventory_verus, verus_verify)]
impl<'a> BoundObservation<'a> {
    #[cfg(not(inventory_verus))]
    pub fn matches_identity(&self, check_id: CheckId, subject: Subject<'a>) -> bool {
        self.check_id.eq(&check_id)
            && self.kind == subject.kind
            && self.account.eq(subject.account)
            && self.region.eq(subject.region)
            && self.resource_id.eq(subject.resource_id)
            && self.related.eq(&subject.related)
    }

    #[cfg(inventory_verus)]
    #[verus_spec(result => ensures result == self.identity_spec(check_id, subject))]
    pub fn matches_identity(&self, check_id: CheckId, subject: Subject<'a>) -> bool {
        let account_matches = same_resource_id(self.account, subject.account);
        let region_matches = same_resource_id(self.region, subject.region);
        let resource_matches = same_resource_id(self.resource_id, subject.resource_id);
        let related_matches = same_related_resources(self.related, subject.related);
        let matches_identity = self.check_id == check_id
            && self.kind == subject.kind
            && account_matches
            && region_matches
            && resource_matches
            && related_matches;
        proof! {
            assert(account_matches == (self.account@ == subject.account@));
            assert(region_matches == (self.region@ == subject.region@));
            assert(resource_matches == (self.resource_id@ == subject.resource_id@));
            assert(related_matches == related_resources_identity_spec(self.related, subject.related));
            assert(matches_identity == self.identity_spec(check_id, subject)) by {
                reveal(BoundObservation::identity_spec);
                reveal(related_resources_identity_spec);
                reveal(optional_resource_id_spec);
            }
        }
        matches_identity
    }

    #[cfg_attr(inventory_verus, verus_spec(result => ensures result == self.interval_spec()))]
    pub const fn interval(&self) -> Interval {
        self.interval
    }

    #[cfg_attr(inventory_verus, verus_spec(result => ensures result == self.source_mask_spec()))]
    pub const fn source_mask(&self) -> u8 {
        self.source_mask
    }

    #[cfg_attr(inventory_verus, verus_spec(result => ensures result == self.provenance_valid_spec()))]
    pub const fn is_provenance_valid(&self) -> bool {
        self.provenance_valid
    }

    #[cfg_attr(inventory_verus, verus_spec(result => ensures result == self.interval_spec()))]
    pub const fn evidence_interval(&self) -> Interval {
        self.interval
    }

    #[cfg_attr(inventory_verus, verus_spec(result => ensures result == self.scope_spec()))]
    pub const fn scope(&self) -> ScopeState {
        self.scope
    }

    pub const fn provenance(&self) -> [u8; 32] {
        self.provenance
    }

    #[cfg_attr(inventory_verus, verus_spec(result => ensures result == (
        self.interval_spec().start_ms == interval.start_ms
            && self.interval_spec().end_ms == interval.end_ms
    )))]
    fn matches_interval(&self, interval: Interval) -> bool {
        self.interval.start_ms == interval.start_ms && self.interval.end_ms == interval.end_ms
    }

    #[cfg(inventory_verus)]
    #[verus_spec(result => ensures
        result.identity_spec(check_id, subject),
        result.interval_spec() == interval,
        result.source_mask_spec() == source_mask,
        result.scope_spec() == scope,
        result.provenance_valid_spec() == provenance_valid,
        result.observed_attachment_spec() == observed_attachment,
        result.endpoint_inventory_spec() == endpoint_group_inventory,
        result.endpoint_inventory_empty_spec() == match endpoint_group_inventory {
            Some(inventory) => inventory.empty_spec(),
            None => false,
        },
    )]
    pub(crate) const fn witness(
        check_id: CheckId,
        subject: Subject<'a>,
        interval: Interval,
        source_mask: u8,
        scope: ScopeState,
        provenance_valid: bool,
        observed_attachment: Option<AttachmentState>,
        endpoint_group_inventory: Option<EndpointGroupInventoryEvidence>,
    ) -> Self {
        let result = Self {
            check_id,
            kind: subject.kind,
            account: subject.account,
            region: subject.region,
            resource_id: subject.resource_id,
            related: subject.related,
            interval,
            source_mask,
            scope,
            provenance: [1; 32],
            provenance_valid,
            observed_attachment,
            endpoint_group_inventory,
        };
        proof! {
            reveal(BoundObservation::endpoint_inventory_empty_spec);
            reveal(EndpointGroupInventoryEvidence::empty_spec);
            reveal(EndpointGroupInventoryEvidence::complete_spec);
            assert(result.endpoint_inventory_empty_spec() == match endpoint_group_inventory {
                Some(inventory) => inventory.empty_spec(),
                None => false,
            });
        }
        result
    }
}

#[cfg_attr(inventory_verus, verus_verify)]
impl BoundObservation<'_> {
    #[cfg_attr(inventory_verus, verus_spec(result => ensures result == self.observed_attachment_spec()))]
    pub const fn observed_attachment(&self) -> Option<AttachmentState> {
        self.observed_attachment
    }

    #[cfg_attr(inventory_verus, verus_spec(result => ensures result == self.provenance_valid_spec()))]
    pub const fn provenance_is_valid(&self) -> bool {
        self.provenance_valid
    }

    #[cfg_attr(inventory_verus, verus_spec(result => ensures result == self.endpoint_inventory_empty_spec()))]
    pub const fn endpoint_group_inventory_empty(&self) -> bool {
        match self.endpoint_group_inventory {
            Some(inventory) => inventory.is_empty(),
            None => false,
        }
    }

    #[cfg_attr(inventory_verus, verus_spec(result => ensures result == self.endpoint_inventory_has_listeners_spec()))]
    pub const fn endpoint_group_inventory_has_listeners(&self) -> bool {
        match self.endpoint_group_inventory {
            Some(inventory) => inventory.has_listeners(),
            None => false,
        }
    }

    #[cfg_attr(inventory_verus, verus_spec(result => ensures result == self.endpoint_inventory_has_items_spec()))]
    pub const fn endpoint_group_inventory_has_items(&self) -> bool {
        match self.endpoint_group_inventory {
            Some(inventory) => inventory.has_items(),
            None => false,
        }
    }
}

#[cfg(not(inventory_verus))]
#[derive(Clone, Copy)]
pub struct ObservationRecordFields {
    pub association_fields: Option<(FieldId, FieldId)>,
    pub accelerator_arn_field: Option<FieldId>,
    pub listener_arn_field: Option<FieldId>,
}

#[cfg_attr(inventory_verus, verus_verify)]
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
    if let Some(value) = value {
        hash_bytes(hasher, value.as_bytes());
    }
}

#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Copy)]
enum ParentIdentity {
    Subject,
    Firewall,
    VpcEndpoint,
    Listener,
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
    subject: Subject<'_>,
    records: Option<&[Observation]>,
    accelerator_arn_field: Option<FieldId>,
    listener_arn_field: Option<FieldId>,
    scopes: &[ScopeOutcomeEvidence<'_>],
) -> Option<EndpointGroupInventoryEvidence> {
    let records = records?;
    let accelerator_arn_field = accelerator_arn_field?;
    let listener_arn_field = listener_arn_field?;
    let mut listener_count = 0usize;
    let mut subject_listener_present = false;

    for listener in records.iter().filter(|record| {
        let key = record.key();
        key.account.as_str() == subject.account
            && key.region.as_str() == subject.region
            && key.kind.as_str() == "AWS::GlobalAccelerator::Listener"
    }) {
        let Some(ValueRef::Text(accelerator_arn)) = listener
            .record()
            .root()
            .get_field(accelerator_arn_field)
            .ok()
            .flatten()
        else {
            return None;
        };
        if accelerator_arn != subject.resource_id {
            continue;
        }
        listener_count = listener_count.checked_add(1)?;
        let listener_id = listener.key().id.as_str();
        subject_listener_present |= subject.related.listener_id == Some(listener_id);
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

    let mut endpoint_group_count = 0usize;
    let mut subject_endpoint_group_present = false;
    for endpoint_group in records.iter().filter(|record| {
        let key = record.key();
        key.account.as_str() == subject.account
            && key.region.as_str() == subject.region
            && key.kind.as_str() == "AWS::GlobalAccelerator::EndpointGroup"
    }) {
        let Some(ValueRef::Text(listener_arn)) = endpoint_group
            .record()
            .root()
            .get_field(listener_arn_field)
            .ok()
            .flatten()
        else {
            return None;
        };
        let mut belongs_to_accelerator = false;
        let mut listener_record_present = false;
        for listener in records.iter().filter(|record| {
            let key = record.key();
            key.account.as_str() == subject.account
                && key.region.as_str() == subject.region
                && key.kind.as_str() == "AWS::GlobalAccelerator::Listener"
                && key.id.as_str() == listener_arn
        }) {
            listener_record_present = true;
            let Some(ValueRef::Text(accelerator_arn)) = listener
                .record()
                .root()
                .get_field(accelerator_arn_field)
                .ok()
                .flatten()
            else {
                return None;
            };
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
            endpoint_group_count = endpoint_group_count.checked_add(1)?;
            subject_endpoint_group_present |=
                subject.related.endpoint_group_id == Some(endpoint_group.key().id.as_str());
        }
    }
    if subject.related.endpoint_group_id.is_some() && !subject_endpoint_group_present {
        return None;
    }
    Some(EndpointGroupInventoryEvidence::from_validated_counts(
        listener_count,
        child_scope_count,
        endpoint_group_count,
    ))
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
fn firewall_attachment_from_records(
    subject: Subject<'_>,
    scope: ScopeState,
    records: &[Observation],
    firewall_arn_field: FieldId,
    vpc_endpoint_id_field: FieldId,
) -> Option<AttachmentState> {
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
                let root = record.record().root();
                let firewall_arn = match root.get_field(firewall_arn_field).ok()?? {
                    ValueRef::Text(value) => value,
                    _ => return None,
                };
                let association_endpoint = match root.get_field(vpc_endpoint_id_field).ok()?? {
                    ValueRef::Text(value) => value,
                    _ => return None,
                };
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
    Some(if associated {
        AttachmentState::Attached
    } else {
        AttachmentState::Unattached
    })
}

fn parent_id<'a>(subject: Subject<'a>, parent: ParentIdentity) -> Option<&'a str> {
    match parent {
        ParentIdentity::Subject => Some(subject.resource_id),
        ParentIdentity::Firewall => subject.related.firewall_id,
        ParentIdentity::VpcEndpoint => subject.related.vpc_endpoint_id,
        ParentIdentity::Listener => subject.related.listener_id,
    }
}

#[cfg(not(inventory_verus))]
fn parent_is_valid(subject: Subject<'_>, spec: SourceSpec, parent: Option<&ResourceKey>) -> bool {
    let (Some(parent), Some(expected_id)) = (parent, parent_id(subject, spec.parent)) else {
        return false;
    };
    parent.account.as_str() == subject.account
        && parent.region.as_str() == subject.region
        && parent.kind.as_str() == spec.kind
        && parent.id.as_str() == expected_id
}

#[cfg_attr(inventory_verus, verus_verify)]
pub const fn required_source_mask(check_id: CheckId) -> u8 {
    match check_id {
        CheckId::FirewallEndpoint => 7,
        CheckId::Accelerator => 15,
    }
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures result == 7))]
pub const fn required_source_mask_for_subject(check_id: CheckId, _subject: Subject<'_>) -> u8 {
    match check_id {
        CheckId::Accelerator => 7,
        CheckId::FirewallEndpoint => 7,
    }
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    subject.is_some() ==> result == 7
))]
fn expected_source_mask(check_id: CheckId, subject: Option<Subject<'_>>) -> u8 {
    match subject {
        Some(subject) => required_source_mask_for_subject(check_id, subject),
        None => required_source_mask(check_id),
    }
}

#[cfg_attr(inventory_verus, verus_verify)]
fn sources_for_subject(check_id: CheckId, _subject: Subject<'_>) -> &'static [&'static str] {
    match check_id {
        CheckId::Accelerator => &[
            "global-accelerator:ListAccelerators",
            "global-accelerator:DescribeAccelerator",
            "global-accelerator:ListListeners",
        ],
        _ => policy(check_id).sources(),
    }
}

#[cfg(inventory_verus)]
verus! {

pub open spec fn valid_absolute_interval_spec(policy: Policy, interval: Interval) -> bool {
    interval.start_ms >= 0 && interval.end_ms > interval.start_ms && interval.end_ms as int
        - interval.start_ms as int == policy.lookback_ms as int
}

}
#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures result == valid_absolute_interval_spec(policy, interval)))]
pub fn valid_absolute_interval(policy: Policy, interval: Interval) -> bool {
    interval.start_ms >= 0
        && interval.end_ms > interval.start_ms
        && i128::from(interval.end_ms).checked_sub(i128::from(interval.start_ms))
            == Some(i128::from(policy.lookback_ms))
}

#[cfg(not(inventory_verus))]
impl<'a> ObservationEvidence<'a> {
    pub fn from_scopes(
        check_id: CheckId,
        subject: Subject<'a>,
        interval: Interval,
        scopes: &[ScopeOutcomeEvidence<'_>],
    ) -> Self {
        Self::from_scopes_inner(
            check_id,
            subject,
            interval,
            scopes,
            None,
            ObservationRecordFields {
                association_fields: None,
                accelerator_arn_field: None,
                listener_arn_field: None,
            },
        )
    }

    pub fn from_scopes_with_records(
        check_id: CheckId,
        subject: Subject<'a>,
        interval: Interval,
        scopes: &[ScopeOutcomeEvidence<'_>],
        records: &[Observation],
        record_fields: ObservationRecordFields,
    ) -> Self {
        Self::from_scopes_inner(
            check_id,
            subject,
            interval,
            scopes,
            Some(records),
            record_fields,
        )
    }

    fn from_scopes_inner(
        check_id: CheckId,
        subject: Subject<'a>,
        interval: Interval,
        scopes: &[ScopeOutcomeEvidence<'_>],
        records: Option<&[Observation]>,
        record_fields: ObservationRecordFields,
    ) -> Self {
        let policy = policy(check_id);
        if !valid_absolute_interval(policy, interval) {
            return Self::Rejected(ObservationRejection::InvalidInterval);
        }
        if !related_path_valid(check_id, subject) {
            return Self::Rejected(ObservationRejection::InvalidSource);
        }
        let required_sources = sources_for_subject(check_id, subject);
        let expected = required_source_mask_for_subject(check_id, subject);
        #[cfg(not(inventory_verus))]
        let endpoint_group_inventory = if check_id == CheckId::Accelerator {
            let Some(inventory) = records_have_complete_endpoint_group_scopes(
                subject,
                records,
                record_fields.accelerator_arn_field,
                record_fields.listener_arn_field,
                scopes,
            ) else {
                return Self::Rejected(ObservationRejection::MissingScope);
            };
            Some(inventory)
        } else {
            None
        };
        let listener_scope_count = if check_id == CheckId::Accelerator {
            scopes
                .iter()
                .filter(|evidence| evidence.scope().operation().as_str() == "ListEndpointGroups")
                .count()
        } else {
            0
        };
        if required_sources.len().checked_add(listener_scope_count) != Some(scopes.len()) {
            return Self::Rejected(ObservationRejection::MissingSource);
        }
        let mut seen = 0u8;
        let mut scope_state = ScopeState::Complete;
        for evidence in scopes {
            let scope = evidence.scope();
            if check_id == CheckId::Accelerator
                && scope.operation().as_str() == "ListEndpointGroups"
            {
                continue;
            }
            let Some(spec) = source_spec(
                check_id,
                scope.service().as_str(),
                scope.operation().as_str(),
            ) else {
                return Self::Rejected(ObservationRejection::InvalidSource);
            };
            if scope.account().as_str() != subject.account
                || scope.region().as_str() != subject.region
                || scope.service().as_str() != spec.service
            {
                return Self::Rejected(ObservationRejection::InvalidSource);
            }
            if !parent_is_valid(subject, spec, scope.parent()) {
                return Self::Rejected(ObservationRejection::InvalidSource);
            }
            if expected & spec.bit == 0 || seen & spec.bit != 0 {
                return Self::Rejected(ObservationRejection::InvalidSource);
            }
            let Some(context) = scope.context() else {
                return Self::Rejected(ObservationRejection::InvalidProvenance);
            };
            if evidence.evidence_source().len() != 32
                || evidence.evidence_source() != &context.as_bytes()[..]
            {
                return Self::Rejected(ObservationRejection::InvalidProvenance);
            }
            match evidence.outcome() {
                ScopeOutcome::Complete => {}
                ScopeOutcome::Partial => {
                    if scope_state == ScopeState::Complete {
                        scope_state = ScopeState::Partial;
                    }
                }
                _ => scope_state = ScopeState::Unknown,
            }
            seen |= spec.bit;
        }
        if seen != expected {
            return Self::Rejected(ObservationRejection::MissingSource);
        }
        if check_id == CheckId::Accelerator && scope_state != ScopeState::Complete {
            return Self::Rejected(ObservationRejection::MissingScope);
        }
        let observed_attachment = if check_id == CheckId::FirewallEndpoint {
            match (record_fields.association_fields, records) {
                (Some((firewall_arn_field, vpc_endpoint_id_field)), Some(records)) => {
                    firewall_attachment_from_records(
                        subject,
                        scope_state,
                        records,
                        firewall_arn_field,
                        vpc_endpoint_id_field,
                    )
                }
                _ => None,
            }
        } else {
            None
        };

        let mut hasher = blake3::Hasher::new();
        hash_bytes(&mut hasher, b"aws-inventory-v2/wnetwork04/observation/v7\0");
        hash_bytes(&mut hasher, check_id.stable_id().as_bytes());
        hash_bytes(&mut hasher, subject.account.as_bytes());
        hash_bytes(&mut hasher, subject.region.as_bytes());
        hash_bytes(&mut hasher, subject.kind.aws_kind().as_bytes());
        hash_bytes(&mut hasher, subject.resource_id.as_bytes());
        match endpoint_group_inventory {
            Some(inventory) => {
                hash_bytes(&mut hasher, b"endpoint-group-inventory\0");
                hash_bytes(
                    &mut hasher,
                    &u128::try_from(inventory.listeners)
                        .unwrap_or(u128::MAX)
                        .to_le_bytes(),
                );
                hash_bytes(
                    &mut hasher,
                    &u128::try_from(inventory.complete_endpoint_group_scopes)
                        .unwrap_or(u128::MAX)
                        .to_le_bytes(),
                );
                hash_bytes(
                    &mut hasher,
                    &u128::try_from(inventory.endpoint_groups)
                        .unwrap_or(u128::MAX)
                        .to_le_bytes(),
                );
            }
            None => hash_bytes(&mut hasher, b"endpoint-group-inventory-missing\0"),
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
        for source in required_sources {
            let Some((service, operation)) = source.split_once(':') else {
                return Self::Rejected(ObservationRejection::InvalidSource);
            };
            let Some(evidence) = scopes.iter().find(|evidence| {
                let scope = evidence.scope();
                scope.service().as_str() == service && scope.operation().as_str() == operation
            }) else {
                return Self::Rejected(ObservationRejection::MissingSource);
            };
            let scope = evidence.scope();
            let parent = scope.parent();
            hash_bytes(&mut hasher, scope.service().as_str().as_bytes());
            hash_bytes(&mut hasher, scope.operation().as_str().as_bytes());
            match parent {
                Some(parent) => {
                    hash_bytes(&mut hasher, b"parent\0");
                    hash_bytes(&mut hasher, parent.account.as_str().as_bytes());
                    hash_bytes(&mut hasher, parent.region.as_str().as_bytes());
                    hash_bytes(&mut hasher, parent.kind.as_str().as_bytes());
                    hash_bytes(&mut hasher, parent.id.as_str().as_bytes());
                }
                None => hash_bytes(&mut hasher, b"no-parent\0"),
            }
            hash_bytes(&mut hasher, evidence.outcome().as_str().as_bytes());
            hash_bytes(&mut hasher, evidence.evidence_source());
        }
        Self::Bound(BoundObservation {
            check_id,
            kind: subject.kind,
            account: subject.account,
            region: subject.region,
            resource_id: subject.resource_id,
            related: subject.related,
            interval,
            source_mask: seen,
            scope: scope_state,
            provenance: *hasher.finalize().as_bytes(),
            provenance_valid: true,
            observed_attachment,
            endpoint_group_inventory,
        })
    }
}

#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PriceRejection {
    InvalidUnit,
    InvalidPrice,
}

#[cfg_attr(inventory_verus, verus_verify)]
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

#[cfg(inventory_verus)]
verus! {

impl<'a> BoundPrice<'a> {

    pub closed spec fn interval_spec(&self) -> Interval {
        self.interval
    }

    pub closed spec fn amount_spec(&self) -> i128 {
        self.amount
    }

    pub closed spec fn quantity_scaled_spec(&self) -> i128 {
        self.quantity_scaled
    }

    pub closed spec fn rate_scaled_spec(&self) -> i128 {
        self.rate_scaled
    }

    pub closed spec fn unit_valid_spec(&self) -> bool {
        self.unit_valid
    }

    pub closed spec fn amount_valid_spec(&self) -> bool {
        self.amount_valid
    }

    pub closed spec fn effective_start_ms_spec(&self) -> i64 {
        self.effective_start_ms
    }

    pub closed spec fn effective_end_ms_spec(&self) -> Option<i64> {
        self.effective_end_ms
    }

    pub closed spec fn identity_spec(&self, check_id: CheckId, subject: Subject<'a>) -> bool {
        self.check_id == check_id && self.kind == subject.kind && self.account@ == subject.account@
            && self.region@ == subject.region@ && self.resource_id@ == subject.resource_id@
    }

}

}
#[cfg_attr(inventory_verus, verus_verify)]
impl<'a> BoundPrice<'a> {
    #[cfg(not(inventory_verus))]
    pub fn matches_identity(&self, check_id: CheckId, subject: Subject<'a>) -> bool {
        self.check_id.eq(&check_id)
            && self.kind == subject.kind
            && self.account.eq(subject.account)
            && self.region.eq(subject.region)
            && self.resource_id.eq(subject.resource_id)
    }

    pub const fn amount(&self) -> i128 {
        self.amount
    }

    pub const fn quantity_scaled(&self) -> i128 {
        self.quantity_scaled
    }

    pub const fn rate_scaled(&self) -> i128 {
        self.rate_scaled
    }

    pub const fn rate_date_key(&self) -> i32 {
        self.rate_date_key
    }

    pub const fn effective_start_ms(&self) -> i64 {
        self.effective_start_ms
    }

    pub const fn effective_end_ms(&self) -> Option<i64> {
        self.effective_end_ms
    }

    pub const fn source_sha256(&self) -> &[u8; 32] {
        &self.source_sha256
    }

    pub const fn source_row(&self) -> usize {
        self.source_row
    }

    #[cfg(inventory_verus)]
    #[verus_spec(result => ensures result == self.identity_spec(check_id, subject))]
    pub fn matches_identity(&self, check_id: CheckId, subject: Subject<'a>) -> bool {
        let account_matches = same_resource_id(self.account, subject.account);
        let region_matches = same_resource_id(self.region, subject.region);
        let resource_matches = same_resource_id(self.resource_id, subject.resource_id);
        let matches_identity = self.check_id == check_id
            && self.kind == subject.kind
            && account_matches
            && region_matches
            && resource_matches;
        proof! {
            assert(account_matches == (self.account@ == subject.account@));
            assert(region_matches == (self.region@ == subject.region@));
            assert(resource_matches == (self.resource_id@ == subject.resource_id@));
            assert(matches_identity == self.identity_spec(check_id, subject)) by {
                reveal(BoundPrice::identity_spec);
            }
        }
        matches_identity
    }

    #[cfg_attr(inventory_verus, verus_spec(result => ensures result == (
        self.interval_spec().start_ms == interval.start_ms
            && self.interval_spec().end_ms == interval.end_ms
    )))]
    fn matches_interval(&self, interval: Interval) -> bool {
        self.interval.start_ms == interval.start_ms && self.interval.end_ms == interval.end_ms
    }

    #[cfg_attr(inventory_verus, verus_spec(result => ensures result == (
        self.effective_start_ms_spec() <= interval.start_ms
            && match self.effective_end_ms_spec() {
                Some(end) => interval.end_ms <= end,
                None => true,
            }
    )))]
    fn rate_covers(&self, interval: Interval) -> bool {
        self.effective_start_ms <= interval.start_ms
            && match self.effective_end_ms {
                Some(end) => interval.end_ms <= end,
                None => true,
            }
    }

    #[cfg(inventory_verus)]
    #[verus_spec(result => ensures
        result.identity_spec(check_id, subject),
        result.interval_spec() == interval,
        result.amount_spec() == amount,
        result.quantity_scaled_spec() == quantity_scaled,
        result.rate_scaled_spec() == rate_scaled,
        result.unit_valid_spec() == unit_valid,
        result.amount_valid_spec() == amount_valid,
        result.effective_start_ms_spec() == effective_start_ms,
        result.effective_end_ms_spec() == effective_end_ms,
    )]
    pub(crate) const fn witness(
        check_id: CheckId,
        subject: Subject<'a>,
        interval: Interval,
        amount: i128,
        quantity_scaled: i128,
        rate_scaled: i128,
        unit_valid: bool,
        amount_valid: bool,
        effective_start_ms: i64,
        effective_end_ms: Option<i64>,
    ) -> Self {
        Self {
            check_id,
            kind: subject.kind,
            account: subject.account,
            region: subject.region,
            resource_id: subject.resource_id,
            interval,
            amount,
            quantity_scaled,
            rate_scaled,
            rate_date_key: 20_260_101,
            effective_start_ms,
            effective_end_ms,
            source_sha256: [2; 32],
            source_row: 1,
            unit_valid,
            amount_valid,
        }
    }
}

#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PriceEvidence<'a> {
    MissingQuantity,
    MissingPrice,
    Rejected(PriceRejection),
    Bound(BoundPrice<'a>),
}

#[cfg_attr(inventory_verus, verus_verify)]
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

#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct PricedComponent<'a> {
    check_id: CheckId,
    subject: Subject<'a>,
    interval: Interval,
    price: BoundPrice<'a>,
}

#[cfg_attr(inventory_verus, verus_verify)]
impl<'a> PricedComponent<'a> {
    pub const fn check_id(&self) -> CheckId {
        self.check_id
    }

    pub const fn amount(&self) -> i128 {
        self.price.amount
    }

    pub const fn quantity_scaled(&self) -> i128 {
        self.price.quantity_scaled
    }

    pub const fn rate_scaled(&self) -> i128 {
        self.price.rate_scaled
    }

    pub const fn rate_date_key(&self) -> i32 {
        self.price.rate_date_key
    }

    pub const fn effective_start_ms(&self) -> i64 {
        self.price.effective_start_ms
    }

    pub const fn effective_end_ms(&self) -> Option<i64> {
        self.price.effective_end_ms
    }

    pub const fn source_sha256(&self) -> &[u8; 32] {
        &self.price.source_sha256
    }

    pub const fn source_row(&self) -> usize {
        self.price.source_row
    }

    pub const fn subject(&self) -> Subject<'a> {
        self.subject
    }

    pub const fn interval(&self) -> Interval {
        self.interval
    }
}

#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CleanupGuidance<'a> {
    Allowed(&'a str),
    Blocked(ProtectionBlock),
    Withheld,
}

#[cfg_attr(inventory_verus, verus_verify)]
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

#[cfg(inventory_verus)]
verus! {

    pub open spec fn assessment_decision_spec(check_id: CheckId, input: CoreInput) -> CoreDecision {
    super::decision::evaluate_spec(super::decision::policy_spec(check_id), input)
}

impl<'a> Assessment<'a> {
    pub closed spec fn check_id_spec(&self) -> CheckId {
        self.check_id
    }

    pub closed spec fn decision_ref_spec(&self) -> CoreDecision {
        self.decision
    }

    pub closed spec fn evaluation_spec(&self) -> CoreInput {
        self.evaluation
    }

    pub closed spec fn decision_mapping_spec(&self) -> bool {
        self.decision == assessment_decision_spec(self.check_id, self.evaluation)
    }

}

}
#[cfg_attr(inventory_verus, verus_verify)]
impl<'a> Assessment<'a> {
    #[cfg(inventory_verus)]
    #[verus_spec(result => requires self.decision_mapping_spec(), ensures
        result.0 == self.check_id_spec()
            && result.1 == self.evaluation_spec()
            && result.2 == assessment_decision_spec(result.0, result.1)
    )]
    pub fn core_view(&self) -> (CheckId, CoreInput, CoreDecision) {
        #[cfg(inventory_verus)]
        proof! {
            reveal(Assessment::check_id_spec);
            reveal(Assessment::evaluation_spec);
            reveal(Assessment::decision_ref_spec);
        }
        (self.check_id, self.evaluation, self.decision)
    }

    #[cfg(inventory_verus)]
    #[verus_spec(result => ensures result == self.evaluation_spec())]
    pub fn core_input(&self) -> CoreInput {
        #[cfg(inventory_verus)]
        proof! { reveal(Assessment::evaluation_spec); }
        self.evaluation
    }

    #[cfg(inventory_verus)]
    #[verus_spec(result => ensures result == self.check_id_spec())]
    pub fn check_id(&self) -> CheckId {
        #[cfg(inventory_verus)]
        proof! { reveal(Assessment::check_id_spec); }
        self.check_id
    }

    #[cfg(not(inventory_verus))]
    pub const fn check_id(&self) -> CheckId {
        self.check_id
    }

    pub const fn stable_id(&self) -> &'static str {
        self.check_id.stable_id()
    }

    pub const fn subject(&self) -> Option<Subject<'a>> {
        self.subject
    }

    pub const fn signal(&self) -> Option<Signal> {
        self.signal
    }

    pub const fn interval(&self) -> Option<Interval> {
        self.interval
    }

    #[cfg(inventory_verus)]
    #[verus_spec(result => requires self.decision_mapping_spec(), ensures
        result == assessment_decision_spec(self.check_id_spec(), self.evaluation_spec())
    )]
    pub fn decision(&self) -> CoreDecision {
        #[cfg(inventory_verus)]
        proof! {
            reveal(Assessment::decision_ref_spec);
            reveal(Assessment::check_id_spec);
            reveal(Assessment::evaluation_spec);
            reveal(assessment_decision_spec);
        }
        self.decision
    }

    #[cfg(not(inventory_verus))]
    pub const fn decision(&self) -> CoreDecision {
        self.decision
    }

    #[cfg(inventory_verus)]
    pub fn decision_ref(&self) -> CoreDecision {
        self.decision
    }

    #[cfg(not(inventory_verus))]
    pub const fn decision_ref(&self) -> CoreDecision {
        self.decision
    }

    pub const fn cleanup_guidance(&self) -> CleanupGuidance<'a> {
        self.cleanup_guidance
    }

    pub fn sources(&self) -> &'static [&'static str] {
        let expected = expected_source_mask(self.check_id, self.subject);
        match self.observation {
            Some(ObservationEvidence::Bound(observation))
                if observation.source_mask == expected =>
            {
                match self.subject {
                    Some(subject) => sources_for_subject(self.check_id, subject),
                    None => policy(self.check_id).sources(),
                }
            }
            _ => &[],
        }
    }

    #[cfg(inventory_verus)]
    #[verus_spec(result => ensures result == assessment_provenance_spec(*self))]
    pub fn provenance(&self) -> Option<[u8; 32]> {
        match self.observation {
            Some(ObservationEvidence::Bound(observation)) if observation.provenance_valid => {
                Some(observation.provenance)
            }
            _ => None,
        }
    }

    #[cfg(not(inventory_verus))]
    pub fn provenance(&self) -> Option<[u8; 32]> {
        match self.observation {
            Some(ObservationEvidence::Bound(observation)) if observation.provenance_valid => {
                Some(observation.provenance())
            }
            _ => None,
        }
    }

    #[cfg_attr(inventory_verus, verus_spec(result => requires self.decision_mapping_spec()))]
    pub fn component(&self) -> Option<PricedComponent<'a>> {
        let amount = match self.decision {
            CoreDecision::Priced { amount } | CoreDecision::BelowThreshold { amount } => amount,
            CoreDecision::CredibleZero => 0,
            _ => return None,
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

    #[cfg_attr(inventory_verus, verus_spec(result => requires self.decision_mapping_spec()))]
    pub fn savings(&self) -> Option<i128> {
        match (savings_amount(self.decision), self.component()) {
            (Some(amount), Some(component)) if component.amount() == amount => Some(amount),
            _ => None,
        }
    }
}

#[cfg_attr(inventory_verus, verus_verify)]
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

#[cfg_attr(inventory_verus, verus_verify)]
pub const fn policy_for_kind(kind: NetworkKind) -> Option<Policy> {
    match kind {
        NetworkKind::FirewallEndpoint => Some(super::decision::FIREWALL_POLICY),
        NetworkKind::Accelerator => Some(super::decision::ACCELERATOR_POLICY),
        NetworkKind::Other => None,
    }
}

#[cfg(inventory_verus)]
verus! {

pub closed spec fn assessment_provenance_spec(assessment: Assessment) -> Option<[u8; 32]> {
    match assessment.observation {
        Some(ObservationEvidence::Bound(observation)) if observation.provenance_valid => {
            Some(observation.provenance)
        },
        _ => None,
    }
}

pub open spec fn bound_provenance_valid_spec(observation: BoundObservation) -> bool {
    observation.provenance_valid_spec()
}

pub open spec fn core_interval_spec(
    policy: Policy,
    interval: Option<Interval>,
    observation: Option<ObservationEvidence>,
    price: Option<PriceEvidence>,
) -> Option<CoreInterval> {
    match interval {
        None => None,
        Some(interval) => {
            let observation_mismatch = match observation {
                Some(ObservationEvidence::Bound(observation)) => {
                    observation.interval_spec().start_ms != interval.start_ms
                        || observation.interval_spec().end_ms != interval.end_ms
                }
                Some(ObservationEvidence::Rejected(ObservationRejection::InvalidInterval)) => true,
                _ => false,
            };
            let price_mismatch = match price {
                Some(PriceEvidence::Bound(price)) => {
                    price.interval_spec().start_ms != interval.start_ms
                        || price.interval_spec().end_ms != interval.end_ms
                }
                _ => false,
            };
            if !valid_absolute_interval_spec(policy, interval) || observation_mismatch || price_mismatch {
                Some(CoreInterval { start_ms: 0, end_ms: 0 })
            } else {
                Some(CoreInterval { start_ms: interval.start_ms, end_ms: interval.end_ms })
            }
        }
    }
}

pub open spec fn core_input_spec(evidence: NetworkEvidence) -> CoreInput {
    let policy = super::decision::policy_spec(evidence.check_id);
    let (source, provenance, scope) = observation_states_spec(
        evidence.check_id,
        evidence.subject,
        evidence.observation,
    );
    let signal = effective_signal_spec(evidence, source, provenance, scope);
    let (quantity, price, amount) = price_states_spec(
        evidence.check_id,
        evidence.subject,
        evidence.interval,
        evidence.price,
    );
    CoreInput {
        subject_present: match evidence.subject {
            Some(subject) => nonempty_spec(subject.account)
                && nonempty_spec(subject.region)
                && nonempty_spec(subject.resource_id),
            None => false,
        },
        kind: match evidence.subject {
            Some(subject) => subject.kind,
            None => NetworkKind::Other,
        },
        signal: match signal {
            Some(signal) => Some(core_signal_spec(signal)),
            None => None,
        },
        source,
        provenance,
        interval: core_interval_spec(
            policy,
            evidence.interval,
            evidence.observation,
            evidence.price,
        ),
        scope,
        protection: evidence.protection,
        quantity,
        price,
        amount,
    }
}

pub open spec fn observation_states_spec(
    check_id: CheckId,
    subject: Option<Subject>,
    observation: Option<ObservationEvidence>,
) -> (EvidenceState, EvidenceState, Option<ScopeState>) {
    (
        observation_source_spec(check_id, subject, observation),
        observation_provenance_spec(check_id, subject, observation),
        observation_scope_spec(observation),
    )
}

pub open spec fn effective_signal_spec(
    evidence: NetworkEvidence,
    source: EvidenceState,
    provenance: EvidenceState,
    scope: Option<ScopeState>,
) -> Option<Signal> {
    if evidence.check_id == CheckId::FirewallEndpoint {
        if source != EvidenceState::Valid || provenance != EvidenceState::Valid
            || scope != Some(ScopeState::Complete)
        {
            Some(Signal::Firewall(AttachmentState::Unknown))
        } else {
            match evidence.observation {
                Some(ObservationEvidence::Bound(observation)) => Some(Signal::Firewall(
                    match observation.observed_attachment_spec() {
                        Some(attachment) => attachment,
                        None => AttachmentState::Unknown,
                    },
                )),
                _ => Some(Signal::Firewall(AttachmentState::Unknown)),
            }
        }
    } else if evidence.check_id == CheckId::Accelerator {
        if source != EvidenceState::Valid || provenance != EvidenceState::Valid
            || scope != Some(ScopeState::Complete)
        {
            Some(Signal::Accelerator(AcceleratorState::Unknown))
        } else {
            match evidence.observation {
                Some(ObservationEvidence::Bound(observation)) => {
                    if observation.endpoint_inventory_has_listeners_spec()
                        || observation.endpoint_inventory_has_items_spec()
                    {
                        Some(Signal::Accelerator(AcceleratorState::Active))
                    } else if observation.endpoint_inventory_empty_spec() {
                        Some(Signal::Accelerator(AcceleratorState::Unused))
                    } else {
                        Some(Signal::Accelerator(AcceleratorState::Unknown))
                    }
                },
                _ => Some(Signal::Accelerator(AcceleratorState::Unknown)),
            }
        }
    } else {
        evidence.signal
    }
}

pub open spec fn core_signal_spec(signal: Signal) -> CoreSignal {
    match signal {
        Signal::Firewall(state) => CoreSignal {
            kind: NetworkKind::FirewallEndpoint,
            state: match state {
                AttachmentState::Unattached => SignalState::Unattached,
                AttachmentState::Attached => SignalState::Attached,
                AttachmentState::Unknown => SignalState::Unknown,
            },
        },
        Signal::Accelerator(state) => CoreSignal {
            kind: NetworkKind::Accelerator,
            state: match state {
                AcceleratorState::Unused => SignalState::Unused,
                AcceleratorState::Active => SignalState::Active,
                AcceleratorState::Unknown => SignalState::Unknown,
            },
        },
    }
}

pub open spec fn price_states_spec(
    check_id: CheckId,
    subject: Option<Subject>,
    interval: Option<Interval>,
    price_evidence: Option<PriceEvidence>,
) -> (QuantityState, PriceState, Option<i128>) {
    match price_evidence {
        None | Some(PriceEvidence::MissingPrice) => {
            (QuantityState::Valid, PriceState::Missing, None)
        },
        Some(PriceEvidence::MissingQuantity) => (QuantityState::Missing, PriceState::Missing, None),
        Some(PriceEvidence::Rejected(PriceRejection::InvalidUnit)) => {
            (QuantityState::InvalidUnit, PriceState::Invalid, None)
        },
        Some(PriceEvidence::Rejected(PriceRejection::InvalidPrice)) => {
            (QuantityState::Valid, PriceState::Invalid, None)
        },
        Some(PriceEvidence::Bound(price)) => {
            if !price.unit_valid_spec() {
                (QuantityState::InvalidUnit, PriceState::Invalid, Some(price.amount_spec()))
            } else {
                let identity = match subject {
                    Some(subject) => price_identity_spec(price, check_id, subject),
                    None => false,
                };
                let interval_matches = match interval {
                    Some(interval) => price_interval_matches_spec(price, interval),
                    None => false,
                };
                let amount = price.amount_spec();
                let quantity = price.quantity_scaled_spec();
                let rate = price.rate_scaled_spec();
                (
                    QuantityState::Valid,
                    if identity && interval_matches && price.amount_valid_spec()
                        && amount >= 0 && quantity >= 0 && rate >= 0
                    {
                        PriceState::Valid
                    } else {
                        PriceState::Invalid
                    },
                    Some(amount),
                )
            }
        },
    }
}

pub open spec fn price_identity_spec(
    price: BoundPrice,
    check_id: CheckId,
    subject: Subject,
) -> bool {
    price.identity_spec(check_id, subject)
}

pub open spec fn price_interval_matches_spec(price: BoundPrice, interval: Interval) -> bool {
    price.interval_spec().start_ms == interval.start_ms
        && price.interval_spec().end_ms == interval.end_ms
        && price.effective_start_ms_spec() <= interval.start_ms
        && match price.effective_end_ms_spec() {
            Some(end) => end >= interval.end_ms,
            None => true,
        }
}

pub open spec fn source_mask_for_subject_spec(check_id: CheckId, subject: Subject) -> u8 {
    match check_id {
        CheckId::FirewallEndpoint => 7,
        CheckId::Accelerator => 7,
    }
}

pub open spec fn observation_source_spec(
    check_id: CheckId,
    subject: Option<Subject>,
    observation: Option<ObservationEvidence>,
) -> EvidenceState {
    match observation {
        None => EvidenceState::Missing,
        Some(ObservationEvidence::MissingProvenance) => EvidenceState::Valid,
        Some(ObservationEvidence::Rejected(ObservationRejection::MissingSource)) => EvidenceState::Missing,
        Some(ObservationEvidence::Rejected(ObservationRejection::InvalidSource)) => EvidenceState::Invalid,
        Some(ObservationEvidence::Rejected(ObservationRejection::MissingScope))
        | Some(ObservationEvidence::Rejected(ObservationRejection::InvalidProvenance))
        | Some(ObservationEvidence::Rejected(ObservationRejection::InvalidInterval)) => EvidenceState::Valid,
        Some(ObservationEvidence::Bound(observation)) => {
            let related_valid = match subject {
                Some(subject) => related_path_valid_spec(check_id, subject),
                None => false,
            };
            let source_mask_matches = match subject {
                Some(subject) => {
                    observation.source_mask_spec() == source_mask_for_subject_spec(check_id, subject)
                }
                None => false,
            };
            if related_valid && source_mask_matches {
                EvidenceState::Valid
            } else {
                EvidenceState::Invalid
            }
        }
    }
}

pub open spec fn observation_provenance_spec(
    check_id: CheckId,
    subject: Option<Subject>,
    observation: Option<ObservationEvidence>,
) -> EvidenceState {
    match observation {
        None => EvidenceState::Missing,
        Some(ObservationEvidence::MissingProvenance) => EvidenceState::Missing,
        Some(ObservationEvidence::Rejected(ObservationRejection::MissingSource)) => EvidenceState::Missing,
        Some(ObservationEvidence::Rejected(ObservationRejection::MissingScope)) => EvidenceState::Valid,
        Some(ObservationEvidence::Rejected(ObservationRejection::InvalidSource)) => EvidenceState::Missing,
        Some(ObservationEvidence::Rejected(ObservationRejection::InvalidProvenance)) => EvidenceState::Invalid,
        Some(ObservationEvidence::Rejected(ObservationRejection::InvalidInterval)) => EvidenceState::Valid,
        Some(ObservationEvidence::Bound(observation)) => {
            if bound_provenance_valid_spec(observation) {
                match subject {
                    Some(subject) if bound_observation_identity_spec(observation, check_id, subject) => EvidenceState::Valid,
                    _ => EvidenceState::Invalid,
                }
            } else {
                EvidenceState::Invalid
            }
        }
    }
}

pub open spec fn observation_scope_spec(
    observation: Option<ObservationEvidence>,
) -> Option<ScopeState> {
    match observation {
        None => None,
        Some(ObservationEvidence::MissingProvenance) => Some(ScopeState::Complete),
        Some(ObservationEvidence::Rejected(ObservationRejection::MissingSource))
        | Some(ObservationEvidence::Rejected(ObservationRejection::InvalidSource))
        | Some(ObservationEvidence::Rejected(ObservationRejection::MissingScope)) => None,
        Some(ObservationEvidence::Rejected(ObservationRejection::InvalidProvenance))
        | Some(ObservationEvidence::Rejected(ObservationRejection::InvalidInterval)) => {
            Some(ScopeState::Complete)
        }
        Some(ObservationEvidence::Bound(observation)) => Some(observation.scope_spec()),
    }
}

pub open spec fn nonempty_spec(value: &str) -> bool {
    value.len() > 0
}
pub open spec fn related_path_valid_spec(check_id: CheckId, subject: Subject) -> bool {
    match check_id {
        CheckId::Accelerator => subject.related.listener_id.is_some()
            || subject.related.endpoint_group_id.is_none(),
        _ => true,
    }
}

pub open spec fn bound_observation_identity_spec(
    observation: BoundObservation,
    check_id: CheckId,
    subject: Subject,
) -> bool {
    observation.identity_spec(check_id, subject)
}

closed spec fn bound_price_identity_spec(
    price: BoundPrice,
    check_id: CheckId,
    subject: Subject,
) -> bool {
    price.check_id == check_id && price.kind == subject.kind && price.account@ == subject.account@
        && price.region@ == subject.region@ && price.resource_id@ == subject.resource_id@
}

}
#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    result.0 == observation_source_spec(check_id, subject, observation),
    result.1 == observation_provenance_spec(check_id, subject, observation),
    result.2 == observation_scope_spec(observation),
))]
fn observation_states(
    check_id: CheckId,
    subject: Option<Subject<'_>>,
    observation: Option<ObservationEvidence<'_>>,
) -> (EvidenceState, EvidenceState, Option<ScopeState>) {
    let result = match observation {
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
        Some(ObservationEvidence::Bound(observation)) => {
            let related_valid = match subject {
                Some(subject) => related_path_valid(check_id, subject),
                None => false,
            };
            let source = if related_valid
                && observation.source_mask == expected_source_mask(check_id, subject)
            {
                EvidenceState::Valid
            } else {
                EvidenceState::Invalid
            };
            let provenance = if observation.is_provenance_valid() {
                match subject {
                    Some(subject) if observation.matches_identity(check_id, subject) => {
                        EvidenceState::Valid
                    }
                    _ => EvidenceState::Invalid,
                }
            } else {
                EvidenceState::Invalid
            };
            (source, provenance, Some(observation.scope()))
        }
    };
    #[cfg(inventory_verus)]
    proof! {
        reveal(observation_source_spec);
        reveal(observation_provenance_spec);
        reveal(observation_scope_spec);
        reveal(BoundObservation::scope_spec);
        reveal(BoundObservation::provenance_valid_spec);
        reveal(BoundObservation::identity_spec);
        reveal(bound_observation_identity_spec);
        reveal(related_resources_identity_spec);
        assert(result.0 == observation_source_spec(check_id, subject, observation));
        assert(result.1 == observation_provenance_spec(check_id, subject, observation));
        assert(result.2 == observation_scope_spec(observation));
    }
    result
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures result == core_interval_spec(policy, interval, observation, price)))]
fn core_interval(
    policy: Policy,
    interval: Option<Interval>,
    observation: Option<ObservationEvidence<'_>>,
    price: Option<PriceEvidence<'_>>,
) -> Option<CoreInterval> {
    let interval = interval?;
    let observation_mismatch = match observation {
        Some(ObservationEvidence::Bound(observation)) => !observation.matches_interval(interval),
        Some(ObservationEvidence::Rejected(ObservationRejection::InvalidInterval)) => true,
        _ => false,
    };
    let price_mismatch = match price {
        Some(PriceEvidence::Bound(price)) => !price.matches_interval(interval),
        _ => false,
    };
    if !valid_absolute_interval(policy, interval) || observation_mismatch || price_mismatch {
        Some(CoreInterval {
            start_ms: 0,
            end_ms: 0,
        })
    } else {
        Some(CoreInterval {
            start_ms: interval.start_ms,
            end_ms: interval.end_ms,
        })
    }
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures result == price_states_spec(check_id, subject, interval, price)))]
fn price_states(
    check_id: CheckId,
    subject: Option<Subject<'_>>,
    interval: Option<Interval>,
    price: Option<PriceEvidence<'_>>,
) -> (QuantityState, PriceState, Option<i128>) {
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
        Some(PriceEvidence::Bound(price)) => {
            if !price.unit_valid {
                return (
                    QuantityState::InvalidUnit,
                    PriceState::Invalid,
                    Some(price.amount),
                );
            }
            let identity = match subject {
                Some(subject) => price.matches_identity(check_id, subject),
                None => false,
            };
            let interval_matches = match interval {
                Some(interval) => price.matches_interval(interval) && price.rate_covers(interval),
                None => false,
            };
            let valid = identity
                && interval_matches
                && price.amount_valid
                && price.amount >= 0
                && price.quantity_scaled >= 0
                && price.rate_scaled >= 0;
            (
                QuantityState::Valid,
                if valid {
                    PriceState::Valid
                } else {
                    PriceState::Invalid
                },
                Some(price.amount),
            )
        }
    }
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    result == core_input_spec(*evidence),
    result.source == observation_source_spec(evidence.check_id, evidence.subject, evidence.observation),
    result.provenance == observation_provenance_spec(evidence.check_id, evidence.subject, evidence.observation),
    result.scope == observation_scope_spec(evidence.observation),
    result.interval == core_interval_spec(super::decision::policy_spec(evidence.check_id), evidence.interval, evidence.observation, evidence.price),
))]
pub fn make_core_input<'a>(evidence: &NetworkEvidence<'a>) -> CoreInput {
    let policy = policy(evidence.check_id);
    let (source, provenance, scope) =
        observation_states(evidence.check_id, evidence.subject, evidence.observation);
    let signal = effective_signal(evidence, source, provenance, scope);
    let (quantity, price, amount) = price_states(
        evidence.check_id,
        evidence.subject,
        evidence.interval,
        evidence.price,
    );
    let result = CoreInput {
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
        interval: core_interval(
            policy,
            evidence.interval,
            evidence.observation,
            evidence.price,
        ),
        scope,
        protection: evidence.protection,
        quantity,
        price,
        amount,
    };
    #[cfg(inventory_verus)]
    proof! {
        reveal(core_input_spec);
        reveal(price_states_spec);
        reveal(effective_signal_spec);
        reveal(nonempty_spec);
        reveal(core_interval_spec);
        reveal(valid_absolute_interval_spec);
        reveal(price_interval_matches_spec);
        reveal(price_identity_spec);
        reveal(BoundPrice::identity_spec);
        reveal(BoundPrice::unit_valid_spec);
        reveal(BoundPrice::amount_valid_spec);
        reveal(BoundPrice::amount_spec);
        reveal(BoundPrice::quantity_scaled_spec);
        reveal(BoundPrice::rate_scaled_spec);
        assert(result.subject_present == core_input_spec(*evidence).subject_present);
        assert(result.kind == core_input_spec(*evidence).kind);
        assert(result.signal == core_input_spec(*evidence).signal);
        assert(result.source == core_input_spec(*evidence).source);
        assert(result.provenance == core_input_spec(*evidence).provenance);
        assert(result.interval == core_input_spec(*evidence).interval);
        assert(result.scope == core_input_spec(*evidence).scope);
        assert(result.protection == core_input_spec(*evidence).protection);
        assert(result.quantity == core_input_spec(*evidence).quantity);
        assert(result.price == core_input_spec(*evidence).price);
        assert(result.amount == core_input_spec(*evidence).amount);
        assert(result == core_input_spec(*evidence));
    }
    result
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => requires
    decision == super::decision::evaluate_spec(super::decision::policy_spec(evidence.check_id), evaluation), ensures
        result.check_id_spec() == evidence.check_id
            && result.decision_ref_spec() == decision
            && result.evaluation_spec() == evaluation
            && result.decision_mapping_spec()
))]
fn assessment_with_decision<'a>(
    evidence: &NetworkEvidence<'a>,
    evaluation: CoreInput,
    decision: CoreDecision,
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
    let result = Assessment {
        check_id: evidence.check_id,
        subject: evidence.subject,
        signal: evidence.signal,
        interval: evidence.interval,
        observation: evidence.observation,
        protection: evidence.protection,
        price: evidence.price,
        decision,
        cleanup_guidance,
        evaluation,
    };
    #[cfg(inventory_verus)]
    proof! {
        reveal(Assessment::decision_ref_spec);
        reveal(Assessment::evaluation_spec);
        reveal(Assessment::check_id_spec);
        reveal(Assessment::decision_mapping_spec);
        reveal(assessment_decision_spec);
        assert(decision == super::decision::evaluate_spec(
            super::decision::policy_spec(evidence.check_id),
            evaluation,
        ));
        assert(result.decision_mapping_spec());
    }
    result
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    result.check_id_spec() == evidence.check_id
        && result.evaluation_spec() == core_input_spec(*evidence)
        && result.decision_ref_spec() == assessment_decision_spec(
            evidence.check_id,
            result.evaluation_spec(),
        )
        && result.decision_mapping_spec()
))]
pub fn assess<'a>(evidence: &NetworkEvidence<'a>) -> Assessment<'a> {
    let policy = policy(evidence.check_id);
    let input = make_core_input(evidence);
    let decision = evaluate_core(policy, input);
    let result = assessment_with_decision(evidence, input, decision);
    #[cfg(inventory_verus)]
    proof! {
        reveal(Assessment::decision_ref_spec);
        reveal(Assessment::evaluation_spec);
        assert(result.decision_ref_spec() == decision);
        assert(decision == super::decision::evaluate_spec(
            super::decision::policy_spec(evidence.check_id),
            input,
        ));
        assert(result.evaluation_spec() == input);
        assert(result.decision_ref_spec() == super::decision::evaluate_spec(
            super::decision::policy_spec(evidence.check_id),
            result.evaluation_spec(),
        ));
    }
    result
}
