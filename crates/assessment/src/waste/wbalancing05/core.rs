#[cfg(inventory_verus)]
use vstd::{prelude::*, string::StringSliceAdditionalSpecFns};

#[cfg(not(any(inventory_verus, flux)))]
use std::vec::Vec;

#[path = "core/decision.rs"]
pub mod decision;
use self::decision::threshold_met;

#[cfg(not(inventory_verus))]
pub const LOOKBACK_MS: i128 = 7 * 24 * 60 * 60 * 1000;
#[cfg(not(inventory_verus))]
pub const MONEY_SCALE: i128 = 10_000_000_000;

#[cfg(inventory_verus)]
verus! {
    pub const LOOKBACK_MS: i128 = 7 * 24 * 60 * 60 * 1000;
    pub const MONEY_SCALE: i128 = 10_000_000_000;

    pub open spec fn lookback_ms_spec() -> int { 604_800_000int }
    pub open spec fn money_scale_spec() -> int { 10_000_000_000int }
}
pub const MAX_OBSERVATIONS: usize = 1024;
pub const MAX_PRICES: usize = 1024;

#[derive(Clone, Copy, Debug, Eq, Ord, PartialEq, PartialOrd)]
#[cfg_attr(inventory_verus, verus_verify)]
pub enum CheckId {
    UnreferencedSharedListener,
    DuplicateOverlappingLoadBalancer,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
#[cfg_attr(inventory_verus, verus_verify)]
pub enum Kind {
    Elbv2Listener,
    Elbv2LoadBalancer,
    Other,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
#[cfg_attr(inventory_verus, verus_verify)]
pub enum AwsSource {
    DescribeListeners,
    DescribeLoadBalancers,
    DescribeRules,
    Other,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
#[cfg_attr(inventory_verus, verus_verify)]
pub enum SignalUnit {
    ListenerReferences,
    OverlappingLoadBalancers,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
#[cfg_attr(inventory_verus, verus_verify)]
pub enum SignalState {
    Shared,
    Unshared,
    Overlapping,
    Disjoint,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
#[cfg_attr(inventory_verus, verus_verify)]
pub enum EvidenceScope {
    Complete,
    Partial,
    Unknown,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
#[cfg_attr(inventory_verus, verus_verify)]
pub enum Protection {
    None,
    Protected,
    RetentionLocked,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
#[cfg_attr(inventory_verus, verus_verify)]
pub enum Exclusion {
    Protection,
    RetentionLock,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
#[cfg_attr(inventory_verus, verus_verify)]
pub enum Remediation {
    ReviewAndRemoveUnreferencedSharedListener,
    ReviewAndConsolidateDuplicateLoadBalancer,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
#[cfg_attr(inventory_verus, verus_verify)]
pub enum PriceUnit {
    ListenerHours,
    LoadBalancerHours,
    Other,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
#[cfg_attr(inventory_verus, verus_verify)]
pub enum PriceSource {
    AwsPriceList,
    Unknown,
}

#[derive(Clone, Copy, Debug, Eq, Ord, PartialEq, PartialOrd)]
#[cfg_attr(inventory_verus, verus_verify)]
pub struct RateDate {
    pub(crate) year: u16,
    pub(crate) month: u8,
    pub(crate) day: u8,
}

#[cfg_attr(inventory_verus, verus_verify)]
impl RateDate {
    pub const fn new(year: u16, month: u8, day: u8) -> Self {
        Self { year, month, day }
    }
    pub const fn year(self) -> u16 {
        self.year
    }
    pub const fn month(self) -> u8 {
        self.month
    }
    pub const fn day(self) -> u8 {
        self.day
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
#[cfg_attr(inventory_verus, verus_verify)]
pub enum RateVerification {
    Verified,
    Unverified,
}

/// Copyable canonical region identity carried from the AWS observation scope
/// into rate provenance without relying on caller-supplied price dimensions.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
#[cfg_attr(inventory_verus, verus_verify)]
pub struct RegionBinding {
    pub(crate) bytes: [u8; 64],
    pub(crate) length: u8,
}

#[cfg(not(inventory_verus))]
impl RegionBinding {
    pub fn from_region(region: &inventory_core::inventory::Region) -> Option<Self> {
        let value = region.as_str();
        let bytes = value.as_bytes();
        if value == "global"
            || bytes.is_empty()
            || bytes.len() > 64
            || !bytes.iter().all(u8::is_ascii)
        {
            return None;
        }
        let mut region = [0; 64];
        region.get_mut(..bytes.len())?.copy_from_slice(bytes);
        Some(Self {
            bytes: region,
            length: u8::try_from(bytes.len()).ok()?,
        })
    }

    pub fn as_str(&self) -> &str {
        self.bytes
            .get(..usize::from(self.length))
            .and_then(|bytes| std::str::from_utf8(bytes).ok())
            .unwrap_or("")
    }

    pub(crate) fn matches(&self, value: &str) -> bool {
        let value = value.as_bytes();
        let length = usize::from(self.length);
        length == value.len()
            && self
                .bytes
                .get(..length)
                .is_some_and(|region| region == value)
    }
}

/// Independent price-list evidence. Its fields are crate-visible only so a
/// consumer cannot mint a verified rate; the adapter obtains them from a
/// resolved PriceIndex rate. Getters expose the audit trail without minting.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
#[cfg_attr(inventory_verus, verus_verify)]
pub struct RateProvenance {
    pub(crate) source_sha256: [u8; 32],
    pub(crate) product: PriceUnit,
    pub(crate) verification: RateVerification,
    pub(crate) rate_minor_per_scaled_hour: i128,
    pub(crate) quantity_scaled: i128,
    pub(crate) currency: [u8; 3],
    pub(crate) rate_date: RateDate,
    pub(crate) interval: Interval,
    pub(crate) effective_start: RateDate,
    pub(crate) effective_end: Option<RateDate>,
    pub(crate) region: RegionBinding,
}

#[cfg(not(inventory_verus))]
impl RateProvenance {
    pub const fn source_sha256(&self) -> &[u8; 32] {
        &self.source_sha256
    }
    pub const fn product(&self) -> PriceUnit {
        self.product
    }
    pub const fn verification(&self) -> RateVerification {
        self.verification
    }
    pub const fn currency(&self) -> [u8; 3] {
        self.currency
    }
    pub const fn rate_date(&self) -> RateDate {
        self.rate_date
    }
    pub const fn interval(&self) -> Interval {
        self.interval
    }
    pub const fn region(&self) -> RegionBinding {
        self.region
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
#[cfg_attr(inventory_verus, verus_verify)]
pub struct Interval {
    pub start_ms: i128,
    pub end_ms: i128,
    pub complete: bool,
    /// UTC date containing start_ms. The classifier derives this from the
    /// timestamps rather than trusting the producer's label.
    pub date: RateDate,
}

#[cfg(not(inventory_verus))]
const MILLIS_PER_DAY: i128 = 86_400_000;

#[cfg(inventory_verus)]
verus! {
    const MILLIS_PER_DAY: i128 = 86_400_000;
    pub open spec fn millis_per_day_spec() -> int { 86_400_000int }
}

/// Derive the UTC calendar date containing a Unix timestamp. Keeping this
/// conversion in the verified core prevents a producer from pairing a valid
/// rate with a mislabeled observation interval.
#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures result == utc_date_spec(milliseconds)))]
fn utc_date(milliseconds: i128) -> Option<RateDate> {
    if milliseconds < 0 {
        return None;
    }
    // Howard Hinnant's civil-from-days algorithm, with the Unix epoch
    // offset. All inputs here are non-negative, so division and remainder
    // have the same truncation semantics in Rust and in the spec.
    let days = milliseconds / 86_400_000;
    let z = days + 719_468;
    let era = z / 146_097;
    let day_of_era = z % 146_097;
    let year_of_era =
        (day_of_era - day_of_era / 1_460 + day_of_era / 36_524 - day_of_era / 146_096) / 365;
    let mut year = year_of_era + era * 400;
    let day_of_year = day_of_era - (365 * year_of_era + year_of_era / 4 - year_of_era / 100);
    let month_prime = (5 * day_of_year + 2) / 153;
    let day = day_of_year - (153 * month_prime + 2) / 5 + 1;
    let month = if month_prime < 10 {
        month_prime + 3
    } else {
        month_prime - 9
    };
    if month <= 2 {
        year += 1;
    }
    if year < 0 || year > 65_535 || month < 0 || month > 255 || day < 0 || day > 255 {
        return None;
    }
    Some(RateDate::new(
        u16::try_from(year).ok()?,
        u8::try_from(month).ok()?,
        u8::try_from(day).ok()?,
    ))
}

/// Return the first and last UTC dates covered by a half-open interval.
/// The end timestamp is exclusive, hence the one-millisecond adjustment.
#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures result == interval_dates_spec(*interval)))]
fn interval_dates(interval: &Interval) -> Option<(RateDate, RateDate)> {
    if interval.start_ms < 0 || interval.end_ms <= interval.start_ms {
        return None;
    }
    let start = utc_date(interval.start_ms)?;
    let end_millis = interval.end_ms.checked_sub(1)?;
    let end = utc_date(end_millis)?;
    Some((start, end))
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
#[cfg_attr(inventory_verus, verus_verify)]
pub struct Provenance {
    pub evidence_id: u64,
    pub scope_digest: u64,
    pub observation_digest: u64,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
#[cfg_attr(inventory_verus, verus_verify)]
pub struct Signal {
    pub unit: SignalUnit,
    pub state: SignalState,
    pub count: i128,
    /// Measured listener-hours or load-balancer-hours, in 10^10-scaled units.
    pub billable_quantity_scaled: Option<i128>,
    pub active_counterexample: bool,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
#[cfg_attr(inventory_verus, verus_verify)]
pub struct Observation<S> {
    pub id: CheckId,
    pub subject: S,
    /// Canonical deployed AWS region captured with the observation, never copied from pricing input.
    pub region: RegionBinding,
    pub kind: Kind,
    pub source: Option<AwsSource>,
    pub dependency_source: Option<AwsSource>,
    pub provenance: Option<Provenance>,
    pub interval: Option<Interval>,
    pub scope: EvidenceScope,
    pub signal: Option<Signal>,
    pub protection: Protection,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
#[cfg_attr(inventory_verus, verus_verify)]
pub struct Price<S> {
    pub id: CheckId,
    pub subject: S,
    pub interval: Interval,
    pub unit: PriceUnit,
    pub source: PriceSource,
    pub rate_provenance: Option<RateProvenance>,
    pub quantity_scaled: i128,
    pub rate_minor_per_scaled_hour: i128,
    pub amount_minor: i128,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
#[cfg_attr(inventory_verus, verus_verify)]
pub struct PolicyCore {
    pub kind: Kind,
    pub source: AwsSource,
    pub dependency_source: AwsSource,
    pub unit: SignalUnit,
    pub state: SignalState,
    pub threshold: i128,
    pub at_least: bool,
    pub lookback_ms: i128,
    pub price_unit: PriceUnit,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct Policy {
    pub core: PolicyCore,
    pub eligible_kind: &'static str,
    pub aws_service: &'static str,
    pub sources: [AwsSource; 2],
    pub units: &'static str,
    pub evidenced_signal: &'static str,
    pub threshold_rule: &'static str,
    pub lookback: &'static str,
    pub exclusions: [Exclusion; 2],
    pub remediation: Remediation,
    pub remediation_guidance: &'static str,
}

pub const POLICIES: [Policy; 2] = [
    Policy {
        core: CheckId::UnreferencedSharedListener.core(),
        eligible_kind: "AWS::ElasticLoadBalancingV2::Listener",
        aws_service: "Elastic Load Balancing v2",
        sources: [AwsSource::DescribeListeners, AwsSource::DescribeRules],
        units: "listener references",
        evidenced_signal: "shared listener with zero references in the complete rule scope",
        threshold_rule: "reference count == 0",
        lookback: "complete 7-day observation interval",
        exclusions: [Exclusion::Protection, Exclusion::RetentionLock],
        remediation: Remediation::ReviewAndRemoveUnreferencedSharedListener,
        remediation_guidance: "Review ownership and dependencies, then remove the unreferenced shared listener.",
    },
    Policy {
        core: CheckId::DuplicateOverlappingLoadBalancer.core(),
        eligible_kind: "AWS::ElasticLoadBalancingV2::LoadBalancer",
        aws_service: "Elastic Load Balancing v2",
        sources: [
            AwsSource::DescribeLoadBalancers,
            AwsSource::DescribeListeners,
        ],
        units: "overlapping load balancers",
        evidenced_signal: "duplicate footprint with at least one overlapping peer in the complete listener scope",
        threshold_rule: "overlapping peer count >= 1",
        lookback: "complete 7-day observation interval",
        exclusions: [Exclusion::Protection, Exclusion::RetentionLock],
        remediation: Remediation::ReviewAndConsolidateDuplicateLoadBalancer,
        remediation_guidance: "Review ownership and traffic dependencies, then consolidate the duplicate load balancer.",
    },
];

impl CheckId {
    pub const ALL: [Self; 2] = [
        Self::UnreferencedSharedListener,
        Self::DuplicateOverlappingLoadBalancer,
    ];

    pub const fn as_str(self) -> &'static str {
        match self {
            Self::UnreferencedSharedListener => {
                "aiwbalancing05.balancing.unreferenced_shared_listener"
            }
            Self::DuplicateOverlappingLoadBalancer => {
                "aiwbalancing05.balancing.duplicate_overlapping_lb_footprint"
            }
        }
    }

    pub const fn policy(self) -> Policy {
        let [listener, duplicate] = POLICIES;
        match self {
            Self::UnreferencedSharedListener => listener,
            Self::DuplicateOverlappingLoadBalancer => duplicate,
        }
    }

    #[cfg_attr(inventory_verus, verus_verify)]
    #[cfg_attr(inventory_verus, verus_spec(result => ensures result == policy_core_spec(self)))]
    pub const fn core(self) -> PolicyCore {
        match self {
            Self::UnreferencedSharedListener => PolicyCore {
                kind: Kind::Elbv2Listener,
                source: AwsSource::DescribeListeners,
                dependency_source: AwsSource::DescribeRules,
                unit: SignalUnit::ListenerReferences,
                state: SignalState::Shared,
                threshold: 0,
                at_least: false,
                lookback_ms: 604_800_000,
                price_unit: PriceUnit::ListenerHours,
            },
            Self::DuplicateOverlappingLoadBalancer => PolicyCore {
                kind: Kind::Elbv2LoadBalancer,
                source: AwsSource::DescribeLoadBalancers,
                dependency_source: AwsSource::DescribeListeners,
                unit: SignalUnit::OverlappingLoadBalancers,
                state: SignalState::Overlapping,
                threshold: 1,
                at_least: true,
                lookback_ms: 604_800_000,
                price_unit: PriceUnit::LoadBalancerHours,
            },
        }
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
#[cfg_attr(inventory_verus, verus_verify)]
pub enum NotAssessedReason {
    MissingSource,
    MissingDependencySource,
    MissingProvenance,
    MissingInterval,
    InvalidInterval,
    IncompleteInterval,
    InsufficientLookback,
    IncompleteScope,
    MissingSignal,
    MissingQuantity,
    InvalidSignal,
    ConflictingEvidence,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
#[cfg_attr(inventory_verus, verus_verify)]
pub enum UnpricedReason {
    MissingPrice,
    ConflictingPrice,
    /// The policy has no independently evidenced avoidable charge.
    NoAvoidableCharge,
    SubjectMismatch,
    CheckMismatch,
    IntervalMismatch,
    UnitMismatch,
    UnknownSource,
    MissingProvenance,
    UnverifiedRate,
    StaleRate,
    RateMismatch,
    ProductMismatch,
    CurrencyMismatch,
    InvalidQuantity,
    InvalidAmount,
    AmountOverflow,
    InexactAmount,
    AmountQuantityMismatch,
    QuantityMismatch,
    RegionMismatch,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
#[cfg_attr(inventory_verus, verus_verify)]
pub enum Decision {
    NotAssessed,
    NoSavings,
    RemediationRecommended,
    Protected,
    RetentionBlocked,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
#[cfg_attr(inventory_verus, verus_verify)]
pub enum Pricing<S> {
    Priced(Price<S>),
    Unpriced(UnpricedReason),
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
#[cfg_attr(inventory_verus, verus_verify)]
pub struct Assessment<S> {
    pub id: CheckId,
    pub subject: S,
    pub evidence: Observation<S>,
    pub pricing: Pricing<S>,
    pub decision: Decision,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
#[cfg_attr(inventory_verus, verus_verify)]
pub struct Publication<S> {
    pub id: CheckId,
    pub subject: S,
    pub amount_minor: i128,
    pub rate_provenance: RateProvenance,
}

#[cfg(not(inventory_verus))]
impl<S> Assessment<S> {
    pub fn remediation(&self) -> Option<Remediation> {
        if self.decision == Decision::RemediationRecommended {
            Some(self.id.policy().remediation)
        } else {
            None
        }
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
#[cfg_attr(inventory_verus, verus_verify)]
pub enum Classification<S> {
    Match(Assessment<S>),
    NoMatch,
    Unknown(NotAssessedReason),
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
#[cfg_attr(inventory_verus, verus_verify)]
pub(crate) enum PriceSelection<S> {
    Missing,
    One(Price<S>),
    Conflict,
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures result == observation_fault_spec(*observation)))]
fn observation_fault<S: Copy>(observation: &Observation<S>) -> Option<NotAssessedReason> {
    let policy = observation.id.core();
    if observation.source.is_none() {
        return Some(NotAssessedReason::MissingSource);
    }
    if observation.dependency_source.is_none() {
        return Some(NotAssessedReason::MissingDependencySource);
    }
    if observation.provenance.is_none() {
        return Some(NotAssessedReason::MissingProvenance);
    }
    let Some(interval) = observation.interval else {
        return Some(NotAssessedReason::MissingInterval);
    };
    if !interval.complete {
        return Some(NotAssessedReason::IncompleteInterval);
    }
    if interval.start_ms < 0 || interval.end_ms <= interval.start_ms {
        return Some(NotAssessedReason::InvalidInterval);
    }
    if interval.end_ms - interval.start_ms < policy.lookback_ms {
        return Some(NotAssessedReason::InsufficientLookback);
    }
    if observation.scope != EvidenceScope::Complete {
        return Some(NotAssessedReason::IncompleteScope);
    }
    let Some(signal) = observation.signal else {
        return Some(NotAssessedReason::MissingSignal);
    };
    if signal.count < 0 {
        return Some(NotAssessedReason::InvalidSignal);
    }
    let Some(quantity_scaled) = signal.billable_quantity_scaled else {
        return Some(NotAssessedReason::MissingQuantity);
    };
    if quantity_scaled < 0 {
        return Some(NotAssessedReason::InvalidSignal);
    }
    None
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures result == eligible_spec(*observation)))]
fn eligible<S: Copy>(observation: &Observation<S>) -> bool {
    let policy = observation.id.core();
    observation.kind == policy.kind
        && observation.source == Some(policy.source)
        && observation.dependency_source == Some(policy.dependency_source)
        && match observation.signal {
            Some(signal) => {
                signal.unit == policy.unit
                    && signal.state == policy.state
                    && !signal.active_counterexample
                    && threshold_met(signal.count, policy.threshold, policy.at_least)
            }
            None => false,
        }
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures result == price_fault_spec(*observation, *price)))]
fn price_fault<S: Copy + PartialEq>(
    observation: &Observation<S>,
    price: &Price<S>,
) -> Option<UnpricedReason> {
    if price.subject != observation.subject {
        return Some(UnpricedReason::SubjectMismatch);
    }
    if price.id != observation.id {
        return Some(UnpricedReason::CheckMismatch);
    }
    let Some(interval) = observation.interval else {
        return Some(UnpricedReason::IntervalMismatch);
    };
    if price.interval != interval {
        return Some(UnpricedReason::IntervalMismatch);
    }
    let Some((start_date, end_date)) = interval_dates(&interval) else {
        return Some(UnpricedReason::IntervalMismatch);
    };
    if interval.date != start_date {
        return Some(UnpricedReason::IntervalMismatch);
    }
    if price.unit != observation.id.core().price_unit {
        return Some(UnpricedReason::UnitMismatch);
    }
    if price.source != PriceSource::AwsPriceList {
        return Some(UnpricedReason::UnknownSource);
    }
    if price.quantity_scaled < 0 || price.rate_minor_per_scaled_hour < 0 {
        return Some(UnpricedReason::InvalidQuantity);
    }
    if price.amount_minor < 0 {
        return Some(UnpricedReason::InvalidAmount);
    }
    let Some(provenance) = price.rate_provenance else {
        return Some(UnpricedReason::MissingProvenance);
    };
    if provenance.verification != RateVerification::Verified {
        return Some(UnpricedReason::UnverifiedRate);
    }
    if provenance.source_sha256 == [0; 32] {
        return Some(UnpricedReason::MissingProvenance);
    }
    if provenance.product != price.unit || provenance.product != observation.id.core().price_unit {
        return Some(UnpricedReason::ProductMismatch);
    }
    if provenance.region != observation.region {
        return Some(UnpricedReason::RegionMismatch);
    }
    if provenance.currency != *b"USD" {
        return Some(UnpricedReason::CurrencyMismatch);
    }
    if provenance.interval != price.interval {
        return Some(UnpricedReason::IntervalMismatch);
    }
    if provenance.rate_date != start_date
        || provenance.effective_start > start_date
        || match provenance.effective_end {
            Some(end) => end <= end_date,
            None => false,
        }
    {
        return Some(UnpricedReason::StaleRate);
    }
    if provenance.rate_minor_per_scaled_hour != price.rate_minor_per_scaled_hour {
        return Some(UnpricedReason::RateMismatch);
    }
    if provenance.quantity_scaled != price.quantity_scaled {
        return Some(UnpricedReason::QuantityMismatch);
    }
    let Some(product) = price
        .quantity_scaled
        .checked_mul(price.rate_minor_per_scaled_hour)
    else {
        return Some(UnpricedReason::AmountOverflow);
    };
    if product % 10_000_000_000 != 0 {
        return Some(UnpricedReason::InexactAmount);
    }
    if product / 10_000_000_000 != price.amount_minor {
        return Some(UnpricedReason::AmountQuantityMismatch);
    }
    let Some(quantity_scaled) = observation
        .signal
        .and_then(|signal| signal.billable_quantity_scaled)
    else {
        return Some(UnpricedReason::QuantityMismatch);
    };
    if quantity_scaled != price.quantity_scaled {
        return Some(UnpricedReason::QuantityMismatch);
    }
    // A listener reference count is not a separately metered avoidable
    // charge. Until independent listener-hour evidence exists, never turn
    // this signal into savings or a remediation publication.
    if observation.id == CheckId::UnreferencedSharedListener {
        return Some(UnpricedReason::NoAvoidableCharge);
    }
    None
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures result == decision_spec(*observation, amount_minor)))]
fn decision<S: Copy>(observation: &Observation<S>, amount_minor: i128) -> Decision {
    if amount_minor == 0 {
        return Decision::NoSavings;
    }
    match observation.protection {
        Protection::None => Decision::RemediationRecommended,
        Protection::Protected => Decision::Protected,
        Protection::RetentionLocked => Decision::RetentionBlocked,
    }
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures result == matched_selection_spec(observation, selection)))]
fn matched<S: Copy + PartialEq>(
    observation: Observation<S>,
    selection: PriceSelection<S>,
) -> Classification<S> {
    let pricing = match selection {
        PriceSelection::Missing
            if observation.id == CheckId::UnreferencedSharedListener
                && observation_fault(&observation).is_none() =>
        {
            Pricing::Unpriced(UnpricedReason::NoAvoidableCharge)
        }
        PriceSelection::Missing => Pricing::Unpriced(UnpricedReason::MissingPrice),
        PriceSelection::Conflict => Pricing::Unpriced(UnpricedReason::ConflictingPrice),
        PriceSelection::One(price) => match price_fault(&observation, &price) {
            Some(reason) => Pricing::Unpriced(reason),
            None => Pricing::Priced(price),
        },
    };
    let decision = match pricing {
        Pricing::Priced(price) => decision(&observation, price.amount_minor),
        Pricing::Unpriced(_) => Decision::NotAssessed,
    };
    Classification::Match(Assessment {
        id: observation.id,
        subject: observation.subject,
        evidence: observation,
        pricing,
        decision,
    })
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures result == classify_selection_spec(observation, selection)))]
fn classify_selection<S: Copy + PartialEq>(
    observation: Observation<S>,
    selection: PriceSelection<S>,
) -> Classification<S> {
    if let Some(reason) = observation_fault(&observation) {
        return Classification::Unknown(reason);
    }
    if !eligible(&observation) {
        return Classification::NoMatch;
    }
    matched(observation, selection)
}

/// Classify one observation. `NoMatch` is an active counterexample, near miss,
/// or ineligible kind/source; `Unknown` is missing or insufficient evidence.
#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures result == classify_spec(observation, price)))]
pub fn classify<S: Copy + PartialEq>(
    observation: Observation<S>,
    price: Option<Price<S>>,
) -> Classification<S> {
    let selection = match price {
        Some(price) => PriceSelection::One(price),
        None => PriceSelection::Missing,
    };
    classify_selection(observation, selection)
}

/// Publish only a remediation recommended by the same classification that
/// validated the observation and its independently sourced rate. In
/// particular, a priced protected/no-savings item and an adverse priced item
/// are not publications.
#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures result == publication_spec(observation, price)))]
pub fn publication<S: Copy + PartialEq>(
    observation: Observation<S>,
    price: Option<Price<S>>,
) -> Option<Publication<S>> {
    match classify(observation, price) {
        Classification::Match(Assessment {
            id,
            subject,
            pricing: Pricing::Priced(price),
            decision: Decision::RemediationRecommended,
            ..
        }) => Some(Publication {
            id,
            subject,
            amount_minor: price.amount_minor,
            rate_provenance: price.rate_provenance?,
        }),
        _ => None,
    }
}

#[cfg(not(any(inventory_verus, flux)))]
#[derive(Clone, Debug, Eq, PartialEq)]
pub enum Item<S> {
    Assessed(Assessment<S>),
    Unknown {
        id: CheckId,
        subject: S,
        region: RegionBinding,
        reason: NotAssessedReason,
    },
}

#[cfg(not(any(inventory_verus, flux)))]
impl<S> Item<S> {
    pub fn id(&self) -> CheckId {
        match self {
            Self::Assessed(assessment) => assessment.id,
            Self::Unknown { id, .. } => *id,
        }
    }

    pub fn subject(&self) -> &S {
        match self {
            Self::Assessed(assessment) => &assessment.subject,
            Self::Unknown { subject, .. } => subject,
        }
    }

    pub fn region(&self) -> RegionBinding {
        match self {
            Self::Assessed(assessment) => assessment.evidence.region,
            Self::Unknown { region, .. } => *region,
        }
    }

    pub fn amount_minor(&self) -> Option<i128> {
        match self {
            Self::Assessed(Assessment {
                pricing: Pricing::Priced(price),
                ..
            }) => Some(price.amount_minor),
            _ => None,
        }
    }

    pub fn publication(&self) -> Option<Publication<S>>
    where
        S: Copy + PartialEq,
    {
        match self {
            Self::Assessed(assessment) => {
                let price = match assessment.pricing {
                    Pricing::Priced(price) => Some(price),
                    Pricing::Unpriced(_) => None,
                };
                publication(assessment.evidence, price)
            }
            Self::Unknown { .. } => None,
        }
    }
}

#[cfg(not(any(inventory_verus, flux)))]
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Batch<S> {
    pub items: Vec<Item<S>>,
}

#[cfg(not(any(inventory_verus, flux)))]
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct BalancingReport<S> {
    pub items: Vec<Item<S>>,
    pub recommended_savings_minor: i128,
}

#[cfg(not(any(inventory_verus, flux)))]
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum BatchError {
    TooManyObservations,
    TooManyPrices,
    AllocationFailed,
    SavingsOverflow,
}

#[cfg(not(any(inventory_verus, flux)))]
fn same_key<S: PartialEq>(left: &Observation<S>, right: &Observation<S>) -> bool {
    left.id == right.id && left.subject == right.subject && left.region == right.region
}

#[cfg(not(any(inventory_verus, flux)))]
fn price_key<S: PartialEq>(observation: &Observation<S>, price: &Price<S>) -> bool {
    observation.id == price.id
        && observation.subject == price.subject
        && price
            .rate_provenance
            .map_or(true, |provenance| provenance.region == observation.region)
}

#[cfg(not(any(inventory_verus, flux)))]
fn push<S>(items: &mut Vec<Item<S>>, item: Item<S>) -> Result<(), BatchError> {
    items
        .try_reserve(1)
        .map_err(|_| BatchError::AllocationFailed)?;
    items.push(item);
    Ok(())
}

/// Consume evidence as a new bounded batch. Exact duplicates within a region
/// collapse; conflicting duplicates become unknown/unpriced. Sorting by
/// subject, ID, and region makes reordering irrelevant without merging local
/// resource IDs from distinct regions.
#[cfg(not(any(inventory_verus, flux)))]
pub fn assess_batch<S: Copy + Ord>(
    observations: &[Observation<S>],
    prices: &[Price<S>],
) -> Result<Batch<S>, BatchError> {
    if observations.len() > MAX_OBSERVATIONS {
        return Err(BatchError::TooManyObservations);
    }
    if prices.len() > MAX_PRICES {
        return Err(BatchError::TooManyPrices);
    }
    let mut items = Vec::new();
    for (index, observation) in observations.iter().enumerate() {
        if observations
            .iter()
            .take(index)
            .any(|prior| same_key(prior, observation))
        {
            continue;
        }
        if observations
            .iter()
            .any(|other| same_key(observation, other) && other != observation)
        {
            push(
                &mut items,
                Item::Unknown {
                    id: observation.id,
                    subject: observation.subject,
                    region: observation.region,
                    reason: NotAssessedReason::ConflictingEvidence,
                },
            )?;
            continue;
        }
        let mut selected = None;
        let mut foreign_region = None;
        let mut conflict = false;
        for price in prices {
            if price.id != observation.id || price.subject != observation.subject {
                continue;
            }
            if !price_key(observation, price) {
                if foreign_region.is_none() {
                    foreign_region = Some(*price);
                }
                continue;
            }
            match selected {
                None => selected = Some(*price),
                Some(previous) if previous != *price => conflict = true,
                Some(_) => {}
            }
        }
        if selected.is_none() {
            selected = foreign_region;
        }
        let selection = if conflict {
            PriceSelection::Conflict
        } else {
            match selected {
                Some(price) => PriceSelection::One(price),
                None => PriceSelection::Missing,
            }
        };
        match classify_selection(*observation, selection) {
            Classification::Match(assessment) => push(&mut items, Item::Assessed(assessment))?,
            Classification::Unknown(reason) => push(
                &mut items,
                Item::Unknown {
                    id: observation.id,
                    subject: observation.subject,
                    region: observation.region,
                    reason,
                },
            )?,
            Classification::NoMatch => {}
        }
    }
    items.sort_unstable_by(|left, right| {
        left.subject()
            .cmp(right.subject())
            .then_with(|| left.id().cmp(&right.id()))
            .then_with(|| left.region().as_str().cmp(right.region().as_str()))
    });
    Ok(Batch { items })
}

/// Build the public Balancing report from one evidence and pricing snapshot.
/// The report is returned only after the bounded batch has been fully assessed;
/// its savings total includes only priced remediation recommendations.
#[cfg(not(any(inventory_verus, flux)))]
pub fn assess_report<S: Copy + Ord>(
    observations: &[Observation<S>],
    prices: &[Price<S>],
) -> Result<BalancingReport<S>, BatchError> {
    let batch = assess_batch(observations, prices)?;
    let recommended_savings_minor = batch.items.iter().try_fold(0i128, |total, item| {
        let amount = match item {
            Item::Assessed(assessment)
                if assessment.decision == Decision::RemediationRecommended =>
            {
                match assessment.pricing {
                    Pricing::Priced(price) => price.amount_minor,
                    Pricing::Unpriced(_) => 0,
                }
            }
            Item::Assessed(_) | Item::Unknown { .. } => 0,
        };
        total.checked_add(amount).ok_or(BatchError::SavingsOverflow)
    })?;
    Ok(BalancingReport {
        items: batch.items,
        recommended_savings_minor,
    })
}

#[cfg(inventory_verus)]
mod spec {
    include!("core/spec.rs");
}
#[cfg(inventory_verus)]
use spec::*;
