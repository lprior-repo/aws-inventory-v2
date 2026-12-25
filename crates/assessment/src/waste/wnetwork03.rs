#![cfg_attr(inventory_verus, feature(proc_macro_hygiene))]

#[cfg(flux)]
extern crate flux_core;
#[cfg(inventory_verus)]
use vstd::prelude::*;

#[cfg(inventory_verus)]
#[path = "wnetwork03/consumer.rs"]
pub(crate) mod consumer;
#[cfg(not(any(inventory_verus, flux)))]
mod consumer;
#[cfg(not(any(inventory_verus, flux)))]
mod report;
#[cfg(all(test, not(any(inventory_verus, flux))))]
mod tests;

#[cfg(not(any(inventory_verus, flux)))]
pub use consumer::Consumer;
#[cfg(not(any(inventory_verus, flux)))]
pub use consumer::{Request, assess};
#[cfg(not(any(inventory_verus, flux)))]
pub use report::{ReportConsumer, ReportError, ReportRequest};

pub const DAY_MS: i128 = 86_400_000;
#[cfg(not(inventory_verus))]
pub const VPN_IDLE_BYTE_THRESHOLD: i128 = 0;
#[cfg(not(inventory_verus))]
pub const VPN_SERIES_DAYS: usize = 30;
#[cfg(inventory_verus)]
verus! {
    pub const VPN_IDLE_BYTE_THRESHOLD: i128 = 0;
    pub const VPN_SERIES_DAYS: usize = 30;
}

pub const PRICE_SCALE: i128 = 10_000_000_000;
#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures result as int == price_scale_spec()))]
pub const fn price_scale() -> i128 {
    PRICE_SCALE
}

#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum PolicyId {
    EmptyTransitGateway,
    VpnSustainedIdle,
}
#[cfg_attr(inventory_verus, verus_verify)]
impl PolicyId {
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::EmptyTransitGateway => "wnetwork03.empty_transit_gateway",
            Self::VpnSustainedIdle => "wnetwork03.vpn_sustained_idle",
        }
    }
}
#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum NetworkKind {
    TransitGateway,
    VpnConnection,
    Other,
}
#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum EvidenceSource {
    Ec2TransitGatewayAttachments,
    CloudWatchVpnTunnelMetrics,
    BillingHoursLedger,
}
#[cfg_attr(inventory_verus, verus_verify)]
impl EvidenceSource {
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Ec2TransitGatewayAttachments => "ec2:transit-gateway-attachments",
            Self::CloudWatchVpnTunnelMetrics => "cloudwatch:vpn-tunnel-metrics",
            Self::BillingHoursLedger => "billing:hours-ledger",
        }
    }
}
#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Provenance {
    AwsEc2Api,
    AwsCloudWatch,
    AwsBilling,
}
#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Unit {
    Attachments,
    Bytes,
    Hours,
}
#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RuleSignal {
    EmptyAttachments,
    SustainedIdleVpn,
}
#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Rule {
    pub id: PolicyId,
    pub kind: NetworkKind,
    pub source: EvidenceSource,
    pub provenance: Provenance,
    pub signal_unit: Unit,
    pub price_unit: Unit,
    pub price_source: EvidenceSource,
    pub price_provenance: Provenance,
    pub rate_year: u16,
    pub rate_month: u8,
    pub rate_day: u8,
    pub signal: RuleSignal,
    pub threshold: i128,
    pub lookback_ms: i128,
}
#[cfg_attr(inventory_verus, verus_verify)]
pub const RULES: [Rule; 2] = [
    Rule {
        id: PolicyId::EmptyTransitGateway,
        kind: NetworkKind::TransitGateway,
        source: EvidenceSource::Ec2TransitGatewayAttachments,
        provenance: Provenance::AwsEc2Api,
        signal_unit: Unit::Attachments,
        price_unit: Unit::Hours,
        price_source: EvidenceSource::BillingHoursLedger,
        price_provenance: Provenance::AwsBilling,
        rate_year: 2026,
        rate_month: 12,
        rate_day: 19,
        signal: RuleSignal::EmptyAttachments,
        threshold: 0,
        lookback_ms: 2_592_000_000,
    },
    Rule {
        id: PolicyId::VpnSustainedIdle,
        kind: NetworkKind::VpnConnection,
        source: EvidenceSource::CloudWatchVpnTunnelMetrics,
        provenance: Provenance::AwsCloudWatch,
        signal_unit: Unit::Bytes,
        price_unit: Unit::Hours,
        price_source: EvidenceSource::BillingHoursLedger,
        price_provenance: Provenance::AwsBilling,
        rate_year: 2026,
        rate_month: 12,
        rate_day: 19,
        signal: RuleSignal::SustainedIdleVpn,
        threshold: VPN_IDLE_BYTE_THRESHOLD,
        lookback_ms: 2_592_000_000,
    },
];
#[cfg(inventory_verus)]
verus! {
    pub open spec fn price_scale_spec() -> int { 10_000_000_000int }
    pub open spec fn rule_for_spec(id: PolicyId) -> Rule {
        match id {
            PolicyId::EmptyTransitGateway => RULES[0],
            PolicyId::VpnSustainedIdle => RULES[1],
        }
    }
}
#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    result == rule_for_spec(id),
    id == PolicyId::EmptyTransitGateway ==> result.lookback_ms == 2_592_000_000,
    id == PolicyId::VpnSustainedIdle ==> result.lookback_ms == 2_592_000_000,
    result.threshold >= 0,
))]
pub const fn rule_for(id: PolicyId) -> Rule {
    let result = match id {
        PolicyId::EmptyTransitGateway => RULES[0],
        PolicyId::VpnSustainedIdle => RULES[1],
    };
    #[cfg(inventory_verus)]
    proof! {
        reveal(RULES);
        if id == PolicyId::EmptyTransitGateway {
            assert(result.lookback_ms == 30 * DAY_MS);
        } else {
            assert(result.lookback_ms == 30 * DAY_MS);
        }
        assert(result.threshold >= 0);
    }
    result
}

#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Interval {
    pub start_ms: i64,
    pub end_ms: i64,
}
#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct DependencyScope {
    pub account: u64,
    pub region: u32,
}
#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct BillingPartition {
    pub policy: PolicyId,
    pub subject: u64,
    pub interval: Interval,
    pub scope: DependencyScope,
}
#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Protection {
    Unprotected,
    Protected,
    RetentionLocked,
}
#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ProvenQuantity {
    pub amount_scaled: i128,
    pub unit: Unit,
    pub source: EvidenceSource,
    pub provenance: Provenance,
    pub scope: DependencyScope,
    pub partition: BillingPartition,
}
#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct VpnSample {
    pub day_offset: u32,
    pub tunnels_up: i64,
    pub traffic_bytes: i128,
}
#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct VpnSeries {
    pub samples: [VpnSample; VPN_SERIES_DAYS],
    pub present: [bool; VPN_SERIES_DAYS],
}
#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Observation {
    pub policy: PolicyId,
    pub subject: Option<u64>,
    pub kind: Option<NetworkKind>,
    pub source: Option<EvidenceSource>,
    pub unit: Option<Unit>,
    pub interval: Option<Interval>,
    pub subject_scope: Option<DependencyScope>,
    pub dependency_scope: Option<DependencyScope>,
    pub provenance: Option<Provenance>,
    pub attachments: Option<u32>,
    pub routes: Option<u32>,
    pub bytes: Option<i128>,
    pub series: Option<VpnSeries>,
    pub protection: Option<Protection>,
    pub quantity: Option<ProvenQuantity>,
}
#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum UnknownReason {
    MissingSubject,
    MissingKind,
    MissingSource,
    SourceMismatch,
    MissingUnit,
    UnitMismatch,
    MissingInterval,
    InvalidInterval,
    InsufficientLookback,
    IncompleteSeries,
    MissingDependencyScope,
    DependencyScopeMismatch,
    MissingProvenance,
    ProvenanceMismatch,
    MissingSignal,
    InvalidSignal,
    MissingProtection,
}
#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Decision {
    Match,
    NoMatch,
    Unknown(UnknownReason),
}
#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Evidence {
    pub source: Option<EvidenceSource>,
    pub unit: Option<Unit>,
    pub interval: Option<Interval>,
    pub scope: Option<DependencyScope>,
    pub provenance: Option<Provenance>,
    pub protection: Option<Protection>,
    pub attachments: Option<u32>,
    pub routes: Option<u32>,
    pub bytes: Option<i128>,
    pub series: Option<VpnSeries>,
}
#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Evaluation {
    pub rule: Rule,
    pub subject: Option<u64>,
    pub decision: Decision,
    pub evidence: Option<Evidence>,
}

#[cfg(inventory_verus)]
verus! {
    impl Publication {
        pub closed spec fn policy_spec(self) -> PolicyId { self.policy }
        pub closed spec fn subject_spec(self) -> Option<u64> { self.subject }
        pub closed spec fn decision_spec(self) -> Decision { self.decision }
        pub closed spec fn evidence_spec(self) -> Option<Evidence> { self.evidence }
        pub open spec fn savings_spec(self) -> Savings { self.savings }
    }
    impl Evaluation {
        pub open spec fn rule_spec(self) -> Rule { self.rule }
        pub open spec fn subject_spec(self) -> Option<u64> { self.subject }
        pub open spec fn decision_spec(self) -> Decision { self.decision }
        pub open spec fn evidence_spec(self) -> Option<Evidence> { self.evidence }
        pub open spec fn matches_observation(self, observation: Observation, rule: Rule) -> bool {
            self.rule_spec() == rule
                && self.subject_spec() == observation.subject
                && self.decision_spec() == classification(observation, rule)
                && (self.decision_spec() == Decision::Match ==> self.evidence_spec() == Some(Evidence {
                    source: observation.source,
                    unit: observation.unit,
                    interval: observation.interval,
                    scope: observation.dependency_scope,
                    provenance: observation.provenance,
                    protection: observation.protection,
                    attachments: observation.attachments,
                    routes: observation.routes,
                    bytes: observation.bytes,
                    series: observation.series,
                }))
                && (self.decision_spec() != Decision::Match ==> self.evidence_spec().is_none())
        }
    }

    pub open spec fn interval_admits_spec(duration_ms: int, lookback_ms: int) -> bool {
        duration_ms > 0 && duration_ms >= lookback_ms
    }
    pub open spec fn within_threshold_spec(value: i128, threshold: i128) -> bool {
        value >= 0 && value <= threshold
    }
    pub open spec fn vpn_signal_is_idle_spec(both_tunnels_up: bool, traffic_bytes: i128, threshold: i128) -> bool {
        both_tunnels_up && traffic_bytes == threshold && threshold == 0
    }
    pub open spec fn series_complete_partial_spec(series: VpnSeries, end: int) -> bool
        decreases if end <= 0 { 0 } else { end }
    {
        if end <= 0 { true }
        else if end <= VPN_SERIES_DAYS as int {
            series_complete_partial_spec(series, end - 1)
                && series.present[end - 1]
                && series.samples[end - 1].day_offset as int == end - 1
        } else { false }
    }
    pub open spec fn series_complete_spec(series: VpnSeries) -> bool {
        series_complete_partial_spec(series, 30int)
    }
    pub proof fn series_complete_partial_unfold(series: VpnSeries, end: int)
        requires 0 < end <= VPN_SERIES_DAYS as int,
        ensures series_complete_partial_spec(series, end)
            == (series_complete_partial_spec(series, end - 1)
                && series.present[end - 1]
                && series.samples[end - 1].day_offset as int == end - 1),
    {
        reveal(series_complete_partial_spec);
    }
    pub open spec fn series_values_valid_partial_spec(series: VpnSeries, end: int) -> bool
        decreases if end <= 0 { 0 } else { end }
    {
        if end <= 0 { true }
        else if end <= VPN_SERIES_DAYS as int {
            series_values_valid_partial_spec(series, end - 1)
                && 0 <= series.samples[end - 1].traffic_bytes <= i64::MAX as int
                && series.samples[end - 1].tunnels_up >= 0
        } else { false }
    }
    pub open spec fn series_values_valid_spec(series: VpnSeries) -> bool {
        series_values_valid_partial_spec(series, 30int)
    }
    pub proof fn series_values_valid_partial_unfold(series: VpnSeries, end: int)
        requires 0 < end <= VPN_SERIES_DAYS as int,
        ensures series_values_valid_partial_spec(series, end)
            == (series_values_valid_partial_spec(series, end - 1)
                && 0 <= series.samples[end - 1].traffic_bytes <= i64::MAX as int
                && series.samples[end - 1].tunnels_up >= 0),
    {
        reveal(series_values_valid_partial_spec);
    }
    pub proof fn series_values_valid_partial_mono(series: VpnSeries, a: int, b: int)
        requires
            0 <= a <= b <= VPN_SERIES_DAYS as int,
            series_values_valid_partial_spec(series, b),
        ensures series_values_valid_partial_spec(series, a),
        decreases b - a,
    {
        if a < b {
            series_values_valid_partial_unfold(series, b);
            series_values_valid_partial_mono(series, a, b - 1);
        }
    }
    pub open spec fn series_all_up_partial_spec(series: VpnSeries, end: int) -> bool
        decreases if end <= 0 { 0 } else { end }
    {
        if end <= 0 { true }
        else if end <= VPN_SERIES_DAYS as int {
            series_all_up_partial_spec(series, end - 1)
                && series.samples[end - 1].tunnels_up == 2
        } else { false }
    }
    pub open spec fn series_all_up_spec(series: VpnSeries) -> bool {
        series_all_up_partial_spec(series, 30int)
    }
    pub open spec fn series_partial_total_spec(series: VpnSeries, end: int) -> int
        decreases if end <= 0 { 0 } else { end }
    {
        if end <= 0 {
            0
        } else if end <= VPN_SERIES_DAYS as int {
            series_partial_total_spec(series, end - 1) + series.samples[end - 1].traffic_bytes as int
        } else {
            0
        }
    }
    pub open spec fn series_total_spec(series: VpnSeries) -> int {
        series_partial_total_spec(series, 30int)
    }
    pub open spec fn classification(observation: Observation, rule: Rule) -> Decision {
        if observation.subject.is_none() {
            Decision::Unknown(UnknownReason::MissingSubject)
        } else if observation.kind.is_none() {
            Decision::Unknown(UnknownReason::MissingKind)
        } else if observation.kind != Some(rule.kind) {
            Decision::NoMatch
        } else if observation.source.is_none() {
            Decision::Unknown(UnknownReason::MissingSource)
        } else if observation.source != Some(rule.source) {
            Decision::Unknown(UnknownReason::SourceMismatch)
        } else if observation.unit.is_none() {
            Decision::Unknown(UnknownReason::MissingUnit)
        } else if observation.unit != Some(rule.signal_unit) {
            Decision::Unknown(UnknownReason::UnitMismatch)
        } else if observation.interval.is_none() {
            Decision::Unknown(UnknownReason::MissingInterval)
        } else {
            let interval = observation.interval.get_Some_0();
            let duration = interval.end_ms as int - interval.start_ms as int;
            if duration <= 0 {
                Decision::Unknown(UnknownReason::InvalidInterval)
            } else if !interval_admits_spec(duration, rule.lookback_ms as int) {
                Decision::Unknown(UnknownReason::InsufficientLookback)
            } else if duration != rule.lookback_ms as int {
                Decision::Unknown(UnknownReason::IncompleteSeries)
            } else if observation.subject_scope.is_none() || observation.dependency_scope.is_none() {
                Decision::Unknown(UnknownReason::MissingDependencyScope)
            } else if observation.subject_scope != observation.dependency_scope {
                Decision::Unknown(UnknownReason::DependencyScopeMismatch)
            } else if observation.provenance.is_none() {
                Decision::Unknown(UnknownReason::MissingProvenance)
            } else if observation.provenance != Some(rule.provenance) {
                Decision::Unknown(UnknownReason::ProvenanceMismatch)
            } else if observation.protection.is_none() {
                Decision::Unknown(UnknownReason::MissingProtection)
            } else if rule.signal == RuleSignal::EmptyAttachments {
                if observation.attachments.is_none() || observation.routes.is_none() || observation.bytes.is_none() {
                    Decision::Unknown(UnknownReason::MissingSignal)
                } else if observation.attachments.get_Some_0() > 0
                    || observation.routes.get_Some_0() > 0
                    || observation.bytes.get_Some_0() > 0
                {
                    Decision::NoMatch
                } else {
                    Decision::Match
                }
            } else if observation.series.is_none() {
                Decision::Unknown(UnknownReason::MissingSignal)
            } else {
                let series = observation.series.get_Some_0();
                if !series_complete_spec(series) {
                    Decision::Unknown(UnknownReason::IncompleteSeries)
                } else if !series_values_valid_spec(series) {
                    Decision::Unknown(UnknownReason::InvalidSignal)
                } else if !vpn_signal_is_idle_spec(
                    series_all_up_spec(series),
                    series_total_spec(series) as i128,
                    rule.threshold,
                ) {
                    Decision::NoMatch
                } else {
                    Decision::Match
                }
            }
        }
    }
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures result == interval_admits_spec(duration_ms as int, lookback_ms as int)))]
#[cfg_attr(flux, flux::sig(fn(duration_ms: i128, lookback_ms: i128) -> bool[duration_ms > 0 && duration_ms >= lookback_ms]))]
pub const fn interval_admits(duration_ms: i128, lookback_ms: i128) -> bool {
    duration_ms > 0 && duration_ms >= lookback_ms
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures result == within_threshold_spec(value, threshold)))]
#[cfg_attr(flux, flux::sig(fn(value: i128, threshold: i128) -> bool[value >= 0 && value <= threshold]))]
pub const fn within_threshold(value: i128, threshold: i128) -> bool {
    value >= 0 && value <= threshold
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures result == vpn_signal_is_idle_spec(both_tunnels_up, traffic_bytes, threshold)))]
#[cfg_attr(flux, flux::sig(fn(both_tunnels_up: bool, traffic_bytes: i128, threshold: i128) -> bool[both_tunnels_up && traffic_bytes == threshold && threshold == 0]))]
pub const fn vpn_signal_is_idle(
    both_tunnels_up: bool,
    traffic_bytes: i128,
    threshold: i128,
) -> bool {
    both_tunnels_up && traffic_bytes == threshold && threshold == 0
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures result == series_complete_spec(*series)))]
fn series_complete(series: &VpnSeries) -> bool {
    let mut index = 0usize;
    let mut complete = true;
    #[cfg(inventory_verus)]
    proof! {
        reveal(series_complete_spec);
        reveal(series_complete_partial_spec);
        reveal(series_complete_partial_spec);
    }
    #[cfg_attr(inventory_verus, verus_spec(
        invariant
            index <= VPN_SERIES_DAYS,
            complete == series_complete_partial_spec(*series, index as int),
        decreases VPN_SERIES_DAYS - index,
    ))]
    while index < VPN_SERIES_DAYS {
        let Some(sample) = series.samples.get(index) else {
            return false;
        };
        let Some(present) = series.present.get(index) else {
            return false;
        };
        #[cfg(inventory_verus)]
        proof! {
            assert(*sample == series.samples@[index as int]);
            assert(*present == series.present@[index as int]);
        }
        if !*present || usize::try_from(sample.day_offset).ok() != Some(index) {
            complete = false;
        }
        #[cfg(inventory_verus)]
        proof! {
            series_complete_partial_unfold(*series, index as int + 1);
            assert(series.present@[index as int] == *present);
            assert(series.samples@[index as int].day_offset == sample.day_offset);
            assert((sample.day_offset as int == index as int)
                ==> (sample.day_offset as usize == index));
            assert(series_complete_partial_spec(*series, index as int + 1)
                == (series_complete_partial_spec(*series, index as int)
                    && *present
                    && sample.day_offset as int == index as int));
            assert(complete == series_complete_partial_spec(*series, index as int + 1));
        }
        index = index.saturating_add(1);
    }
    complete
}
#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures result == series_values_valid_spec(*series)))]
pub(crate) fn series_values_valid(series: &VpnSeries) -> bool {
    let mut index = 0usize;
    let mut valid = true;
    #[cfg(inventory_verus)]
    proof! {
        reveal(series_values_valid_spec);
        reveal(series_values_valid_partial_spec);
    }
    #[cfg_attr(inventory_verus, verus_spec(
        invariant
            index <= VPN_SERIES_DAYS,
            valid == series_values_valid_partial_spec(*series, index as int),
        decreases VPN_SERIES_DAYS - index,
    ))]
    while index < VPN_SERIES_DAYS {
        let Some(sample) = series.samples.get(index) else {
            return false;
        };
        #[cfg(inventory_verus)]
        proof! {
            assert(*sample == series.samples@[index as int]);
        }
        let sample_valid = sample.traffic_bytes >= 0
            && sample.traffic_bytes <= i128::from(i64::MAX)
            && sample.tunnels_up >= 0;
        if !sample_valid {
            valid = false;
        }
        #[cfg(inventory_verus)]
        proof! {
            assert((sample.tunnels_up < 0 || sample.traffic_bytes < 0 || sample.traffic_bytes > i64::MAX as i128) ==> !sample_valid);
            reveal(series_values_valid_partial_spec);
            series_values_valid_partial_unfold(*series, index as int + 1);
            assert(series.samples@[index as int].traffic_bytes == sample.traffic_bytes);
            assert(series.samples@[index as int].tunnels_up == sample.tunnels_up);
            assert(series_values_valid_partial_spec(*series, index as int + 1)
                == (series_values_valid_partial_spec(*series, index as int)
                    && 0 <= sample.traffic_bytes <= i64::MAX as int
                    && sample.tunnels_up >= 0));
            assert(!sample_valid ==> !valid);
            assert(valid == series_values_valid_partial_spec(*series, index as int + 1));
        }
        index = index.saturating_add(1);
    }
    valid
}
#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures result == series_all_up_spec(*series)))]
fn series_all_up(series: &VpnSeries) -> bool {
    let mut index = 0usize;
    let mut all_up = true;
    #[cfg(inventory_verus)]
    proof! {
        reveal(series_all_up_spec);
        reveal(series_all_up_partial_spec);
    }
    #[cfg_attr(inventory_verus, verus_spec(
        invariant
            index <= VPN_SERIES_DAYS,
            all_up == series_all_up_partial_spec(*series, index as int),
        decreases VPN_SERIES_DAYS - index,
    ))]
    while index < VPN_SERIES_DAYS {
        let Some(sample) = series.samples.get(index) else {
            return false;
        };
        #[cfg(inventory_verus)]
        proof! {
            assert(*sample == series.samples@[index as int]);
        }
        if sample.tunnels_up != 2 {
            all_up = false;
        }
        #[cfg(inventory_verus)]
        proof! {
            reveal(series_all_up_partial_spec);
            assert(series.samples@[index as int].tunnels_up == sample.tunnels_up);
            assert(series_all_up_partial_spec(*series, index as int + 1)
                == (series_all_up_partial_spec(*series, index as int)
                    && sample.tunnels_up == 2));
            assert(all_up == series_all_up_partial_spec(*series, index as int + 1));
        }
        index = index.saturating_add(1);
    }
    all_up
}
#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => requires series_values_valid_spec(*series), ensures result as int == series_total_spec(*series)))]
fn series_total(series: &VpnSeries) -> i128 {
    let mut index = 0usize;
    let mut total = 0i128;
    #[cfg(inventory_verus)]
    proof! {
        reveal(series_values_valid_spec);
        reveal(series_partial_total_spec);
        reveal(series_total_spec);
    }
    #[cfg_attr(inventory_verus, verus_spec(
        invariant
            index <= VPN_SERIES_DAYS,
            series_values_valid_spec(*series),
            series_values_valid_partial_spec(*series, index as int),
            total >= 0,
            total <= index as i128 * i64::MAX as i128,
            total as int == series_partial_total_spec(*series, index as int),
        decreases VPN_SERIES_DAYS - index,
    ))]
    while index < VPN_SERIES_DAYS {
        let Some(sample) = series.samples.get(index) else {
            return total;
        };
        #[cfg(inventory_verus)]
        proof! {
            assert(*sample == series.samples@[index as int]);
            reveal(series_values_valid_spec);
            reveal(series_values_valid_partial_spec);
            series_values_valid_partial_mono(*series, index as int + 1, VPN_SERIES_DAYS as int);
            series_values_valid_partial_unfold(*series, index as int + 1);
            assert(0 <= sample.traffic_bytes <= i64::MAX as i128);
        }
        total = match total.checked_add(sample.traffic_bytes) {
            Some(next) => next,
            None => return total,
        };
        #[cfg(inventory_verus)]
        proof! {
            reveal(series_values_valid_partial_spec);
            reveal(series_partial_total_spec);
            assert(series.samples@[index as int].traffic_bytes == sample.traffic_bytes);
            assert(series_partial_total_spec(*series, index as int + 1)
                == series_partial_total_spec(*series, index as int) + sample.traffic_bytes as int);
            assert(total as int == series_partial_total_spec(*series, index as int + 1));
        }
        index = index.saturating_add(1);
    }
    total
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures result == (a == b)))]
fn network_kind_eq(a: NetworkKind, b: NetworkKind) -> bool {
    match a {
        NetworkKind::TransitGateway => matches!(b, NetworkKind::TransitGateway),
        NetworkKind::VpnConnection => matches!(b, NetworkKind::VpnConnection),
        NetworkKind::Other => matches!(b, NetworkKind::Other),
    }
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures result == (o == Some(v))))]
fn opt_kind_is(o: Option<NetworkKind>, v: NetworkKind) -> bool {
    match o {
        Some(x) => network_kind_eq(x, v),
        None => false,
    }
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures result == (a == b)))]
fn source_eq(a: EvidenceSource, b: EvidenceSource) -> bool {
    match a {
        EvidenceSource::Ec2TransitGatewayAttachments => {
            matches!(b, EvidenceSource::Ec2TransitGatewayAttachments)
        }
        EvidenceSource::CloudWatchVpnTunnelMetrics => {
            matches!(b, EvidenceSource::CloudWatchVpnTunnelMetrics)
        }
        EvidenceSource::BillingHoursLedger => matches!(b, EvidenceSource::BillingHoursLedger),
    }
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures result == (o == Some(v))))]
fn opt_source_is(o: Option<EvidenceSource>, v: EvidenceSource) -> bool {
    match o {
        Some(x) => source_eq(x, v),
        None => false,
    }
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures result == (a == b)))]
fn unit_eq(a: Unit, b: Unit) -> bool {
    match a {
        Unit::Attachments => matches!(b, Unit::Attachments),
        Unit::Bytes => matches!(b, Unit::Bytes),
        Unit::Hours => matches!(b, Unit::Hours),
    }
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures result == (o == Some(v))))]
fn opt_unit_is(o: Option<Unit>, v: Unit) -> bool {
    match o {
        Some(x) => unit_eq(x, v),
        None => false,
    }
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures result == (a == b)))]
fn provenance_eq(a: Provenance, b: Provenance) -> bool {
    match a {
        Provenance::AwsEc2Api => matches!(b, Provenance::AwsEc2Api),
        Provenance::AwsCloudWatch => matches!(b, Provenance::AwsCloudWatch),
        Provenance::AwsBilling => matches!(b, Provenance::AwsBilling),
    }
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures result == (o == Some(v))))]
fn opt_provenance_is(o: Option<Provenance>, v: Provenance) -> bool {
    match o {
        Some(x) => provenance_eq(x, v),
        None => false,
    }
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures result == (a == b)))]
fn scope_eq(a: DependencyScope, b: DependencyScope) -> bool {
    a.account == b.account && a.region == b.region
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures result == (a == b)))]
fn opt_scope_eq(a: Option<DependencyScope>, b: Option<DependencyScope>) -> bool {
    match a {
        Some(x) => match b {
            Some(y) => scope_eq(x, y),
            None => false,
        },
        None => b.is_none(),
    }
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures result as int == end_ms as int - start_ms as int))]
fn interval_duration(start_ms: i64, end_ms: i64) -> i128 {
    i128::from(end_ms)
        .checked_sub(i128::from(start_ms))
        .unwrap_or_default()
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures result == classification(observation, rule)))]
pub fn classify(observation: Observation, rule: Rule) -> Decision {
    let result = if observation.subject.is_none() {
        Decision::Unknown(UnknownReason::MissingSubject)
    } else if observation.kind.is_none() {
        Decision::Unknown(UnknownReason::MissingKind)
    } else if !opt_kind_is(observation.kind, rule.kind) {
        Decision::NoMatch
    } else if observation.source.is_none() {
        Decision::Unknown(UnknownReason::MissingSource)
    } else if !opt_source_is(observation.source, rule.source) {
        Decision::Unknown(UnknownReason::SourceMismatch)
    } else if observation.unit.is_none() {
        Decision::Unknown(UnknownReason::MissingUnit)
    } else if !opt_unit_is(observation.unit, rule.signal_unit) {
        Decision::Unknown(UnknownReason::UnitMismatch)
    } else if let Some(interval) = observation.interval {
        let duration = interval_duration(interval.start_ms, interval.end_ms);
        if duration <= 0 {
            Decision::Unknown(UnknownReason::InvalidInterval)
        } else if !interval_admits(duration, rule.lookback_ms) {
            Decision::Unknown(UnknownReason::InsufficientLookback)
        } else if duration != rule.lookback_ms {
            Decision::Unknown(UnknownReason::IncompleteSeries)
        } else if observation.subject_scope.is_none() || observation.dependency_scope.is_none() {
            Decision::Unknown(UnknownReason::MissingDependencyScope)
        } else if !opt_scope_eq(observation.subject_scope, observation.dependency_scope) {
            Decision::Unknown(UnknownReason::DependencyScopeMismatch)
        } else if observation.provenance.is_none() {
            Decision::Unknown(UnknownReason::MissingProvenance)
        } else if !opt_provenance_is(observation.provenance, rule.provenance) {
            Decision::Unknown(UnknownReason::ProvenanceMismatch)
        } else if observation.protection.is_none() {
            Decision::Unknown(UnknownReason::MissingProtection)
        } else if matches!(rule.signal, RuleSignal::EmptyAttachments) {
            match (
                observation.attachments,
                observation.routes,
                observation.bytes,
            ) {
                (Some(attachments), Some(routes), Some(bytes)) => {
                    if attachments > 0 || routes > 0 || bytes > 0 {
                        Decision::NoMatch
                    } else {
                        Decision::Match
                    }
                }
                _ => Decision::Unknown(UnknownReason::MissingSignal),
            }
        } else if let Some(series) = observation.series {
            let complete = series_complete(&series);
            let values_valid = series_values_valid(&series);
            let all_up = series_all_up(&series);
            let total = if values_valid {
                series_total(&series)
            } else {
                0
            };
            #[cfg(inventory_verus)]
            proof! {
                reveal(series_complete_spec);
                reveal(series_values_valid_spec);
                reveal(series_all_up_spec);
                reveal(series_total_spec);
                reveal(series_complete_partial_spec);
                reveal(series_values_valid_partial_spec);
                reveal(series_all_up_partial_spec);
                reveal(series_partial_total_spec);
                assert(complete == series_complete_spec(series));
                assert(values_valid == series_values_valid_spec(series));
                assert(all_up == series_all_up_spec(series));
                if values_valid {
                    assert(total as int == series_total_spec(series));
                }
            }
            if !complete {
                #[cfg(inventory_verus)]
                proof! {
                    assert(complete == series_complete_spec(series));
                    assert(!complete);
                    assert(!series_complete_spec(series));
                }
                Decision::Unknown(UnknownReason::IncompleteSeries)
            } else if !values_valid {
                #[cfg(inventory_verus)]
                proof! {
                    assert(values_valid == series_values_valid_spec(series));
                    assert(!values_valid);
                    assert(!series_values_valid_spec(series));
                }
                Decision::Unknown(UnknownReason::InvalidSignal)
            } else if !vpn_signal_is_idle(all_up, total, rule.threshold) {
                Decision::NoMatch
            } else {
                Decision::Match
            }
        } else {
            Decision::Unknown(UnknownReason::MissingSignal)
        }
    } else {
        Decision::Unknown(UnknownReason::MissingInterval)
    };
    #[cfg(inventory_verus)]
    proof! {
        assert(result == classification(observation, rule)) by {
            reveal(classification);
            reveal(series_complete_spec);
            reveal(series_complete_partial_spec);
            reveal(series_values_valid_spec);
            reveal(series_values_valid_partial_spec);
            reveal(series_all_up_spec);
            reveal(series_all_up_partial_spec);
            reveal(series_total_spec);
            reveal(series_partial_total_spec);
            reveal(interval_admits_spec);
            reveal(within_threshold_spec);
            reveal(vpn_signal_is_idle_spec);
        }
    }
    result
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures result.matches_observation(observation, rule)))]
pub fn evaluate(observation: Observation, rule: Rule) -> Evaluation {
    let decision = classify(observation, rule);
    let evidence = match decision {
        Decision::Match => Some(Evidence {
            source: observation.source,
            unit: observation.unit,
            interval: observation.interval,
            scope: observation.dependency_scope,
            provenance: observation.provenance,
            protection: observation.protection,
            attachments: observation.attachments,
            routes: observation.routes,
            bytes: observation.bytes,
            series: observation.series,
        }),
        _ => None,
    };
    #[cfg(inventory_verus)]
    proof! {
        reveal(classification);
        assert(decision == classification(observation, rule));
        assert(decision == Decision::Match ==> evidence.is_some());
        assert(decision != Decision::Match ==> evidence.is_none());
        if decision == Decision::Match {
            assert(evidence == Some(Evidence {
                source: observation.source,
                unit: observation.unit,
                interval: observation.interval,
                scope: observation.dependency_scope,
                provenance: observation.provenance,
                protection: observation.protection,
                attachments: observation.attachments,
                routes: observation.routes,
                bytes: observation.bytes,
                series: observation.series,
            }));
            assert(evidence.get_Some_0().source == observation.source);
            assert(evidence.get_Some_0().unit == observation.unit);
            assert(evidence.get_Some_0().interval == observation.interval);
            assert(evidence.get_Some_0().provenance == observation.provenance);
            assert(evidence.get_Some_0().attachments == observation.attachments);
            assert(evidence.get_Some_0().routes == observation.routes);
            assert(evidence.get_Some_0().series == observation.series);
            assert(evidence.get_Some_0().protection == observation.protection);
            assert(evidence.get_Some_0().scope == observation.dependency_scope);
        } else {
            assert(evidence == None);
        }
    }
    let result = Evaluation {
        rule,
        subject: observation.subject,
        decision,
        evidence,
    };
    #[cfg(inventory_verus)]
    proof! {
        assert(decision == classification(observation, rule));
    }
    #[cfg(inventory_verus)]
    proof! {
        reveal(Evaluation::matches_observation);
        assert(result.matches_observation(observation, rule));
    }
    result
}

#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum UnpricedReason {
    QuantityUnavailable,
    RateUnavailable,
    QuantityNotProven,
    RateNotProven,
    PricingRejected,
    NegativeAmount,
}
#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BlockReason {
    Protected,
    RetentionLocked,
}
#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct PriceAmount {
    minor: i128,
    currency: [u8; 3],
    unit: Unit,
    rate_year: u16,
    rate_month: u8,
    rate_day: u8,
    rate_scaled: i128,
    quantity_scaled: i128,
    source: EvidenceSource,
    provenance: Provenance,
    scope: DependencyScope,
}
#[cfg(inventory_verus)]
verus! {
    impl PriceAmount {
        pub closed spec fn minor_spec(self) -> i128 { self.minor }
        pub closed spec fn unit_spec(self) -> Unit { self.unit }
        pub closed spec fn currency_spec(self) -> [u8; 3] { self.currency }
        pub closed spec fn rate_year_spec(self) -> u16 { self.rate_year }
        pub closed spec fn rate_month_spec(self) -> u8 { self.rate_month }
        pub closed spec fn rate_day_spec(self) -> u8 { self.rate_day }
        pub closed spec fn rate_scaled_spec(self) -> i128 { self.rate_scaled }
        pub closed spec fn quantity_scaled_spec(self) -> i128 { self.quantity_scaled }
        pub closed spec fn source_spec(self) -> EvidenceSource { self.source }
        pub closed spec fn provenance_spec(self) -> Provenance { self.provenance }
        pub closed spec fn scope_spec(self) -> DependencyScope { self.scope }
    }
}
#[cfg_attr(inventory_verus, verus_verify)]
impl PriceAmount {
    #[cfg_attr(inventory_verus, verus_spec(result => ensures result == self.minor_spec()))]
    pub const fn minor(self) -> i128 {
        self.minor
    }
    #[cfg_attr(inventory_verus, verus_spec(result => ensures result == self.unit_spec()))]
    pub const fn unit(self) -> Unit {
        self.unit
    }
    #[cfg_attr(inventory_verus, verus_spec(result => ensures result == self.currency_spec()))]
    pub const fn currency(self) -> [u8; 3] {
        self.currency
    }
    #[cfg_attr(inventory_verus, verus_spec(result => ensures result == self.rate_scaled_spec()))]
    pub const fn rate_scaled(self) -> i128 {
        self.rate_scaled
    }
    #[cfg_attr(inventory_verus, verus_spec(result => ensures result == self.quantity_scaled_spec()))]
    pub const fn quantity_scaled(self) -> i128 {
        self.quantity_scaled
    }
    #[cfg_attr(inventory_verus, verus_spec(result => ensures result == self.source_spec()))]
    pub const fn source(self) -> EvidenceSource {
        self.source
    }
    #[cfg_attr(inventory_verus, verus_spec(result => ensures result == self.provenance_spec()))]
    pub const fn provenance(self) -> Provenance {
        self.provenance
    }
    #[cfg_attr(inventory_verus, verus_spec(result => ensures result == self.scope_spec()))]
    pub const fn scope(self) -> DependencyScope {
        self.scope
    }
}
#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Savings {
    NotAssessed,
    NoMatch,
    Blocked(BlockReason),
    Unpriced(UnpricedReason),
    Priced(PriceAmount),
}
#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Remediation {
    NotAssessed,
    NoMatch,
    Blocked(BlockReason),
    ReviewCleanup,
}
#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Publication {
    pub policy: PolicyId,
    pub subject: Option<u64>,
    pub decision: Decision,
    pub evidence: Option<Evidence>,
    pub savings: Savings,
    pub remediation: Remediation,
}

#[cfg(not(any(inventory_verus, flux)))]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct PolicyDetails {
    pub id: &'static str,
    pub eligible_kind: &'static str,
    pub aws_source: &'static str,
    pub units: &'static str,
    pub evidenced_signal: &'static str,
    pub threshold: &'static str,
    pub lookback: &'static str,
    pub exclusions: &'static str,
    pub remediation: &'static str,
    pub billing: &'static str,
}
#[cfg(not(any(inventory_verus, flux)))]
pub const POLICIES: [PolicyDetails; 2] = [
    PolicyDetails {
        id: "wnetwork03.empty_transit_gateway",
        eligible_kind: "AWS::EC2::TransitGateway",
        aws_source: "EC2 DescribeTransitGatewayAttachments, DescribeTransitGatewayRouteTables, and 30-day byte evidence",
        units: "attachments, routes, bytes/30d; independently proven billed hours; USD total over the 30-day lookback",
        evidenced_signal: "zero active attachments, zero routes, and zero bytes in the same account and region",
        threshold: "attachments == 0 && routes == 0 && bytes == 0",
        lookback: "exactly 30 days",
        exclusions: "any attachment; wrong kind; incomplete or mismatched scope",
        remediation: "review then remove only when unprotected and not retention-locked",
        billing: "verified billed hours and proven rate derive price; hygiene creates no charge",
    },
    PolicyDetails {
        id: "wnetwork03.vpn_sustained_idle",
        eligible_kind: "AWS::EC2::VPNConnection",
        aws_source: "CloudWatch VPN tunnel metrics",
        units: "30 daily tunnel/traffic samples; independently proven billed hours; USD total over the 30-day lookback",
        evidenced_signal: "complete 30-day series with both tunnels up and zero traffic bytes",
        threshold: "series traffic total == 0 and every tunnels_up == 2",
        lookback: "exactly 30 complete daily buckets",
        exclusions: "missing/reordered days; either tunnel down; any traffic; wrong kind or scope",
        remediation: "review then disable or remove only when unprotected and not retention-locked",
        billing: "verified billed hours and proven rate derive price; hygiene creates no charge",
    },
];
