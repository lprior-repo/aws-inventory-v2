#[cfg(not(inventory_verus))]
use inventory_core::inventory::Region;
#[cfg(inventory_verus)]
use vstd::prelude::*;

#[cfg(inventory_verus)]
verus! {
pub open spec fn checked_product_fits(quantity: i128, rate: i128) -> bool {
    i128::MIN as int <= quantity as int * rate as int <= i128::MAX as int
}
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    (result is Some) == checked_product_fits(quantity, rate),
    (result is Some) ==> result->Some_0 as int == quantity as int * rate as int,
))]
pub fn checked_monthly_micros(quantity: i128, rate: i128) -> Option<i128> {
    flux_core::checked_monthly_micros(quantity, rate)
}

#[path = "webs05/flux_core.rs"]
pub(crate) mod flux_core;

#[cfg(not(inventory_verus))]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CheckId {
    StoppedInstanceRetention,
    UnclaimedKubernetesDisk,
}

#[cfg(not(inventory_verus))]
impl CheckId {
    pub const fn as_str(&self) -> &'static str {
        match self {
            CheckId::StoppedInstanceRetention => "ebs.stopped_instance_retention",
            CheckId::UnclaimedKubernetesDisk => "ebs.unclaimed_kubernetes_disk",
        }
    }
}

#[cfg(not(inventory_verus))]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ResourceKind {
    EbsVolume,
    Snapshot,
}

#[cfg(not(inventory_verus))]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct MonthlyRateEvidence {
    rate: crate::prices::p01::Rate,
    volume_api_name: VolumeApiName,
    region_bytes: [u8; 64],
    region_len: u8,
}

#[cfg(not(inventory_verus))]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum VolumeApiName {
    Gp2,
    Gp3,
    Io1,
    Io2,
    St1,
    Sc1,
    Standard,
}

#[cfg(not(inventory_verus))]
impl VolumeApiName {
    const fn as_str(self) -> &'static str {
        match self {
            Self::Gp2 => "gp2",
            Self::Gp3 => "gp3",
            Self::Io1 => "io1",
            Self::Io2 => "io2",
            Self::St1 => "st1",
            Self::Sc1 => "sc1",
            Self::Standard => "standard",
        }
    }
}

#[cfg(not(inventory_verus))]
impl MonthlyRateEvidence {
    pub fn from_resolved(
        resolved: crate::prices::rate::ResolvedRate<'_>,
        region: &Region,
        at: crate::prices::p02::PriceInstant,
        volume_sku: &str,
        volume_api_name: VolumeApiName,
    ) -> Option<Self> {
        if resolved.source().region() != region {
            return None;
        }
        let volume_api_name_str = volume_api_name.as_str();
        let region_bytes = region.as_str().as_bytes();
        let region_len = u8::try_from(region_bytes.len()).ok()?;
        let mut bound_region = [0_u8; 64];
        bound_region
            .get_mut(..region_bytes.len())?
            .copy_from_slice(region_bytes);
        let indexed = resolved.rate();
        let offer = resolved.offer();
        let rate = indexed.as_rate()?;
        let is_ebs_volume = offer.product_family() == Some("Storage")
            && offer
                .dimensions()
                .iter()
                .any(|(key, value)| key == "servicecode" && value == "AmazonEC2")
            && offer
                .dimensions()
                .iter()
                .any(|(key, value)| key == "volumeApiName" && value == volume_api_name_str)
            && offer.dimensions().iter().any(|(key, value)| {
                key == "usagetype"
                    && value.strip_prefix("EBS:VolumeUsage.") == Some(volume_api_name_str)
            });
        (resolved.source().region() == region
            && resolved.offer().sku() == volume_sku
            && is_ebs_volume
            && indexed.term_type() == "OnDemand"
            && indexed.unit() == "GB-Mo"
            && resolved.metadata().applies_to().is_empty()
            && matches!(rate.unit(), crate::prices::p01::Unit::GBMonth)
            && indexed.effective_interval().contains_instant(at))
        .then_some(Self {
            rate,
            volume_api_name,
            region_bytes: bound_region,
            region_len,
        })
    }

    pub fn volume_api_name(self) -> VolumeApiName {
        self.volume_api_name
    }

    fn matches_region(self, region: &inventory_core::inventory::Region) -> bool {
        let bytes = region.as_str().as_bytes();
        usize::from(self.region_len) == bytes.len()
            && self.region_bytes.get(..bytes.len()) == Some(bytes)
    }

    fn is_gib_month(self) -> bool {
        matches!(self.rate.unit(), crate::prices::p01::Unit::GBMonth)
    }

    fn rate_micros(self) -> Option<i128> {
        flux_core::scaled_rate_micros(self.rate.amount().scaled_units())
    }

    fn is_usd(self) -> bool {
        matches!(
            self.rate.amount().currency(),
            crate::prices::p01::Currency::USD
        )
    }
}

#[cfg(not(inventory_verus))]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum InstanceState {
    Running,
    Stopped,
}

#[cfg(not(inventory_verus))]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ClaimState {
    Bound,
    Released,
    Unbound,
}

#[cfg(not(inventory_verus))]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum KubernetesReferenceState {
    Referenced,
    Unreferenced,
}

#[cfg(not(inventory_verus))]
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum RelatedSubject {
    Ec2Attachment {
        instance: inventory_core::inventory::ResourceKey,
        volume_id: String,
    },
    KubernetesClaim {
        cluster: String,
        namespace: String,
        uid: String,
        volume_handle: String,
    },
}

#[cfg(not(inventory_verus))]
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct BoundSignal {
    target: inventory_core::inventory::ResourceKey,
    related: RelatedSubject,
    reference: crate::evidence::fact::EvidenceReference,
    observed_at_ms: u64,
    state: SignalState,
    observation_window_days: Option<i128>,
    observed_days: Option<i128>,
    dependency_scope_complete: Option<bool>,
}

#[cfg(not(inventory_verus))]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct AttachmentObservation {
    pub state: Option<InstanceState>,
    pub observation_window_days: Option<i128>,
    pub observed_days: Option<i128>,
    pub dependency_scope_complete: Option<bool>,
    pub observed_at_ms: u64,
}

#[cfg(not(inventory_verus))]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ClaimObservation {
    pub state: Option<ClaimState>,
    pub references: Option<KubernetesReferenceState>,
    pub observation_window_days: Option<i128>,
    pub observed_days: Option<i128>,
    pub dependency_scope_complete: Option<bool>,
    pub observed_at_ms: u64,
}

#[cfg(not(inventory_verus))]
#[derive(Clone, Debug, PartialEq, Eq)]
enum SignalState {
    Instance(Option<InstanceState>),
    Claim(Option<ClaimState>, Option<KubernetesReferenceState>),
}

#[cfg(not(inventory_verus))]
#[derive(Clone, Copy, Debug, PartialEq, Eq, thiserror::Error)]
pub enum BoundSignalError {
    #[error("relation target is not the supplied EBS volume")]
    TargetMismatch,
    #[error("attachment instance is outside the volume account or region")]
    AttachmentScopeMismatch,
    #[error("attachment relation has the wrong resource kinds")]
    AttachmentKindMismatch,
    #[error("claim identity fields must be non-empty and bounded")]
    InvalidClaimIdentity,
    #[error("observation reference must not be all zeroes")]
    InvalidReference,
    #[error("relation observation interval or dependency completeness is invalid")]
    InvalidObservation,
}

#[cfg(not(inventory_verus))]
impl BoundSignal {
    fn valid_volume(volume: &inventory_core::inventory::ResourceKey) -> bool {
        volume.kind.as_str() == "AWS::EC2::Volume" && !volume.id.as_str().is_empty()
    }

    fn valid_interval(window: Option<i128>, observed: Option<i128>) -> bool {
        match (window, observed) {
            (Some(window), Some(observed)) => window > 0 && observed >= 0 && observed <= window,
            (Some(window), None) => window > 0,
            (None, Some(observed)) => observed >= 0,
            (None, None) => true,
        }
    }

    fn valid_reference(reference: crate::evidence::fact::EvidenceReference) -> bool {
        !reference.as_bytes().iter().all(|byte| *byte == 0)
    }

    pub fn attachment(
        volume: &inventory_core::inventory::ResourceKey,
        attached_volume_id: &str,
        instance: &inventory_core::inventory::ResourceKey,
        reference: crate::evidence::fact::EvidenceReference,
        observation: AttachmentObservation,
    ) -> Result<Self, BoundSignalError> {
        if !Self::valid_volume(volume) || attached_volume_id != volume.id.as_str() {
            return Err(BoundSignalError::TargetMismatch);
        }
        if instance.kind.as_str() != "AWS::EC2::Instance" {
            return Err(BoundSignalError::AttachmentKindMismatch);
        }
        if instance.account != volume.account || instance.region != volume.region {
            return Err(BoundSignalError::AttachmentScopeMismatch);
        }
        if !Self::valid_reference(reference) || observation.observed_at_ms == 0 {
            return Err(BoundSignalError::InvalidReference);
        }
        if !Self::valid_interval(
            observation.observation_window_days,
            observation.observed_days,
        ) {
            return Err(BoundSignalError::InvalidObservation);
        }
        Ok(Self {
            target: volume.clone(),
            related: RelatedSubject::Ec2Attachment {
                instance: instance.clone(),
                volume_id: attached_volume_id.to_owned(),
            },
            reference,
            observed_at_ms: observation.observed_at_ms,
            state: SignalState::Instance(observation.state),
            observation_window_days: observation.observation_window_days,
            observed_days: observation.observed_days,
            dependency_scope_complete: observation.dependency_scope_complete,
        })
    }

    pub fn claim(
        volume: &inventory_core::inventory::ResourceKey,
        volume_handle: &str,
        cluster: &str,
        namespace: &str,
        uid: &str,
        reference: crate::evidence::fact::EvidenceReference,
        observation: ClaimObservation,
    ) -> Result<Self, BoundSignalError> {
        if !Self::valid_volume(volume) || volume_handle != volume.id.as_str() {
            return Err(BoundSignalError::TargetMismatch);
        }
        if [cluster, namespace, uid]
            .iter()
            .any(|value| value.is_empty() || value.len() > 256)
        {
            return Err(BoundSignalError::InvalidClaimIdentity);
        }
        if !Self::valid_reference(reference) || observation.observed_at_ms == 0 {
            return Err(BoundSignalError::InvalidReference);
        }
        if !Self::valid_interval(
            observation.observation_window_days,
            observation.observed_days,
        ) {
            return Err(BoundSignalError::InvalidObservation);
        }
        Ok(Self {
            target: volume.clone(),
            related: RelatedSubject::KubernetesClaim {
                cluster: cluster.to_owned(),
                namespace: namespace.to_owned(),
                uid: uid.to_owned(),
                volume_handle: volume_handle.to_owned(),
            },
            reference,
            observed_at_ms: observation.observed_at_ms,
            state: SignalState::Claim(observation.state, observation.references),
            observation_window_days: observation.observation_window_days,
            observed_days: observation.observed_days,
            dependency_scope_complete: observation.dependency_scope_complete,
        })
    }

    pub fn reference(&self) -> crate::evidence::fact::EvidenceReference {
        self.reference
    }

    pub fn observed_at_ms(&self) -> u64 {
        self.observed_at_ms
    }

    pub(crate) fn has_reference(
        &self,
        reference: crate::evidence::fact::EvidenceReference,
    ) -> bool {
        self.reference == reference
    }

    pub(crate) fn apply_to(self, check: CheckId, evidence: &mut Evidence) -> bool {
        if evidence.observation_window_days != self.observation_window_days
            || evidence.observed_days != self.observed_days
            || evidence.dependency_scope_complete != self.dependency_scope_complete
        {
            return false;
        }
        match (check, self.state) {
            (CheckId::StoppedInstanceRetention, SignalState::Instance(state)) => {
                evidence.instance_state = state;
                evidence.instance_volume_attached = Some(true);
            }
            (CheckId::UnclaimedKubernetesDisk, SignalState::Claim(state, references)) => {
                evidence.claim_state = state;
                evidence.kubernetes_references = references;
            }
            _ => return false,
        }
        true
    }

    pub(crate) fn target(&self) -> &inventory_core::inventory::ResourceKey {
        &self.target
    }

    fn relation(&self) -> flux_core::Relation<'_> {
        match &self.related {
            RelatedSubject::Ec2Attachment {
                instance,
                volume_id,
            } => flux_core::Relation::Attachment {
                instance_account: instance.account.as_str().as_bytes(),
                instance_region: instance.region.as_str().as_bytes(),
                volume_id: volume_id.as_bytes(),
            },
            RelatedSubject::KubernetesClaim {
                cluster,
                namespace,
                uid,
                volume_handle,
            } => flux_core::Relation::Claim {
                cluster: cluster.as_bytes(),
                namespace: namespace.as_bytes(),
                uid: uid.as_bytes(),
                volume_handle: volume_handle.as_bytes(),
            },
        }
    }

    pub(crate) fn binds(
        &self,
        check: CheckId,
        resource: &inventory_core::inventory::ResourceKey,
    ) -> bool {
        self.target == *resource
            && flux_core::relation_binds_target(
                check == CheckId::StoppedInstanceRetention,
                volume_identity(resource),
                self.relation(),
            )
    }
}

#[cfg(not(inventory_verus))]
pub(crate) fn volume_identity(
    resource: &inventory_core::inventory::ResourceKey,
) -> flux_core::VolumeIdentity<'_> {
    flux_core::VolumeIdentity {
        kind: resource.kind.as_str().as_bytes(),
        account: resource.account.as_str().as_bytes(),
        region: resource.region.as_str().as_bytes(),
        id: resource.id.as_str().as_bytes(),
    }
}

#[cfg(not(inventory_verus))]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Evidence {
    pub resource_kind: ResourceKind,
    pub instance_state: Option<InstanceState>,
    pub instance_volume_attached: Option<bool>,
    pub claim_state: Option<ClaimState>,
    pub kubernetes_references: Option<KubernetesReferenceState>,
    pub observation_window_days: Option<i128>,
    pub observed_days: Option<i128>,
    pub dependency_scope_complete: Option<bool>,
    pub protected: bool,
    pub retained: bool,
    pub provisioned_gib: Option<i128>,
    pub priced_gib: Option<i128>,
    pub volume_api_name: Option<VolumeApiName>,
    pub monthly_rate: Option<MonthlyRateEvidence>,
    pub price_scope_complete: bool,
}

#[cfg(not(inventory_verus))]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Rule {
    pub id: &'static str,
    pub check: CheckId,
    pub eligible_kind: &'static str,
    pub aws_source: &'static str,
    pub unit: &'static str,
    pub signal: &'static str,
    pub threshold_days: i128,
    pub lookback_days: i128,
    pub exclusion: &'static str,
    pub remediation: &'static str,
}

#[cfg(not(inventory_verus))]
pub const STOPPED_RULE: Rule = Rule {
    id: "ebs.stopped_instance_retention",
    check: CheckId::StoppedInstanceRetention,
    eligible_kind: "AWS::EC2::Volume attached to a stopped EC2 instance",
    aws_source: "EC2 DescribeInstances/DescribeVolumes attachment mapping + CUR",
    unit: "billed GiB-month; USD/month",
    signal: "instance proven stopped for more than 30 consecutive days",
    threshold_days: flux_core::stopped_threshold_days(),
    lookback_days: flux_core::stopped_lookback_days(),
    exclusion: "protected, retained, wrong kind, running or unattached instance, or incomplete mapping/window",
    remediation: "review snapshotting and detaching the idle volume; do not modify automatically",
};

#[cfg(not(inventory_verus))]
pub const UNCLAIMED_RULE: Rule = Rule {
    id: "ebs.unclaimed_kubernetes_disk",
    check: CheckId::UnclaimedKubernetesDisk,
    eligible_kind: "AWS::EC2::Volume backing a Kubernetes PV with no PVC or pod reference",
    aws_source: "Kubernetes PV/PVC/pod references + EC2 DescribeVolumes + CUR",
    unit: "billed GiB-month; USD/month",
    signal: "PV claim and backing-volume ownership absent for more than 30 consecutive days with a 90-day complete reference window",
    threshold_days: flux_core::unclaimed_threshold_days(),
    lookback_days: flux_core::unclaimed_lookback_days(),
    exclusion: "protected, retained, wrong kind, existing PVC/pod reference, or incomplete cluster/EC2 scope",
    remediation: "review archiving and deleting the unclaimed disk; do not modify automatically",
};

#[cfg(not(inventory_verus))]
pub const RULES: [Rule; 2] = [STOPPED_RULE, UNCLAIMED_RULE];

#[cfg(not(inventory_verus))]
pub const fn rule(check: CheckId) -> &'static Rule {
    match check {
        CheckId::StoppedInstanceRetention => &STOPPED_RULE,
        CheckId::UnclaimedKubernetesDisk => &UNCLAIMED_RULE,
    }
}

#[cfg(not(inventory_verus))]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Unknown {
    MissingInstanceState,
    MissingClaimState,
    MissingVolumeAttachment,
    MissingKubernetesReferences,
    MissingObservationWindow,
    MissingObservations,
    ShortLookback,
    InconsistentObservation,
    MissingDependencyScope,
    IncompleteDependencyScope,
    InvalidQuantity,
    InvalidRate,
    ArithmeticOverflow,
    PriceRegionMismatch,
}

#[cfg(not(inventory_verus))]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Unpriced {
    MissingQuantity,
    MissingPriceScope,
    MissingRate,
    UnsupportedCurrency,
    QuantityMismatch,
}

#[cfg(not(inventory_verus))]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Component {
    Priced { monthly_micros: i128 },
    Unpriced(Unpriced),
}

#[cfg(not(inventory_verus))]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Exclusion {
    Protected,
    Retained,
    WrongKind,
    ActiveCounterexample,
    BelowThreshold,
}

#[cfg(not(inventory_verus))]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Outcome {
    Match {
        check: CheckId,
        observed_days: i128,
        component: Component,
    },
    NoMatch(Exclusion),
    NotAssessed(Unknown),
}

#[cfg(not(inventory_verus))]
fn signal_gate(check: CheckId, ev: &Evidence) -> Option<Outcome> {
    let instance = match ev.instance_state {
        None => -1,
        Some(InstanceState::Running) => 0,
        Some(InstanceState::Stopped) => 1,
    };
    let claim = match ev.claim_state {
        None => -1,
        Some(ClaimState::Bound) => 0,
        Some(ClaimState::Released | ClaimState::Unbound) => 1,
    };
    let check = match check {
        CheckId::StoppedInstanceRetention => 0,
        CheckId::UnclaimedKubernetesDisk => 1,
    };
    match flux_core::signal_decision(check, instance, claim) {
        0 => None,
        1 => Some(Outcome::NotAssessed(Unknown::MissingInstanceState)),
        2 => Some(Outcome::NotAssessed(Unknown::MissingClaimState)),
        _ => Some(Outcome::NoMatch(Exclusion::ActiveCounterexample)),
    }
}

#[cfg(not(inventory_verus))]
fn attachment_gate(check: CheckId, ev: &Evidence) -> Option<Outcome> {
    if check != CheckId::StoppedInstanceRetention {
        return None;
    }
    match ev.instance_volume_attached {
        None => Some(Outcome::NotAssessed(Unknown::MissingVolumeAttachment)),
        Some(false) => Some(Outcome::NoMatch(Exclusion::ActiveCounterexample)),
        Some(true) => None,
    }
}

#[cfg(not(inventory_verus))]
fn kubernetes_reference_gate(check: CheckId, ev: &Evidence) -> Option<Outcome> {
    if check != CheckId::UnclaimedKubernetesDisk {
        return None;
    }
    match ev.kubernetes_references {
        None => Some(Outcome::NotAssessed(Unknown::MissingKubernetesReferences)),
        Some(KubernetesReferenceState::Referenced) => {
            Some(Outcome::NoMatch(Exclusion::ActiveCounterexample))
        }
        Some(KubernetesReferenceState::Unreferenced) => None,
    }
}

#[cfg(not(inventory_verus))]
fn interval_gate(check: CheckId, ev: &Evidence) -> Option<Outcome> {
    let (window_present, window) = ev.observation_window_days.map_or((false, 0), |v| (true, v));
    let (observed_present, observed) = ev.observed_days.map_or((false, 0), |v| (true, v));
    match flux_core::interval_decision(
        window_present,
        window,
        observed_present,
        observed,
        rule(check).lookback_days,
    ) {
        0 => None,
        1 => Some(Outcome::NotAssessed(Unknown::MissingObservationWindow)),
        2 => Some(Outcome::NotAssessed(Unknown::MissingObservations)),
        3 => Some(Outcome::NotAssessed(Unknown::InvalidQuantity)),
        4 => Some(Outcome::NotAssessed(Unknown::InconsistentObservation)),
        _ => Some(Outcome::NotAssessed(Unknown::ShortLookback)),
    }
}

#[cfg(not(inventory_verus))]
fn scope_gate(ev: &Evidence) -> Option<Outcome> {
    match flux_core::scope_decision(
        ev.dependency_scope_complete.is_some(),
        ev.dependency_scope_complete.unwrap_or(false),
    ) {
        0 => None,
        1 => Some(Outcome::NotAssessed(Unknown::MissingDependencyScope)),
        _ => Some(Outcome::NotAssessed(Unknown::IncompleteDependencyScope)),
    }
}

#[cfg(not(inventory_verus))]
fn threshold_gate(check: CheckId, ev: &Evidence) -> Option<Outcome> {
    match flux_core::threshold_decision(
        ev.observed_days.is_some(),
        ev.observed_days.unwrap_or(0),
        rule(check).threshold_days,
    ) {
        0 => None,
        1 => Some(Outcome::NotAssessed(Unknown::MissingObservations)),
        _ => Some(Outcome::NoMatch(Exclusion::BelowThreshold)),
    }
}

#[cfg(not(inventory_verus))]
fn price(check: CheckId, ev: &Evidence, observed_days: i128) -> Result<Outcome, Unknown> {
    let quantity = match ev.provisioned_gib {
        None => return Ok(unpriced(check, observed_days, Unpriced::MissingQuantity)),
        Some(quantity) => quantity,
    };
    if quantity <= 0 {
        return Err(Unknown::InvalidQuantity);
    }
    if !ev.price_scope_complete {
        return Ok(unpriced(check, observed_days, Unpriced::MissingPriceScope));
    }
    let priced = match ev.priced_gib {
        None => return Ok(unpriced(check, observed_days, Unpriced::MissingQuantity)),
        Some(priced) => priced,
    };
    if priced < 0 {
        return Err(Unknown::InvalidQuantity);
    }
    if priced != quantity {
        return Ok(unpriced(check, observed_days, Unpriced::QuantityMismatch));
    }
    let rate = match ev.monthly_rate {
        None => return Ok(unpriced(check, observed_days, Unpriced::MissingRate)),
        Some(rate) if !rate.is_gib_month() => {
            return Ok(unpriced(check, observed_days, Unpriced::MissingRate));
        }
        Some(rate) if ev.volume_api_name != Some(rate.volume_api_name()) => {
            return Ok(unpriced(check, observed_days, Unpriced::MissingRate));
        }
        Some(rate) if !rate.is_usd() => {
            return Ok(unpriced(
                check,
                observed_days,
                Unpriced::UnsupportedCurrency,
            ));
        }
        Some(rate) => rate,
    };
    let rate_micros = rate.rate_micros().ok_or(Unpriced::MissingRate);
    let rate_micros = match rate_micros {
        Ok(rate) if flux_core::positive_rate(rate) => rate,
        Ok(_) => return Err(Unknown::InvalidRate),
        Err(reason) => return Ok(unpriced(check, observed_days, reason)),
    };
    let monthly_micros =
        checked_monthly_micros(quantity, rate_micros).ok_or(Unknown::ArithmeticOverflow)?;
    Ok(Outcome::Match {
        check,
        observed_days,
        component: Component::Priced { monthly_micros },
    })
}

#[cfg(not(inventory_verus))]
fn unpriced(check: CheckId, observed_days: i128, reason: Unpriced) -> Outcome {
    Outcome::Match {
        check,
        observed_days,
        component: Component::Unpriced(reason),
    }
}

#[cfg(not(inventory_verus))]
#[cfg(test)]
pub(crate) fn classify(check: CheckId, ev: Evidence, region: &Region) -> Outcome {
    classify_for_resource(check, ev, region)
}

#[cfg(not(inventory_verus))]
pub(crate) fn classify_for_resource(check: CheckId, ev: Evidence, region: &Region) -> Outcome {
    if ev.protected {
        return Outcome::NoMatch(Exclusion::Protected);
    }
    if ev.retained {
        return Outcome::NoMatch(Exclusion::Retained);
    }
    if ev.resource_kind != ResourceKind::EbsVolume {
        return Outcome::NoMatch(Exclusion::WrongKind);
    }
    if let Some(outcome) = attachment_gate(check, &ev) {
        return outcome;
    }
    if let Some(outcome) = kubernetes_reference_gate(check, &ev) {
        return outcome;
    }
    if let Some(outcome) = signal_gate(check, &ev) {
        return outcome;
    }
    if let Some(outcome) = interval_gate(check, &ev) {
        return outcome;
    }
    if let Some(outcome) = scope_gate(&ev) {
        return outcome;
    }
    if let Some(outcome) = threshold_gate(check, &ev) {
        return outcome;
    }
    let observed = match ev.observed_days {
        Some(observed) => observed,
        None => return Outcome::NotAssessed(Unknown::MissingObservations),
    };
    if let Some(rate) = ev.monthly_rate
        && !rate.matches_region(region)
    {
        return Outcome::NotAssessed(Unknown::PriceRegionMismatch);
    }
    match price(check, &ev, observed) {
        Ok(outcome) => outcome,
        Err(reason) => Outcome::NotAssessed(reason),
    }
}
#[cfg(not(inventory_verus))]
pub mod savings;

#[cfg(test)]
#[path = "webs05/tests.rs"]
mod tests;
