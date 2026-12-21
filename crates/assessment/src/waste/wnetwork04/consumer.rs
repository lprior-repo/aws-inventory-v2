#![cfg_attr(inventory_verus, feature(proc_macro_hygiene))]

//! Public network-waste consumer.  Pricing is accepted only from the production
//! CUR-to-offer estimate record; observation provenance is content-addressed and
//! bound to the same absolute subject and interval.

#[cfg(inventory_verus)]
use vstd::prelude::*;

use super::decision::{
    CheckId, CoreDecision, CoreGuidance, CoreInput, CoreInterval, CoreSignal, EvidenceState,
    NetworkKind, NoMatchReason, NotAssessedReason, Policy, PriceState, Protection, ProtectionBlock,
    QuantityState, ScopeState, SignalState, evaluate_core, guidance, policy, savings_amount,
};
#[cfg(not(inventory_verus))]
use crate::evidence::view::ScopeOutcomeEvidence;
#[cfg(not(inventory_verus))]
use inventory_core::inventory::{ResourceKey, ScopeOutcome};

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
    /// Listener parent for the endpoint-group inventory and evidence of a path.
    pub listener_id: Option<&'a str>,
    /// Present endpoint-group child; it is not the ListEndpointGroups parent.
    pub endpoint_group_id: Option<&'a str>,
}

#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct Subject<'a> {
    pub account: &'a str,
    pub region: &'a str,
    pub resource_id: &'a str,
    pub kind: NetworkKind,
    /// Identities captured from the subject's actual AWS relationships. Parent
    /// scopes must match the related parent; child IDs record path presence and
    /// are bound into provenance rather than treated as parent identities.
    pub related: RelatedResources<'a>,
}

#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct Interval {
    pub start_ms: i64,
    pub end_ms: i64,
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

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct FirewallEndpointAssociation<'a> {
    firewall_id: &'a str,
    endpoint_id: &'a str,
}

impl<'a> FirewallEndpointAssociation<'a> {
    pub const fn new(firewall_id: &'a str, endpoint_id: &'a str) -> Self {
        Self {
            firewall_id,
            endpoint_id,
        }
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
}

#[cfg_attr(inventory_verus, verus_verify)]
impl<'a> BoundObservation<'a> {
    pub const fn interval(&self) -> Interval {
        self.interval
    }

    pub const fn source_mask(&self) -> u8 {
        self.source_mask
    }

    pub const fn scope(&self) -> ScopeState {
        self.scope
    }

    pub const fn provenance(&self) -> &[u8; 32] {
        &self.provenance
    }

    const fn matches_identity(&self, check_id: CheckId, subject: Subject<'a>) -> bool {
        self.check_id == check_id
            && self.kind == subject.kind
            && self.account == subject.account
            && self.region == subject.region
            && self.resource_id == subject.resource_id
            && self.related == subject.related
    }

    const fn matches_interval(&self, interval: Interval) -> bool {
        self.interval.start_ms == interval.start_ms && self.interval.end_ms == interval.end_ms
    }

    #[cfg(inventory_verus)]
    pub(crate) const fn witness(
        check_id: CheckId,
        subject: Subject<'a>,
        interval: Interval,
        source_mask: u8,
        scope: ScopeState,
        provenance_valid: bool,
        observed_attachment: Option<AttachmentState>,
    ) -> Self {
        Self {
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
        }
    }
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
    hasher.update(&(bytes.len() as u64).to_le_bytes());
    hasher.update(bytes);
}

#[cfg(not(inventory_verus))]
fn hash_optional(hasher: &mut blake3::Hasher, value: Option<&str>) {
    hasher.update(&[u8::from(value.is_some())]);
    if let Some(value) = value {
        hash_bytes(hasher, value.as_bytes());
    }
}

#[cfg(not(inventory_verus))]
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
pub const fn required_source_mask_for_subject(check_id: CheckId, subject: Subject<'_>) -> u8 {
    match check_id {
        CheckId::Accelerator if subject.related.listener_id.is_none() => {
            required_source_mask(check_id) & !8
        }
        _ => required_source_mask(check_id),
    }
}

#[cfg_attr(inventory_verus, verus_verify)]
fn expected_source_mask(check_id: CheckId, subject: Option<Subject<'_>>) -> u8 {
    match subject {
        Some(subject) => required_source_mask_for_subject(check_id, subject),
        None => required_source_mask(check_id),
    }
}

#[cfg_attr(inventory_verus, verus_verify)]
fn sources_for_subject(check_id: CheckId, subject: Subject<'_>) -> &'static [&'static str] {
    match check_id {
        CheckId::Accelerator if subject.related.listener_id.is_none() => &[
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
        interval.start_ms >= 0
            && interval.end_ms > interval.start_ms
            && interval.end_ms as int - interval.start_ms as int == policy.lookback_ms as int
    }
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures result == valid_absolute_interval_spec(policy, interval)))]
pub const fn valid_absolute_interval(policy: Policy, interval: Interval) -> bool {
    interval.start_ms >= 0
        && interval.end_ms > interval.start_ms
        && interval.end_ms as i128 - interval.start_ms as i128 == policy.lookback_ms as i128
}

#[cfg(not(inventory_verus))]
impl<'a> ObservationEvidence<'a> {
    /// Build observation evidence only from typed, content-addressed scope
    /// outcomes. Direct operations bind to the subject; dependent operations
    /// bind to the explicit related resource identity on `Subject`. The digest
    /// is canonicalized in policy source order so source reordering cannot
    /// change identity or double-count a finding.
    pub fn from_scopes(
        check_id: CheckId,
        subject: Subject<'a>,
        interval: Interval,
        scopes: &[ScopeOutcomeEvidence<'_>],
        firewall_associations: Option<&[FirewallEndpointAssociation<'_>]>,
    ) -> Self {
        let policy = policy(check_id);
        if !valid_absolute_interval(policy, interval) {
            return Self::Rejected(ObservationRejection::InvalidInterval);
        }
        let required_sources = sources_for_subject(check_id, subject);
        let expected = required_source_mask_for_subject(check_id, subject);
        if firewall_associations.is_some_and(|associations| {
            associations.len() > 4096
                || associations.iter().any(|association| {
                    association.firewall_id.is_empty() || association.endpoint_id.is_empty()
                })
                || associations.windows(2).any(|pair| {
                    (pair[0].firewall_id, pair[0].endpoint_id)
                        >= (pair[1].firewall_id, pair[1].endpoint_id)
                })
        }) {
            return Self::Rejected(ObservationRejection::InvalidSource);
        }
        let observed_attachment = match check_id {
            CheckId::FirewallEndpoint => Some(match firewall_associations {
                None => AttachmentState::Unknown,
                Some(associations)
                    if associations.iter().any(|association| {
                        association.firewall_id == subject.related.firewall_id.unwrap_or("")
                            && association.endpoint_id == subject.resource_id
                    }) =>
                {
                    AttachmentState::Attached
                }
                Some(associations)
                    if associations
                        .iter()
                        .any(|association| association.endpoint_id == subject.resource_id) =>
                {
                    AttachmentState::Unknown
                }
                Some(_) => AttachmentState::Unattached,
            }),
            CheckId::Accelerator
                if firewall_associations.is_none_or(|associations| associations.is_empty()) =>
            {
                None
            }
            CheckId::Accelerator => {
                return Self::Rejected(ObservationRejection::InvalidSource);
            }
        };
        if !related_path_valid(check_id, subject)
            || (check_id == CheckId::Accelerator
                && subject.related.listener_id.is_none()
                && scopes
                    .iter()
                    .any(|evidence| evidence.scope().operation().as_str() == "ListEndpointGroups"))
        {
            return Self::Rejected(ObservationRejection::InvalidSource);
        }
        if scopes.len() != required_sources.len() {
            return Self::Rejected(ObservationRejection::MissingSource);
        }
        let mut seen = 0u8;
        let mut scope_state = ScopeState::Complete;
        for evidence in scopes {
            let scope = evidence.scope();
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

        let mut hasher = blake3::Hasher::new();
        hash_bytes(&mut hasher, b"aws-inventory-v2/wnetwork04/observation/v6\0");
        hash_bytes(&mut hasher, check_id.stable_id().as_bytes());
        hash_bytes(&mut hasher, subject.account.as_bytes());
        hash_bytes(&mut hasher, subject.region.as_bytes());
        hash_bytes(&mut hasher, subject.kind.aws_kind().as_bytes());
        hash_bytes(&mut hasher, subject.resource_id.as_bytes());
        hash_optional(&mut hasher, subject.related.firewall_id);
        hash_optional(&mut hasher, subject.related.vpc_endpoint_id);
        hash_optional(&mut hasher, subject.related.listener_id);
        hash_optional(&mut hasher, subject.related.endpoint_group_id);
        hasher.update(&interval.start_ms.to_le_bytes());
        hasher.update(&interval.end_ms.to_le_bytes());
        hasher.update(&[u8::from(firewall_associations.is_some())]);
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
        for association in firewall_associations.unwrap_or_default() {
            hash_bytes(&mut hasher, association.firewall_id.as_bytes());
            hash_bytes(&mut hasher, association.endpoint_id.as_bytes());
        }
        for source in required_sources {
            let (service, operation) = source.split_once(':').unwrap();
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

#[cfg_attr(inventory_verus, verus_verify)]
impl<'a> BoundPrice<'a> {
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

    const fn matches_identity(&self, check_id: CheckId, subject: Subject<'a>) -> bool {
        self.check_id == check_id
            && self.kind == subject.kind
            && self.account == subject.account
            && self.region == subject.region
            && self.resource_id == subject.resource_id
    }

    const fn matches_interval(&self, interval: Interval) -> bool {
        self.interval.start_ms == interval.start_ms && self.interval.end_ms == interval.end_ms
    }

    const fn rate_covers(&self, interval: Interval) -> bool {
        self.effective_start_ms <= interval.start_ms
            && match self.effective_end_ms {
                Some(end) => interval.end_ms <= end,
                None => true,
            }
    }

    #[cfg(inventory_verus)]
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
}

#[cfg_attr(inventory_verus, verus_verify)]
impl<'a> Assessment<'a> {
    pub const fn check_id(&self) -> CheckId {
        self.check_id
    }

    pub const fn stable_id(&self) -> &'static str {
        self.check_id.stable_id()
    }

    pub const fn subject(&self) -> Option<Subject<'a>> {
        self.subject
    }

    pub const fn interval(&self) -> Option<Interval> {
        self.interval
    }

    pub const fn decision(&self) -> CoreDecision {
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

    pub const fn provenance(&self) -> Option<&[u8; 32]> {
        match self.observation {
            Some(ObservationEvidence::Bound(observation)) if observation.provenance_valid => {
                Some(&observation.provenance)
            }
            _ => None,
        }
    }

    pub const fn component(&self) -> Option<PricedComponent<'a>> {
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

    /// Scaled USD minor units.  Only a current, bound priced decision publishes.
    pub const fn savings(&self) -> Option<i128> {
        match (savings_amount(self.decision), self.component()) {
            (Some(amount), Some(component)) if component.amount() == amount => Some(amount),
            _ => None,
        }
    }
}

#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BatchError<'a> {
    TooManyEvidence,
    ConflictingEvidence {
        check_id: CheckId,
        subject: Option<Subject<'a>>,
    },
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

#[cfg_attr(inventory_verus, verus_verify)]
fn observation_states(
    check_id: CheckId,
    subject: Option<Subject<'_>>,
    observation: Option<ObservationEvidence<'_>>,
) -> (EvidenceState, EvidenceState, Option<ScopeState>) {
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
        Some(ObservationEvidence::Bound(observation)) => {
            let related_valid = match subject {
                Some(subject) => related_path_valid(check_id, subject),
                None => true,
            };
            let source = if related_valid
                && observation.source_mask == expected_source_mask(check_id, subject)
            {
                EvidenceState::Valid
            } else {
                EvidenceState::Invalid
            };
            let provenance = if observation.provenance_valid
                && subject.is_some_and(|subject| observation.matches_identity(check_id, subject))
            {
                EvidenceState::Valid
            } else {
                EvidenceState::Invalid
            };
            (source, provenance, Some(observation.scope))
        }
    }
}

#[cfg_attr(inventory_verus, verus_verify)]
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
            let identity = subject.is_some_and(|subject| price.matches_identity(check_id, subject));
            let interval_matches = interval.is_some_and(|interval| {
                price.matches_interval(interval) && price.rate_covers(interval)
            });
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
fn make_core_input<'a>(evidence: &NetworkEvidence<'a>) -> CoreInput {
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
    CoreInput {
        subject_present: evidence.subject.is_some_and(|subject| {
            !subject.account.is_empty()
                && !subject.region.is_empty()
                && !subject.resource_id.is_empty()
        }),
        kind: evidence
            .subject
            .map_or(NetworkKind::Other, |subject| subject.kind),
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
    }
}

/// Assess through the same executable core used by the formal model, after
/// joining only bound production observation and price records.
#[cfg_attr(inventory_verus, verus_verify)]
pub fn assess<'a>(evidence: &NetworkEvidence<'a>) -> Assessment<'a> {
    let policy = policy(evidence.check_id);
    let input = make_core_input(evidence);
    let decision = evaluate_core(policy, input);
    let cleanup_guidance = match (decision, evidence.protection) {
        (CoreDecision::Priced { .. }, Some(protection)) => match guidance(protection) {
            CoreGuidance::Allowed => CleanupGuidance::Allowed(policy.remediation()),
            CoreGuidance::Blocked(block) => CleanupGuidance::Blocked(block),
        },
        _ => CleanupGuidance::Withheld,
    };
    Assessment {
        check_id: evidence.check_id,
        subject: evidence.subject,
        signal: evidence.signal,
        interval: evidence.interval,
        observation: evidence.observation,
        protection: evidence.protection,
        price: evidence.price,
        decision,
        cleanup_guidance,
    }
}
