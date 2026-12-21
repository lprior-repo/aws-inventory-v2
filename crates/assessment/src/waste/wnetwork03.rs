#![cfg_attr(inventory_verus, feature(proc_macro_hygiene))]

#[cfg(flux)]
extern crate flux_core;
#[cfg(inventory_verus)]
use vstd::prelude::*;

#[cfg(inventory_verus)]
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
pub const VPN_IDLE_BYTE_THRESHOLD: i128 = 1_000_000;
pub const VPN_SERIES_DAYS: usize = 14;
pub const PRICE_SCALE: i128 = 10_000_000_000;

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
        lookback_ms: 7 * DAY_MS,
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
        lookback_ms: 14 * DAY_MS,
    },
];
#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures result == match id {
    PolicyId::EmptyTransitGateway => RULES[0],
    PolicyId::VpnSustainedIdle => RULES[1],
}))]
pub const fn rule_for(id: PolicyId) -> Rule {
    match id {
        PolicyId::EmptyTransitGateway => RULES[0],
        PolicyId::VpnSustainedIdle => RULES[1],
    }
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
    pub series: Option<VpnSeries>,
}
#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Evaluation {
    rule: Rule,
    pub subject: Option<u64>,
    pub decision: Decision,
    pub evidence: Option<Evidence>,
}

#[cfg(inventory_verus)]
verus! {
    pub open spec fn interval_admits_spec(duration_ms: int, lookback_ms: int) -> bool {
        duration_ms > 0 && duration_ms >= lookback_ms
    }
    pub open spec fn within_threshold_spec(value: i128, threshold: i128) -> bool {
        value >= 0 && value <= threshold
    }
    pub open spec fn series_complete_partial_spec(series: VpnSeries, end: int) -> bool
        decreases end
    {
        if end <= 0 {
            true
        } else {
            series_complete_partial_spec(series, end - 1)
                && series.present[end - 1]
                && series.samples[end - 1].day_offset as int == end - 1
        }
    }
    pub open spec fn series_complete_spec(series: VpnSeries) -> bool {
        series_complete_partial_spec(series, VPN_SERIES_DAYS as int)
    }
    pub open spec fn series_values_valid_partial_spec(series: VpnSeries, end: int) -> bool
        decreases end
    {
        if end <= 0 {
            true
        } else {
            series_values_valid_partial_spec(series, end - 1)
                && 0 <= series.samples[end - 1].traffic_bytes <= i64::MAX as int
                && series.samples[end - 1].tunnels_up >= 0
        }
    }
    pub open spec fn series_values_valid_spec(series: VpnSeries) -> bool {
        series_values_valid_partial_spec(series, VPN_SERIES_DAYS as int)
    }
    pub open spec fn series_any_up_partial_spec(series: VpnSeries, end: int) -> bool
        decreases end
    {
        if end <= 0 {
            false
        } else {
            series_any_up_partial_spec(series, end - 1)
                || series.samples[end - 1].tunnels_up > 0
        }
    }
    pub open spec fn series_any_up_spec(series: VpnSeries) -> bool {
        series_any_up_partial_spec(series, VPN_SERIES_DAYS as int)
    }
    pub open spec fn series_partial_total_spec(series: VpnSeries, end: int) -> int
        decreases end
    {
        if end <= 0 {
            0
        } else {
            series_partial_total_spec(series, end - 1) + series.samples[end - 1].traffic_bytes as int
        }
    }
    pub open spec fn series_total_spec(series: VpnSeries) -> int {
        series_partial_total_spec(series, VPN_SERIES_DAYS as int)
    }
    pub open spec fn classification(observation: Observation, rule: Rule) -> Decision {
        if observation.subject.is_none() {
            Decision::Unknown(UnknownReason::MissingSubject)
        } else if observation.kind.is_none() {
            Decision::Unknown(UnknownReason::MissingKind)
        } else if observation.kind.get_Some_0() != rule.kind {
            Decision::NoMatch
        } else if observation.source.is_none() {
            Decision::Unknown(UnknownReason::MissingSource)
        } else if observation.source.get_Some_0() != rule.source {
            Decision::Unknown(UnknownReason::SourceMismatch)
        } else if observation.unit.is_none() {
            Decision::Unknown(UnknownReason::MissingUnit)
        } else if observation.unit.get_Some_0() != rule.signal_unit {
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
            } else if rule.signal == RuleSignal::SustainedIdleVpn && duration != rule.lookback_ms as int {
                Decision::Unknown(UnknownReason::IncompleteSeries)
            } else if observation.subject_scope.is_none() || observation.dependency_scope.is_none() {
                Decision::Unknown(UnknownReason::MissingDependencyScope)
            } else if observation.subject_scope.get_Some_0() != observation.dependency_scope.get_Some_0() {
                Decision::Unknown(UnknownReason::DependencyScopeMismatch)
            } else if observation.provenance.is_none() {
                Decision::Unknown(UnknownReason::MissingProvenance)
            } else if observation.provenance.get_Some_0() != rule.provenance {
                Decision::Unknown(UnknownReason::ProvenanceMismatch)
            } else if observation.protection.is_none() {
                Decision::Unknown(UnknownReason::MissingProtection)
            } else if rule.signal == RuleSignal::EmptyAttachments {
                if observation.attachments.is_none() {
                    Decision::Unknown(UnknownReason::MissingSignal)
                } else if observation.attachments.get_Some_0() > 0 {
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
                } else if series_any_up_spec(series) {
                    Decision::NoMatch
                } else if series_total_spec(series) > rule.threshold as int {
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
#[cfg_attr(inventory_verus, verus_spec(result => ensures result == series_complete_spec(*series)))]
fn series_complete(series: &VpnSeries) -> bool {
    let mut index = 0usize;
    let mut complete = true;
    #[cfg(inventory_verus)]
    proof! {
        reveal(series_complete_spec);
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
            reveal(series_complete_partial_spec);
            assert(series.present@[index as int] == *present);
            assert(series.samples@[index as int].day_offset == sample.day_offset);
            assert((usize::try_from(sample.day_offset).ok() == Some(index))
                == (sample.day_offset as int == index as int));
            assert(series_complete_partial_spec(*series, index as int + 1)
                == (series_complete_partial_spec(*series, index as int)
                    && *present
                    && sample.day_offset as int == index as int));
            assert(complete == series_complete_partial_spec(*series, index as int + 1));
        }
        index += 1;
    }
    complete
}
#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures result == series_values_valid_spec(*series)))]
fn series_values_valid(series: &VpnSeries) -> bool {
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
        if sample.traffic_bytes < 0
            || sample.traffic_bytes > i128::from(i64::MAX)
            || sample.tunnels_up < 0
        {
            valid = false;
        }
        #[cfg(inventory_verus)]
        proof! {
            reveal(series_values_valid_partial_spec);
            assert(series.samples@[index as int].traffic_bytes == sample.traffic_bytes);
            assert(series.samples@[index as int].tunnels_up == sample.tunnels_up);
            assert(series_values_valid_partial_spec(*series, index as int + 1)
                == (series_values_valid_partial_spec(*series, index as int)
                    && 0 <= sample.traffic_bytes <= i64::MAX
                    && sample.tunnels_up >= 0));
            assert(valid == series_values_valid_partial_spec(*series, index as int + 1));
        }
        index += 1;
    }
    valid
}
#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures result == series_any_up_spec(*series)))]
fn series_any_up(series: &VpnSeries) -> bool {
    let mut index = 0usize;
    let mut any_up = false;
    #[cfg(inventory_verus)]
    proof! {
        reveal(series_any_up_spec);
        reveal(series_any_up_partial_spec);
    }
    #[cfg_attr(inventory_verus, verus_spec(
        invariant
            index <= VPN_SERIES_DAYS,
            any_up == series_any_up_partial_spec(*series, index as int),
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
        if sample.tunnels_up > 0 {
            any_up = true;
        }
        #[cfg(inventory_verus)]
        proof! {
            reveal(series_any_up_partial_spec);
            assert(series.samples@[index as int].tunnels_up == sample.tunnels_up);
            assert(series_any_up_partial_spec(*series, index as int + 1)
                == (series_any_up_partial_spec(*series, index as int)
                    || sample.tunnels_up > 0));
            assert(any_up == series_any_up_partial_spec(*series, index as int + 1));
        }
        index += 1;
    }
    any_up
}
#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => requires series_values_valid_spec(*series), ensures result as int == series_total_spec(*series)))]
fn series_total(series: &VpnSeries) -> i128 {
    let mut index = 0usize;
    let mut total = 0i128;
    #[cfg(inventory_verus)]
    proof! {
        reveal(series_values_valid_spec);
        reveal_with_fuel(series_values_valid_partial_spec, 16);
        reveal(series_partial_total_spec);
        reveal(series_total_spec);
    }
    #[cfg_attr(inventory_verus, verus_spec(
        invariant
            index <= VPN_SERIES_DAYS,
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
        }
        total = total + sample.traffic_bytes;
        #[cfg(inventory_verus)]
        proof! {
            reveal(series_partial_total_spec);
            assert(series.samples@[index as int].traffic_bytes == sample.traffic_bytes);
            assert(series_partial_total_spec(*series, index as int + 1)
                == series_partial_total_spec(*series, index as int) + sample.traffic_bytes as int);
            assert(total as int == series_partial_total_spec(*series, index as int + 1));
        }
        index += 1;
    }
    total
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures result == classification(observation, rule)))]
pub fn classify(observation: Observation, rule: Rule) -> Decision {
    let result = if observation.subject.is_none() {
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
        let interval = observation.interval.unwrap();
        let duration = i128::from(interval.end_ms) - i128::from(interval.start_ms);
        if duration <= 0 {
            Decision::Unknown(UnknownReason::InvalidInterval)
        } else if !interval_admits(duration, rule.lookback_ms) {
            Decision::Unknown(UnknownReason::InsufficientLookback)
        } else if rule.signal == RuleSignal::SustainedIdleVpn && duration != rule.lookback_ms {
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
            if observation.attachments.is_none() {
                Decision::Unknown(UnknownReason::MissingSignal)
            } else if observation.attachments.unwrap() > 0 {
                Decision::NoMatch
            } else {
                Decision::Match
            }
        } else if observation.series.is_none() {
            Decision::Unknown(UnknownReason::MissingSignal)
        } else {
            let series = observation.series.unwrap();
            if !series_complete(&series) {
                Decision::Unknown(UnknownReason::IncompleteSeries)
            } else if !series_values_valid(&series) {
                Decision::Unknown(UnknownReason::InvalidSignal)
            } else if series_any_up(&series) {
                Decision::NoMatch
            } else if series_total(&series) > rule.threshold {
                Decision::NoMatch
            } else {
                Decision::Match
            }
        }
    };
    #[cfg(inventory_verus)]
    proof! {
        reveal(classification);
        reveal(series_complete_spec);
        reveal(series_complete_partial_spec);
        reveal(series_values_valid_spec);
        reveal(series_values_valid_partial_spec);
        reveal(series_any_up_spec);
        reveal(series_any_up_partial_spec);
        reveal(series_total_spec);
        reveal(series_partial_total_spec);
    }
    result
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    result.rule == rule,
    result.subject == observation.subject,
    result.decision == classification(observation, rule),
    result.decision == Decision::Match ==> result.evidence.is_some(),
    result.decision != Decision::Match ==> result.evidence.is_none(),
    result.decision == Decision::Match && result.evidence.is_some() ==> result.evidence.get_Some_0().series == observation.series,
    result.decision == Decision::Match && result.evidence.is_some() ==> result.evidence.get_Some_0().protection == observation.protection,
    result.decision == Decision::Match && result.evidence.is_some() ==> result.evidence.get_Some_0().scope == observation.dependency_scope,
))]
pub fn evaluate(observation: Observation, rule: Rule) -> Evaluation {
    let decision = classify(observation, rule);
    let evidence = if decision == Decision::Match {
        Some(Evidence {
            source: observation.source,
            unit: observation.unit,
            interval: observation.interval,
            scope: observation.dependency_scope,
            provenance: observation.provenance,
            protection: observation.protection,
            attachments: observation.attachments,
            series: observation.series,
        })
    } else {
        None
    };
    Evaluation {
        rule,
        subject: observation.subject,
        decision,
        evidence,
    }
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
#[cfg_attr(inventory_verus, verus_verify)]
impl PriceAmount {
    #[cfg_attr(inventory_verus, verus_spec(result => ensures result == self.minor))]
    pub const fn minor(self) -> i128 {
        self.minor
    }
    #[cfg_attr(inventory_verus, verus_spec(result => ensures result == self.currency))]
    pub const fn currency(self) -> [u8; 3] {
        self.currency
    }
    #[cfg_attr(inventory_verus, verus_spec(result => ensures result == self.rate_scaled))]
    pub const fn rate_scaled(self) -> i128 {
        self.rate_scaled
    }
    #[cfg_attr(inventory_verus, verus_spec(result => ensures result == self.quantity_scaled))]
    pub const fn quantity_scaled(self) -> i128 {
        self.quantity_scaled
    }
    #[cfg_attr(inventory_verus, verus_spec(result => ensures result == self.source))]
    pub const fn source(self) -> EvidenceSource {
        self.source
    }
    #[cfg_attr(inventory_verus, verus_spec(result => ensures result == self.provenance))]
    pub const fn provenance(self) -> Provenance {
        self.provenance
    }
    #[cfg_attr(inventory_verus, verus_spec(result => ensures result == self.scope))]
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
        aws_source: "EC2 DescribeTransitGatewayAttachments",
        units: "attachments; independently proven billed hours; USD/hour",
        evidenced_signal: "zero attachments in the same account and region",
        threshold: "attachments == 0",
        lookback: "7 days",
        exclusions: "any attachment; wrong kind; incomplete or mismatched scope",
        remediation: "review then remove only when unprotected and not retention-locked",
        billing: "verified billed hours and proven rate derive price; hygiene creates no charge",
    },
    PolicyDetails {
        id: "wnetwork03.vpn_sustained_idle",
        eligible_kind: "AWS::EC2::VPNConnection",
        aws_source: "CloudWatch VPN tunnel metrics",
        units: "14 daily tunnel/traffic samples; independently proven billed hours; USD/hour",
        evidenced_signal: "complete 14-day series with zero up tunnels and idle traffic",
        threshold: "series traffic total <= 1000000 and every tunnels_up == 0",
        lookback: "exactly 14 complete daily buckets",
        exclusions: "missing/reordered days; any up tunnel; excess total; wrong kind or scope",
        remediation: "review then disable or remove only when unprotected and not retention-locked",
        billing: "verified billed hours and proven rate derive price; hygiene creates no charge",
    },
];
