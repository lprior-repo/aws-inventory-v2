#![allow(
    warnings,
    clippy::all,
    clippy::panic_in_result_fn,
    clippy::indexing_slicing,
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::arithmetic_side_effects,
    clippy::as_conversions,
    clippy::string_slice,
    clippy::panic,
    clippy::let_underscore_must_use,
    reason = "integration tests are checked for behavior, not production lint policy"
)]

use super::super::{
    Assessment, CostDecision, NoMatchReason as N, PolicyId, PolicyId as I, UnknownReason as U,
    assess,
};
use super::fixtures::*;

#[derive(Clone, Copy)]
pub struct Control {
    pub id: I,
    pub mutation: Mutation,
    pub expected: Expect,
}

macro_rules! both {
    ($mutation:ident, $ipam:expr, $endpoint:expr) => {
        (
            Control {
                id: I::UnassociatedIpamAllocationCost,
                mutation: Mutation::$mutation,
                expected: $ipam,
            },
            Control {
                id: I::OrphanedInterfaceEndpoint,
                mutation: Mutation::$mutation,
                expected: $endpoint,
            },
        )
    };
}

const fn p(amount: u64) -> Expect {
    Expect::Priced(amount)
}
const Z: Expect = Expect::Zero;
const UP: Expect = Expect::Unpriced;
const fn u(reason: U) -> Expect {
    Expect::Unknown(reason)
}
const fn n(reason: N) -> Expect {
    Expect::NoMatch(reason)
}
const fn e(reason: super::super::ExclusionReason) -> Expect {
    Expect::Excluded(reason)
}

pub const CONTROLS: [(Control, Control); 89] = [
    both!(None, UP, p(1_000_000)),
    both!(MissingSubject, u(U::MissingSubject), u(U::MissingSubject)),
    both!(MissingKind, u(U::MissingKind), u(U::MissingKind)),
    both!(MissingSource, u(U::MissingSource), u(U::MissingSource)),
    both!(
        MissingInterval,
        u(U::MissingInterval),
        u(U::MissingInterval)
    ),
    both!(
        MissingDependencyScope,
        u(U::IncompleteDependencyScope),
        u(U::IncompleteDependencyScope)
    ),
    both!(MissingSignal, u(U::MissingSignal), u(U::MissingSignal)),
    both!(
        MissingQuantity,
        u(U::MissingQuantity),
        u(U::MissingQuantity)
    ),
    both!(
        MissingSignalField,
        u(U::MissingSignalField),
        u(U::MissingSignalField)
    ),
    both!(
        MissingEndpointType,
        u(U::MissingSignalField),
        u(U::MissingSignalField)
    ),
    both!(
        MissingEndpointState,
        u(U::MissingSignalField),
        u(U::MissingSignalField)
    ),
    both!(
        MissingEndpointCount,
        u(U::MissingSignalField),
        u(U::MissingSignalField)
    ),
    both!(WrongKind, n(N::WrongKind), n(N::WrongKind)),
    both!(WrongSource, n(N::WrongSource), n(N::WrongSource)),
    both!(WrongSignal, n(N::WrongSignal), n(N::WrongSignal)),
    both!(
        IpamAssociated,
        n(N::ActiveCounterexample),
        n(N::ActiveCounterexample)
    ),
    both!(
        EndpointActive,
        n(N::ActiveCounterexample),
        n(N::ActiveCounterexample)
    ),
    both!(
        ActiveFlag,
        n(N::ActiveCounterexample),
        n(N::ActiveCounterexample)
    ),
    both!(
        EndpointGateway,
        n(N::WrongSignal),
        n(N::EndpointNotInterface)
    ),
    both!(
        EndpointPending,
        n(N::WrongSignal),
        n(N::EndpointNotAvailable)
    ),
    both!(
        EndpointDeleted,
        n(N::WrongSignal),
        n(N::EndpointNotAvailable)
    ),
    both!(
        QuantityZero,
        n(N::BelowQuantityThreshold),
        n(N::BelowQuantityThreshold)
    ),
    both!(
        QuantityWrongUnit,
        u(U::QuantityProvenanceMismatch),
        u(U::QuantityProvenanceMismatch)
    ),
    both!(
        QuantityWrongSource,
        u(U::QuantityProvenanceMismatch),
        u(U::QuantityProvenanceMismatch)
    ),
    both!(
        QuantityWrongProvenance,
        u(U::QuantityProvenanceMismatch),
        u(U::QuantityProvenanceMismatch)
    ),
    both!(
        QuantityWrongSubject,
        u(U::QuantitySubjectMismatch),
        u(U::QuantitySubjectMismatch)
    ),
    both!(IntervalZero, u(U::InvalidInterval), u(U::InvalidInterval)),
    both!(
        IntervalPartialHour,
        u(U::InvalidInterval),
        u(U::InvalidInterval)
    ),
    both!(
        IntervalTooLong,
        u(U::InvalidInterval),
        u(U::InvalidInterval)
    ),
    both!(IntervalFuture, u(U::InvalidInterval), u(U::InvalidInterval)),
    both!(
        IntervalStale,
        u(U::ObservationOutsideLookback),
        u(U::ObservationOutsideLookback)
    ),
    both!(
        IntervalLookbackExact,
        n(N::BelowDurationThreshold),
        p(1_000_000)
    ),
    both!(
        IntervalLookbackOutside,
        u(U::ObservationOutsideLookback),
        u(U::ObservationOutsideLookback)
    ),
    both!(
        IntervalDurationLookbackExact,
        n(N::BelowDurationThreshold),
        p(720_000_000)
    ),
    both!(
        IntervalDurationLookbackOutside,
        u(U::InvalidInterval),
        u(U::InvalidInterval)
    ),
    both!(
        ScopeIncomplete,
        u(U::IncompleteDependencyScope),
        u(U::IncompleteDependencyScope)
    ),
    both!(EndpointRoutesMissing, UP, u(U::MissingRouteEvidence)),
    both!(EndpointRoutesPartial, UP, u(U::PartialRouteEvidence)),
    both!(EndpointDnsMissing, UP, u(U::MissingDnsEvidence)),
    both!(EndpointDnsPartial, UP, u(U::PartialDnsEvidence)),
    both!(
        EndpointConsumersMissing,
        UP,
        u(U::MissingServiceConsumerEvidence)
    ),
    both!(
        EndpointConsumersPartial,
        UP,
        u(U::PartialServiceConsumerEvidence)
    ),
    both!(
        EndpointScopeIdentityMismatch,
        UP,
        u(U::EndpointScopeIdentityMismatch)
    ),
    both!(EndpointScopeShort, UP, u(U::EndpointScopeTooShort)),
    both!(
        EndpointShared,
        UP,
        e(super::super::ExclusionReason::SharedEndpoint)
    ),
    both!(
        EndpointPrivateDns,
        UP,
        e(super::super::ExclusionReason::PrivateDnsUse)
    ),
    both!(PriceMissing, UP, UP),
    both!(PriceWrongUnit, UP, u(U::InvalidPrice)),
    both!(PriceZero, UP, Z),
    both!(PriceBelow, UP, n(N::BelowSavingsThreshold)),
    both!(PriceExact, UP, p(1_000_000)),
    both!(PriceAbove, UP, p(1_000_001)),
    both!(PriceOverflow, UP, u(U::AmountOverflow)),
    both!(
        Protected,
        e(super::super::ExclusionReason::Protected),
        e(super::super::ExclusionReason::Protected)
    ),
    both!(
        Retention,
        e(super::super::ExclusionReason::Retention),
        e(super::super::ExclusionReason::Retention)
    ),
    both!(
        ProtectedAndRetention,
        e(super::super::ExclusionReason::Protected),
        e(super::super::ExclusionReason::Protected)
    ),
    both!(EmptySubject, u(U::MissingSubject), u(U::MissingSubject)),
    both!(
        IpamResourcePresentEmpty,
        n(N::ActiveCounterexample),
        n(N::ActiveCounterexample)
    ),
    both!(EndpointCountTwo, UP, n(N::ActiveCounterexample)),
    both!(QuantityOneIpam, UP, p(1_000_000)),
    both!(QuantityTwoEndpoint, UP, n(N::BelowQuantityThreshold)),
    both!(PriceOne, UP, n(N::BelowSavingsThreshold)),
    both!(PriceMax, UP, p(u64::MAX)),
    both!(IntervalTwoHours, n(N::BelowDurationThreshold), p(2_000_000)),
    both!(IntervalAgeOneMs, n(N::BelowDurationThreshold), p(1_000_000)),
    both!(
        IntervalAgeLookback,
        n(N::BelowDurationThreshold),
        p(1_000_000)
    ),
    both!(
        IntervalAgeLookbackPlusOne,
        u(U::ObservationOutsideLookback),
        u(U::ObservationOutsideLookback)
    ),
    both!(ScopeTrue, UP, p(1_000_000)),
    both!(
        ScopeFalse,
        u(U::IncompleteDependencyScope),
        u(U::IncompleteDependencyScope)
    ),
    both!(SignalIpamNull, UP, n(N::WrongSignal)),
    both!(
        SignalIpamMissing,
        u(U::MissingSignalField),
        n(N::WrongSignal)
    ),
    both!(SignalEndpointZero, n(N::WrongSignal), p(1_000_000)),
    both!(
        SignalEndpointMissing,
        n(N::WrongSignal),
        u(U::MissingSignalField)
    ),
    both!(PriceAws, UP, p(1_000_000)),
    both!(PriceOtherUnit, UP, u(U::InvalidPrice)),
    both!(QuantityAddressUnit, UP, u(U::QuantityProvenanceMismatch)),
    both!(
        QuantityEndpointUnit,
        u(U::QuantityProvenanceMismatch),
        p(1_000_000)
    ),
    both!(ProvenanceCidr, UP, u(U::QuantityProvenanceMismatch)),
    both!(
        ProvenanceInventory,
        u(U::QuantityProvenanceMismatch),
        p(1_000_000)
    ),
    both!(SourceIpam, UP, u(U::QuantityProvenanceMismatch)),
    both!(
        SourceEndpoint,
        u(U::QuantityProvenanceMismatch),
        p(1_000_000)
    ),
    both!(KindIpam, UP, n(N::WrongKind)),
    both!(KindEndpoint, n(N::WrongKind), p(1_000_000)),
    both!(SubjectOther, UP, p(1_000_000)),
    both!(DuplicateSubjectSame, UP, p(1_000_000)),
    both!(ConflictingPrice, UP, p(1_000_001)),
    both!(
        IntervalReversed,
        u(U::InvalidInterval),
        u(U::InvalidInterval)
    ),
    both!(QuantityMax, UP, n(N::BelowQuantityThreshold)),
    both!(
        ProtectedUnpriced,
        e(super::super::ExclusionReason::Protected),
        e(super::super::ExclusionReason::Protected)
    ),
];

#[test]
fn preserves_stable_policy_ids() {
    assert_eq!(
        PolicyId::UnassociatedIpamAllocationCost.as_str(),
        "network.unassociated_ipam_allocation_cost"
    );
    assert_eq!(
        PolicyId::OrphanedInterfaceEndpoint.as_str(),
        "network.orphaned_interface_endpoint"
    );
}

#[test]
fn network_scope_controls_reject_incomplete_evidence() {
    let cases = [
        (Mutation::EndpointRoutesMissing, U::MissingRouteEvidence),
        (Mutation::EndpointRoutesPartial, U::PartialRouteEvidence),
        (Mutation::EndpointDnsMissing, U::MissingDnsEvidence),
        (Mutation::EndpointDnsPartial, U::PartialDnsEvidence),
        (
            Mutation::EndpointConsumersMissing,
            U::MissingServiceConsumerEvidence,
        ),
        (
            Mutation::EndpointConsumersPartial,
            U::PartialServiceConsumerEvidence,
        ),
        (
            Mutation::EndpointScopeIdentityMismatch,
            U::EndpointScopeIdentityMismatch,
        ),
        (
            Mutation::EndpointResourceIdentityMissing,
            U::InvalidEndpointScopeEvidence,
        ),
        (Mutation::EndpointScopeShort, U::EndpointScopeTooShort),
    ];
    for (mutation, expected) in cases {
        assert!(matches!(
            assess(fixture(PolicyId::OrphanedInterfaceEndpoint, mutation)),
            Assessment::Unknown { reason, .. } if reason == expected
        ));
    }
    assert!(matches!(
        assess(fixture(
            PolicyId::OrphanedInterfaceEndpoint,
            Mutation::EndpointShared
        )),
        Assessment::Match {
            decision: CostDecision::Excluded {
                reason: super::super::ExclusionReason::SharedEndpoint,
            },
            remediation: None,
            ..
        }
    ));
    assert!(matches!(
        assess(fixture(
            PolicyId::OrphanedInterfaceEndpoint,
            Mutation::EndpointPrivateDns
        )),
        Assessment::Match {
            decision: CostDecision::Excluded {
                reason: super::super::ExclusionReason::PrivateDnsUse,
            },
            remediation: None,
            ..
        }
    ));
}

#[test]
fn endpoint_scope_subject_must_match_observation_subject() {
    let mut observation = base(PolicyId::OrphanedInterfaceEndpoint);
    observation.subject = Some("other-endpoint");
    if let Some(quantity) = observation.quantity.as_mut() {
        quantity.subject = "other-endpoint";
    }
    assert!(matches!(
        assess(observation),
        Assessment::Unknown {
            reason: U::EndpointScopeIdentityMismatch,
            ..
        }
    ));
}

#[test]
fn preserves_all_independent_controls() {
    assert_eq!(CONTROLS.len() * 2, 178);
    for (ipam, endpoint) in CONTROLS {
        println!("checking ipam control {:?}", ipam.mutation);
        assert_control(fixture(ipam.id, ipam.mutation), ipam.expected);
        assert_endpoint_control(fixture(endpoint.id, endpoint.mutation), endpoint.expected);
    }
}

#[test]
fn ipam_allocation_below_lookback_duration_is_no_match() {
    for end_ms in [1_700_003_600_000, LOOKBACK_END_MS] {
        let mut observation = base(PolicyId::UnassociatedIpamAllocationCost);
        observation.interval = Some(super::super::Interval {
            start_ms: START_MS,
            end_ms,
            as_of_ms: end_ms,
        });
        assert!(matches!(
            assess(observation),
            Assessment::NoMatch {
                reason: N::BelowDurationThreshold,
                ..
            }
        ));
    }
    let observation = base(PolicyId::UnassociatedIpamAllocationCost);
    assert!(matches!(
        assess(observation),
        Assessment::Match {
            decision: CostDecision::Unpriced { .. },
            ..
        }
    ));
}
