#[cfg(flux)]
extern crate flux_core;

#[cfg(inventory_verus)]
use vstd::prelude::*;

#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum PolicyId {
    UnnecessaryCrossZoneNatBytes,
}

#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ResourceKind {
    NatGateway,
    Other,
}

#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum EvidenceSource {
    AwsVpcFlowLogs,
    Other,
}

#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DependencyScope {
    CrossZoneNat,
    Other,
}

#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Unit {
    Bytes,
    Other,
}

#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Currency {
    Usd,
    Other,
}

#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PriceSource {
    AwsPriceList,
    Other,
}

#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Remediation {
    ReviewCrossZoneRouting,
}

#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ObservationInterval {
    pub start_unix_ms: i128,
    pub end_unix_ms: i128,
}

#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Policy {
    pub id: PolicyId,
    pub eligible_kind: ResourceKind,
    pub source: EvidenceSource,
    pub scope: DependencyScope,
    pub unit: Unit,
    pub threshold_bytes: i128,
    pub lookback_ms: i128,
    pub remediation: Remediation,
}

#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct SubjectEvidence {
    pub subject: u64,
    pub assessment_at_unix_ms: i128,
    pub kind: Option<ResourceKind>,
    pub interval: Option<ObservationInterval>,
    pub source: Option<EvidenceSource>,
    pub scope: Option<DependencyScope>,
    pub cross_zone_nat_bytes: Option<i128>,
    pub active_counterexample: bool,
    pub cleanup_protected: bool,
}

#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct NetworkPricing {
    pub(super) amount_minor: i128,
    pub(super) currency: Currency,
    pub(super) unit: Unit,
    pub(super) source: PriceSource,
}

#[cfg(not(inventory_verus))]
impl NetworkPricing {
    read_fields! {
        const_take amount_minor: i128;
        const_take currency: Currency;
        const_take unit: Unit;
        const_take source: PriceSource;
    }
}

#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Finding {
    pub id: PolicyId,
    pub subject: u64,
    pub interval: ObservationInterval,
    pub source: EvidenceSource,
    pub scope: DependencyScope,
    pub unit: Unit,
    pub bytes: i128,
    pub remediation: Option<Remediation>,
}

#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum NotAssessedReason {
    MissingEligibleKind,
    MissingInterval,
    InvalidInterval,
    MissingSource,
    SourceMismatch,
    MissingDependencyScope,
    ScopeMismatch,
    MissingBytes,
    InvalidBytes,
    InvalidThreshold,
    InvalidLookback,
    ConflictingEvidence,
}

#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum UnpricedReason {
    ProtectionBlocksCleanup,
    PriceUnavailable,
    InvalidPrice,
}

#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Assessment {
    Priced {
        finding: Finding,
        price: NetworkPricing,
    },
    Unpriced {
        finding: Finding,
        reason: UnpricedReason,
    },
    BelowThreshold {
        subject: u64,
        observed_bytes: i128,
    },
    NotAssessed {
        subject: u64,
        reason: NotAssessedReason,
    },
    NoMatch,
}

#[cfg(not(inventory_verus))]
impl PolicyId {
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::UnnecessaryCrossZoneNatBytes => "unnecessary_cross_zone_nat_bytes",
        }
    }
}

#[cfg(not(inventory_verus))]
impl EvidenceSource {
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::AwsVpcFlowLogs => "AWS::VPC::FlowLogs",
            Self::Other => "other",
        }
    }
}

#[cfg(not(inventory_verus))]
impl Unit {
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Bytes => "bytes",
            Self::Other => "other",
        }
    }
}

#[cfg(not(inventory_verus))]
impl Currency {
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Usd => "USD",
            Self::Other => "other",
        }
    }
}

#[cfg(not(inventory_verus))]
impl PriceSource {
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::AwsPriceList => "AWS Price List",
            Self::Other => "other",
        }
    }
}

#[cfg(not(inventory_verus))]
impl Remediation {
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::ReviewCrossZoneRouting => {
                "Review cross-zone routing and remove unnecessary NAT hairpins after ownership review"
            }
        }
    }
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verifier::when_used_as_spec(meets_threshold_spec))]
#[cfg_attr(inventory_verus, verus_spec(met => ensures
    met == meets_threshold_spec(bytes, threshold_bytes),
))]
#[cfg_attr(flux, flux::sig(fn(bytes: i128, threshold_bytes: i128) -> bool[0 < threshold_bytes && threshold_bytes <= bytes]))]
pub const fn meets_threshold(bytes: i128, threshold_bytes: i128) -> bool {
    threshold_bytes > 0 && bytes >= threshold_bytes
}

#[cfg(inventory_verus)]
verus! {

pub open spec fn checked_sub_fits(left: i128, right: i128) -> bool {
    i128::MIN as int <= left as int - right as int && left as int - right as int <= i128::MAX as int
}

}
#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    result == match evidence_kind {
        Some(ResourceKind::NatGateway) => resource_is_nat,
        Some(ResourceKind::Other) | None => false,
    },
))]
pub const fn resource_kind_matches(
    resource_is_nat: bool,
    evidence_kind: Option<ResourceKind>,
) -> bool {
    match evidence_kind {
        Some(ResourceKind::NatGateway) => resource_is_nat,
        Some(ResourceKind::Other) | None => false,
    }
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(flux, flux::opts(check_overflow = "strict"))]
#[cfg_attr(
    flux,
    flux::sig(fn(left: i128, right: i128) -> Option<i128[left - right]>[
        i128::MIN <= left - right && left - right <= i128::MAX
    ])
)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    result.is_some() == checked_sub_fits(left, right),
    result.is_some() ==> result->Some_0 as int == left as int - right as int,
))]
fn checked_sub_i128(left: i128, right: i128) -> Option<i128> {
    left.checked_sub(right)
}

macro_rules! wnetwork08_core {
    ($($item:item)*) => {
        #[cfg(inventory_verus)]
        verus! { $($item)* }
        $(
            #[cfg(not(inventory_verus))]
            $item
        )*
    };
}

wnetwork08_core! {
    pub const POLICY: Policy = Policy {
        id: PolicyId::UnnecessaryCrossZoneNatBytes,
        eligible_kind: ResourceKind::NatGateway,
        source: EvidenceSource::AwsVpcFlowLogs,
        scope: DependencyScope::CrossZoneNat,
        unit: Unit::Bytes,
        threshold_bytes: 1_000_000,
        lookback_ms: 3_600_000,
        remediation: Remediation::ReviewCrossZoneRouting,
    };
}

#[cfg(inventory_verus)]
verus! {

pub open spec fn meets_threshold_spec(bytes: i128, threshold_bytes: i128) -> bool {
    0 < threshold_bytes && threshold_bytes <= bytes
}

pub open spec fn interval_valid_spec(
    interval: ObservationInterval,
    assessment_at_unix_ms: i128,
    lookback_ms: i128,
) -> bool {
    lookback_ms > 0 && checked_sub_fits(assessment_at_unix_ms, lookback_ms) && checked_sub_fits(
        interval.end_unix_ms,
        interval.start_unix_ms,
    ) && interval.end_unix_ms as int > interval.start_unix_ms as int && interval.end_unix_ms as int
        - interval.start_unix_ms as int <= lookback_ms as int && interval.end_unix_ms as int
        <= assessment_at_unix_ms as int && interval.start_unix_ms as int
        >= assessment_at_unix_ms as int - lookback_ms as int
}

pub closed spec fn price_valid_spec(price: NetworkPricing, policy: Policy) -> bool {
    price.amount_minor >= 0 && matches!(price.currency, Currency::Usd)
        && matches!((price.unit, policy.unit), (Unit::Bytes, Unit::Bytes) | (Unit::Other, Unit::Other))
        && matches!(price.source, PriceSource::AwsPriceList)
}

pub open spec fn finding_spec(
    policy: Policy,
    evidence: SubjectEvidence,
    interval: ObservationInterval,
    source: EvidenceSource,
    scope: DependencyScope,
    bytes: i128,
) -> Finding {
    Finding {
        id: policy.id,
        subject: evidence.subject,
        interval,
        source,
        scope,
        unit: policy.unit,
        bytes,
        remediation: if evidence.cleanup_protected {
            None
        } else {
            Some(policy.remediation)
        },
    }
}

pub open spec fn assess_spec(
    policy: Policy,
    evidence: SubjectEvidence,
    price: Option<NetworkPricing>,
) -> Assessment {
    if policy.threshold_bytes <= 0 {
        Assessment::NotAssessed {
            subject: evidence.subject,
            reason: NotAssessedReason::InvalidThreshold,
        }
    } else if policy.lookback_ms <= 0 {
        Assessment::NotAssessed {
            subject: evidence.subject,
            reason: NotAssessedReason::InvalidLookback,
        }
    } else {
        match evidence.kind {
            None => Assessment::NotAssessed {
                subject: evidence.subject,
                reason: NotAssessedReason::MissingEligibleKind,
            },
            Some(kind) => match evidence.interval {
                None => Assessment::NotAssessed {
                    subject: evidence.subject,
                    reason: NotAssessedReason::MissingInterval,
                },
                Some(interval) => {
                    if !interval_valid_spec(
                        interval,
                        evidence.assessment_at_unix_ms,
                        policy.lookback_ms,
                    ) {
                        Assessment::NotAssessed {
                            subject: evidence.subject,
                            reason: NotAssessedReason::InvalidInterval,
                        }
                    } else {
                        match evidence.source {
                            None => Assessment::NotAssessed {
                                subject: evidence.subject,
                                reason: NotAssessedReason::MissingSource,
                            },
                            Some(source) => match evidence.scope {
                                None => Assessment::NotAssessed {
                                    subject: evidence.subject,
                                    reason: NotAssessedReason::MissingDependencyScope,
                                },
                                Some(scope) => match evidence.cross_zone_nat_bytes {
                                    None => Assessment::NotAssessed {
                                        subject: evidence.subject,
                                        reason: NotAssessedReason::MissingBytes,
                                    },
                                    Some(bytes) if bytes < 0 => Assessment::NotAssessed {
                                        subject: evidence.subject,
                                        reason: NotAssessedReason::InvalidBytes,
                                    },
                                    Some(
                                        bytes,
                                    ) if evidence.active_counterexample => Assessment::NoMatch,
                                    Some(bytes) if !matches!(
                                        (kind, policy.eligible_kind),
                                        (ResourceKind::NatGateway, ResourceKind::NatGateway)
                                            | (ResourceKind::Other, ResourceKind::Other),
                                    ) => Assessment::NoMatch,
                                    Some(bytes) if !matches!(
                                        (source, policy.source),
                                        (EvidenceSource::AwsVpcFlowLogs, EvidenceSource::AwsVpcFlowLogs)
                                            | (EvidenceSource::Other, EvidenceSource::Other),
                                    ) => Assessment::NotAssessed {
                                        subject: evidence.subject,
                                        reason: NotAssessedReason::SourceMismatch,
                                    },
                                    Some(bytes) if !matches!(
                                        (scope, policy.scope),
                                        (DependencyScope::CrossZoneNat, DependencyScope::CrossZoneNat)
                                            | (DependencyScope::Other, DependencyScope::Other),
                                    ) => Assessment::NotAssessed {
                                        subject: evidence.subject,
                                        reason: NotAssessedReason::ScopeMismatch,
                                    },
                                    Some(bytes) if !meets_threshold_spec(
                                        bytes,
                                        policy.threshold_bytes,
                                    ) => Assessment::BelowThreshold {
                                        subject: evidence.subject,
                                        observed_bytes: bytes,
                                    },
                                    Some(bytes) => {
                                        let finding = finding_spec(
                                            policy,
                                            evidence,
                                            interval,
                                            source,
                                            scope,
                                            bytes,
                                        );
                                        if evidence.cleanup_protected {
                                            Assessment::Unpriced {
                                                finding,
                                                reason: UnpricedReason::ProtectionBlocksCleanup,
                                            }
                                        } else {
                                            match price {
                                                None => Assessment::Unpriced {
                                                    finding,
                                                    reason: UnpricedReason::PriceUnavailable,
                                                },
                                                Some(price) if !price_valid_spec(
                                                    price,
                                                    policy,
                                                ) => Assessment::Unpriced {
                                                    finding,
                                                    reason: UnpricedReason::InvalidPrice,
                                                },
                                                Some(price) => Assessment::Priced {
                                                    finding,
                                                    price,
                                                },
                                            }
                                        }
                                    },
                                },
                            },
                        }
                    }
                },
            },
        }
    }
}

}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    result == interval_valid_spec(interval, assessment_at_unix_ms, lookback_ms),
))]
fn interval_valid(
    interval: ObservationInterval,
    assessment_at_unix_ms: i128,
    lookback_ms: i128,
) -> bool {
    let duration = checked_sub_i128(interval.end_unix_ms, interval.start_unix_ms);
    let lookback_start = checked_sub_i128(assessment_at_unix_ms, lookback_ms);
    let result = lookback_ms > 0
        && matches!(duration, Some(value) if value > 0 && value <= lookback_ms)
        && interval.end_unix_ms <= assessment_at_unix_ms
        && matches!(lookback_start, Some(start) if interval.start_unix_ms >= start);
    #[cfg(inventory_verus)]
    proof! {
        assert(result == interval_valid_spec(interval, assessment_at_unix_ms, lookback_ms));
    }
    result
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verifier::when_used_as_spec(assess_spec))]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    result == assess_spec(policy, evidence, price),
))]
pub fn assess(
    policy: Policy,
    evidence: SubjectEvidence,
    price: Option<NetworkPricing>,
) -> Assessment {
    let result = if policy.threshold_bytes <= 0 {
        Assessment::NotAssessed {
            subject: evidence.subject,
            reason: NotAssessedReason::InvalidThreshold,
        }
    } else if policy.lookback_ms <= 0 {
        Assessment::NotAssessed {
            subject: evidence.subject,
            reason: NotAssessedReason::InvalidLookback,
        }
    } else {
        match evidence.kind {
            None => Assessment::NotAssessed {
                subject: evidence.subject,
                reason: NotAssessedReason::MissingEligibleKind,
            },
            Some(kind) => match evidence.interval {
                None => Assessment::NotAssessed {
                    subject: evidence.subject,
                    reason: NotAssessedReason::MissingInterval,
                },
                Some(interval) => {
                    if !interval_valid(interval, evidence.assessment_at_unix_ms, policy.lookback_ms)
                    {
                        Assessment::NotAssessed {
                            subject: evidence.subject,
                            reason: NotAssessedReason::InvalidInterval,
                        }
                    } else {
                        match evidence.source {
                            None => Assessment::NotAssessed {
                                subject: evidence.subject,
                                reason: NotAssessedReason::MissingSource,
                            },
                            Some(source) => match evidence.scope {
                                None => Assessment::NotAssessed {
                                    subject: evidence.subject,
                                    reason: NotAssessedReason::MissingDependencyScope,
                                },
                                Some(scope) => match evidence.cross_zone_nat_bytes {
                                    None => Assessment::NotAssessed {
                                        subject: evidence.subject,
                                        reason: NotAssessedReason::MissingBytes,
                                    },
                                    Some(bytes) if bytes < 0 => Assessment::NotAssessed {
                                        subject: evidence.subject,
                                        reason: NotAssessedReason::InvalidBytes,
                                    },
                                    Some(_) if evidence.active_counterexample => {
                                        Assessment::NoMatch
                                    }
                                    Some(_)
                                        if !matches!(
                                            (kind, policy.eligible_kind),
                                            (ResourceKind::NatGateway, ResourceKind::NatGateway)
                                                | (ResourceKind::Other, ResourceKind::Other),
                                        ) =>
                                    {
                                        Assessment::NoMatch
                                    }
                                    Some(_)
                                        if !matches!(
                                            (source, policy.source),
                                            (
                                                EvidenceSource::AwsVpcFlowLogs,
                                                EvidenceSource::AwsVpcFlowLogs
                                            ) | (EvidenceSource::Other, EvidenceSource::Other),
                                        ) =>
                                    {
                                        Assessment::NotAssessed {
                                            subject: evidence.subject,
                                            reason: NotAssessedReason::SourceMismatch,
                                        }
                                    }
                                    Some(_)
                                        if !matches!(
                                            (scope, policy.scope),
                                            (
                                                DependencyScope::CrossZoneNat,
                                                DependencyScope::CrossZoneNat
                                            ) | (DependencyScope::Other, DependencyScope::Other),
                                        ) =>
                                    {
                                        Assessment::NotAssessed {
                                            subject: evidence.subject,
                                            reason: NotAssessedReason::ScopeMismatch,
                                        }
                                    }
                                    Some(bytes)
                                        if !meets_threshold(bytes, policy.threshold_bytes) =>
                                    {
                                        Assessment::BelowThreshold {
                                            subject: evidence.subject,
                                            observed_bytes: bytes,
                                        }
                                    }
                                    Some(bytes) => {
                                        let finding = Finding {
                                            id: policy.id,
                                            subject: evidence.subject,
                                            interval,
                                            source,
                                            scope,
                                            unit: policy.unit,
                                            bytes,
                                            remediation: if evidence.cleanup_protected {
                                                None
                                            } else {
                                                Some(policy.remediation)
                                            },
                                        };
                                        if evidence.cleanup_protected {
                                            Assessment::Unpriced {
                                                finding,
                                                reason: UnpricedReason::ProtectionBlocksCleanup,
                                            }
                                        } else {
                                            match price {
                                                None => Assessment::Unpriced {
                                                    finding,
                                                    reason: UnpricedReason::PriceUnavailable,
                                                },
                                                Some(present_price)
                                                    if present_price.amount_minor >= 0
                                                        && matches!(
                                                            present_price.currency,
                                                            Currency::Usd
                                                        )
                                                        && matches!(
                                                            (present_price.unit, policy.unit),
                                                            (Unit::Bytes, Unit::Bytes)
                                                                | (Unit::Other, Unit::Other)
                                                        )
                                                        && matches!(
                                                            present_price.source,
                                                            PriceSource::AwsPriceList
                                                        ) =>
                                                {
                                                    Assessment::Priced {
                                                        finding,
                                                        price: present_price,
                                                    }
                                                }
                                                Some(_) => Assessment::Unpriced {
                                                    finding,
                                                    reason: UnpricedReason::InvalidPrice,
                                                },
                                            }
                                        }
                                    }
                                },
                            },
                        }
                    }
                }
            },
        }
    };
    #[cfg(inventory_verus)]
    proof! {
        assert(result == assess_spec(policy, evidence, price)) by {
            reveal(assess_spec);
            reveal(interval_valid_spec);
            reveal(checked_sub_fits);
            reveal(meets_threshold_spec);
            reveal(finding_spec);
            reveal(price_valid_spec);
        }
    }
    result
}

#[cfg(not(inventory_verus))]
impl Assessment {
    #[must_use]
    pub const fn subject(&self) -> Option<u64> {
        match self {
            Self::Priced { finding, .. } | Self::Unpriced { finding, .. } => Some(finding.subject),
            Self::BelowThreshold { subject, .. } | Self::NotAssessed { subject, .. } => {
                Some(*subject)
            }
            Self::NoMatch => None,
        }
    }

    #[must_use]
    pub const fn priced_amount(&self) -> Option<i128> {
        match self {
            Self::Priced { price, .. } => Some(price.amount_minor),
            Self::Unpriced { .. }
            | Self::BelowThreshold { .. }
            | Self::NotAssessed { .. }
            | Self::NoMatch => None,
        }
    }

    #[must_use]
    pub const fn finding(&self) -> Option<&Finding> {
        match self {
            Self::Priced { finding, .. } | Self::Unpriced { finding, .. } => Some(finding),
            Self::BelowThreshold { .. } | Self::NotAssessed { .. } | Self::NoMatch => None,
        }
    }

    #[must_use]
    pub const fn remediation(&self) -> Option<Remediation> {
        match self.finding() {
            Some(finding) => finding.remediation,
            None => None,
        }
    }
}
