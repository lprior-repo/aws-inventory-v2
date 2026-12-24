#[cfg(inventory_verus)]
use vstd::prelude::*;

#[cfg_attr(inventory_verus, verus_verify)]
pub const HOSTED_ZONE_LOOKBACK_MS: u64 = 7_776_000_000;

#[cfg_attr(inventory_verus, verus_spec(result => ensures result == (interval_ms > 0 && interval_ms >= required_lookback_ms && lookback_ms >= required_lookback_ms)))]
#[cfg_attr(flux, flux::sig(fn(interval_ms: u64, lookback_ms: u64, required_lookback_ms: u64) -> bool[interval_ms > 0 && interval_ms >= required_lookback_ms && lookback_ms >= required_lookback_ms]))]
pub const fn window_meets_lookback(
    interval_ms: u64,
    lookback_ms: u64,
    required_lookback_ms: u64,
) -> bool {
    interval_ms > 0 && interval_ms >= required_lookback_ms && lookback_ms >= required_lookback_ms
}

#[cfg_attr(inventory_verus, verus_spec(result => ensures result == (interval_ms > 0
    && interval_ms >= required_lookback_ms
    && (required_lookback_ms == 0
        || (lookback_ms matches Some(value) && value >= required_lookback_ms)))))]
pub const fn evidence_window_sufficient(
    interval_ms: u64,
    lookback_ms: Option<u64>,
    required_lookback_ms: u64,
) -> bool {
    match lookback_ms {
        Some(value) => window_meets_lookback(interval_ms, value, required_lookback_ms),
        None => interval_ms > 0 && required_lookback_ms == 0,
    }
}

#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum PolicyId {
    UnreferencedResolverEndpoint,
    UnusedPrivateHostedZone,
}

impl PolicyId {
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::UnreferencedResolverEndpoint => "network.unreferenced_resolver_endpoint",
            Self::UnusedPrivateHostedZone => "network.unused_private_hosted_zone",
        }
    }

    pub(crate) const fn code(self) -> u8 {
        match self {
            Self::UnreferencedResolverEndpoint => 0,
            Self::UnusedPrivateHostedZone => 1,
        }
    }
}

#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum NetworkKind {
    ResolverEndpoint,
    PrivateHostedZone,
}

#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AwsSource {
    Route53Resolver,
    Route53HostedZones,
}

#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DependencyScope {
    ResolverRuleAndVpcAssociations,
    HostedZoneQueryLogsAndVpcAssociations,
}

#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PricingUnit {
    Hours,
    Other,
}

#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PriceProvenance {
    AwsPriceList,
    CostAndUsageReport,
}

#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct SubjectId(pub u64);

#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct RegionId(pub u64);

#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum NetworkSignal {
    Candidate,
    Active,
    Protected,
    Retained,
    SharedDependency,
    DisasterRecovery,
    Unknown,
}

#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct NetworkEvidence {
    pub kind: Option<NetworkKind>,
    pub subject: Option<SubjectId>,
    pub source: Option<AwsSource>,
    pub region: Option<RegionId>,
    pub observed_at_ms: Option<u64>,
    pub interval_ms: Option<u64>,
    pub lookback_ms: Option<u64>,
    pub dependency_scope: Option<DependencyScope>,
    pub quantity_scaled: Option<i128>,
    pub signal: NetworkSignal,
}

#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct CorePrice {
    pub subject: SubjectId,
    pub interval_ms: u64,
    pub source: AwsSource,
    pub unit: PricingUnit,
    pub provenance: Option<PriceProvenance>,
    pub amount_minor: Option<i128>,
}

#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Policy {
    pub id: PolicyId,
    pub kind: NetworkKind,
    pub source: AwsSource,
    pub dependency_scope: DependencyScope,
    pub unit: PricingUnit,
    pub candidate_signal: NetworkSignal,
    pub protection_signal: NetworkSignal,
    pub retention_signal: NetworkSignal,
    pub required_lookback_ms: u64,
    pub remediation: Remediation,
}

#[cfg_attr(inventory_verus, verus_verify)]
pub const RESOLVER_POLICY: Policy = Policy {
    id: PolicyId::UnreferencedResolverEndpoint,
    kind: NetworkKind::ResolverEndpoint,
    source: AwsSource::Route53Resolver,
    dependency_scope: DependencyScope::ResolverRuleAndVpcAssociations,
    unit: PricingUnit::Hours,
    candidate_signal: NetworkSignal::Candidate,
    protection_signal: NetworkSignal::Protected,
    retention_signal: NetworkSignal::Retained,
    required_lookback_ms: 0,
    remediation: Remediation::ReviewDependenciesThenRemoveEndpoint,
};

#[cfg_attr(inventory_verus, verus_verify)]
pub const HOSTED_ZONE_POLICY: Policy = Policy {
    id: PolicyId::UnusedPrivateHostedZone,
    kind: NetworkKind::PrivateHostedZone,
    source: AwsSource::Route53HostedZones,
    dependency_scope: DependencyScope::HostedZoneQueryLogsAndVpcAssociations,
    unit: PricingUnit::Hours,
    candidate_signal: NetworkSignal::Candidate,
    protection_signal: NetworkSignal::Protected,
    retention_signal: NetworkSignal::Retained,
    required_lookback_ms: HOSTED_ZONE_LOOKBACK_MS,
    remediation: Remediation::ReviewDependenciesThenRemoveHostedZone,
};

#[cfg_attr(inventory_verus, verus_verify)]
pub const POLICIES: [Policy; 2] = [RESOLVER_POLICY, HOSTED_ZONE_POLICY];

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures result == policy_spec(id),))]
pub const fn policy(id: PolicyId) -> Policy {
    match id {
        PolicyId::UnreferencedResolverEndpoint => RESOLVER_POLICY,
        PolicyId::UnusedPrivateHostedZone => HOSTED_ZONE_POLICY,
    }
}

#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Decision {
    Match,
    NoMatch,
    Unknown,
    Excluded,
}

#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum UnknownReason {
    MissingRequiredField,
    MissingObservationInterval,
    MissingDependencyScope,
    InvalidObservation,
    ConflictingPrice,
    ConflictingEvidence,
}

#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum NoMatchReason {
    DependencyObserved,
    KindMismatch,
    SourceMismatch,
}

#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ExcludedReason {
    Protection,
    Retention,
    SharedDependency,
    DisasterRecovery,
}

#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum UnpricedReason {
    MissingPrice,
    MissingProvenance,
    InvalidPrice,
    UnadmittedProvenance,
}

#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Remediation {
    ReviewDependenciesThenRemoveEndpoint,
    ReviewDependenciesThenRemoveHostedZone,
    NoneBlocked,
    NoneNoMatch,
    NoneUnknown,
}

#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct EvidenceSummary {
    pub kind: NetworkKind,
    pub subject: SubjectId,
    pub source: AwsSource,
    pub region: RegionId,
    pub observed_at_ms: u64,
    pub interval_ms: u64,
    pub lookback_ms: u64,
    pub dependency_scope: DependencyScope,
    pub quantity_scaled: i128,
    pub unit: PricingUnit,
}

#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct CoreAssessment {
    pub policy_id: PolicyId,
    pub subject: Option<SubjectId>,
    pub decision: Decision,
    pub evidence: Option<EvidenceSummary>,
    pub amount_minor: Option<i128>,
    pub provenance: Option<PriceProvenance>,
    pub unknown_reason: Option<UnknownReason>,
    pub no_match_reason: Option<NoMatchReason>,
    pub excluded_reason: Option<ExcludedReason>,
    pub unpriced_reason: Option<UnpricedReason>,
    pub remediation: Remediation,
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    result == verified_savings_admitted_spec(
        decision,
        assessment_policy,
        price_policy,
        assessment_subject,
        price_subject,
        provenance,
        amount_minor,
    ),
    result == (decision == Decision::Match
        && assessment_policy == price_policy
        && assessment_subject == Some(price_subject)
        && provenance == Some(PriceProvenance::AwsPriceList)
        && amount_minor >= 0),
))]
pub(crate) const fn verified_savings_admitted(
    decision: Decision,
    assessment_policy: PolicyId,
    price_policy: PolicyId,
    assessment_subject: Option<SubjectId>,
    price_subject: SubjectId,
    provenance: Option<PriceProvenance>,
    amount_minor: i128,
) -> bool {
    let subject_matches =
        matches!(assessment_subject, Some(SubjectId(subject)) if subject == price_subject.0);
    let policy_matches = matches!(
        (assessment_policy, price_policy),
        (
            PolicyId::UnreferencedResolverEndpoint,
            PolicyId::UnreferencedResolverEndpoint
        ) | (
            PolicyId::UnusedPrivateHostedZone,
            PolicyId::UnusedPrivateHostedZone
        )
    );
    let decision_matches = matches!(decision, Decision::Match);
    let provenance_matches = matches!(provenance, Some(PriceProvenance::AwsPriceList));
    let admitted = decision_matches
        && policy_matches
        && subject_matches
        && provenance_matches
        && amount_minor >= 0;
    #[cfg(inventory_verus)]
    proof! {
        reveal(verified_savings_admitted_spec);
        assert(
            admitted
                == verified_savings_admitted_spec(
                    decision,
                    assessment_policy,
                    price_policy,
                    assessment_subject,
                    price_subject,
                    provenance,
                    amount_minor,
                )
        );
    }
    admitted
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    result == base_spec(id, subject, decision),
))]
const fn base(id: PolicyId, subject: Option<SubjectId>, decision: Decision) -> CoreAssessment {
    CoreAssessment {
        policy_id: id,
        subject,
        decision,
        evidence: None,
        amount_minor: None,
        provenance: None,
        unknown_reason: None,
        no_match_reason: None,
        excluded_reason: None,
        unpriced_reason: None,
        remediation: Remediation::NoneUnknown,
    }
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    result == unknown_spec(id, subject, reason),
))]
pub(crate) const fn unknown(
    id: PolicyId,
    subject: Option<SubjectId>,
    reason: UnknownReason,
) -> CoreAssessment {
    let mut result = base(id, subject, Decision::Unknown);
    result.unknown_reason = Some(reason);
    result
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    result == no_match_spec(id, subject, reason),
))]
const fn no_match(
    id: PolicyId,
    subject: Option<SubjectId>,
    reason: NoMatchReason,
) -> CoreAssessment {
    let mut result = base(id, subject, Decision::NoMatch);
    result.no_match_reason = Some(reason);
    result.remediation = Remediation::NoneNoMatch;
    result
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures result == network_kind_matches_spec(left, right),))]
fn network_kind_matches(left: NetworkKind, right: NetworkKind) -> bool {
    matches!(
        (left, right),
        (NetworkKind::ResolverEndpoint, NetworkKind::ResolverEndpoint)
            | (
                NetworkKind::PrivateHostedZone,
                NetworkKind::PrivateHostedZone
            )
    )
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures result == aws_source_matches_spec(left, right),))]
fn aws_source_matches(left: AwsSource, right: AwsSource) -> bool {
    matches!(
        (left, right),
        (AwsSource::Route53Resolver, AwsSource::Route53Resolver)
            | (AwsSource::Route53HostedZones, AwsSource::Route53HostedZones)
    )
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures result == pricing_unit_matches_spec(left, right),))]
fn pricing_unit_matches(left: PricingUnit, right: PricingUnit) -> bool {
    matches!(
        (left, right),
        (PricingUnit::Hours, PricingUnit::Hours) | (PricingUnit::Other, PricingUnit::Other)
    )
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures result == dependency_scope_matches_spec(left, right),))]
fn dependency_scope_matches(left: DependencyScope, right: DependencyScope) -> bool {
    matches!(
        (left, right),
        (
            DependencyScope::ResolverRuleAndVpcAssociations,
            DependencyScope::ResolverRuleAndVpcAssociations,
        ) | (
            DependencyScope::HostedZoneQueryLogsAndVpcAssociations,
            DependencyScope::HostedZoneQueryLogsAndVpcAssociations,
        )
    )
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures result == is_unused_zone_spec(id),))]
fn is_unused_zone(id: PolicyId) -> bool {
    matches!(id, PolicyId::UnusedPrivateHostedZone)
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures result == network_signal_matches_spec(left, right),))]
fn network_signal_matches(left: NetworkSignal, right: NetworkSignal) -> bool {
    matches!(
        (left, right),
        (NetworkSignal::Candidate, NetworkSignal::Candidate)
            | (NetworkSignal::Active, NetworkSignal::Active)
            | (NetworkSignal::Protected, NetworkSignal::Protected)
            | (NetworkSignal::Retained, NetworkSignal::Retained)
            | (
                NetworkSignal::SharedDependency,
                NetworkSignal::SharedDependency
            )
            | (
                NetworkSignal::DisasterRecovery,
                NetworkSignal::DisasterRecovery
            )
            | (NetworkSignal::Unknown, NetworkSignal::Unknown)
    )
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    result == price_matches_spec(price, subject, interval, source, unit),
))]
fn price_matches(
    price: CorePrice,
    subject: SubjectId,
    interval: u64,
    source: AwsSource,
    unit: PricingUnit,
) -> bool {
    let subject_matches = price.subject.0 == subject.0;
    let interval_matches = price.interval_ms == interval;
    let source_matches = aws_source_matches(price.source, source);
    let unit_matches = pricing_unit_matches(price.unit, unit);
    let result = subject_matches && interval_matches && source_matches && unit_matches;
    #[cfg(inventory_verus)]
    proof! {
        reveal(price_matches_spec);
        reveal(aws_source_matches_spec);
        reveal(pricing_unit_matches_spec);
        assert(subject_matches == (price.subject.0 == subject.0));
        assert(interval_matches == (price.interval_ms == interval));
        assert(source_matches == aws_source_matches_spec(price.source, source));
        assert(unit_matches == pricing_unit_matches_spec(price.unit, unit));
        assert(result == price_matches_spec(price, subject, interval, source, unit));
    }
    result
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    result == evaluate_spec(id, evidence, price),
))]
pub fn evaluate(
    id: PolicyId,
    evidence: NetworkEvidence,
    price: Option<CorePrice>,
) -> CoreAssessment {
    let policy = policy(id);
    let subject = evidence.subject;
    #[cfg(inventory_verus)]
    proof! {
        reveal(policy_spec);
        assert(policy == policy_spec(id));
        assert(policy.id == policy_spec(id).id);
        assert(policy.kind == policy_spec(id).kind);
        assert(policy.source == policy_spec(id).source);
        assert(policy.dependency_scope == policy_spec(id).dependency_scope);
        assert(policy.candidate_signal == policy_spec(id).candidate_signal);
        assert(policy.protection_signal == policy_spec(id).protection_signal);
        assert(policy.retention_signal == policy_spec(id).retention_signal);
        assert(policy.required_lookback_ms == policy_spec(id).required_lookback_ms);
        assert(policy.unit == policy_spec(id).unit);
        assert(policy.remediation == policy_spec(id).remediation);
    }
    if evidence.kind.is_none()
        || evidence.subject.is_none()
        || evidence.source.is_none()
        || evidence.region.is_none()
        || evidence.observed_at_ms.is_none()
        || evidence.quantity_scaled.is_none()
    {
        return unknown(id, subject, UnknownReason::MissingRequiredField);
    }
    let (Some(interval), Some(quantity)) = (evidence.interval_ms, evidence.quantity_scaled) else {
        return unknown(id, subject, UnknownReason::MissingObservationInterval);
    };
    let lookback = evidence.lookback_ms.unwrap_or(0);
    #[cfg(inventory_verus)]
    proof! {
        assert(evidence.interval_ms == Some(interval));
        assert(evidence.lookback_ms.unwrap_or(0) == lookback);
        assert(evidence.quantity_scaled == Some(quantity));
    }
    let (Some(kind), Some(source), Some(region), Some(observed_at)) = (
        evidence.kind,
        evidence.source,
        evidence.region,
        evidence.observed_at_ms,
    ) else {
        return unknown(id, subject, UnknownReason::MissingRequiredField);
    };
    #[cfg(inventory_verus)]
    proof! {
        assert(evidence.kind == Some(kind));
        assert(evidence.source == Some(source));
        assert(evidence.region == Some(region));
        assert(evidence.observed_at_ms == Some(observed_at));
    }
    if observed_at == 0 {
        #[cfg(inventory_verus)]
        proof! {
            reveal(evaluate_spec);
            assert(unknown_spec(id, subject, UnknownReason::InvalidObservation)
                == evaluate_spec(id, evidence, price));
        }
        return unknown(id, subject, UnknownReason::InvalidObservation);
    }
    let kind_matches = network_kind_matches(kind, policy.kind);
    #[cfg(inventory_verus)]
    proof! {
        assert(kind_matches == network_kind_matches_spec(kind, policy.kind));
    }
    if !kind_matches {
        let result = no_match(id, subject, NoMatchReason::KindMismatch);
        #[cfg(inventory_verus)]
        proof! {
            if !kind_matches {
                reveal(evaluate_spec);
                reveal(valid_required_spec);
                reveal(network_kind_matches_spec);
                assert(valid_required_spec(evidence));
                assert(evidence.interval_ms.is_some());
                assert(evidence.observed_at_ms != Some(0));
                assert(kind_matches == network_kind_matches_spec(kind, policy.kind));
                assert(!network_kind_matches_spec(kind, policy_spec(id).kind));
                assert(policy.kind == policy_spec(id).kind);
                assert(kind != policy.kind);
                assert(evidence.kind == Some(kind));
                assert(result == no_match_spec(id, subject, NoMatchReason::KindMismatch));
                assert(result == evaluate_spec(id, evidence, price));
            }
        }
        return result;
    }
    let source_matches = aws_source_matches(source, policy.source);
    #[cfg(inventory_verus)]
    proof! {
        assert(source_matches == aws_source_matches_spec(source, policy.source));
    }
    if !source_matches {
        let result = no_match(id, subject, NoMatchReason::SourceMismatch);
        #[cfg(inventory_verus)]
        proof! {
            if !source_matches {
                reveal(evaluate_spec);
                reveal(valid_required_spec);
                reveal(network_kind_matches_spec);
                reveal(aws_source_matches_spec);
                assert(valid_required_spec(evidence));
                assert(evidence.interval_ms.is_some());
                assert(evidence.observed_at_ms != Some(0));
                assert(kind_matches == network_kind_matches_spec(kind, policy.kind));
                assert(network_kind_matches_spec(kind, policy_spec(id).kind));
                assert(source_matches == aws_source_matches_spec(source, policy.source));
                assert(!aws_source_matches_spec(source, policy_spec(id).source));
                assert(policy.kind == policy_spec(id).kind);
                assert(policy.source == policy_spec(id).source);
                assert(kind == policy.kind);
                assert(source != policy.source);
                assert(evidence.kind == Some(kind));
                assert(evidence.source == Some(source));
                assert(result == no_match_spec(id, subject, NoMatchReason::SourceMismatch));
                assert(result == evaluate_spec(id, evidence, price));
            }
        }
        return result;
    }
    let active = network_signal_matches(evidence.signal, NetworkSignal::Active);
    let unused_zone = is_unused_zone(id);
    #[cfg(inventory_verus)]
    proof! {
        assert(active == network_signal_matches_spec(evidence.signal, NetworkSignal::Active));
        assert(unused_zone == is_unused_zone_spec(id));
    }
    // A hosted zone with any VPC association or query log is in use, so it is not a candidate.
    let dependency_observed = active || (unused_zone && quantity > 0);
    #[cfg(inventory_verus)]
    proof! {
        assert(dependency_observed == (network_signal_matches_spec(evidence.signal, NetworkSignal::Active)
            || (is_unused_zone_spec(id) && quantity > 0)));
    }
    if dependency_observed {
        #[cfg(inventory_verus)]
        proof! {
            if kind_matches && source_matches && dependency_observed {
                reveal(evaluate_spec);
                assert(kind_matches == network_kind_matches_spec(kind, policy.kind));
                assert(source_matches == aws_source_matches_spec(source, policy.source));
                assert(dependency_observed == (network_signal_matches_spec(evidence.signal, NetworkSignal::Active)
                    || (id == PolicyId::UnusedPrivateHostedZone && quantity > 0)));
                assert(policy.kind == policy_spec(id).kind);
                assert(policy.source == policy_spec(id).source);
                assert(evidence.kind == Some(kind));
                assert(evidence.source == Some(source));
                assert(no_match_spec(id, subject, NoMatchReason::DependencyObserved)
                    == evaluate_spec(id, evidence, price));
            }
        }
        return no_match(id, subject, NoMatchReason::DependencyObserved);
    }
    #[cfg(inventory_verus)]
    proof! {
        if evidence.dependency_scope.is_none()
            && !dependency_observed
            && source_matches
            && kind_matches
        {
            reveal(evaluate_spec);
            assert(unknown_spec(id, subject, UnknownReason::MissingDependencyScope)
                == evaluate_spec(id, evidence, price));
        }
    }
    let Some(scope) = evidence.dependency_scope else {
        return unknown(id, subject, UnknownReason::MissingDependencyScope);
    };
    let unknown_signal = network_signal_matches(evidence.signal, NetworkSignal::Unknown);
    #[cfg(inventory_verus)]
    proof! {
        assert(evidence.dependency_scope == Some(scope));
        assert(kind_matches);
        assert(source_matches);
        assert(unknown_signal == network_signal_matches_spec(evidence.signal, NetworkSignal::Unknown));
        if unknown_signal {
            reveal(evaluate_spec);
            assert(unknown_spec(id, subject, UnknownReason::InvalidObservation)
                == evaluate_spec(id, evidence, price));
        }
    }
    if unknown_signal {
        return unknown(id, subject, UnknownReason::InvalidObservation);
    }
    let protected = network_signal_matches(evidence.signal, policy.protection_signal);
    let retained = network_signal_matches(evidence.signal, policy.retention_signal);
    let shared = network_signal_matches(evidence.signal, NetworkSignal::SharedDependency);
    let disaster_recovery =
        network_signal_matches(evidence.signal, NetworkSignal::DisasterRecovery);
    let candidate = network_signal_matches(evidence.signal, policy.candidate_signal);
    #[cfg(inventory_verus)]
    proof! {
        assert(protected == network_signal_matches_spec(evidence.signal, policy.protection_signal));
        assert(retained == network_signal_matches_spec(evidence.signal, policy.retention_signal));
    }
    if protected || retained || shared || disaster_recovery {
        #[cfg(inventory_verus)]
        proof! {
            reveal(evaluate_spec);
            assert(protected == network_signal_matches_spec(evidence.signal, policy.protection_signal));
            assert(retained == network_signal_matches_spec(evidence.signal, policy.retention_signal));
            assert(shared == network_signal_matches_spec(evidence.signal, NetworkSignal::SharedDependency));
            assert(disaster_recovery == network_signal_matches_spec(evidence.signal, NetworkSignal::DisasterRecovery));
            assert(!dependency_observed);
            assert(network_signal_matches_spec(evidence.signal, NetworkSignal::Unknown) == unknown_signal);
            assert(evaluate_spec(id, evidence, price).decision == Decision::Excluded);
        }
        let mut result = base(id, subject, Decision::Excluded);
        result.excluded_reason = Some(if protected {
            ExcludedReason::Protection
        } else if retained {
            ExcludedReason::Retention
        } else if shared {
            ExcludedReason::SharedDependency
        } else {
            ExcludedReason::DisasterRecovery
        });
        result.remediation = Remediation::NoneBlocked;
        return result;
    }
    #[cfg(inventory_verus)]
    proof! {
        assert(candidate == network_signal_matches_spec(evidence.signal, policy.candidate_signal));
    }
    if !candidate {
        #[cfg(inventory_verus)]
        proof! {
            reveal(evaluate_spec);
            assert(candidate == network_signal_matches_spec(evidence.signal, policy.candidate_signal));
            assert(protected == network_signal_matches_spec(evidence.signal, policy.protection_signal));
            assert(retained == network_signal_matches_spec(evidence.signal, policy.retention_signal));
            assert(!network_signal_matches_spec(evidence.signal, NetworkSignal::SharedDependency));
            assert(!network_signal_matches_spec(evidence.signal, NetworkSignal::DisasterRecovery));
            assert(unknown_spec(id, subject, UnknownReason::InvalidObservation)
                == evaluate_spec(id, evidence, price));
        }
        return unknown(id, subject, UnknownReason::InvalidObservation);
    }
    let scope_matches = dependency_scope_matches(scope, policy.dependency_scope);
    #[cfg(inventory_verus)]
    proof! {
        assert(scope_matches == dependency_scope_matches_spec(scope, policy.dependency_scope));
    }
    if !scope_matches || quantity < 0 {
        #[cfg(inventory_verus)]
        proof! {
            reveal(evaluate_spec);
            assert(unknown_spec(id, subject, UnknownReason::InvalidObservation)
                == evaluate_spec(id, evidence, price));
        }
        return unknown(id, subject, UnknownReason::InvalidObservation);
    }
    if evidence.lookback_ms.is_none() && policy.required_lookback_ms > 0 {
        #[cfg(inventory_verus)]
        proof! {
            reveal(evaluate_spec);
            assert(unknown_spec(id, subject, UnknownReason::MissingObservationInterval)
                == evaluate_spec(id, evidence, price));
        }
        return unknown(id, subject, UnknownReason::MissingObservationInterval);
    }
    if !evidence_window_sufficient(interval, evidence.lookback_ms, policy.required_lookback_ms) {
        #[cfg(inventory_verus)]
        proof! {
            reveal(evaluate_spec);
            assert(unknown_spec(id, subject, UnknownReason::InvalidObservation)
                == evaluate_spec(id, evidence, price));
        }
        return unknown(id, subject, UnknownReason::InvalidObservation);
    }
    let summary = EvidenceSummary {
        kind,
        subject: match subject {
            Some(value) => value,
            None => return unknown(id, subject, UnknownReason::MissingRequiredField),
        },
        source,
        region,
        observed_at_ms: observed_at,
        interval_ms: interval,
        lookback_ms: lookback,
        dependency_scope: scope,
        quantity_scaled: quantity,
        unit: policy.unit,
    };
    let mut result = base(id, subject, Decision::Match);
    result.evidence = Some(summary);
    result.remediation = policy.remediation;
    let Some(price) = price else {
        result.unpriced_reason = Some(UnpricedReason::MissingPrice);
        return result;
    };
    let price_matches = price_matches(price, summary.subject, interval, source, policy.unit);
    #[cfg(inventory_verus)]
    proof! {
        assert(price_matches == price_matches_spec(
            price,
            summary.subject,
            interval,
            source,
            policy.unit,
        ));
    }
    if !price_matches {
        result.decision = Decision::Unknown;
        result.unknown_reason = Some(UnknownReason::ConflictingPrice);
        result.evidence = None;
        result.remediation = Remediation::NoneUnknown;
        #[cfg(inventory_verus)]
        proof! {
            if !price_matches {
                assert(price_matches == price_matches_spec(
                    price,
                    summary.subject,
                    interval,
                    source,
                    policy.unit,
                ));
                reveal(price_matches_spec);
                reveal(evaluate_spec);
                reveal(match_spec);
                reveal(match_base_spec);
                reveal(summary_spec);
                reveal(conflicting_price_spec);
                assert(result == conflicting_price_spec(match_base_spec(id, evidence)));
                assert(result == evaluate_spec(id, evidence, Some(price)));
            }
        }
        return result;
    }
    let Some(provenance) = price.provenance else {
        result.unpriced_reason = Some(UnpricedReason::MissingProvenance);
        #[cfg(inventory_verus)]
        proof! {
            if price.provenance.is_none() {
                assert(price_matches);
                assert(price_matches_spec(
                    price,
                    summary.subject,
                    interval,
                    source,
                    policy.unit,
                ));
                reveal(evaluate_spec);
                reveal(match_spec);
                reveal(match_base_spec);
                reveal(summary_spec);
                reveal(unpriced_spec);
                assert(result == unpriced_spec(
                    match_base_spec(id, evidence),
                    UnpricedReason::MissingProvenance,
                ));
                assert(result == match_spec(id, evidence, Some(price)));
                assert(result == evaluate_spec(id, evidence, Some(price)));
            }
        }
        return result;
    };
    let Some(amount) = price.amount_minor else {
        result.unpriced_reason = Some(UnpricedReason::InvalidPrice);
        #[cfg(inventory_verus)]
        proof! {
            if price.amount_minor.is_none() {
                assert(price.provenance.is_some());
                assert(price_matches);
                assert(price_matches_spec(
                    price,
                    summary.subject,
                    interval,
                    source,
                    policy.unit,
                ));
                reveal(evaluate_spec);
                reveal(match_spec);
                reveal(match_base_spec);
                reveal(summary_spec);
                reveal(unpriced_spec);
                assert(result == unpriced_spec(
                    match_base_spec(id, evidence),
                    UnpricedReason::InvalidPrice,
                ));
                assert(result == match_spec(id, evidence, Some(price)));
                assert(result == evaluate_spec(id, evidence, Some(price)));
            }
        }
        return result;
    };
    if amount < 0 {
        result.unpriced_reason = Some(UnpricedReason::InvalidPrice);
        return result;
    }
    if !verified_savings_admitted(
        result.decision,
        id,
        id,
        subject,
        summary.subject,
        Some(provenance),
        amount,
    ) {
        result.unpriced_reason = Some(UnpricedReason::UnadmittedProvenance);
        return result;
    }
    result.amount_minor = Some(amount);
    result.provenance = Some(provenance);
    result.unpriced_reason = None;
    result
}

#[cfg(inventory_verus)]
verus! {
    pub closed spec fn required_observation_window_spec(
        interval: u64,
        lookback: Option<u64>,
        required_lookback: u64,
    ) -> bool {
        interval > 0
            && interval >= required_lookback
            && (required_lookback == 0
                || (lookback.is_some() && lookback.unwrap() >= required_lookback))
    }

    pub closed spec fn verified_savings_admitted_spec(
        decision: Decision,
        assessment_policy: PolicyId,
        price_policy: PolicyId,
        assessment_subject: Option<SubjectId>,
        price_subject: SubjectId,
        provenance: Option<PriceProvenance>,
        amount_minor: i128,
    ) -> bool {
        decision == Decision::Match
            && assessment_policy == price_policy
            && assessment_subject == Some(price_subject)
            && provenance == Some(PriceProvenance::AwsPriceList)
            && amount_minor >= 0
    }

    pub open spec fn policy_spec(id: PolicyId) -> Policy {
        match id {
            PolicyId::UnreferencedResolverEndpoint => RESOLVER_POLICY,
            PolicyId::UnusedPrivateHostedZone => HOSTED_ZONE_POLICY,
        }
    }

    pub open spec fn base_spec(
        id: PolicyId,
        subject: Option<SubjectId>,
        decision: Decision,
    ) -> CoreAssessment {
        CoreAssessment {
            policy_id: id,
            subject,
            decision,
            evidence: None,
            amount_minor: None,
            provenance: None,
            unknown_reason: None,
            no_match_reason: None,
            excluded_reason: None,
            unpriced_reason: None,
            remediation: Remediation::NoneUnknown,
        }
    }

    pub open spec fn unknown_spec(
        id: PolicyId,
        subject: Option<SubjectId>,
        reason: UnknownReason,
    ) -> CoreAssessment {
        CoreAssessment {
            policy_id: id,
            subject,
            decision: Decision::Unknown,
            evidence: None,
            amount_minor: None,
            provenance: None,
            unknown_reason: Some(reason),
            no_match_reason: None,
            excluded_reason: None,
            unpriced_reason: None,
            remediation: Remediation::NoneUnknown,
        }
    }

    pub open spec fn no_match_spec(
        id: PolicyId,
        subject: Option<SubjectId>,
        reason: NoMatchReason,
    ) -> CoreAssessment {
        CoreAssessment {
            policy_id: id,
            subject,
            decision: Decision::NoMatch,
            evidence: None,
            amount_minor: None,
            provenance: None,
            unknown_reason: None,
            no_match_reason: Some(reason),
            excluded_reason: None,
            unpriced_reason: None,
            remediation: Remediation::NoneNoMatch,
        }
    }

    pub open spec fn valid_required_spec(evidence: NetworkEvidence) -> bool {
        evidence.kind.is_some()
            && evidence.subject.is_some()
            && evidence.source.is_some()
            && evidence.region.is_some()
            && evidence.observed_at_ms.is_some()
            && evidence.quantity_scaled.is_some()
    }

    pub open spec fn summary_spec(id: PolicyId, evidence: NetworkEvidence) -> EvidenceSummary {
        EvidenceSummary {
            kind: evidence.kind.unwrap(),
            subject: evidence.subject.unwrap(),
            source: evidence.source.unwrap(),
            region: evidence.region.unwrap(),
            observed_at_ms: evidence.observed_at_ms.unwrap(),
            interval_ms: evidence.interval_ms.unwrap(),
            lookback_ms: evidence.lookback_ms.unwrap_or(0),
            dependency_scope: evidence.dependency_scope.unwrap(),
            quantity_scaled: evidence.quantity_scaled.unwrap(),
            unit: policy_spec(id).unit,
        }
    }

    pub open spec fn match_base_spec(id: PolicyId, evidence: NetworkEvidence) -> CoreAssessment {
        CoreAssessment {
            policy_id: id,
            subject: evidence.subject,
            decision: Decision::Match,
            evidence: Some(summary_spec(id, evidence)),
            amount_minor: None,
            provenance: None,
            unknown_reason: None,
            no_match_reason: None,
            excluded_reason: None,
            unpriced_reason: None,
            remediation: policy_spec(id).remediation,
        }
    }

    pub open spec fn unpriced_spec(
        base: CoreAssessment,
        reason: UnpricedReason,
    ) -> CoreAssessment {
        CoreAssessment {
            policy_id: base.policy_id,
            subject: base.subject,
            decision: base.decision,
            evidence: base.evidence,
            amount_minor: None,
            provenance: None,
            unknown_reason: None,
            no_match_reason: None,
            excluded_reason: None,
            unpriced_reason: Some(reason),
            remediation: base.remediation,
        }
    }

    pub open spec fn conflicting_price_spec(base: CoreAssessment) -> CoreAssessment {
        CoreAssessment {
            policy_id: base.policy_id,
            subject: base.subject,
            decision: Decision::Unknown,
            evidence: None,
            amount_minor: None,
            provenance: None,
            unknown_reason: Some(UnknownReason::ConflictingPrice),
            no_match_reason: None,
            excluded_reason: None,
            unpriced_reason: None,
            remediation: Remediation::NoneUnknown,
        }
    }

    pub open spec fn priced_spec(base: CoreAssessment, price: CorePrice) -> CoreAssessment {
        CoreAssessment {
            policy_id: base.policy_id,
            subject: base.subject,
            decision: base.decision,
            evidence: base.evidence,
            amount_minor: price.amount_minor,
            provenance: price.provenance,
            unknown_reason: None,
            no_match_reason: None,
            excluded_reason: None,
            unpriced_reason: None,
            remediation: base.remediation,
        }
    }

    pub open spec fn match_spec(
        id: PolicyId,
        evidence: NetworkEvidence,
        price: Option<CorePrice>,
    ) -> CoreAssessment {
        let base = match_base_spec(id, evidence);
        let summary = summary_spec(id, evidence);
        match price {
            None => unpriced_spec(base, UnpricedReason::MissingPrice),
            Some(price) => {
                if !price_matches_spec(
                    price,
                    summary.subject,
                    summary.interval_ms,
                    summary.source,
                    policy_spec(id).unit,
                )
                {
                    conflicting_price_spec(base)
                } else if price.provenance.is_none() {
                    unpriced_spec(base, UnpricedReason::MissingProvenance)
                } else if price.amount_minor.is_none() || price.amount_minor.unwrap() < 0 {
                    unpriced_spec(base, UnpricedReason::InvalidPrice)
                } else if price.provenance != Some(PriceProvenance::AwsPriceList) {
                    unpriced_spec(base, UnpricedReason::UnadmittedProvenance)
                } else {
                    priced_spec(base, price)
                }
            }
        }
    }

    pub open spec fn network_kind_matches_spec(left: NetworkKind, right: NetworkKind) -> bool {
        match (left, right) {
            (NetworkKind::ResolverEndpoint, NetworkKind::ResolverEndpoint)
            | (NetworkKind::PrivateHostedZone, NetworkKind::PrivateHostedZone) => true,
            _ => false,
        }
    }

    pub open spec fn aws_source_matches_spec(left: AwsSource, right: AwsSource) -> bool {
        match (left, right) {
            (AwsSource::Route53Resolver, AwsSource::Route53Resolver)
            | (AwsSource::Route53HostedZones, AwsSource::Route53HostedZones) => true,
            _ => false,
        }
    }

    pub open spec fn pricing_unit_matches_spec(left: PricingUnit, right: PricingUnit) -> bool {
        match (left, right) {
            (PricingUnit::Hours, PricingUnit::Hours) | (PricingUnit::Other, PricingUnit::Other) => true,
            _ => false,
        }
    }

    pub open spec fn dependency_scope_matches_spec(
        left: DependencyScope,
        right: DependencyScope,
    ) -> bool {
        match (left, right) {
            (
                DependencyScope::ResolverRuleAndVpcAssociations,
                DependencyScope::ResolverRuleAndVpcAssociations,
            )
            | (
                DependencyScope::HostedZoneQueryLogsAndVpcAssociations,
                DependencyScope::HostedZoneQueryLogsAndVpcAssociations,
            ) => true,
            _ => false,
        }
    }

    pub open spec fn is_unused_zone_spec(id: PolicyId) -> bool {
        id == PolicyId::UnusedPrivateHostedZone
    }

    pub open spec fn network_signal_matches_spec(left: NetworkSignal, right: NetworkSignal) -> bool {
        match (left, right) {
            (NetworkSignal::Candidate, NetworkSignal::Candidate)
            | (NetworkSignal::Active, NetworkSignal::Active)
            | (NetworkSignal::Protected, NetworkSignal::Protected)
            | (NetworkSignal::Retained, NetworkSignal::Retained)
            | (NetworkSignal::SharedDependency, NetworkSignal::SharedDependency)
            | (NetworkSignal::DisasterRecovery, NetworkSignal::DisasterRecovery)
            | (NetworkSignal::Unknown, NetworkSignal::Unknown) => true,
            _ => false,
        }
    }

    pub open spec fn price_matches_spec(
        price: CorePrice,
        subject: SubjectId,
        interval: u64,
        source: AwsSource,
        unit: PricingUnit,
    ) -> bool {
        price.subject.0 == subject.0
            && price.interval_ms == interval
            && aws_source_matches_spec(price.source, source)
            && pricing_unit_matches_spec(price.unit, unit)
    }

    pub open spec fn evaluate_spec(
        id: PolicyId,
        evidence: NetworkEvidence,
        price: Option<CorePrice>,
    ) -> CoreAssessment {
        let policy = policy_spec(id);
        let subject = evidence.subject;
        if evidence.kind.is_none()
            || evidence.subject.is_none()
            || evidence.source.is_none()
            || evidence.region.is_none()
            || evidence.observed_at_ms.is_none()
            || evidence.quantity_scaled.is_none()
        {
            unknown_spec(id, subject, UnknownReason::MissingRequiredField)
        } else if evidence.interval_ms.is_none() {
            unknown_spec(id, subject, UnknownReason::MissingObservationInterval)
        } else if evidence.observed_at_ms == Some(0) {
            unknown_spec(id, subject, UnknownReason::InvalidObservation)
        } else {
            let kind = evidence.kind.unwrap();
            let source = evidence.source.unwrap();
            let interval = evidence.interval_ms.unwrap();
            let lookback = evidence.lookback_ms.unwrap_or(0);
            let quantity = evidence.quantity_scaled.unwrap();
            if !network_kind_matches_spec(kind, policy.kind) {
                no_match_spec(id, subject, NoMatchReason::KindMismatch)
            } else if !aws_source_matches_spec(source, policy.source) {
                no_match_spec(id, subject, NoMatchReason::SourceMismatch)
            } else if network_signal_matches_spec(evidence.signal, NetworkSignal::Active)
                || (id == PolicyId::UnusedPrivateHostedZone && quantity > 0)
            {
                no_match_spec(id, subject, NoMatchReason::DependencyObserved)
            } else if evidence.dependency_scope.is_none() {
                unknown_spec(id, subject, UnknownReason::MissingDependencyScope)
            } else if network_signal_matches_spec(evidence.signal, NetworkSignal::Unknown) {
                unknown_spec(id, subject, UnknownReason::InvalidObservation)
            } else if network_signal_matches_spec(evidence.signal, policy.protection_signal)
                || network_signal_matches_spec(evidence.signal, policy.retention_signal)
                || network_signal_matches_spec(evidence.signal, NetworkSignal::SharedDependency)
                || network_signal_matches_spec(evidence.signal, NetworkSignal::DisasterRecovery)
            {
                CoreAssessment {
                    policy_id: id,
                    subject,
                    decision: Decision::Excluded,
                    evidence: None,
                    amount_minor: None,
                    provenance: None,
                    unknown_reason: None,
                    no_match_reason: None,
                    excluded_reason: Some(if network_signal_matches_spec(
                        evidence.signal,
                        policy.protection_signal,
                    ) {
                        ExcludedReason::Protection
                    } else if network_signal_matches_spec(evidence.signal, policy.retention_signal) {
                        ExcludedReason::Retention
                    } else if network_signal_matches_spec(evidence.signal, NetworkSignal::SharedDependency) {
                        ExcludedReason::SharedDependency
                    } else {
                        ExcludedReason::DisasterRecovery
                    }),
                    unpriced_reason: None,
                    remediation: Remediation::NoneBlocked,
                }
            } else if !network_signal_matches_spec(evidence.signal, policy.candidate_signal) {
                unknown_spec(id, subject, UnknownReason::InvalidObservation)
            } else if !dependency_scope_matches_spec(
                evidence.dependency_scope.unwrap(),
                policy.dependency_scope,
            ) || quantity < 0 {
                unknown_spec(id, subject, UnknownReason::InvalidObservation)
            } else if policy.required_lookback_ms > 0 && evidence.lookback_ms.is_none() {
                unknown_spec(id, subject, UnknownReason::MissingObservationInterval)
            } else if interval == 0
                || interval < policy.required_lookback_ms
                || (policy.required_lookback_ms > 0 && lookback < policy.required_lookback_ms)
            {
                unknown_spec(id, subject, UnknownReason::InvalidObservation)
            } else {
                match_spec(id, evidence, price)
            }
        }
    }

    pub fn witness_evidence(id: PolicyId) -> (result: NetworkEvidence)
        ensures result.kind == Some(policy_spec(id).kind),
                result.subject == Some(SubjectId(7)),
                result.source == Some(policy_spec(id).source),
                result.region == Some(RegionId(3)),
                result.observed_at_ms == Some(1_800_000_000),
        result.interval_ms == Some(if id == PolicyId::UnreferencedResolverEndpoint { 1 } else { HOSTED_ZONE_LOOKBACK_MS }),
        result.lookback_ms == if id == PolicyId::UnreferencedResolverEndpoint {
            None
        } else {
            Some(HOSTED_ZONE_LOOKBACK_MS)
        },
        result.dependency_scope == Some(policy_spec(id).dependency_scope),
        result.quantity_scaled == Some(0),
                result.signal == NetworkSignal::Candidate
    {
        let policy = policy(id);
        let result = NetworkEvidence {
            kind: Some(policy.kind),
            subject: Some(SubjectId(7)),
            source: Some(policy.source),
            region: Some(RegionId(3)),
            observed_at_ms: Some(1_800_000_000),
            interval_ms: Some(match id {
                PolicyId::UnreferencedResolverEndpoint => 1,
                PolicyId::UnusedPrivateHostedZone => HOSTED_ZONE_LOOKBACK_MS,
            }),
            lookback_ms: match id {
                PolicyId::UnreferencedResolverEndpoint => None,
                PolicyId::UnusedPrivateHostedZone => Some(HOSTED_ZONE_LOOKBACK_MS),
            },
            dependency_scope: Some(policy.dependency_scope),
            quantity_scaled: Some(0),
            signal: NetworkSignal::Candidate,
        };
        assert(result.kind == Some(policy_spec(id).kind));
        assert(result.subject == Some(SubjectId(7)));
        assert(result.source == Some(policy_spec(id).source));
        assert(result.region == Some(RegionId(3)));
        assert(result.observed_at_ms == Some(1_800_000_000));
        assert(result.interval_ms == Some(if id == PolicyId::UnreferencedResolverEndpoint { 1 } else { HOSTED_ZONE_LOOKBACK_MS }));
        assert(result.lookback_ms == if id == PolicyId::UnreferencedResolverEndpoint {
            None
        } else {
            Some(HOSTED_ZONE_LOOKBACK_MS)
        });
        assert(result.dependency_scope == Some(policy_spec(id).dependency_scope));
        assert(result.quantity_scaled == Some(0));
        assert(result.signal == NetworkSignal::Candidate);
        result
    }

    pub fn witness_price(id: PolicyId) -> (result: CorePrice)
        ensures result == (CorePrice {
            subject: SubjectId(7),
            interval_ms:             if id == PolicyId::UnreferencedResolverEndpoint { 1 } else { HOSTED_ZONE_LOOKBACK_MS },
            source: policy_spec(id).source,
            unit: PricingUnit::Hours,
            provenance: Some(PriceProvenance::AwsPriceList),
            amount_minor: Some(42),
        })
    {
        let result = CorePrice {
            subject: SubjectId(7),
            interval_ms: match id {
                PolicyId::UnreferencedResolverEndpoint => 1,
                PolicyId::UnusedPrivateHostedZone => HOSTED_ZONE_LOOKBACK_MS,
            },
            source: policy(id).source,
            unit: PricingUnit::Hours,
            provenance: Some(PriceProvenance::AwsPriceList),
            amount_minor: Some(42),
        };
        assert(result.subject == SubjectId(7));
        assert(result.interval_ms == if id == PolicyId::UnreferencedResolverEndpoint { 1 } else { HOSTED_ZONE_LOOKBACK_MS });
        assert(result.source == policy_spec(id).source);
        assert(result.unit == PricingUnit::Hours);
        assert(result.provenance == Some(PriceProvenance::AwsPriceList));
        assert(result.amount_minor == Some(42));
        result
    }

    pub fn resolver_priced_witness() -> (result: CoreAssessment)
        ensures
            result.policy_id == PolicyId::UnreferencedResolverEndpoint,
            result.subject == Some(SubjectId(7)),
            result.decision == Decision::Match,
            result.evidence.is_some(),
            result.amount_minor == Some(42),
            result.provenance == Some(PriceProvenance::AwsPriceList),
    {
        let evidence = witness_evidence(PolicyId::UnreferencedResolverEndpoint);
        let price = Some(witness_price(PolicyId::UnreferencedResolverEndpoint));
        let result = evaluate(
            PolicyId::UnreferencedResolverEndpoint,
            evidence,
            price,
        );
        assert(result.policy_id == PolicyId::UnreferencedResolverEndpoint);
        assert(result.subject == Some(SubjectId(7)));
        assert(result.decision == Decision::Match);
        assert(result.evidence.is_some());
        assert(result.amount_minor == Some(42));
        assert(result.provenance == Some(PriceProvenance::AwsPriceList));
        result
    }

    /// Every amount the production evaluation can publish is backed by AWS price-list provenance.
    pub proof fn published_implies_aws_provenance(
        id: PolicyId,
        evidence: NetworkEvidence,
        price: CorePrice,
    )
        requires
            evaluate_spec(id, evidence, Some(price)).amount_minor.is_some(),
        ensures
            price.provenance == Some(PriceProvenance::AwsPriceList),
    {
        reveal(evaluate_spec);
        reveal(match_spec);
        reveal(match_base_spec);
        reveal(summary_spec);
        reveal(unpriced_spec);
        reveal(conflicting_price_spec);
    }

    pub fn unadmitted_provenance_witness() -> (result: CoreAssessment)
        ensures
            result.policy_id == PolicyId::UnreferencedResolverEndpoint,
            result.subject == Some(SubjectId(7)),
            result.decision == Decision::Match,
            result.evidence.is_some(),
            result.amount_minor.is_none(),
            result.provenance.is_none(),
            result.unpriced_reason == Some(UnpricedReason::UnadmittedProvenance),
    {
        let evidence = witness_evidence(PolicyId::UnreferencedResolverEndpoint);
        let mut price = witness_price(PolicyId::UnreferencedResolverEndpoint);
        price.provenance = Some(PriceProvenance::CostAndUsageReport);
        let result = evaluate(
            PolicyId::UnreferencedResolverEndpoint,
            evidence,
            Some(price),
        );
        assert(result.policy_id == PolicyId::UnreferencedResolverEndpoint);
        assert(result.subject == Some(SubjectId(7)));
        assert(result.decision == Decision::Match);
        assert(result.evidence.is_some());
        assert(result.amount_minor.is_none());
        assert(result.provenance.is_none());
        assert(result.unpriced_reason == Some(UnpricedReason::UnadmittedProvenance));
        result
    }

    pub fn hosted_zone_unpriced_witness() -> (result: CoreAssessment)
        ensures
            result.policy_id == PolicyId::UnusedPrivateHostedZone,
            result.subject == Some(SubjectId(7)),
            result.decision == Decision::Match,
            result.evidence.is_some(),
            result.amount_minor.is_none(),
            result.provenance.is_none(),
            result.unpriced_reason == Some(UnpricedReason::MissingPrice),
            !verified_savings_admitted_spec(
                result.decision,
                result.policy_id,
                PolicyId::UnusedPrivateHostedZone,
                result.subject,
                SubjectId(7),
                result.provenance,
                result.amount_minor.unwrap_or(0),
            ),
    {
        let result = evaluate(
            PolicyId::UnusedPrivateHostedZone,
            witness_evidence(PolicyId::UnusedPrivateHostedZone),
            None,
        );
        assert(result.policy_id == PolicyId::UnusedPrivateHostedZone);
        assert(result.subject == Some(SubjectId(7)));
        assert(result.decision == Decision::Match);
        assert(result.evidence.is_some());
        assert(result.amount_minor.is_none());
        assert(result.provenance.is_none());
        assert(result.unpriced_reason == Some(UnpricedReason::MissingPrice));
        result
    }

    pub fn missing_required_witness() -> (result: CoreAssessment)
        ensures
            result.policy_id == PolicyId::UnreferencedResolverEndpoint,
            result.subject == Some(SubjectId(7)),
            result.decision == Decision::Unknown,
            result.unknown_reason == Some(UnknownReason::MissingRequiredField),
            result.evidence.is_none(),
            result.amount_minor.is_none(),
    {
        let mut evidence = witness_evidence(PolicyId::UnreferencedResolverEndpoint);
        evidence.kind = None;
        let result = evaluate(
            PolicyId::UnreferencedResolverEndpoint,
            evidence,
            Some(witness_price(PolicyId::UnreferencedResolverEndpoint)),
        );
        assert(result.policy_id == PolicyId::UnreferencedResolverEndpoint);
        assert(result.subject == Some(SubjectId(7)));
        assert(result.decision == Decision::Unknown);
        assert(result.unknown_reason == Some(UnknownReason::MissingRequiredField));
        assert(result.evidence.is_none());
        assert(result.amount_minor.is_none());
        result
    }

    pub fn missing_interval_witness() -> (result: CoreAssessment)
        ensures
            result.policy_id == PolicyId::UnreferencedResolverEndpoint,
            result.subject == Some(SubjectId(7)),
            result.decision == Decision::Unknown,
            result.unknown_reason == Some(UnknownReason::MissingObservationInterval),
            result.evidence.is_none(),
            result.amount_minor.is_none(),
    {
        let mut evidence = witness_evidence(PolicyId::UnreferencedResolverEndpoint);
        evidence.interval_ms = None;
        let result = evaluate(
            PolicyId::UnreferencedResolverEndpoint,
            evidence,
            Some(witness_price(PolicyId::UnreferencedResolverEndpoint)),
        );
        assert(result.policy_id == PolicyId::UnreferencedResolverEndpoint);
        assert(result.subject == Some(SubjectId(7)));
        assert(result.decision == Decision::Unknown);
        assert(result.unknown_reason == Some(UnknownReason::MissingObservationInterval));
        assert(result.evidence.is_none());
        assert(result.amount_minor.is_none());
        result
    }

    pub fn zero_observation_time_witness(id: PolicyId) -> (result: CoreAssessment)
        ensures
            result.policy_id == id,
            result.subject == Some(SubjectId(7)),
            result.decision == Decision::Unknown,
            result.unknown_reason == Some(UnknownReason::InvalidObservation),
            result.evidence.is_none(),
            result.amount_minor.is_none(),
            !verified_savings_admitted_spec(
                result.decision,
                result.policy_id,
                id,
                result.subject,
                SubjectId(7),
                Some(PriceProvenance::AwsPriceList),
                42,
            ),
    {
        let mut evidence = witness_evidence(id);
        evidence.observed_at_ms = Some(0);
        let result = evaluate(id, evidence, Some(witness_price(id)));
        assert(result.policy_id == id);
        assert(result.subject == Some(SubjectId(7)));
        assert(result.decision == Decision::Unknown);
        assert(result.unknown_reason == Some(UnknownReason::InvalidObservation));
        assert(result.evidence.is_none());
        assert(result.amount_minor.is_none());
        result
    }

    pub fn missing_scope_witness() -> (result: CoreAssessment)
        ensures
            result.policy_id == PolicyId::UnusedPrivateHostedZone,
            result.subject == Some(SubjectId(7)),
            result.decision == Decision::Unknown,
            result.unknown_reason == Some(UnknownReason::MissingDependencyScope),
            result.evidence.is_none(),
            result.amount_minor.is_none(),
    {
        let mut evidence = witness_evidence(PolicyId::UnusedPrivateHostedZone);
        evidence.dependency_scope = None;
        evidence.signal = NetworkSignal::Candidate;
        let result = evaluate(PolicyId::UnusedPrivateHostedZone, evidence, None);
        assert(result.policy_id == PolicyId::UnusedPrivateHostedZone);
        assert(result.subject == Some(SubjectId(7)));
        assert(result.decision == Decision::Unknown);
        assert(result.unknown_reason == Some(UnknownReason::MissingDependencyScope));
        assert(result.evidence.is_none());
        assert(result.amount_minor.is_none());
        result
    }

    pub fn resolver_missing_scope_active_witness() -> (result: CoreAssessment)
        ensures
            result.policy_id == PolicyId::UnreferencedResolverEndpoint,
            result.subject == Some(SubjectId(7)),
            result.decision == Decision::NoMatch,
            result.no_match_reason == Some(NoMatchReason::DependencyObserved),
            result.evidence.is_none(),
            result.amount_minor.is_none(),
    {
        let mut evidence = witness_evidence(PolicyId::UnreferencedResolverEndpoint);
        evidence.dependency_scope = None;
        evidence.signal = NetworkSignal::Active;
        let result = evaluate(
            PolicyId::UnreferencedResolverEndpoint,
            evidence,
            Some(witness_price(PolicyId::UnreferencedResolverEndpoint)),
        );
        assert(result.policy_id == PolicyId::UnreferencedResolverEndpoint);
        assert(result.subject == Some(SubjectId(7)));
        assert(result.decision == Decision::NoMatch);
        assert(result.no_match_reason == Some(NoMatchReason::DependencyObserved));
        assert(result.evidence.is_none());
        assert(result.amount_minor.is_none());
        result
    }

    pub fn active_counterexample_witness() -> (result: CoreAssessment)
        ensures
            result.policy_id == PolicyId::UnreferencedResolverEndpoint,
            result.subject == Some(SubjectId(7)),
            result.decision == Decision::NoMatch,
            result.no_match_reason == Some(NoMatchReason::DependencyObserved),
            result.evidence.is_none(),
            result.amount_minor.is_none(),
    {
        let mut evidence = witness_evidence(PolicyId::UnreferencedResolverEndpoint);
        evidence.signal = NetworkSignal::Active;
        let result = evaluate(
            PolicyId::UnreferencedResolverEndpoint,
            evidence,
            Some(witness_price(PolicyId::UnreferencedResolverEndpoint)),
        );
        assert(result.policy_id == PolicyId::UnreferencedResolverEndpoint);
        assert(result.subject == Some(SubjectId(7)));
        assert(result.decision == Decision::NoMatch);
        assert(result.no_match_reason == Some(NoMatchReason::DependencyObserved));
        assert(result.evidence.is_none());
        assert(result.amount_minor.is_none());
        result
    }

    pub fn hosted_zone_missing_scope_active_witness() -> (result: CoreAssessment)
        ensures
            result.policy_id == PolicyId::UnusedPrivateHostedZone,
            result.subject == Some(SubjectId(7)),
            result.decision == Decision::NoMatch,
            result.no_match_reason == Some(NoMatchReason::DependencyObserved),
            result.evidence.is_none(),
            result.amount_minor.is_none(),
    {
        let mut evidence = witness_evidence(PolicyId::UnusedPrivateHostedZone);
        evidence.dependency_scope = None;
        evidence.signal = NetworkSignal::Active;
        let result = evaluate(PolicyId::UnusedPrivateHostedZone, evidence, None);
        assert(result.policy_id == PolicyId::UnusedPrivateHostedZone);
        assert(result.subject == Some(SubjectId(7)));
        assert(result.decision == Decision::NoMatch);
        assert(result.no_match_reason == Some(NoMatchReason::DependencyObserved));
        assert(result.evidence.is_none());
        assert(result.amount_minor.is_none());
        result
    }

    pub fn hosted_zone_active_counterexample_witness() -> (result: CoreAssessment)
        ensures
            result.policy_id == PolicyId::UnusedPrivateHostedZone,
            result.subject == Some(SubjectId(7)),
            result.decision == Decision::NoMatch,
            result.no_match_reason == Some(NoMatchReason::DependencyObserved),
            result.evidence.is_none(),
            result.amount_minor.is_none(),
    {
        let mut evidence = witness_evidence(PolicyId::UnusedPrivateHostedZone);
        evidence.signal = NetworkSignal::Active;
        let result = evaluate(PolicyId::UnusedPrivateHostedZone, evidence, None);
        assert(result.policy_id == PolicyId::UnusedPrivateHostedZone);
        assert(result.subject == Some(SubjectId(7)));
        assert(result.decision == Decision::NoMatch);
        assert(result.no_match_reason == Some(NoMatchReason::DependencyObserved));
        assert(result.evidence.is_none());
        assert(result.amount_minor.is_none());
        result
    }

    pub fn protected_witness() -> (result: CoreAssessment)
        ensures
            result.policy_id == PolicyId::UnusedPrivateHostedZone,
            result.subject == Some(SubjectId(7)),
            result.decision == Decision::Excluded,
            result.excluded_reason == Some(ExcludedReason::Protection),
            result.remediation == Remediation::NoneBlocked,
            result.amount_minor.is_none(),
    {
        let mut evidence = witness_evidence(PolicyId::UnusedPrivateHostedZone);
        evidence.signal = NetworkSignal::Protected;
        evaluate(PolicyId::UnusedPrivateHostedZone, evidence, None)
    }
}
