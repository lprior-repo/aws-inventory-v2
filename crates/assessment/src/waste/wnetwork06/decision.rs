// Dependency-free executable decision core for the two aiwnetwork06 policy IDs.

#[cfg(inventory_verus)]
use vstd::prelude::*;

#[cfg_attr(inventory_verus, verus_verify)]
pub const LOOKBACK_MS: u64 = 2_592_000_000; // 30 days.
#[cfg_attr(inventory_verus, verus_verify)]
pub const THRESHOLD_QUANTITY_SCALED: i128 = 10_000_000_000; // One hour at decimal scale 10.

#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum PolicyId {
    UnreferencedResolverEndpoint,
    UnusedPrivateHostedZone,
}

impl PolicyId {
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::UnreferencedResolverEndpoint => "aiwnetwork06.unreferenced_resolver_endpoint",
            Self::UnusedPrivateHostedZone => "aiwnetwork06.unused_private_hosted_zone",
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

/// `Candidate` means unreferenced for a resolver endpoint and unused for a private hosted zone.
#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum NetworkSignal {
    Candidate,
    Active,
    Protected,
    Retained,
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
    /// Proven usage in `DecimalScaled` units; one hour is 10_000_000_000.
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
    /// Produced by `prices::p01::price_quantity` in the public adapter.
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
    pub threshold_quantity_scaled: i128,
    pub lookback_ms: u64,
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
    threshold_quantity_scaled: THRESHOLD_QUANTITY_SCALED,
    lookback_ms: LOOKBACK_MS,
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
    threshold_quantity_scaled: THRESHOLD_QUANTITY_SCALED,
    lookback_ms: LOOKBACK_MS,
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
    ActiveCounterexample,
    BelowThreshold,
    KindMismatch,
    SourceMismatch,
}

#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ExcludedReason {
    Protection,
    Retention,
}

#[cfg_attr(inventory_verus, verus_verify)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum UnpricedReason {
    MissingPrice,
    MissingProvenance,
    InvalidPrice,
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

/// The savings consumer may publish only a priced Match for the same policy and subject.
/// Adverse decisions, another policy ID, another subject, or missing AwsPriceList provenance
/// cannot be recovered into a claim by changing only the amount.
#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    result ==> decision == Decision::Match,
    result ==> assessment_policy == price_policy,
    result ==> assessment_subject == Some(price_subject),
    result ==> provenance == Some(PriceProvenance::AwsPriceList),
    result ==> amount_minor >= 0,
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
    let subject_matches = match assessment_subject {
        Some(SubjectId(subject)) => subject == price_subject.0,
        None => false,
    };
    let policy_matches = match (assessment_policy, price_policy) {
        (PolicyId::UnreferencedResolverEndpoint, PolicyId::UnreferencedResolverEndpoint)
        | (PolicyId::UnusedPrivateHostedZone, PolicyId::UnusedPrivateHostedZone) => true,
        _ => false,
    };
    let decision_matches = match decision {
        Decision::Match => true,
        _ => false,
    };
    let provenance_matches = match provenance {
        Some(PriceProvenance::AwsPriceList) => true,
        _ => false,
    };
    decision_matches
        && policy_matches
        && subject_matches
        && provenance_matches
        && amount_minor >= 0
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
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    result == valid_required_spec(*evidence),
))]
fn valid_required(evidence: &NetworkEvidence) -> bool {
    evidence.kind.is_some()
        && evidence.subject.is_some()
        && evidence.source.is_some()
        && evidence.region.is_some()
        && evidence.observed_at_ms.is_some()
        && evidence.quantity_scaled.is_some()
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    result == (quantity >= threshold && interval >= required_lookback && lookback >= required_lookback),
))]
#[cfg_attr(flux, flux::sig(fn(quantity: i128, interval: u64, lookback: u64, required_lookback: u64, threshold: i128) -> bool[
    quantity >= threshold && interval >= required_lookback && lookback >= required_lookback
]))]
pub fn threshold_met(
    quantity: i128,
    interval: u64,
    lookback: u64,
    required_lookback: u64,
    threshold: i128,
) -> bool {
    quantity >= threshold && interval >= required_lookback && lookback >= required_lookback
}

/// The single pure decision core. `price` is already calculated by the production `p01`
/// adapter; no amount is accepted without matching subject, interval, source, unit and provenance.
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
    if !valid_required(&evidence) {
        return unknown(id, subject, UnknownReason::MissingRequiredField);
    }
    let (Some(interval), Some(lookback), Some(quantity)) = (
        evidence.interval_ms,
        evidence.lookback_ms,
        evidence.quantity_scaled,
    ) else {
        return unknown(id, subject, UnknownReason::MissingObservationInterval);
    };
    let Some(scope) = evidence.dependency_scope else {
        return unknown(id, subject, UnknownReason::MissingDependencyScope);
    };
    let (Some(kind), Some(source), Some(region), Some(observed_at)) = (
        evidence.kind,
        evidence.source,
        evidence.region,
        evidence.observed_at_ms,
    ) else {
        return unknown(id, subject, UnknownReason::MissingRequiredField);
    };
    if kind != policy.kind {
        return no_match(id, subject, NoMatchReason::KindMismatch);
    }
    if source != policy.source {
        return no_match(id, subject, NoMatchReason::SourceMismatch);
    }
    if evidence.signal == NetworkSignal::Active {
        return no_match(id, subject, NoMatchReason::ActiveCounterexample);
    }
    if evidence.signal == NetworkSignal::Unknown {
        return unknown(id, subject, UnknownReason::InvalidObservation);
    }
    if evidence.signal == policy.protection_signal || evidence.signal == policy.retention_signal {
        let mut result = base(id, subject, Decision::Excluded);
        result.excluded_reason = Some(if evidence.signal == policy.protection_signal {
            ExcludedReason::Protection
        } else {
            ExcludedReason::Retention
        });
        result.remediation = Remediation::NoneBlocked;
        return result;
    }
    if evidence.signal != policy.candidate_signal {
        return unknown(id, subject, UnknownReason::InvalidObservation);
    }
    if scope != policy.dependency_scope || interval == 0 || lookback == 0 || quantity < 0 {
        return unknown(id, subject, UnknownReason::InvalidObservation);
    }
    if !threshold_met(
        quantity,
        interval,
        lookback,
        policy.lookback_ms,
        policy.threshold_quantity_scaled,
    ) {
        return no_match(id, subject, NoMatchReason::BelowThreshold);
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
    if price.subject != summary.subject
        || price.interval_ms != interval
        || price.source != source
        || price.unit != policy.unit
    {
        result.decision = Decision::Unknown;
        result.unknown_reason = Some(UnknownReason::ConflictingPrice);
        result.evidence = None;
        result.remediation = Remediation::NoneUnknown;
        return result;
    }
    let Some(provenance) = price.provenance else {
        result.unpriced_reason = Some(UnpricedReason::MissingProvenance);
        return result;
    };
    let Some(amount) = price.amount_minor else {
        result.unpriced_reason = Some(UnpricedReason::InvalidPrice);
        return result;
    };
    if amount < 0 {
        result.unpriced_reason = Some(UnpricedReason::InvalidPrice);
        return result;
    }
    result.amount_minor = Some(amount);
    result.provenance = Some(provenance);
    result.unpriced_reason = None;
    result
}

#[cfg(inventory_verus)]
verus! {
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
            lookback_ms: evidence.lookback_ms.unwrap(),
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
                if price.subject != summary.subject
                    || price.interval_ms != summary.interval_ms
                    || price.source != summary.source
                    || price.unit != policy_spec(id).unit
                {
                    conflicting_price_spec(base)
                } else if price.provenance.is_none() {
                    unpriced_spec(base, UnpricedReason::MissingProvenance)
                } else if price.amount_minor.is_none() || price.amount_minor.unwrap() < 0 {
                    unpriced_spec(base, UnpricedReason::InvalidPrice)
                } else {
                    priced_spec(base, price)
                }
            }
        }
    }

    pub open spec fn evaluate_spec(
        id: PolicyId,
        evidence: NetworkEvidence,
        price: Option<CorePrice>,
    ) -> CoreAssessment {
        let policy = policy_spec(id);
        let subject = evidence.subject;
        if !valid_required_spec(evidence) {
            unknown_spec(id, subject, UnknownReason::MissingRequiredField)
        } else if evidence.interval_ms.is_none() || evidence.lookback_ms.is_none() {
            unknown_spec(id, subject, UnknownReason::MissingObservationInterval)
        } else if evidence.dependency_scope.is_none() {
            unknown_spec(id, subject, UnknownReason::MissingDependencyScope)
        } else {
            let kind = evidence.kind.unwrap();
            let source = evidence.source.unwrap();
            let interval = evidence.interval_ms.unwrap();
            let lookback = evidence.lookback_ms.unwrap();
            let quantity = evidence.quantity_scaled.unwrap();
            let scope = evidence.dependency_scope.unwrap();
            if kind != policy.kind {
                no_match_spec(id, subject, NoMatchReason::KindMismatch)
            } else if source != policy.source {
                no_match_spec(id, subject, NoMatchReason::SourceMismatch)
            } else if evidence.signal == NetworkSignal::Active {
                no_match_spec(id, subject, NoMatchReason::ActiveCounterexample)
            } else if evidence.signal == NetworkSignal::Unknown {
                unknown_spec(id, subject, UnknownReason::InvalidObservation)
            } else if evidence.signal == policy.protection_signal
                || evidence.signal == policy.retention_signal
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
                    excluded_reason: Some(if evidence.signal == policy.protection_signal {
                        ExcludedReason::Protection
                    } else {
                        ExcludedReason::Retention
                    }),
                    unpriced_reason: None,
                    remediation: Remediation::NoneBlocked,
                }
            } else if evidence.signal != policy.candidate_signal {
                unknown_spec(id, subject, UnknownReason::InvalidObservation)
            } else if scope != policy.dependency_scope
                || interval == 0
                || lookback == 0
                || quantity < 0
            {
                unknown_spec(id, subject, UnknownReason::InvalidObservation)
            } else if quantity < policy.threshold_quantity_scaled
                || interval < policy.lookback_ms
                || lookback < policy.lookback_ms
            {
                no_match_spec(id, subject, NoMatchReason::BelowThreshold)
            } else {
                match_spec(id, evidence, price)
            }
        }
    }

    fn witness_evidence(id: PolicyId) -> (result: NetworkEvidence)
        ensures result == (NetworkEvidence {
            kind: Some(policy_spec(id).kind),
            subject: Some(SubjectId(7)),
            source: Some(policy_spec(id).source),
            region: Some(RegionId(3)),
            observed_at_ms: Some(1_800_000_000),
            interval_ms: Some(policy_spec(id).lookback_ms),
            lookback_ms: Some(policy_spec(id).lookback_ms),
            dependency_scope: Some(policy_spec(id).dependency_scope),
            quantity_scaled: Some(policy_spec(id).threshold_quantity_scaled),
            signal: NetworkSignal::Candidate,
        })
    {
        let policy = policy(id);
        NetworkEvidence {
            kind: Some(policy.kind),
            subject: Some(SubjectId(7)),
            source: Some(policy.source),
            region: Some(RegionId(3)),
            observed_at_ms: Some(1_800_000_000),
            interval_ms: Some(policy.lookback_ms),
            lookback_ms: Some(policy.lookback_ms),
            dependency_scope: Some(policy.dependency_scope),
            quantity_scaled: Some(policy.threshold_quantity_scaled),
            signal: NetworkSignal::Candidate,
        }
    }

    fn witness_price(id: PolicyId) -> (result: CorePrice)
        ensures result == (CorePrice {
            subject: SubjectId(7),
            interval_ms: LOOKBACK_MS,
            source: policy_spec(id).source,
            unit: PricingUnit::Hours,
            provenance: Some(PriceProvenance::AwsPriceList),
            amount_minor: Some(42),
        })
    {
        CorePrice {
            subject: SubjectId(7),
            interval_ms: LOOKBACK_MS,
            source: policy(id).source,
            unit: PricingUnit::Hours,
            provenance: Some(PriceProvenance::AwsPriceList),
            amount_minor: Some(42),
        }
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
        evaluate(
            PolicyId::UnreferencedResolverEndpoint,
            evidence,
            Some(witness_price(PolicyId::UnreferencedResolverEndpoint)),
        )
    }

    pub fn hosted_zone_unpriced_witness() -> (result: CoreAssessment)
        ensures
            result.policy_id == PolicyId::UnusedPrivateHostedZone,
            result.decision == Decision::Match,
            result.evidence.is_some(),
            result.amount_minor.is_none(),
            result.unpriced_reason == Some(UnpricedReason::MissingPrice),
    {
        evaluate(
            PolicyId::UnusedPrivateHostedZone,
            witness_evidence(PolicyId::UnusedPrivateHostedZone),
            None,
        )
    }

    pub fn missing_required_witness() -> (result: CoreAssessment)
        ensures
            result.policy_id == PolicyId::UnreferencedResolverEndpoint,
            result.decision == Decision::Unknown,
            result.unknown_reason == Some(UnknownReason::MissingRequiredField),
            result.evidence.is_none(),
            result.amount_minor.is_none(),
    {
        let mut evidence = witness_evidence(PolicyId::UnreferencedResolverEndpoint);
        evidence.kind = None;
        evaluate(
            PolicyId::UnreferencedResolverEndpoint,
            evidence,
            Some(witness_price(PolicyId::UnreferencedResolverEndpoint)),
        )
    }

    pub fn missing_interval_witness() -> (result: CoreAssessment)
        ensures
            result.policy_id == PolicyId::UnreferencedResolverEndpoint,
            result.decision == Decision::Unknown,
            result.unknown_reason == Some(UnknownReason::MissingObservationInterval),
            result.evidence.is_none(),
            result.amount_minor.is_none(),
    {
        let mut evidence = witness_evidence(PolicyId::UnreferencedResolverEndpoint);
        evidence.interval_ms = None;
        evaluate(
            PolicyId::UnreferencedResolverEndpoint,
            evidence,
            Some(witness_price(PolicyId::UnreferencedResolverEndpoint)),
        )
    }

    pub fn missing_scope_witness() -> (result: CoreAssessment)
        ensures
            result.policy_id == PolicyId::UnusedPrivateHostedZone,
            result.decision == Decision::Unknown,
            result.unknown_reason == Some(UnknownReason::MissingDependencyScope),
            result.evidence.is_none(),
            result.amount_minor.is_none(),
    {
        let mut evidence = witness_evidence(PolicyId::UnusedPrivateHostedZone);
        evidence.dependency_scope = None;
        evidence.signal = NetworkSignal::Active;
        evaluate(PolicyId::UnusedPrivateHostedZone, evidence, None)
    }

    pub fn resolver_missing_scope_active_witness() -> (result: CoreAssessment)
        ensures
            result.policy_id == PolicyId::UnreferencedResolverEndpoint,
            result.decision == Decision::Unknown,
            result.unknown_reason == Some(UnknownReason::MissingDependencyScope),
            result.evidence.is_none(),
            result.amount_minor.is_none(),
    {
        let mut evidence = witness_evidence(PolicyId::UnreferencedResolverEndpoint);
        evidence.dependency_scope = None;
        evidence.signal = NetworkSignal::Active;
        evaluate(
            PolicyId::UnreferencedResolverEndpoint,
            evidence,
            Some(witness_price(PolicyId::UnreferencedResolverEndpoint)),
        )
    }

    pub fn active_counterexample_witness() -> (result: CoreAssessment)
        ensures
            result.policy_id == PolicyId::UnreferencedResolverEndpoint,
            result.decision == Decision::NoMatch,
            result.no_match_reason == Some(NoMatchReason::ActiveCounterexample),
            result.evidence.is_none(),
            result.amount_minor.is_none(),
    {
        let mut evidence = witness_evidence(PolicyId::UnreferencedResolverEndpoint);
        evidence.signal = NetworkSignal::Active;
        evaluate(
            PolicyId::UnreferencedResolverEndpoint,
            evidence,
            Some(witness_price(PolicyId::UnreferencedResolverEndpoint)),
        )
    }

    pub fn hosted_zone_active_counterexample_witness() -> (result: CoreAssessment)
        ensures
            result.policy_id == PolicyId::UnusedPrivateHostedZone,
            result.decision == Decision::NoMatch,
            result.no_match_reason == Some(NoMatchReason::ActiveCounterexample),
            result.evidence.is_none(),
            result.amount_minor.is_none(),
    {
        let mut evidence = witness_evidence(PolicyId::UnusedPrivateHostedZone);
        evidence.signal = NetworkSignal::Active;
        evaluate(
            PolicyId::UnusedPrivateHostedZone,
            evidence,
            Some(witness_price(PolicyId::UnusedPrivateHostedZone)),
        )
    }

    pub fn hosted_zone_priced_witness() -> (result: CoreAssessment)
        ensures
            result.policy_id == PolicyId::UnusedPrivateHostedZone,
            result.subject == Some(SubjectId(7)),
            result.decision == Decision::Match,
            result.evidence.is_some(),
            result.amount_minor == Some(42),
            result.provenance == Some(PriceProvenance::AwsPriceList),
    {
        evaluate(
            PolicyId::UnusedPrivateHostedZone,
            witness_evidence(PolicyId::UnusedPrivateHostedZone),
            Some(witness_price(PolicyId::UnusedPrivateHostedZone)),
        )
    }

    pub fn protected_witness() -> (result: CoreAssessment)
        ensures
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
