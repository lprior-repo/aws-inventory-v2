//! webs05 — EBS retention waste checks: stopped-instance retention and
//! unclaimed Kubernetes disks.
//!
//! Pure, deterministic, table-driven; no I/O. Two stable IDs share one policy
//! table and one pure core. Pricing is joined only on proven quantities: a
//! resolved per-GiB monthly rate and a priced quantity equal to the proven
//! provisioned size. Missing evidence yields [`Outcome::NotAssessed`] — never a
//! zero, a negative, or a savings claim. A hygiene flag alone (stopped instance
//! or unclaimed claim with no resolved rate) is a match with an explicit
//! [`Unpriced`] reason, never a billing claim. Protection and retention are
//! exclusions: they yield no match and therefore no cleanup guidance.
//!
//! Each ID is isolated: the stopped-instance check reads only instance state,
//! the Kubernetes check reads only claim state, and both emit only their own
//! ID, evidence and priced component.

#[cfg(not(inventory_verus))]
#[path = "webs05/flux_core.rs"]
mod flux_core;

#[cfg(inventory_verus)]
use vstd::prelude::*;

// =====================================================================
// Verus-native definitions. Types and the pure core live inside `verus!` so

// Verus derives PartialEq/Eq structurally and reduces concrete equality on the
// witnesses in specs/verus/proofAiwebs05.rs.
// =====================================================================
#[cfg(inventory_verus)]
verus! {

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CheckId {
    StoppedInstanceRetention,
    UnclaimedKubernetesDisk,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ResourceKind {
    EbsVolume,
    Snapshot,
}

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

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct MonthlyRateEvidence {
    pub volume_api_name: VolumeApiName,
    pub rate_micros: Option<int>,
    pub is_usd: bool,
    pub is_gib_month: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum InstanceState {
    Running,
    Stopped,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ClaimState {
    Bound,
    Released,
    Unbound,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Evidence {
    pub resource_kind: ResourceKind,
    pub instance_state: Option<InstanceState>,
    pub claim_state: Option<ClaimState>,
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

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Exclusion {
    Protected,
    Retained,
    WrongKind,
    ActiveCounterexample,
    BelowThreshold,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Unknown {
    MissingInstanceState,
    MissingClaimState,
    MissingObservationWindow,
    MissingObservations,
    ShortLookback,
    InconsistentObservation,
    MissingDependencyScope,
    IncompleteDependencyScope,
    InvalidQuantity,
    InvalidRate,
    ArithmeticOverflow,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Unpriced {
    MissingQuantity,
    MissingPriceScope,
    MissingRate,
    UnsupportedCurrency,
    QuantityMismatch,
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Component {
    Priced { monthly_micros: int },
    Unpriced(Unpriced),
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Outcome {
    Match {
        check: CheckId,
        observed_days: int,
        component: Component,
    },
    NoMatch(Exclusion),
    NotAssessed(Unknown),
}

/// Whether the deployed i128 multiplication is representable.
pub open spec fn checked_product_fits(quantity: i128, rate: i128) -> bool {
    i128::MIN as int <= quantity as int * rate as int <= i128::MAX as int
}

/// Verus-executable mirror of the Cargo checked multiplication boundary.
/// Returns `None` precisely when the signed product is not representable.
pub fn checked_monthly_micros(
    quantity: i128,
    rate: i128,
) -> (result: Option<i128>)
    ensures
        checked_product_fits(quantity, rate)
            ==> result == Some((quantity as int * rate as int) as i128),
        !checked_product_fits(quantity, rate) ==> result == None,
{
    if checked_product_fits(quantity, rate) {
        Some(quantity * rate)
    } else {
        None
    }
}

/// Mirrors cargo `Rule::threshold_days` for both registered IDs.
pub open spec fn threshold_days(check: CheckId) -> int {
    match check {
        CheckId::StoppedInstanceRetention => 30,
        CheckId::UnclaimedKubernetesDisk => 14,
    }
}

/// Mirrors cargo `Rule::lookback_days` for both registered IDs.
pub open spec fn lookback_days(check: CheckId) -> int {
    match check {
        CheckId::StoppedInstanceRetention => 90,
        CheckId::UnclaimedKubernetesDisk => 30,
    }
}

    /// Per-check signal gate. The other check's state field is never read.
    pub open spec fn signal_gate(check: CheckId, ev: Evidence) -> Option<Outcome> {
    match check {
        CheckId::StoppedInstanceRetention => match ev.instance_state {
            None => Some(Outcome::NotAssessed(Unknown::MissingInstanceState)),
            Some(InstanceState::Running) => {
                Some(Outcome::NoMatch(Exclusion::ActiveCounterexample))
            }
            Some(InstanceState::Stopped) => None,
        },
        CheckId::UnclaimedKubernetesDisk => match ev.claim_state {
            None => Some(Outcome::NotAssessed(Unknown::MissingClaimState)),
            Some(ClaimState::Bound) => Some(Outcome::NoMatch(Exclusion::ActiveCounterexample)),
            Some(ClaimState::Released) => None,
            Some(ClaimState::Unbound) => None,
        },
    }
}

/// Observation interval gate: a complete window covering the configured
/// lookback and observations that fit inside it.
pub open spec fn interval_gate(check: CheckId, ev: Evidence) -> Option<Outcome> {
    match (ev.observation_window_days, ev.observed_days) {
        (None, _) => Some(Outcome::NotAssessed(Unknown::MissingObservationWindow)),
        (_, None) => Some(Outcome::NotAssessed(Unknown::MissingObservations)),
        (Some(window), Some(observed)) => {
            if window < 0 || observed < 0 {
                Some(Outcome::NotAssessed(Unknown::InvalidQuantity))
            } else if observed > window {
                Some(Outcome::NotAssessed(Unknown::InconsistentObservation))
            } else if window < lookback_days(check) {
                Some(Outcome::NotAssessed(Unknown::ShortLookback))
            } else {
                None
            }
        }
    }
}

/// Dependency scope gate: the join with the instance or claim inventory must be
/// proven complete, otherwise the ID is unknown.
pub open spec fn scope_gate(ev: Evidence) -> Option<Outcome> {
    match ev.dependency_scope_complete {
        None => Some(Outcome::NotAssessed(Unknown::MissingDependencyScope)),
        Some(false) => Some(Outcome::NotAssessed(Unknown::IncompleteDependencyScope)),
        Some(true) => None,
    }
}

/// Threshold gate: strictly fewer than the rule's proven days is a near-miss,
/// not a match.
pub open spec fn threshold_gate(check: CheckId, ev: Evidence) -> Option<Outcome> {
    match ev.observed_days {
        None => Some(Outcome::NotAssessed(Unknown::MissingObservations)),
        Some(observed) => {
            if observed < threshold_days(check) {
                Some(Outcome::NoMatch(Exclusion::BelowThreshold))
            } else {
                None
            }
        }
    }
}

/// Pricing join. The priced quantity must equal the proven provisioned size and
/// the rate scope must be complete; otherwise the match carries an explicit
/// unpriced reason. Negative quantities or rates are not assessed.
pub open spec fn price(check: CheckId, ev: Evidence, observed_days: int) -> Outcome {
    match ev.provisioned_gib {
        None => Outcome::Match {
            check,
            observed_days,
            component: Component::Unpriced(Unpriced::MissingQuantity),
        },
        Some(quantity) => {
            if quantity <= 0 {
                Outcome::NotAssessed(Unknown::InvalidQuantity)
            } else if !ev.price_scope_complete {
                Outcome::Match {
                    check,
                    observed_days,
                    component: Component::Unpriced(Unpriced::MissingPriceScope),
                }
            } else {
                match ev.priced_gib {
                    None => Outcome::Match {
                        check,
                        observed_days,
                        component: Component::Unpriced(Unpriced::MissingQuantity),
                    },
                    Some(priced) => {
                        if priced < 0 {
                            Outcome::NotAssessed(Unknown::InvalidQuantity)
                        } else if priced != quantity {
                            Outcome::Match {
                                check,
                                observed_days,
                                component: Component::Unpriced(Unpriced::QuantityMismatch),
                            }
                        } else {
                            match ev.monthly_rate {
                                None => Outcome::Match {
                                    check,
                                    observed_days,
                                    component: Component::Unpriced(Unpriced::MissingRate),
                                },
                                Some(rate) if !rate.is_gib_month => Outcome::Match {
                                    check,
                                    observed_days,
                                    component: Component::Unpriced(Unpriced::MissingRate),
                                },
                                Some(rate) if ev.volume_api_name != Some(rate.volume_api_name) =>
                                    Outcome::Match {
                                        check,
                                        observed_days,
                                        component: Component::Unpriced(Unpriced::MissingRate),
                                    },
                                Some(rate) if !rate.is_usd => Outcome::Match {
                                    check,
                                    observed_days,
                                    component: Component::Unpriced(Unpriced::UnsupportedCurrency),
                                },
                                Some(rate) if rate.rate_micros.unwrap_or(0) <= 0 => Outcome::NotAssessed(Unknown::InvalidRate),
                                Some(rate) => {
                                    let micros = rate.rate_micros.unwrap_or(0);
                                    if checked_product_fits(quantity, micros) {
                                        Outcome::Match {
                                            check,
                                            observed_days,
                                            component: Component::Priced {
                                                monthly_micros: quantity as int * micros as int,
                                            },
                                        }
                                    } else {
                                        Outcome::NotAssessed(Unknown::ArithmeticOverflow)
                                    }
                                }
                            }
                        }
                    }
                }
            }
        }
    }
}

/// One (check, volume) classification, mirroring cargo `classify` ordering
/// exactly: exclusions, kind, signal, interval, scope, threshold, then pricing.
pub open spec fn classify(check: CheckId, ev: Evidence) -> Outcome {
    if ev.protected {
        Outcome::NoMatch(Exclusion::Protected)
    } else if ev.retained {
        Outcome::NoMatch(Exclusion::Retained)
    } else if ev.resource_kind != ResourceKind::EbsVolume {
        Outcome::NoMatch(Exclusion::WrongKind)
    } else {
        match signal_gate(check, ev) {
            Some(outcome) => outcome,
            None => match interval_gate(check, ev) {
                Some(outcome) => outcome,
                None => match scope_gate(ev) {
                    Some(outcome) => outcome,
                    None => match threshold_gate(check, ev) {
                        Some(outcome) => outcome,
                        None => match ev.observed_days {
                            Some(observed) => price(check, ev, observed as int),
                            None => Outcome::NotAssessed(Unknown::MissingObservations),
                        },
                    },
                },
            },
        }
    }
}

/// Whether a priced classifier result is backed by the exact positive gross
/// USD-micros recorded in the selected finding provenance. This is the formal
/// predicate used at the savings projection boundary: unpriced outcomes,
/// absent/zero basis, and any mismatch are rejected.
pub open spec fn priced_amount_matches_recorded(
    outcome: Outcome,
    recorded_gross_micros: Option<int>,
) -> bool {
    match outcome {
        Outcome::Match {
            component: Component::Priced { monthly_micros },
            ..
        } => monthly_micros > 0 && recorded_gross_micros == Some(monthly_micros),
        _ => false,
    }
}

/// A match always carries exactly one component: priced or explicitly unpriced.
/// Exclusions and unknown outcomes never carry a priced component.
pub open spec fn component_is_exclusive(outcome: Outcome) -> bool {
    match outcome {
        Outcome::Match { component, .. } => match component {
            Component::Priced { monthly_micros } => monthly_micros > 0,
            Component::Unpriced(_) => true,
        },
        Outcome::NoMatch(_) => true,
        Outcome::NotAssessed(_) => true,
    }
}

/// The exact threshold law shared by both IDs: a proven observation at or above
/// the rule threshold matches; one day below is a near-miss.
pub open spec fn threshold_met(observed_days: int, threshold: int) -> bool {
    observed_days >= threshold
}

} // verus!

// =====================================================================
// Cargo-native definitions (mirror the verus versions above).
// =====================================================================

/// Stable check IDs — one per EBS retention waste signal.
#[cfg(not(inventory_verus))]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CheckId {
    /// Volume attached to an instance proven stopped for the rule's days.
    StoppedInstanceRetention,
    /// Volume whose Kubernetes claim is proven released or unbound for the
    /// rule's days.
    UnclaimedKubernetesDisk,
}

#[cfg(not(inventory_verus))]
impl CheckId {
    /// Stable registration key; never renumbered.
    pub const fn as_str(&self) -> &'static str {
        match self {
            CheckId::StoppedInstanceRetention => "webs05.stopped_instance_retention",
            CheckId::UnclaimedKubernetesDisk => "webs05.unclaimed_kubernetes_disk",
        }
    }
}

/// Resource kinds this slice distinguishes; only EBS volumes are subject to
/// these checks, and snapshots are a wrong-kind exclusion.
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
    /// Admits a monthly rate only when its resolved AWS offer matches the
    /// EBS volume SKU and API name, region, unit, term, and effective instant.
    pub fn from_resolved(
        resolved: crate::prices::rate::ResolvedRate<'_>,
        region: &inventory_core::inventory::Region,
        at: crate::prices::p02::PriceInstant,
        volume_sku: &str,
        volume_api_name: VolumeApiName,
    ) -> Option<Self> {
        let volume_api_name_str = volume_api_name.as_str();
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
            && rate.unit() == crate::prices::p01::Unit::GBMonth
            && indexed.effective_interval().contains_instant(at))
        .then_some(Self {
            rate,
            volume_api_name,
        })
    }

    pub const fn volume_api_name(self) -> VolumeApiName {
        self.volume_api_name
    }

    const fn is_gib_month(self) -> bool {
        self.rate.unit() == crate::prices::p01::Unit::GBMonth
    }

    const fn rate_micros(self) -> Option<i128> {
        flux_core::scaled_rate_micros(
            self.rate.amount().scaled_units(),
            self.rate.unit() == crate::prices::p01::Unit::GBMonth,
        )
    }

    const fn is_usd(self) -> bool {
        self.rate.amount().currency() == crate::prices::p01::Currency::USD
    }
}

/// Proven instance attachment state; `None` means not observed.
#[cfg(not(inventory_verus))]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum InstanceState {
    Running,
    Stopped,
}

/// Proven Kubernetes claim state; `None` means not observed.
#[cfg(not(inventory_verus))]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ClaimState {
    Bound,
    Released,
    Unbound,
}

/// Proven per-volume evidence. Absent means unknown, never zero. Each check
/// reads only the state field its ID owns.
#[cfg(not(inventory_verus))]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Evidence {
    pub resource_kind: ResourceKind,
    /// Instance attachment state proven by the stopped-instance check.
    pub instance_state: Option<InstanceState>,
    /// Kubernetes claim state proven by the unclaimed-disk check.
    pub claim_state: Option<ClaimState>,
    /// Complete observation window in whole days; `None` means unavailable.
    pub observation_window_days: Option<i128>,
    /// Proven consecutive days satisfying the check's signal.
    pub observed_days: Option<i128>,
    /// Join with the instance or claim inventory proven complete.
    pub dependency_scope_complete: Option<bool>,
    /// Deletion protection or an equivalent protection flag.
    pub protected: bool,
    /// Backup or compliance retention hold.
    pub retained: bool,
    /// Provisioned size in whole GiB; `None` means not proven.
    pub provisioned_gib: Option<i128>,
    /// Quantity the resolved rate was proven for; must equal the provisioned
    /// size for a priced join.
    pub priced_gib: Option<i128>,
    /// EBS volume class proven by the inventory and used to bind its meter.
    pub volume_api_name: Option<VolumeApiName>,
    /// Rate admitted from the regional price index; callers cannot invent an amount or currency.
    pub monthly_rate: Option<MonthlyRateEvidence>,
    /// The price was resolved for the volume's region/term scope.
    pub price_scope_complete: bool,
}

/// Rule table row: one per registered ID.
#[cfg(not(inventory_verus))]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Rule {
    pub id: &'static str,
    pub check: CheckId,
    /// Eligible resource kind and deployment state.
    pub eligible_kind: &'static str,
    /// AWS APIs the evidence must come from.
    pub aws_source: &'static str,
    /// Unit of the priced quantity and rate.
    pub unit: &'static str,
    /// The evidenced signal this ID matches.
    pub signal: &'static str,
    /// Proven days at or above this threshold match.
    pub threshold_days: i128,
    /// The observation window must cover this many days.
    pub lookback_days: i128,
    /// Conditions that exclude a match.
    pub exclusion: &'static str,
    /// Remediation guidance; guidance is suppressed by any exclusion.
    pub remediation: &'static str,
}

#[cfg(not(inventory_verus))]
pub const STOPPED_RULE: Rule = Rule {
    id: "webs05.stopped_instance_retention",
    check: CheckId::StoppedInstanceRetention,
    eligible_kind: "AWS::EC2::Volume attached to a stopped EC2 instance",
    aws_source: "EC2 DescribeVolumes + DescribeInstances attachment state",
    unit: "GiB-month",
    signal: "instance proven stopped for at least 30 consecutive days",
    threshold_days: flux_core::stopped_threshold_days(),
    lookback_days: flux_core::stopped_lookback_days(),
    exclusion: "protected, retained, wrong kind, running instance, or window below 90 days",
    remediation: "review snapshotting and detaching the idle volume; do not modify automatically",
};

#[cfg(not(inventory_verus))]
pub const UNCLAIMED_RULE: Rule = Rule {
    id: "webs05.unclaimed_kubernetes_disk",
    check: CheckId::UnclaimedKubernetesDisk,
    eligible_kind: "AWS::EC2::Volume with a released or unbound Kubernetes claim",
    aws_source: "EKS/Kubernetes PVC describe + CSIDriver claim binding state",
    unit: "GiB-month",
    signal: "claim proven released or unbound for at least 14 consecutive days",
    threshold_days: flux_core::unclaimed_threshold_days(),
    lookback_days: flux_core::unclaimed_lookback_days(),
    exclusion: "protected, retained, wrong kind, bound claim, or window below 30 days",
    remediation: "review archiving and deleting the unclaimed disk; do not modify automatically",
};

/// Registration order is stable; callers must not filter or reorder it.
#[cfg(not(inventory_verus))]
pub const RULES: [Rule; 2] = [STOPPED_RULE, UNCLAIMED_RULE];

/// Rule lookup by check ID; the table is the single source of thresholds.
#[cfg(not(inventory_verus))]
pub const fn rule(check: CheckId) -> &'static Rule {
    match check {
        CheckId::StoppedInstanceRetention => &STOPPED_RULE,
        CheckId::UnclaimedKubernetesDisk => &UNCLAIMED_RULE,
    }
}

/// Why a check could not be assessed; always maps to "no savings claim".
#[cfg(not(inventory_verus))]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Unknown {
    /// The check's state field (instance or claim) was not observed.
    MissingInstanceState,
    MissingClaimState,
    /// The observation window is unavailable.
    MissingObservationWindow,
    /// The signal observation is unavailable.
    MissingObservations,
    /// The observation window covers less than the rule's lookback.
    ShortLookback,
    /// Observations exceed the window they belong to.
    InconsistentObservation,
    /// Dependency-scope completeness was not observed.
    MissingDependencyScope,
    /// The dependency join is proven incomplete.
    IncompleteDependencyScope,
    /// A quantity (window, observations, GiB) is negative.
    InvalidQuantity,
    /// A resolved rate is negative.
    InvalidRate,
    /// A required multiply would overflow i128.
    ArithmeticOverflow,
}

/// Why an otherwise matching ID carries no priced component.
#[cfg(not(inventory_verus))]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Unpriced {
    /// Provisioned size or priced quantity was not proven.
    MissingQuantity,
    /// The rate was not resolved for the volume's scope.
    MissingPriceScope,
    /// The per-GiB rate was not resolved.
    MissingRate,
    /// The resolved rate is not denominated in USD.
    UnsupportedCurrency,
    /// The priced quantity differs from the proven provisioned size.
    QuantityMismatch,
}

/// The priced component of a match: proven monthly cost, or an explicit
/// unpriced reason. A hygiene flag alone is a match with an explicit unpriced
/// reason, never a billing claim.
#[cfg(not(inventory_verus))]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Component {
    Priced { monthly_micros: i128 },
    Unpriced(Unpriced),
}

/// Exclusions: no match, and therefore no cleanup guidance.
#[cfg(not(inventory_verus))]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Exclusion {
    Protected,
    Retained,
    /// The resource kind is not an EBS volume.
    WrongKind,
    /// The check's signal is actively contradicted (running instance or bound
    /// claim).
    ActiveCounterexample,
    /// Proven days are below the rule threshold (near-miss).
    BelowThreshold,
}

/// The outcome for one (check, volume) pair.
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

/// Per-check signal gate; reads only the field its ID owns. Returns `None`
/// when the signal neither excludes nor blocks assessment.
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
    match flux_core::signal_decision(check as i32, instance, claim) {
        0 => None,
        1 => Some(Outcome::NotAssessed(Unknown::MissingInstanceState)),
        2 => Some(Outcome::NotAssessed(Unknown::MissingClaimState)),
        _ => Some(Outcome::NoMatch(Exclusion::ActiveCounterexample)),
    }
}

/// Observation interval gate: a complete window covering the rule's lookback
/// and observations that fit inside it.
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

/// Dependency scope gate: the inventory join must be proven complete.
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

/// Threshold gate: strictly fewer than the rule's proven days is a near-miss.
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

/// Pricing join. The priced quantity must equal the proven provisioned size and
/// the rate scope must be complete; otherwise the match carries an explicit
/// unpriced reason. Negative quantities or rates are not assessed. The checked
/// multiply is the only overflow-checked step; it fails closed.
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
    let monthly_micros = flux_core::checked_monthly_micros(quantity, rate_micros)
        .ok_or(Unknown::ArithmeticOverflow)?;
    Ok(Outcome::Match {
        check,
        observed_days,
        component: Component::Priced { monthly_micros },
    })
}

/// A matching ID whose component could not be priced; the reason is explicit.
#[cfg(not(inventory_verus))]
fn unpriced(check: CheckId, observed_days: i128, reason: Unpriced) -> Outcome {
    Outcome::Match {
        check,
        observed_days,
        component: Component::Unpriced(reason),
    }
}

/// Classify one volume against one check. Returns `NoMatch` for exclusions,
/// `NotAssessed` when required evidence is missing, otherwise the threshold
/// comparison decides whether the ID matches, and the pricing join decides the
/// component.
#[cfg(not(inventory_verus))]
pub fn classify(check: CheckId, ev: Evidence) -> Outcome {
    if ev.protected {
        return Outcome::NoMatch(Exclusion::Protected);
    }
    if ev.retained {
        return Outcome::NoMatch(Exclusion::Retained);
    }
    if ev.resource_kind != ResourceKind::EbsVolume {
        return Outcome::NoMatch(Exclusion::WrongKind);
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

#[cfg(kani)]
mod kani_proofs;
