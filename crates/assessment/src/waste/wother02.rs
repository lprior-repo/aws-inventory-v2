//! wother02 — Other waste checks: idle OpenSearch domain and unused EFS throughput.
//!
//! Pure, deterministic, table-driven; no I/O. Pricing is joined only on proven
//! quantities: the *measured unused* quantity observed over a full lookback
//! interval with no excluded windows, after service-specific traffic/utilization
//! and protection signals qualify. EFS unused throughput must remain above its
//! documented SLO minimum and is priced only on that exact excess. A hygiene
//! flag (deployed size, kind, or a protection state) alone never
//! produces a billing claim — the priced component is
//! `measured_unused_quantity × resolved_per_unit_rate` for the check's own ID.
//!
//! Missing required evidence (unused quantity not observed, lookback interval
//! removed, excluded windows, unknown control scope, unresolved rate, or a
//! signal that is not the policy's own utilization metric) yields
//! [`Classification::NotAssessed`], never a zero, a negative, or a savings
//! claim. Each check ID is isolated: a resource only ever matches the check
//! whose resource kind it actually is, and only its own evidence and priced
//! component are emitted.
//!
//! Cleanup guidance is blocked when a protection or retention control applies;
//! the classification stays priced (the measured unused quantity is real) but
//! the emitted guidance is `BlockedByProtection`, never "delete it". Unpriced
//! and ineligible outcomes emit `NotRecommended`, never cleanup advice.

#[cfg(inventory_verus)]
use vstd::prelude::*;

#[cfg(not(inventory_verus))]
pub mod consumer;

#[path = "wother02/flux_core.rs"]
mod flux_core;

// One production implementation is used by Cargo and by the Verus harness.
// Verification contracts are attached to these functions below; there is no
// separately maintained executable model.

/// Stable check IDs — one per Other waste subject.
#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CheckId {
    /// OpenSearch domain whose data nodes show no sustained search traffic.
    IdleOpenSearchDomain,
    /// EFS file system paying for provisioned throughput it does not use.
    UnusedEfsThroughput,
}

impl CheckId {
    /// Stable registration key; never renumbered.
    pub const fn as_str(&self) -> &'static str {
        match self {
            CheckId::IdleOpenSearchDomain => "other.idle_opensearch_domain",
            CheckId::UnusedEfsThroughput => "other.unused_efs_throughput",
        }
    }
}

/// Resource kinds this slice distinguishes.
#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ResourceKind {
    OpenSearchDomain,
    EfsFileSystem,
}

/// Provisioned quantities. Absent means unknown, never zero. Hygiene context
/// only: they bound the measurement and are never priced directly.
#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct DeployedQuantity {
    /// OpenSearch data-node count; `None` when not observed.
    pub nodes: Option<i128>,
    /// EFS provisioned throughput MB/s; `None` when not observed.
    pub provisioned_throughput_mbps: Option<i128>,
}

#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SignalCoverage {
    Complete,
    Incomplete,
}

/// Per-policy signal facts needed to distinguish waste from protected capacity.
#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PolicySignalEvidence {
    OpenSearch {
        request_count: Option<u64>,
        standby: Option<bool>,
        search_index_retention: Option<bool>,
        coverage: Option<SignalCoverage>,
    },
    Efs {
        p95_utilization_percent: Option<u8>,
        active_mount_consumers: Option<bool>,
        minimum_throughput_mbps: Option<i128>,
        coverage: Option<SignalCoverage>,
    },
}

/// The measured unused quantity over an observation interval. Absent means not
/// observed, never zero.
#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Measurement {
    /// Measured unused units (idle data nodes, or unused provisioned MB/s)
    /// sustained across the full lookback; `None` when not observed.
    pub unused_quantity: Option<i128>,
    /// Observed interval length in days; `None` when no interval was recorded.
    pub lookback_days: Option<i128>,
    /// True when any window was excluded from the measurement.
    pub exclusions_applied: bool,
}

/// Observed protection or retention state over the resource. `Unknown` fails
/// closed: no savings, no cleanup guidance beyond what a not-assessed result
/// carries.
#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ControlScope {
    /// No protection or retention control was observed.
    None,
    /// A protection control applies.
    Protected,
    /// A retention control applies; cleanup guidance is blocked as well.
    Retention,
    /// Control state not observed: the affected ID is unknown, no savings.
    Unknown,
}

/// Proven per-resource evidence.
#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ResourceEvidence {
    pub kind: ResourceKind,
    pub deployed: DeployedQuantity,
    pub measurement: Measurement,
    pub signal: PolicySignalEvidence,
    pub control: ControlScope,
}

/// Why a check could not be assessed; always maps to "no savings claim".
#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum NotAssessedReason {
    /// A quantity is negative, or the measured unused quantity exceeds the
    /// deployed quantity.
    InvalidQuantity,
    /// A resolved per-unit rate is negative.
    InvalidRate,
    /// The unused quantity was not observed (unknown, not zero).
    MissingMeasurement,
    /// No observation interval was recorded.
    MissingLookback,
    /// The observed interval is shorter than the minimum lookback.
    LookbackTooShort,
    /// Required service-specific signal or exclusion evidence is absent.
    MissingPolicySignal,
    /// Signal samples or request metrics cover less than the full lookback.
    IncompleteSignalCoverage,
    /// Retained search indices, standby, EFS throughput floor or active mount excludes action.
    PolicyExclusion,
    /// Excluded windows inside the interval: sustained idleness is unproven.
    ExcludedInterval,
    /// Control mode not observed: cannot tell whether cleanup is safe.
    UnknownControlScope,
    /// A required multiply/add/subtract would overflow i128.
    ArithmeticOverflow,
    /// The deployed quantity bounding the measurement was not observed.
    MissingDeployedQuantity,
    /// The deployment observation or its dependency scope is absent.
    MissingDeploymentSource,
    /// The signal observation or its dependency scope is absent.
    MissingSignalSource,
    /// An observation came from an AWS source not accepted by this policy.
    SourceMismatch,
    /// The resolved rate has no resource dependency scope.
    MissingPriceScope,
    /// The resolved price and threshold use different currencies.
    CurrencyMismatch,
    /// The resolved price is not exact at the money scale.
    InexactAmount,
    /// A savings threshold cannot be negative.
    InvalidThreshold,
    /// A resolved price is negative or otherwise invalid.
    InvalidPrice,
    /// Two observations for one subject and ID disagree; none is published.
    ConflictingEvidence,
}

/// The outcome for one (check, resource) pair.
#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Classification {
    /// Priced monthly waste from the measured unused quantity.
    Priced { monthly_savings: i128 },
    /// Cost computed but strictly below the flag threshold.
    BelowThreshold { cost: i128 },
    /// Evidence insufficient — no savings claim is made.
    NotAssessed(NotAssessedReason),
    /// Resource kind does not match this check's subject kind.
    NotEligible,
    /// The waste predicate was evaluated and is false: there is no finding.
    NoFinding(NoFindingReason),
    /// A qualified finding whose exact price is absent: no savings claim.
    NoEconomicClaim(NoEconomicClaimReason),
}

#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum NoFindingReason {
    PredicateFalse { observed: i128, threshold: i128 },
}

#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum NoEconomicClaimReason {
    MissingPriceQuote,
    /// The resolved rate and proven quantity use different units.
    UnitMismatch,
    /// The resolved rate belongs to another dependency or subject scope.
    ScopeMismatch,
}

/// Whether the emitted cleanup guidance may recommend deletion.
#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Guidance {
    Cleanup,
    BlockedByProtection,
    NotRecommended,
}

/// One (check, resource) outcome: classification plus the guidance the consumer
/// may surface. Only a priced classification carries cleanup guidance.
#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Assessment {
    pub classification: Classification,
    pub guidance: Guidance,
}

/// Account and region identify the AWS dependency scope. `Unspecified` is
/// unknown evidence, not a wildcard that can join prices across accounts.
#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct DependencyScope {
    pub account_id: u64,
    pub region: Region,
}

#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Region {
    UsEast1,
    UsWest2,
    Unspecified,
}

/// AWS APIs accepted as evidence sources. No arbitrary source string is
/// treated as proof of deployment or of a CloudWatch observation.
#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AwsSource {
    Unspecified,
    OpenSearchDescribeDomains,
    EfsDescribeFileSystems,
    CloudWatchGetMetricData,
    Other,
}

/// The metric semantics accompanying a CloudWatch observation. A generic
/// CloudWatch source is not enough: OpenSearch idleness and EFS unused
/// throughput are different signals and cannot be substituted for each other.
#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SignalKind {
    Unspecified,
    /// Search traffic from which idle OpenSearch data nodes are derived.
    OpenSearchSearchTraffic,
    /// Provisioned-throughput utilization from which unused EFS MB/s is derived.
    EfsThroughputUtilization,
    Other,
}

#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RateUnit {
    NodeMonth,
    MbpsMonth,
    Other,
}

#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Currency {
    Usd,
    Other,
}

/// Dependency identity, AWS sources, and metric semantics accompanying one
/// resource observation. All three are required for a proven signal.
#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct EvidenceScope {
    pub dependency: Option<DependencyScope>,
    pub subject: Option<u64>,
    pub deployment_source: AwsSource,
    pub signal_source: AwsSource,
    pub signal: SignalKind,
}

/// A resolved exact-micros monthly rate, still carrying its join identity.
#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ScopedRate {
    pub dependency: Option<DependencyScope>,
    pub subject: Option<u64>,
    pub currency: Currency,
    pub unit: RateUnit,
    pub amount_micros: i128,
}

/// Typed usage unit carried by a resolved AWS item-price query.
#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum QuoteUsageUnit {
    Hours,
    MonthlyThroughput,
}

/// Convert a successful AWS USD quote amount (in the pricing catalog's scaled
/// currency units) into the policy's exact-micros monthly rate. Invalid scope,
/// negative amounts, and fractional micros are rejected rather than rounded.
#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verifier::when_used_as_spec(quote_rate_view))]
#[cfg_attr(inventory_verus, verus_spec(result => ensures result == quote_rate_view(dependency, subject, unit, usage_unit, scaled_quantity, currency, scaled_usd_amount)))]
pub fn scoped_rate_from_quote_amount(
    dependency: DependencyScope,
    subject: u64,
    unit: RateUnit,
    usage_unit: QuoteUsageUnit,
    scaled_quantity: i128,
    currency: Currency,
    scaled_usd_amount: i128,
) -> Option<ScopedRate> {
    if dependency.account_id == 0
        || matches!(dependency.region, Region::Unspecified)
        || subject == 0
        || !matches!(currency, Currency::Usd)
        || !flux_core::scaled_amount_has_exact_micros(scaled_usd_amount)
        || !flux_core::quote_usage_quantity_matches(
            matches!(unit, RateUnit::NodeMonth) && matches!(usage_unit, QuoteUsageUnit::Hours),
            matches!(unit, RateUnit::MbpsMonth)
                && matches!(usage_unit, QuoteUsageUnit::MonthlyThroughput),
            scaled_quantity,
        )
    {
        return None;
    }
    Some(ScopedRate {
        dependency: Some(dependency),
        subject: Some(subject),
        currency: Currency::Usd,
        unit,
        amount_micros: flux_core::exact_micros_from_scaled_amount(scaled_usd_amount),
    })
}

/// Threshold in the same exact-micros money unit as `ScopedRate`.
#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct MoneyThreshold {
    pub amount_micros: i128,
    pub currency: Currency,
}

/// Minimum observation interval that can prove sustained idleness (days).
#[cfg_attr(inventory_verus, verus_verify)]
pub const MIN_LOOKBACK_DAYS: i128 = 30;

/// Threshold semantics shared by these service checks: the caller supplies an
/// exact-micros USD threshold; it must be nonnegative and is inclusive for
/// positive measured savings. The policy does not invent a fixed dollar floor.
#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ThresholdRule {
    CallerSuppliedNonnegativeUsdMicrosInclusive,
}

/// Whether an observation with any excluded measurement window may be priced.
#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ExclusionRule {
    RejectAnyExcludedWindow,
}

/// Remediation permitted after evidence and pricing pass all gates.
#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RemediationRule {
    CleanupOnlyWhenUnprotected,
}

/// Auditable, table-driven contract for one Other service policy.
#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PriceService {
    AmazonEs,
    AmazonEfs,
}

impl PriceService {
    pub const fn code(self) -> &'static str {
        match self {
            Self::AmazonEs => "AmazonES",
            Self::AmazonEfs => "AmazonEFS",
        }
    }
}

#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct PolicySpecification {
    pub check: CheckId,
    pub eligible_kind: ResourceKind,
    pub deployment_source: AwsSource,
    pub signal_source: AwsSource,
    pub signal: SignalKind,
    pub rate_unit: RateUnit,
    pub price_service: PriceService,
    pub quote_usage_unit: QuoteUsageUnit,
    pub quote_quantity_units: i128,
    pub minimum_lookback_days: i128,
    pub threshold_rule: ThresholdRule,
    pub exclusions: ExclusionRule,
    pub remediation: RemediationRule,
}

#[cfg_attr(inventory_verus, verus_verify)]
const IDLE_OPENSEARCH_SPEC: PolicySpecification = PolicySpecification {
    check: CheckId::IdleOpenSearchDomain,
    eligible_kind: ResourceKind::OpenSearchDomain,
    deployment_source: AwsSource::OpenSearchDescribeDomains,
    signal_source: AwsSource::CloudWatchGetMetricData,
    signal: SignalKind::OpenSearchSearchTraffic,
    rate_unit: RateUnit::NodeMonth,
    price_service: PriceService::AmazonEs,
    quote_usage_unit: QuoteUsageUnit::Hours,
    quote_quantity_units: 730,
    minimum_lookback_days: MIN_LOOKBACK_DAYS,
    threshold_rule: ThresholdRule::CallerSuppliedNonnegativeUsdMicrosInclusive,
    exclusions: ExclusionRule::RejectAnyExcludedWindow,
    remediation: RemediationRule::CleanupOnlyWhenUnprotected,
};

#[cfg_attr(inventory_verus, verus_verify)]
const UNUSED_EFS_SPEC: PolicySpecification = PolicySpecification {
    check: CheckId::UnusedEfsThroughput,
    eligible_kind: ResourceKind::EfsFileSystem,
    deployment_source: AwsSource::EfsDescribeFileSystems,
    signal_source: AwsSource::CloudWatchGetMetricData,
    signal: SignalKind::EfsThroughputUtilization,
    rate_unit: RateUnit::MbpsMonth,
    price_service: PriceService::AmazonEfs,
    quote_usage_unit: QuoteUsageUnit::MonthlyThroughput,
    quote_quantity_units: 1,
    minimum_lookback_days: MIN_LOOKBACK_DAYS,
    threshold_rule: ThresholdRule::CallerSuppliedNonnegativeUsdMicrosInclusive,
    exclusions: ExclusionRule::RejectAnyExcludedWindow,
    remediation: RemediationRule::CleanupOnlyWhenUnprotected,
};

/// Return the complete immutable policy contract for a stable check ID.
#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(
    inventory_verus,
    verifier::when_used_as_spec(policy_specification_view)
)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures result == policy_specification_view(check)))]
pub const fn policy_specification(check: CheckId) -> PolicySpecification {
    match check {
        CheckId::IdleOpenSearchDomain => IDLE_OPENSEARCH_SPEC,
        CheckId::UnusedEfsThroughput => UNUSED_EFS_SPEC,
    }
}

/// Specification views used only in contracts. The executable functions below
/// are verified against these views and are the functions called by consumers.
#[cfg(inventory_verus)]
verus! {
    pub open spec fn kind_matches(check: CheckId, ev: ResourceEvidence) -> bool {
    match check {
        CheckId::IdleOpenSearchDomain => ev.kind == ResourceKind::OpenSearchDomain,
        CheckId::UnusedEfsThroughput => ev.kind == ResourceKind::EfsFileSystem,
    }
}

pub open spec fn deployed_quantity_view(check: CheckId, ev: ResourceEvidence) -> Option<i128> {
    match check {
        CheckId::IdleOpenSearchDomain => ev.deployed.nodes,
        CheckId::UnusedEfsThroughput => ev.deployed.provisioned_throughput_mbps,
    }
}

pub open spec fn measurement_failure(check: CheckId, ev: ResourceEvidence) -> Option<NotAssessedReason> {
    if ev.measurement.exclusions_applied {
        Some(NotAssessedReason::ExcludedInterval)
    } else if ev.measurement.lookback_days.is_None() {
        Some(NotAssessedReason::MissingLookback)
    } else if ev.measurement.lookback_days.unwrap() < MIN_LOOKBACK_DAYS {
        Some(NotAssessedReason::LookbackTooShort)
    } else if deployed_quantity_view(check, ev).is_None()
        && ev.measurement.unused_quantity.is_Some()
        && ev.measurement.unused_quantity.unwrap() >= 0 {
        Some(NotAssessedReason::MissingDeployedQuantity)
    } else if ev.measurement.unused_quantity.is_None() {
        Some(NotAssessedReason::MissingMeasurement)
    } else if ev.measurement.unused_quantity.unwrap() < 0 {
        Some(NotAssessedReason::InvalidQuantity)
    } else if deployed_quantity_view(check, ev).is_None() {
        Some(NotAssessedReason::MissingDeployedQuantity)
    } else if ev.measurement.unused_quantity.unwrap() > deployed_quantity_view(check, ev).unwrap() {
        Some(NotAssessedReason::InvalidQuantity)
    } else {
        None
    }
}

pub open spec fn policy_signal_failure(check: CheckId, ev: ResourceEvidence) -> Option<Classification> {
    match (check, ev.signal) {
        (CheckId::IdleOpenSearchDomain, PolicySignalEvidence::OpenSearch {
            request_count: Some(requests), standby: Some(standby), search_index_retention: Some(retained),
            coverage: Some(SignalCoverage::Complete),
        }) => {
            if standby || retained { Some(Classification::NotAssessed(NotAssessedReason::PolicyExclusion)) }
            else if requests != 0 {
                Some(Classification::NoFinding(NoFindingReason::PredicateFalse { observed: requests as i128, threshold: 0 }))
            }
            else { None }
        },
        (CheckId::IdleOpenSearchDomain, PolicySignalEvidence::OpenSearch {
            request_count: _, standby: _, search_index_retention: _,
            coverage: Some(SignalCoverage::Incomplete),
        }) => Some(Classification::NotAssessed(NotAssessedReason::IncompleteSignalCoverage)),
        (CheckId::UnusedEfsThroughput, PolicySignalEvidence::Efs {
            p95_utilization_percent: Some(percent), active_mount_consumers: Some(active),
            minimum_throughput_mbps: Some(minimum), coverage: Some(SignalCoverage::Complete),
        }) => {
            if ev.deployed.provisioned_throughput_mbps.is_None() {
                Some(Classification::NotAssessed(NotAssessedReason::MissingDeployedQuantity))
            } else if active { Some(Classification::NotAssessed(NotAssessedReason::PolicyExclusion)) }
            else if percent > 20 {
                Some(Classification::NoFinding(NoFindingReason::PredicateFalse { observed: percent as i128, threshold: 20 }))
            }
            else if minimum < 0 || minimum > ev.deployed.provisioned_throughput_mbps.unwrap() {
                Some(Classification::NotAssessed(NotAssessedReason::InvalidQuantity))
            } else if ev.deployed.provisioned_throughput_mbps.unwrap() == 0 {
                Some(Classification::NoFinding(NoFindingReason::PredicateFalse { observed: 0, threshold: 0 }))
            } else if ev.measurement.unused_quantity.is_Some()
                && ev.measurement.unused_quantity.unwrap() > ev.deployed.provisioned_throughput_mbps.unwrap() - minimum {
                Some(Classification::NotAssessed(NotAssessedReason::InvalidQuantity))
            } else { None }
        },
        (CheckId::UnusedEfsThroughput, PolicySignalEvidence::Efs {
            p95_utilization_percent: _, active_mount_consumers: _, minimum_throughput_mbps: _,
            coverage: Some(SignalCoverage::Incomplete),
        }) => Some(Classification::NotAssessed(NotAssessedReason::IncompleteSignalCoverage)),
        _ => Some(Classification::NotAssessed(NotAssessedReason::MissingPolicySignal)),
    }
}

pub open spec fn evidence_failure_view(check: CheckId, ev: ResourceEvidence) -> Option<Classification> {
    if ev.kind != policy_specification_view(check).eligible_kind {
        Some(Classification::NotEligible)
    } else if ev.control == ControlScope::Unknown {
        Some(Classification::NotAssessed(NotAssessedReason::UnknownControlScope))
    } else if policy_signal_failure(check, ev).is_Some() {
        policy_signal_failure(check, ev)
    } else {
        match measurement_failure(check, ev) {
            Some(reason) => Some(Classification::NotAssessed(reason)),
            None => None,
        }
    }
}

pub open spec fn valid_dependency(dependency: DependencyScope) -> bool {
    dependency.account_id > 0 && dependency.region != Region::Unspecified
}

pub open spec fn policy_specification_view(check: CheckId) -> PolicySpecification {
    match check {
        CheckId::IdleOpenSearchDomain => PolicySpecification {
            check: CheckId::IdleOpenSearchDomain,
            eligible_kind: ResourceKind::OpenSearchDomain,
            deployment_source: AwsSource::OpenSearchDescribeDomains,
            signal_source: AwsSource::CloudWatchGetMetricData,
            signal: SignalKind::OpenSearchSearchTraffic,
            rate_unit: RateUnit::NodeMonth,
            price_service: PriceService::AmazonEs,
            quote_usage_unit: QuoteUsageUnit::Hours,
            quote_quantity_units: 730,
            minimum_lookback_days: MIN_LOOKBACK_DAYS,
            threshold_rule: ThresholdRule::CallerSuppliedNonnegativeUsdMicrosInclusive,
            exclusions: ExclusionRule::RejectAnyExcludedWindow,
            remediation: RemediationRule::CleanupOnlyWhenUnprotected,
        },
        CheckId::UnusedEfsThroughput => PolicySpecification {
            check: CheckId::UnusedEfsThroughput,
            eligible_kind: ResourceKind::EfsFileSystem,
            deployment_source: AwsSource::EfsDescribeFileSystems,
            signal_source: AwsSource::CloudWatchGetMetricData,
            signal: SignalKind::EfsThroughputUtilization,
            rate_unit: RateUnit::MbpsMonth,
            price_service: PriceService::AmazonEfs,
            quote_usage_unit: QuoteUsageUnit::MonthlyThroughput,
            quote_quantity_units: 1,
            minimum_lookback_days: MIN_LOOKBACK_DAYS,
            threshold_rule: ThresholdRule::CallerSuppliedNonnegativeUsdMicrosInclusive,
            exclusions: ExclusionRule::RejectAnyExcludedWindow,
            remediation: RemediationRule::CleanupOnlyWhenUnprotected,
        },
    }
}

pub open spec fn expected_source(check: CheckId) -> AwsSource {
    match check {
        CheckId::IdleOpenSearchDomain => AwsSource::OpenSearchDescribeDomains,
        CheckId::UnusedEfsThroughput => AwsSource::EfsDescribeFileSystems,
    }
}

pub open spec fn expected_unit(check: CheckId) -> RateUnit {
    match check {
        CheckId::IdleOpenSearchDomain => RateUnit::NodeMonth,
        CheckId::UnusedEfsThroughput => RateUnit::MbpsMonth,
    }
}

pub open spec fn expected_signal(check: CheckId) -> SignalKind {
    match check {
        CheckId::IdleOpenSearchDomain => SignalKind::OpenSearchSearchTraffic,
        CheckId::UnusedEfsThroughput => SignalKind::EfsThroughputUtilization,
    }
}

pub open spec fn scope_failure_view(check: CheckId, scope: EvidenceScope) -> Option<NotAssessedReason> {
    let dependency_ok = match scope.dependency {
        Some(dependency) => valid_dependency(dependency),
        None => false,
    };
    let subject_ok = match scope.subject {
        Some(subject) => subject != 0,
        None => false,
    };
    if !dependency_ok || !subject_ok || scope.deployment_source == AwsSource::Unspecified {
        Some(NotAssessedReason::MissingDeploymentSource)
    } else if scope.signal_source == AwsSource::Unspecified || scope.signal == SignalKind::Unspecified {
        Some(NotAssessedReason::MissingSignalSource)
    } else if scope.deployment_source != policy_specification_view(check).deployment_source
        || scope.signal_source != policy_specification_view(check).signal_source
        || scope.signal != policy_specification_view(check).signal {
        Some(NotAssessedReason::SourceMismatch)
    } else {
        None
    }
}

pub open spec fn quote_usage_matches(
    rate_unit: RateUnit,
    usage_unit: QuoteUsageUnit,
    scaled_quantity: i128,
) -> bool {
    match (rate_unit, usage_unit) {
        (RateUnit::NodeMonth, QuoteUsageUnit::Hours) => scaled_quantity == 7_300_000_000_000,
        (RateUnit::MbpsMonth, QuoteUsageUnit::MonthlyThroughput) => scaled_quantity == 10_000_000_000,
        _ => false,
    }
}

pub open spec fn quote_rate_view(
    dependency: DependencyScope,
    subject: u64,
    unit: RateUnit,
    usage_unit: QuoteUsageUnit,
    scaled_quantity: i128,
    currency: Currency,
    scaled_usd_amount: i128,
) -> Option<ScopedRate> {
    if !valid_dependency(dependency) || subject == 0 || currency != Currency::Usd
        || !quote_usage_matches(unit, usage_unit, scaled_quantity)
        || scaled_usd_amount < 0 || scaled_usd_amount % 10_000 != 0 {
        None
    } else {
        Some(ScopedRate {
            dependency: Some(dependency),
            subject: Some(subject),
            currency: Currency::Usd,
            unit,
            amount_micros: (scaled_usd_amount / 10_000) as i128,
        })
    }
}

pub open spec fn rate_failure_view(
    check: CheckId,
    scope: EvidenceScope,
    rate: ScopedRate,
    threshold: MoneyThreshold,
) -> Option<Classification> {
    if rate.dependency.is_None() || !valid_dependency(rate.dependency.unwrap())
        || rate.subject.is_None() || rate.subject.unwrap() == 0 {
        Some(Classification::NotAssessed(NotAssessedReason::MissingPriceScope))
    } else if rate.dependency != scope.dependency || rate.subject != scope.subject {
        Some(Classification::NoEconomicClaim(NoEconomicClaimReason::ScopeMismatch))
    } else if rate.currency != threshold.currency || rate.currency != Currency::Usd {
        Some(Classification::NotAssessed(NotAssessedReason::CurrencyMismatch))
    } else if rate.unit != expected_unit(check) {
        Some(Classification::NoEconomicClaim(NoEconomicClaimReason::UnitMismatch))
    } else if rate.amount_micros < 0 {
        Some(Classification::NotAssessed(NotAssessedReason::InvalidPrice))
    } else {
        None
    }
}

pub open spec fn threshold_view(cost: i128, threshold: i128) -> Classification {
    if cost > 0 && cost >= threshold {
        Classification::Priced { monthly_savings: cost }
    } else {
        Classification::BelowThreshold { cost }
    }
}

pub open spec fn guidance_view(control: ControlScope, classification: Classification) -> Guidance {
    match (control, classification) {
        (ControlScope::Protected, Classification::Priced { .. }) => Guidance::BlockedByProtection,
        (ControlScope::Retention, Classification::Priced { .. }) => Guidance::BlockedByProtection,
        (ControlScope::None, Classification::Priced { .. }) => Guidance::Cleanup,
        _ => Guidance::NotRecommended,
    }
}

pub open spec fn product_value(quantity: i128, rate: i128) -> i128
    recommends multiplication_fits(quantity, rate)
{
    (quantity as int * rate as int) as i128
}

pub open spec fn multiplication_fits(quantity: i128, rate: i128) -> bool {
    let product = quantity as int * rate as int;
    i128::MIN as int <= product && product <= i128::MAX as int
}

pub open spec fn classify_scoped_full_rate_view(
    check: CheckId,
    ev: ResourceEvidence,
    scope: EvidenceScope,
    rate: ScopedRate,
    threshold: MoneyThreshold,
) -> Classification {
    classify_scoped_view(check, ev, scope, Some(rate), threshold)
}

pub open spec fn classify_scoped_view(
    check: CheckId,
    ev: ResourceEvidence,
    scope: EvidenceScope,
    rate: Option<ScopedRate>,
    threshold: MoneyThreshold,
) -> Classification {
    match evidence_failure_view(check, ev) {
        Some(failure) => failure,
        None => match scope_failure_view(check, scope) {
            Some(reason) => Classification::NotAssessed(reason),
            None => match rate {
                None => Classification::NoEconomicClaim(NoEconomicClaimReason::MissingPriceQuote),
                Some(resolved) => match rate_failure_view(check, scope, resolved, threshold) {
                    Some(failure) => failure,
                    None => if threshold.amount_micros < 0 {
                        Classification::NotAssessed(NotAssessedReason::InvalidThreshold)
                    } else {
                        let quantity = ev.measurement.unused_quantity.unwrap();
                        if multiplication_fits(quantity, resolved.amount_micros) {
                            threshold_view(product_value(quantity, resolved.amount_micros), threshold.amount_micros)
                        } else {
                            Classification::NotAssessed(NotAssessedReason::ArithmeticOverflow)
                        }
                    },
                },
            },
        },
    }
}
}

/// The deployed quantity bounding the measurement for this check.
#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures result == deployed_quantity_view(check, ev)))]
fn deployed_quantity(check: CheckId, ev: ResourceEvidence) -> Option<i128> {
    match check {
        CheckId::IdleOpenSearchDomain => ev.deployed.nodes,
        CheckId::UnusedEfsThroughput => ev.deployed.provisioned_throughput_mbps,
    }
}

/// The proven service-signal gate; policy thresholds and exclusions are explicit.
#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    match result {
        Ok(()) => policy_signal_failure(check, ev).is_None(),
        Err(classification) => policy_signal_failure(check, ev) == Some(classification),
    },
))]
fn policy_signal_proven(check: CheckId, ev: ResourceEvidence) -> Result<(), Classification> {
    match (check, ev.signal) {
        (
            CheckId::IdleOpenSearchDomain,
            PolicySignalEvidence::OpenSearch {
                request_count: Some(requests),
                standby: Some(standby),
                search_index_retention: Some(retained),
                coverage: Some(SignalCoverage::Complete),
            },
        ) => {
            if standby || retained {
                return Err(Classification::NotAssessed(
                    NotAssessedReason::PolicyExclusion,
                ));
            }
            if requests != 0 {
                return Err(Classification::NoFinding(NoFindingReason::PredicateFalse {
                    observed: i128::from(requests),
                    threshold: 0,
                }));
            }
        }
        (
            CheckId::IdleOpenSearchDomain,
            PolicySignalEvidence::OpenSearch {
                request_count: _,
                standby: _,
                search_index_retention: _,
                coverage: Some(SignalCoverage::Incomplete),
            },
        ) => {
            return Err(Classification::NotAssessed(
                NotAssessedReason::IncompleteSignalCoverage,
            ));
        }
        (
            CheckId::UnusedEfsThroughput,
            PolicySignalEvidence::Efs {
                p95_utilization_percent: Some(percent),
                active_mount_consumers: Some(active_mounts),
                minimum_throughput_mbps: Some(minimum),
                coverage: Some(SignalCoverage::Complete),
            },
        ) => {
            let provisioned =
                ev.deployed
                    .provisioned_throughput_mbps
                    .ok_or(Classification::NotAssessed(
                        NotAssessedReason::MissingDeployedQuantity,
                    ))?;
            if active_mounts {
                return Err(Classification::NotAssessed(
                    NotAssessedReason::PolicyExclusion,
                ));
            }
            if percent > 20 {
                return Err(Classification::NoFinding(NoFindingReason::PredicateFalse {
                    observed: i128::from(percent),
                    threshold: 20,
                }));
            }
            if minimum < 0 || minimum > provisioned {
                return Err(Classification::NotAssessed(
                    NotAssessedReason::InvalidQuantity,
                ));
            }
            if provisioned == 0 {
                return Err(Classification::NoFinding(NoFindingReason::PredicateFalse {
                    observed: provisioned,
                    threshold: 0,
                }));
            }
            let max_unused =
                provisioned
                    .checked_sub(minimum)
                    .ok_or(Classification::NotAssessed(
                        NotAssessedReason::ArithmeticOverflow,
                    ))?;
            match ev.measurement.unused_quantity {
                Some(unused) if unused > max_unused => {
                    return Err(Classification::NotAssessed(
                        NotAssessedReason::InvalidQuantity,
                    ));
                }
                _ => {}
            }
        }
        (
            CheckId::UnusedEfsThroughput,
            PolicySignalEvidence::Efs {
                p95_utilization_percent: _,
                active_mount_consumers: _,
                minimum_throughput_mbps: _,
                coverage: Some(SignalCoverage::Incomplete),
            },
        ) => {
            return Err(Classification::NotAssessed(
                NotAssessedReason::IncompleteSignalCoverage,
            ));
        }
        _ => {
            return Err(Classification::NotAssessed(
                NotAssessedReason::MissingPolicySignal,
            ));
        }
    }
    Ok(())
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    match result {
        Ok(()) => measurement_failure(check, ev).is_None(),
        Err(reason) => measurement_failure(check, ev) == Some(reason),
    },
))]
pub(crate) fn measurement_proven(
    check: CheckId,
    ev: ResourceEvidence,
) -> Result<(), NotAssessedReason> {
    if match policy_specification(check).exclusions {
        ExclusionRule::RejectAnyExcludedWindow => {
            !flux_core::measurement_exclusions_admissible(ev.measurement.exclusions_applied)
        }
    } {
        return Err(NotAssessedReason::ExcludedInterval);
    }
    let lookback = ev
        .measurement
        .lookback_days
        .ok_or(NotAssessedReason::MissingLookback)?;
    if !flux_core::lookback_is_sufficient(
        lookback,
        policy_specification(check).minimum_lookback_days,
    ) {
        return Err(NotAssessedReason::LookbackTooShort);
    }
    let unused = ev
        .measurement
        .unused_quantity
        .ok_or(NotAssessedReason::MissingMeasurement)?;
    if unused < 0 {
        return Err(NotAssessedReason::InvalidQuantity);
    }
    let deployed =
        deployed_quantity(check, ev).ok_or(NotAssessedReason::MissingDeployedQuantity)?;
    if !flux_core::measurement_quantity_admissible(unused, deployed) {
        return Err(NotAssessedReason::InvalidQuantity);
    }
    Ok(())
}

/// Monthly cost of the measured unused quantity: quantity × rate, overflow
/// checked.
#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    (match result {
        Ok(cost) => cost as int == quantity as int * rate as int,
        Err(reason) => reason == NotAssessedReason::ArithmeticOverflow,
    })
    && (match result {
        Ok(_) => multiplication_fits(quantity, rate),
        Err(_) => !multiplication_fits(quantity, rate),
    }),
))]
fn unused_cost(quantity: i128, rate: i128) -> Result<i128, NotAssessedReason> {
    quantity
        .checked_mul(rate)
        .ok_or(NotAssessedReason::ArithmeticOverflow)
}

/// Shared eligibility, control, and measurement gate for every entry point.
/// Returning `None` means all three gates passed; no caller can bypass them.
#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verifier::when_used_as_spec(evidence_failure_view))]
#[cfg_attr(inventory_verus, verus_spec(result => ensures result == evidence_failure_view(check, ev)))]
fn evidence_failure(check: CheckId, ev: ResourceEvidence) -> Option<Classification> {
    let kind_ok = match check {
        CheckId::IdleOpenSearchDomain => matches!(ev.kind, ResourceKind::OpenSearchDomain),
        CheckId::UnusedEfsThroughput => matches!(ev.kind, ResourceKind::EfsFileSystem),
    };
    if !kind_ok {
        return Some(Classification::NotEligible);
    }
    if matches!(ev.control, ControlScope::Unknown) {
        return Some(Classification::NotAssessed(
            NotAssessedReason::UnknownControlScope,
        ));
    }
    if let Err(classification) = policy_signal_proven(check, ev) {
        return Some(classification);
    }
    match measurement_proven(check, ev) {
        Ok(()) => None,
        Err(reason) => Some(Classification::NotAssessed(reason)),
    }
}

/// Validate the observation's AWS sources and account/region/subject scope.
#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verifier::when_used_as_spec(scope_failure_view))]
#[cfg_attr(inventory_verus, verus_spec(result => ensures result == scope_failure_view(check, scope)))]
pub fn scope_failure(check: CheckId, scope: EvidenceScope) -> Option<NotAssessedReason> {
    let dependency_valid = match scope.dependency {
        Some(dependency) => {
            dependency.account_id > 0 && !matches!(dependency.region, Region::Unspecified)
        }
        None => false,
    };
    let subject_valid = match scope.subject {
        Some(subject) => subject != 0,
        None => false,
    };
    if !dependency_valid
        || !subject_valid
        || matches!(scope.deployment_source, AwsSource::Unspecified)
    {
        return Some(NotAssessedReason::MissingDeploymentSource);
    }
    if matches!(scope.signal_source, AwsSource::Unspecified)
        || matches!(scope.signal, SignalKind::Unspecified)
    {
        return Some(NotAssessedReason::MissingSignalSource);
    }
    let sources_match = match check {
        CheckId::IdleOpenSearchDomain => {
            matches!(
                scope.deployment_source,
                AwsSource::OpenSearchDescribeDomains
            ) && matches!(scope.signal_source, AwsSource::CloudWatchGetMetricData)
                && matches!(scope.signal, SignalKind::OpenSearchSearchTraffic)
        }
        CheckId::UnusedEfsThroughput => {
            matches!(scope.deployment_source, AwsSource::EfsDescribeFileSystems)
                && matches!(scope.signal_source, AwsSource::CloudWatchGetMetricData)
                && matches!(scope.signal, SignalKind::EfsThroughputUtilization)
        }
    };
    if !sources_match {
        return Some(NotAssessedReason::SourceMismatch);
    }
    None
}

/// Validate a rate's identity, currency, unit, and sign before it can join the
/// measured quantity. A different account or subject is never a valid join.
#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verifier::when_used_as_spec(rate_failure_view))]
#[cfg_attr(inventory_verus, verus_spec(result => ensures result == rate_failure_view(check, scope, rate, threshold)))]
pub fn rate_failure(
    check: CheckId,
    scope: EvidenceScope,
    rate: ScopedRate,
    threshold: MoneyThreshold,
) -> Option<Classification> {
    let dependency_valid = match rate.dependency {
        Some(dependency) => {
            dependency.account_id > 0 && !matches!(dependency.region, Region::Unspecified)
        }
        None => false,
    };
    let subject_valid = match rate.subject {
        Some(subject) => subject != 0,
        None => false,
    };
    if !dependency_valid || !subject_valid {
        return Some(Classification::NotAssessed(
            NotAssessedReason::MissingPriceScope,
        ));
    }
    let same_dependency = match (rate.dependency, scope.dependency) {
        (Some(rate_dependency), Some(scope_dependency)) => {
            rate_dependency.account_id == scope_dependency.account_id
                && matches!(
                    (rate_dependency.region, scope_dependency.region),
                    (Region::UsEast1, Region::UsEast1) | (Region::UsWest2, Region::UsWest2)
                )
        }
        _ => false,
    };
    let same_subject = match (rate.subject, scope.subject) {
        (Some(rate_subject), Some(scope_subject)) => rate_subject == scope_subject,
        _ => false,
    };
    if !same_dependency || !same_subject {
        return Some(Classification::NoEconomicClaim(
            NoEconomicClaimReason::ScopeMismatch,
        ));
    }
    if !matches!(
        (rate.currency, threshold.currency),
        (Currency::Usd, Currency::Usd)
    ) {
        return Some(Classification::NotAssessed(
            NotAssessedReason::CurrencyMismatch,
        ));
    }
    let unit_matches = match check {
        CheckId::IdleOpenSearchDomain => matches!(rate.unit, RateUnit::NodeMonth),
        CheckId::UnusedEfsThroughput => matches!(rate.unit, RateUnit::MbpsMonth),
    };
    if !unit_matches {
        return Some(Classification::NoEconomicClaim(
            NoEconomicClaimReason::UnitMismatch,
        ));
    }
    if rate.amount_micros < 0 {
        return Some(Classification::NotAssessed(NotAssessedReason::InvalidPrice));
    }
    None
}
/// Scoped production boundary used by the consumer. It joins a rate only when
/// account, region, subject, source, unit, and currency all agree. A rate that
/// disagrees on scope or unit yields no economic claim; a rate that disagrees on
/// currency or sign, or has no scope, is not assessed. No savings is emitted in
/// either case.
#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verifier::when_used_as_spec(classify_scoped_view))]
#[cfg_attr(inventory_verus, verus_spec(result => ensures result == classify_scoped_view(check, ev, scope, rate, threshold)))]
pub fn classify_scoped_optional(
    check: CheckId,
    ev: ResourceEvidence,
    scope: EvidenceScope,
    rate: Option<ScopedRate>,
    threshold: MoneyThreshold,
) -> Classification {
    if let Some(failure) = evidence_failure(check, ev) {
        return failure;
    }
    if let Some(reason) = scope_failure(check, scope) {
        return Classification::NotAssessed(reason);
    }
    let rate = match rate {
        Some(rate) => rate,
        None => {
            return Classification::NoEconomicClaim(NoEconomicClaimReason::MissingPriceQuote);
        }
    };
    if let Some(failure) = rate_failure(check, scope, rate, threshold) {
        return failure;
    }
    let threshold_is_valid = match policy_specification(check).threshold_rule {
        ThresholdRule::CallerSuppliedNonnegativeUsdMicrosInclusive => threshold.amount_micros >= 0,
    };
    if !threshold_is_valid {
        return Classification::NotAssessed(NotAssessedReason::InvalidThreshold);
    }
    let unused = match ev.measurement.unused_quantity {
        Some(unused) => unused,
        None => return Classification::NotAssessed(NotAssessedReason::MissingMeasurement),
    };
    match unused_cost(unused, rate.amount_micros) {
        Ok(cost) => threshold_classification(cost, threshold.amount_micros),
        Err(reason) => Classification::NotAssessed(reason),
    }
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(
    inventory_verus,
    verifier::when_used_as_spec(classify_scoped_full_rate_view)
)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures result == classify_scoped_full_rate_view(check, ev, scope, rate, threshold)))]
pub fn classify_scoped(
    check: CheckId,
    ev: ResourceEvidence,
    scope: EvidenceScope,
    rate: ScopedRate,
    threshold: MoneyThreshold,
) -> Classification {
    classify_scoped_optional(check, ev, scope, Some(rate), threshold)
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    result.classification == classify_scoped_view(check, ev, scope, rate, threshold)
    && result.guidance == guidance_view(ev.control, result.classification),
))]
pub fn assess_scoped_optional(
    check: CheckId,
    ev: ResourceEvidence,
    scope: EvidenceScope,
    rate: Option<ScopedRate>,
    threshold: MoneyThreshold,
) -> Assessment {
    let classification = classify_scoped_optional(check, ev, scope, rate, threshold);
    Assessment {
        classification,
        guidance: policy_guidance_for(check, ev.control, classification),
    }
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    result.classification == classify_scoped_view(check, ev, scope, Some(rate), threshold)
    && result.guidance == guidance_view(ev.control, result.classification),
))]
pub fn assess_scoped(
    check: CheckId,
    ev: ResourceEvidence,
    scope: EvidenceScope,
    rate: ScopedRate,
    threshold: MoneyThreshold,
) -> Assessment {
    assess_scoped_optional(check, ev, scope, Some(rate), threshold)
}

/// Guidance is derived from the classification, never from a hygiene flag alone.
#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures result == guidance_view(control, classification)))]
pub fn guidance_for(control: ControlScope, classification: Classification) -> Guidance {
    match (control, classification) {
        (ControlScope::Protected, Classification::Priced { .. }) => Guidance::BlockedByProtection,
        (ControlScope::Retention, Classification::Priced { .. }) => Guidance::BlockedByProtection,
        (ControlScope::None, Classification::Priced { .. }) => Guidance::Cleanup,
        _ => Guidance::NotRecommended,
    }
}

/// Policy-aware remediation decision; the selected table rule controls whether
/// a priced result can recommend cleanup.
#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures result == guidance_view(control, classification)))]
pub fn policy_guidance_for(
    check: CheckId,
    control: ControlScope,
    classification: Classification,
) -> Guidance {
    match policy_specification(check).remediation {
        RemediationRule::CleanupOnlyWhenUnprotected => guidance_for(control, classification),
    }
}

/// The single threshold decision: a strictly positive cost at or above the
/// threshold flags; anything else (below threshold, zero or negative) does not,
/// so a zero or a loss never becomes a savings claim; negative thresholds are
/// rejected by the classification boundary as invalid.
#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verifier::when_used_as_spec(threshold_view))]
#[cfg_attr(inventory_verus, verus_spec(result => ensures result == threshold_view(cost, threshold)))]
pub fn threshold_classification(cost: i128, threshold: i128) -> Classification {
    if flux_core::positive_cost_meets_threshold(cost, threshold) {
        Classification::Priced {
            monthly_savings: cost,
        }
    } else {
        Classification::BelowThreshold { cost }
    }
}

/// Test-only adapters supply explicit fixture identity to the same public
/// scoped core. They are not a second classifier and are absent from production
/// and Verus builds.
#[cfg(all(not(inventory_verus), any(test, kani)))]
mod fixture {
    use super::*;

    #[derive(Clone, Copy, Debug, PartialEq, Eq)]
    pub(crate) struct KindRates {
        pub per_node_month: Option<i128>,
        pub per_mbps_month: Option<i128>,
    }

    impl KindRates {
        pub(crate) const fn fully_proven() -> Self {
            Self {
                per_node_month: Some(58_400_000),
                per_mbps_month: Some(3_000_000),
            }
        }
    }

    fn scope(check: CheckId) -> EvidenceScope {
        EvidenceScope {
            dependency: Some(DependencyScope {
                account_id: 123456789012,
                region: Region::UsEast1,
            }),
            subject: Some(42),
            deployment_source: match check {
                CheckId::IdleOpenSearchDomain => AwsSource::OpenSearchDescribeDomains,
                CheckId::UnusedEfsThroughput => AwsSource::EfsDescribeFileSystems,
            },
            signal_source: AwsSource::CloudWatchGetMetricData,
            signal: match check {
                CheckId::IdleOpenSearchDomain => SignalKind::OpenSearchSearchTraffic,
                CheckId::UnusedEfsThroughput => SignalKind::EfsThroughputUtilization,
            },
        }
    }

    fn rate(check: CheckId, rates: KindRates) -> Option<ScopedRate> {
        let amount_micros = match check {
            CheckId::IdleOpenSearchDomain => rates.per_node_month,
            CheckId::UnusedEfsThroughput => rates.per_mbps_month,
        };
        amount_micros.map(|amount_micros| ScopedRate {
            dependency: Some(DependencyScope {
                account_id: 123456789012,
                region: Region::UsEast1,
            }),
            subject: Some(42),
            currency: Currency::Usd,
            unit: match check {
                CheckId::IdleOpenSearchDomain => RateUnit::NodeMonth,
                CheckId::UnusedEfsThroughput => RateUnit::MbpsMonth,
            },
            amount_micros,
        })
    }

    fn threshold(amount_micros: i128) -> MoneyThreshold {
        MoneyThreshold {
            amount_micros,
            currency: Currency::Usd,
        }
    }

    pub(crate) fn classify(
        check: CheckId,
        ev: ResourceEvidence,
        rates: KindRates,
        threshold_amount: i128,
    ) -> Classification {
        classify_scoped_optional(
            check,
            ev,
            scope(check),
            rate(check, rates),
            threshold(threshold_amount),
        )
    }

    pub(crate) fn assess(
        check: CheckId,
        ev: ResourceEvidence,
        rates: KindRates,
        threshold_amount: i128,
    ) -> Assessment {
        assess_scoped_optional(
            check,
            ev,
            scope(check),
            rate(check, rates),
            threshold(threshold_amount),
        )
    }
}

#[cfg(test)]
mod tests {
    use super::fixture::{KindRates, assess, classify};
    use super::*;

    const THRESHOLD: i128 = 100_000_000;

    #[test]
    fn policy_table_defines_distinct_service_evidence_and_shared_gates() {
        let opensearch = policy_specification(CheckId::IdleOpenSearchDomain);
        assert_eq!(opensearch.check, CheckId::IdleOpenSearchDomain);
        assert_eq!(opensearch.eligible_kind, ResourceKind::OpenSearchDomain);
        assert_eq!(
            opensearch.deployment_source,
            AwsSource::OpenSearchDescribeDomains
        );
        assert_eq!(opensearch.signal_source, AwsSource::CloudWatchGetMetricData);
        assert_eq!(opensearch.signal, SignalKind::OpenSearchSearchTraffic);
        assert_eq!(opensearch.rate_unit, RateUnit::NodeMonth);
        assert_eq!(opensearch.price_service, PriceService::AmazonEs);
        assert_eq!(opensearch.quote_usage_unit, QuoteUsageUnit::Hours);
        assert_eq!(opensearch.quote_quantity_units, 730);

        let efs = policy_specification(CheckId::UnusedEfsThroughput);
        assert_eq!(efs.check, CheckId::UnusedEfsThroughput);
        assert_eq!(efs.eligible_kind, ResourceKind::EfsFileSystem);
        assert_eq!(efs.deployment_source, AwsSource::EfsDescribeFileSystems);
        assert_eq!(efs.signal_source, AwsSource::CloudWatchGetMetricData);
        assert_eq!(efs.signal, SignalKind::EfsThroughputUtilization);
        assert_eq!(efs.rate_unit, RateUnit::MbpsMonth);
        assert_eq!(efs.price_service, PriceService::AmazonEfs);
        assert_eq!(efs.quote_usage_unit, QuoteUsageUnit::MonthlyThroughput);
        assert_eq!(efs.quote_quantity_units, 1);

        for specification in [opensearch, efs] {
            assert_eq!(specification.minimum_lookback_days, MIN_LOOKBACK_DAYS);
            assert_eq!(
                specification.threshold_rule,
                ThresholdRule::CallerSuppliedNonnegativeUsdMicrosInclusive
            );
            assert_eq!(
                specification.exclusions,
                ExclusionRule::RejectAnyExcludedWindow
            );
            assert_eq!(
                specification.remediation,
                RemediationRule::CleanupOnlyWhenUnprotected
            );
        }
    }

    fn measurement(unused: Option<i128>) -> Measurement {
        Measurement {
            unused_quantity: unused,
            lookback_days: Some(45),
            exclusions_applied: false,
        }
    }

    fn opensearch(unused: Option<i128>, deployed_nodes: Option<i128>) -> ResourceEvidence {
        ResourceEvidence {
            kind: ResourceKind::OpenSearchDomain,
            signal: PolicySignalEvidence::OpenSearch {
                request_count: Some(0),
                standby: Some(false),
                search_index_retention: Some(false),
                coverage: Some(SignalCoverage::Complete),
            },
            deployed: DeployedQuantity {
                nodes: deployed_nodes,
                provisioned_throughput_mbps: None,
            },
            measurement: measurement(unused),
            control: ControlScope::None,
        }
    }

    fn efs(unused: Option<i128>, deployed_mbps: Option<i128>) -> ResourceEvidence {
        ResourceEvidence {
            kind: ResourceKind::EfsFileSystem,
            signal: PolicySignalEvidence::Efs {
                p95_utilization_percent: Some(20),
                active_mount_consumers: Some(false),
                minimum_throughput_mbps: Some(24),
                coverage: Some(SignalCoverage::Complete),
            },
            deployed: DeployedQuantity {
                nodes: None,
                provisioned_throughput_mbps: deployed_mbps,
            },
            measurement: measurement(unused),
            control: ControlScope::None,
        }
    }

    fn rates() -> KindRates {
        KindRates::fully_proven()
    }

    // ---- happy path per ID: priced on the measured unused quantity ----

    #[test]
    fn idle_opensearch_priced_on_measured_idle_nodes() {
        // 4 idle nodes @58,400,000 micros = 233,600,000 >= threshold; deployed 5 bounds the measurement.
        let a = assess(
            CheckId::IdleOpenSearchDomain,
            opensearch(Some(4), Some(5)),
            rates(),
            THRESHOLD,
        );
        assert_eq!(
            a.classification,
            Classification::Priced {
                monthly_savings: 233_600_000
            }
        );
        assert_eq!(a.guidance, Guidance::Cleanup);
    }

    #[test]
    fn unused_efs_throughput_priced_on_measured_unused_mbps() {
        // 40 unused MB/s @3,000,000 micros = 120,000,000; deployed 64 bounds the measurement.
        // The total provisioned 64 would price 192,000,000 — price only measured unused throughput.
        let a = assess(
            CheckId::UnusedEfsThroughput,
            efs(Some(40), Some(64)),
            rates(),
            THRESHOLD,
        );
        assert_eq!(
            a.classification,
            Classification::Priced {
                monthly_savings: 120_000_000
            }
        );
        assert_eq!(a.guidance, Guidance::Cleanup);
        assert_ne!(
            a.classification,
            Classification::Priced {
                monthly_savings: 192_000_000
            }
        );
    }

    #[test]
    fn zero_provisioned_efs_is_predicate_false() {
        let mut ev = efs(Some(0), Some(0));
        ev.signal = PolicySignalEvidence::Efs {
            p95_utilization_percent: Some(20),
            active_mount_consumers: Some(false),
            minimum_throughput_mbps: Some(0),
            coverage: Some(SignalCoverage::Complete),
        };
        let a = assess(CheckId::UnusedEfsThroughput, ev, rates(), THRESHOLD);
        assert_eq!(
            a.classification,
            Classification::NoFinding(NoFindingReason::PredicateFalse {
                observed: 0,
                threshold: 0
            })
        );
        assert_eq!(a.guidance, Guidance::NotRecommended);
    }

    // ---- eligibility isolation: only its own ID matches ----

    #[test]
    fn opensearch_domain_is_not_eligible_for_efs_check() {
        assert_eq!(
            classify(
                CheckId::UnusedEfsThroughput,
                opensearch(Some(4), Some(5)),
                rates(),
                THRESHOLD
            ),
            Classification::NotEligible
        );
    }

    #[test]
    fn efs_filesystem_is_not_eligible_for_opensearch_check() {
        assert_eq!(
            classify(
                CheckId::IdleOpenSearchDomain,
                efs(Some(40), Some(64)),
                rates(),
                THRESHOLD
            ),
            Classification::NotEligible
        );
    }

    #[test]
    fn each_check_is_independent_and_single() {
        let ev = opensearch(Some(4), Some(5));
        let a = classify(CheckId::IdleOpenSearchDomain, ev, rates(), THRESHOLD);
        let b = classify(CheckId::UnusedEfsThroughput, ev, rates(), THRESHOLD);
        assert_eq!(
            a,
            Classification::Priced {
                monthly_savings: 233_600_000
            }
        );
        assert_eq!(b, Classification::NotEligible);
    }

    // ---- threshold exactness on both sides ----

    #[test]
    fn threshold_exact_equality_flags() {
        // 2 idle nodes @58,400,000 micros = 116,800,000 == threshold => Priced.
        let c = classify(
            CheckId::IdleOpenSearchDomain,
            opensearch(Some(2), Some(5)),
            rates(),
            116_800_000,
        );
        assert_eq!(
            c,
            Classification::Priced {
                monthly_savings: 116_800_000
            }
        );
    }

    #[test]
    fn threshold_one_below_does_not_flag() {
        // 39 unused MB/s @3,000,000 micros = 117,000,000 < threshold 120,000,000.
        let c = classify(
            CheckId::UnusedEfsThroughput,
            efs(Some(39), Some(64)),
            rates(),
            120_000_000,
        );
        assert_eq!(c, Classification::BelowThreshold { cost: 117_000_000 });
    }

    #[test]
    fn threshold_one_above_flags() {
        // 40 unused MB/s @3,000,000 micros = 120,000,000 >= 119,999,999 => Priced.
        let c = classify(
            CheckId::UnusedEfsThroughput,
            efs(Some(40), Some(64)),
            rates(),
            119_999_999,
        );
        assert_eq!(
            c,
            Classification::Priced {
                monthly_savings: 120_000_000
            }
        );
    }

    // ---- not-assessed gating (adverse cases): unknown, never zero ----

    #[test]
    fn missing_unused_measurement_is_not_assessed_not_zero() {
        // Deployed nodes observed but no unused measurement: unknown, no savings.
        let c = classify(
            CheckId::IdleOpenSearchDomain,
            opensearch(None, Some(5)),
            rates(),
            THRESHOLD,
        );
        assert_eq!(
            c,
            Classification::NotAssessed(NotAssessedReason::MissingMeasurement)
        );
    }

    #[test]
    fn missing_lookback_interval_is_not_assessed() {
        let ev = ResourceEvidence {
            measurement: Measurement {
                unused_quantity: Some(4),
                lookback_days: None,
                exclusions_applied: false,
            },
            ..opensearch(Some(4), Some(5))
        };
        assert_eq!(
            classify(CheckId::IdleOpenSearchDomain, ev, rates(), THRESHOLD),
            Classification::NotAssessed(NotAssessedReason::MissingLookback)
        );
    }

    #[test]
    fn lookback_shorter_than_minimum_is_not_assessed() {
        let ev = ResourceEvidence {
            measurement: Measurement {
                unused_quantity: Some(4),
                lookback_days: Some(MIN_LOOKBACK_DAYS - 1),
                exclusions_applied: false,
            },
            ..opensearch(Some(4), Some(5))
        };
        assert_eq!(
            classify(CheckId::IdleOpenSearchDomain, ev, rates(), THRESHOLD),
            Classification::NotAssessed(NotAssessedReason::LookbackTooShort)
        );
    }

    #[test]
    fn excluded_windows_are_not_assessed() {
        let ev = ResourceEvidence {
            measurement: Measurement {
                unused_quantity: Some(4),
                lookback_days: Some(45),
                exclusions_applied: true,
            },
            ..opensearch(Some(4), Some(5))
        };
        assert_eq!(
            classify(CheckId::IdleOpenSearchDomain, ev, rates(), THRESHOLD),
            Classification::NotAssessed(NotAssessedReason::ExcludedInterval)
        );
    }

    #[test]
    fn missing_price_quote_is_a_qualified_finding_without_savings() {
        let r = KindRates {
            per_node_month: None,
            per_mbps_month: Some(3_000_000),
        };
        assert_eq!(
            classify(
                CheckId::IdleOpenSearchDomain,
                opensearch(Some(4), Some(5)),
                r,
                THRESHOLD
            ),
            Classification::NoEconomicClaim(NoEconomicClaimReason::MissingPriceQuote)
        );
        let r = KindRates {
            per_node_month: Some(58_400_000),
            per_mbps_month: None,
        };
        assert_eq!(
            classify(
                CheckId::UnusedEfsThroughput,
                efs(Some(40), Some(64)),
                r,
                THRESHOLD
            ),
            Classification::NoEconomicClaim(NoEconomicClaimReason::MissingPriceQuote)
        );
    }

    #[test]
    fn signal_requirements_enforce_idle_thresholds_and_exclusions() {
        let threshold = THRESHOLD;
        for (signal, expected) in [
            (
                PolicySignalEvidence::OpenSearch {
                    request_count: None,
                    standby: Some(false),
                    search_index_retention: Some(false),
                    coverage: Some(SignalCoverage::Complete),
                },
                Classification::NotAssessed(NotAssessedReason::MissingPolicySignal),
            ),
            (
                PolicySignalEvidence::OpenSearch {
                    request_count: Some(1),
                    standby: Some(false),
                    search_index_retention: Some(false),
                    coverage: Some(SignalCoverage::Complete),
                },
                Classification::NoFinding(NoFindingReason::PredicateFalse {
                    observed: 1,
                    threshold: 0,
                }),
            ),
            (
                PolicySignalEvidence::OpenSearch {
                    request_count: Some(0),
                    standby: Some(true),
                    search_index_retention: Some(false),
                    coverage: Some(SignalCoverage::Complete),
                },
                Classification::NotAssessed(NotAssessedReason::PolicyExclusion),
            ),
            (
                PolicySignalEvidence::OpenSearch {
                    request_count: Some(0),
                    standby: Some(false),
                    search_index_retention: Some(true),
                    coverage: Some(SignalCoverage::Complete),
                },
                Classification::NotAssessed(NotAssessedReason::PolicyExclusion),
            ),
            (
                PolicySignalEvidence::OpenSearch {
                    request_count: Some(0),
                    standby: Some(false),
                    search_index_retention: Some(false),
                    coverage: Some(SignalCoverage::Incomplete),
                },
                Classification::NotAssessed(NotAssessedReason::IncompleteSignalCoverage),
            ),
        ] {
            let mut evidence = opensearch(Some(4), Some(5));
            evidence.signal = signal;
            assert_eq!(
                classify(CheckId::IdleOpenSearchDomain, evidence, rates(), threshold),
                expected,
            );
        }

        for (signal, expected) in [
            (
                PolicySignalEvidence::Efs {
                    p95_utilization_percent: None,
                    active_mount_consumers: Some(false),
                    minimum_throughput_mbps: Some(24),
                    coverage: Some(SignalCoverage::Complete),
                },
                Classification::NotAssessed(NotAssessedReason::MissingPolicySignal),
            ),
            (
                PolicySignalEvidence::Efs {
                    p95_utilization_percent: Some(21),
                    active_mount_consumers: Some(false),
                    minimum_throughput_mbps: Some(24),
                    coverage: Some(SignalCoverage::Complete),
                },
                Classification::NoFinding(NoFindingReason::PredicateFalse {
                    observed: 21,
                    threshold: 20,
                }),
            ),
            (
                PolicySignalEvidence::Efs {
                    p95_utilization_percent: Some(20),
                    active_mount_consumers: Some(true),
                    minimum_throughput_mbps: Some(24),
                    coverage: Some(SignalCoverage::Complete),
                },
                Classification::NotAssessed(NotAssessedReason::PolicyExclusion),
            ),
            (
                PolicySignalEvidence::Efs {
                    p95_utilization_percent: Some(20),
                    active_mount_consumers: Some(false),
                    minimum_throughput_mbps: Some(24),
                    coverage: Some(SignalCoverage::Incomplete),
                },
                Classification::NotAssessed(NotAssessedReason::IncompleteSignalCoverage),
            ),
        ] {
            let mut evidence = efs(Some(40), Some(64));
            evidence.signal = signal;
            assert_eq!(
                classify(CheckId::UnusedEfsThroughput, evidence, rates(), threshold),
                expected,
            );
        }

        let floor_consumes_all = ResourceEvidence {
            signal: PolicySignalEvidence::Efs {
                p95_utilization_percent: Some(20),
                active_mount_consumers: Some(false),
                minimum_throughput_mbps: Some(40),
                coverage: Some(SignalCoverage::Complete),
            },
            ..efs(Some(40), Some(64))
        };
        assert_eq!(
            classify(CheckId::UnusedEfsThroughput, floor_consumes_all, rates(), 0),
            Classification::NotAssessed(NotAssessedReason::InvalidQuantity),
        );
    }

    #[test]
    fn unknown_control_scope_fails_closed() {
        // The consumer's adverse case: control state unobserved => the affected ID
        // is unknown, no savings, and no cleanup guidance published.
        let ev = ResourceEvidence {
            control: ControlScope::Unknown,
            ..opensearch(Some(4), Some(5))
        };
        let a = assess(CheckId::IdleOpenSearchDomain, ev, rates(), THRESHOLD);
        assert_eq!(
            a.classification,
            Classification::NotAssessed(NotAssessedReason::UnknownControlScope)
        );
        assert_eq!(a.guidance, Guidance::NotRecommended);
        assert_ne!(
            a.classification,
            Classification::Priced {
                monthly_savings: 233_600_000
            }
        );
    }

    #[test]
    fn protected_resource_blocks_guidance_but_keeps_measured_cost() {
        let ev = ResourceEvidence {
            control: ControlScope::Protected,
            ..opensearch(Some(4), Some(5))
        };
        let a = assess(CheckId::IdleOpenSearchDomain, ev, rates(), THRESHOLD);
        assert_eq!(
            a.classification,
            Classification::Priced {
                monthly_savings: 233_600_000
            }
        );
        assert_eq!(a.guidance, Guidance::BlockedByProtection);
        let ev = ResourceEvidence {
            control: ControlScope::Protected,
            ..efs(Some(40), Some(64))
        };
        let a = assess(CheckId::UnusedEfsThroughput, ev, rates(), THRESHOLD);
        assert_eq!(
            a.classification,
            Classification::Priced {
                monthly_savings: 120_000_000
            }
        );
        assert_eq!(a.guidance, Guidance::BlockedByProtection);
    }

    // ---- invalid values ----

    #[test]
    fn negative_measurement_is_not_assessed() {
        let c = classify(
            CheckId::IdleOpenSearchDomain,
            opensearch(Some(-1), Some(5)),
            rates(),
            THRESHOLD,
        );
        assert_eq!(
            c,
            Classification::NotAssessed(NotAssessedReason::InvalidQuantity)
        );
        let c = classify(
            CheckId::UnusedEfsThroughput,
            efs(Some(-5), Some(64)),
            rates(),
            THRESHOLD,
        );
        assert_eq!(
            c,
            Classification::NotAssessed(NotAssessedReason::InvalidQuantity)
        );
    }

    #[test]
    fn unused_exceeding_deployed_is_invalid_quantity() {
        // 6 idle nodes cannot exceed 5 deployed nodes.
        let c = classify(
            CheckId::IdleOpenSearchDomain,
            opensearch(Some(6), Some(5)),
            rates(),
            THRESHOLD,
        );
        assert_eq!(
            c,
            Classification::NotAssessed(NotAssessedReason::InvalidQuantity)
        );
        // 80 unused MB/s cannot exceed 64 provisioned MB/s.
        let c = classify(
            CheckId::UnusedEfsThroughput,
            efs(Some(80), Some(64)),
            rates(),
            THRESHOLD,
        );
        assert_eq!(
            c,
            Classification::NotAssessed(NotAssessedReason::InvalidQuantity)
        );
    }

    #[test]
    fn negative_rate_is_invalid_price_not_savings() {
        let r = KindRates {
            per_node_month: Some(-58_400_001),
            per_mbps_month: Some(3_000_000),
        };
        assert_eq!(
            classify(
                CheckId::IdleOpenSearchDomain,
                opensearch(Some(4), Some(5)),
                r,
                THRESHOLD
            ),
            Classification::NotAssessed(NotAssessedReason::InvalidPrice)
        );
        let r = KindRates {
            per_node_month: Some(58_400_000),
            per_mbps_month: Some(-3_000_001),
        };
        assert_eq!(
            classify(
                CheckId::UnusedEfsThroughput,
                efs(Some(40), Some(64)),
                r,
                THRESHOLD
            ),
            Classification::NotAssessed(NotAssessedReason::InvalidPrice)
        );
    }

    #[test]
    fn overflow_is_not_assessed_not_panicked() {
        let ev = ResourceEvidence {
            measurement: Measurement {
                unused_quantity: Some(i128::MAX),
                lookback_days: Some(45),
                exclusions_applied: false,
            },
            ..opensearch(Some(i128::MAX), Some(i128::MAX))
        };
        let c = classify(
            CheckId::IdleOpenSearchDomain,
            ev,
            KindRates {
                per_node_month: Some(i128::MAX),
                per_mbps_month: Some(3_000_000),
            },
            THRESHOLD,
        );
        assert_eq!(
            c,
            Classification::NotAssessed(NotAssessedReason::ArithmeticOverflow)
        );
    }

    #[test]
    fn non_positive_threshold_never_prices_zero() {
        let c = classify(
            CheckId::IdleOpenSearchDomain,
            opensearch(Some(0), Some(5)),
            rates(),
            0,
        );
        assert_eq!(c, Classification::BelowThreshold { cost: 0 });
    }

    #[test]
    fn absent_deployed_quantity_is_not_assessed() {
        // The deployed bound is required dependency evidence, not an optional
        // hygiene flag; unknown cannot be replaced with zero or infinity.
        let c = classify(
            CheckId::IdleOpenSearchDomain,
            opensearch(Some(4), None),
            rates(),
            THRESHOLD,
        );
        assert_eq!(
            c,
            Classification::NotAssessed(NotAssessedReason::MissingDeployedQuantity)
        );
    }

    #[test]
    fn check_id_strings_are_stable() {
        assert_eq!(
            CheckId::IdleOpenSearchDomain.as_str(),
            "other.idle_opensearch_domain"
        );
        assert_eq!(
            CheckId::UnusedEfsThroughput.as_str(),
            "other.unused_efs_throughput"
        );
    }

    // ---- the consuming boundary: valid then rejected then recovered ----

    #[test]
    fn valid_then_rejected_then_recovered_sequence() {
        // Valid: priced at 233,600,000 micros on the measured unused quantity.
        let first = assess(
            CheckId::IdleOpenSearchDomain,
            opensearch(Some(4), Some(5)),
            rates(),
            THRESHOLD,
        );
        assert_eq!(
            first.classification,
            Classification::Priced {
                monthly_savings: 233_600_000
            }
        );
        // Rejected immediately after: the observation interval is removed =>
        // unknown, no savings, no stale publication of the earlier 233,600,000.
        let second = assess(
            CheckId::IdleOpenSearchDomain,
            ResourceEvidence {
                measurement: Measurement {
                    unused_quantity: Some(4),
                    lookback_days: None,
                    exclusions_applied: false,
                },
                ..opensearch(Some(4), Some(5))
            },
            rates(),
            THRESHOLD,
        );
        assert_eq!(
            second.classification,
            Classification::NotAssessed(NotAssessedReason::MissingLookback)
        );
        // Active counterexample: an EFS resource cannot satisfy the OpenSearch ID.
        let third = assess(
            CheckId::IdleOpenSearchDomain,
            efs(Some(40), Some(64)),
            rates(),
            THRESHOLD,
        );
        assert_eq!(third.classification, Classification::NotEligible);
        // Recovered: the observation returns and the same ID prices again at 233,600,000.
        let fourth = assess(
            CheckId::IdleOpenSearchDomain,
            opensearch(Some(4), Some(5)),
            rates(),
            THRESHOLD,
        );
        assert_eq!(
            fourth.classification,
            Classification::Priced {
                monthly_savings: 233_600_000
            }
        );
        assert_eq!(fourth.classification, first.classification);
        assert_eq!(second.guidance, Guidance::NotRecommended);
        assert_eq!(third.guidance, Guidance::NotRecommended);
    }

    #[test]
    fn measurement_gate_precedes_rate_resolution() {
        let ev = opensearch(None, Some(5));
        let rates = KindRates {
            per_node_month: None,
            per_mbps_month: None,
        };
        assert_eq!(
            classify(CheckId::IdleOpenSearchDomain, ev, rates, THRESHOLD),
            Classification::NotAssessed(NotAssessedReason::MissingMeasurement)
        );
    }

    #[test]
    fn explicit_unpriced_reason_is_not_zero_savings() {
        let c = classify(
            CheckId::UnusedEfsThroughput,
            efs(Some(40), Some(64)),
            KindRates {
                per_node_month: Some(58_400_000),
                per_mbps_month: None,
            },
            THRESHOLD,
        );
        assert_eq!(
            c,
            Classification::NoEconomicClaim(NoEconomicClaimReason::MissingPriceQuote)
        );
        assert_ne!(c, Classification::BelowThreshold { cost: 0 });
    }
}
