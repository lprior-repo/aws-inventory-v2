use super::super::{NoMatchReason as N, PolicyId as I, UnknownReason as U};
use super::fixtures::*;

#[derive(Clone, Copy)]
pub struct Control {
    pub id: I,
    pub mutation: Mutation,
    pub expected: Expect,
}

macro_rules! both {
    ($mutation:ident, $ipam:expr, $endpoint:expr) => {
        Control { id: I::UnassociatedIpamAllocationCost, mutation: Mutation::$mutation, expected: $ipam },
        Control { id: I::OrphanedInterfaceEndpoint, mutation: Mutation::$mutation, expected: $endpoint }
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

pub const CONTROLS: [Control; 160] = [
    both!(None, p(1_000_000), p(1_000_000)),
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
    both!(IntervalLookbackExact, p(1_000_000), p(1_000_000)),
    both!(
        IntervalLookbackOutside,
        u(U::ObservationOutsideLookback),
        u(U::ObservationOutsideLookback)
    ),
    both!(
        IntervalDurationLookbackExact,
        p(720_000_000),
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
    both!(PriceMissing, UP, UP),
    both!(PriceWrongUnit, u(U::InvalidPrice), u(U::InvalidPrice)),
    both!(
        PriceUnverified,
        u(U::UnverifiedPriceSource),
        u(U::UnverifiedPriceSource)
    ),
    both!(PriceZero, Z, Z),
    both!(
        PriceBelow,
        n(N::BelowSavingsThreshold),
        n(N::BelowSavingsThreshold)
    ),
    both!(PriceExact, p(1_000_000), p(1_000_000)),
    both!(PriceAbove, p(1_001_000), p(1_000_001)),
    both!(PriceOverflow, u(U::AmountOverflow), u(U::AmountOverflow)),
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
    both!(EndpointCountTwo, p(1_000_000), n(N::ActiveCounterexample)),
    both!(QuantityOneIpam, n(N::BelowSavingsThreshold), p(1_000_000)),
    both!(
        QuantityTwoEndpoint,
        n(N::BelowSavingsThreshold),
        n(N::BelowQuantityThreshold)
    ),
    both!(
        PriceOne,
        n(N::BelowSavingsThreshold),
        n(N::BelowSavingsThreshold)
    ),
    both!(PriceMax, u(U::AmountOverflow), p(u64::MAX)),
    both!(IntervalTwoHours, p(2_000_000), p(2_000_000)),
    both!(IntervalAgeOneMs, p(1_000_000), p(1_000_000)),
    both!(IntervalAgeLookback, p(1_000_000), p(1_000_000)),
    both!(
        IntervalAgeLookbackPlusOne,
        u(U::ObservationOutsideLookback),
        u(U::ObservationOutsideLookback)
    ),
    both!(ScopeTrue, p(1_000_000), p(1_000_000)),
    both!(
        ScopeFalse,
        u(U::IncompleteDependencyScope),
        u(U::IncompleteDependencyScope)
    ),
    both!(SignalIpamNull, p(1_000_000), n(N::WrongSignal)),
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
    both!(PriceAws, p(1_000_000), p(1_000_000)),
    both!(PriceOtherUnit, u(U::InvalidPrice), u(U::InvalidPrice)),
    both!(
        QuantityAddressUnit,
        p(1_000_000),
        u(U::QuantityProvenanceMismatch)
    ),
    both!(
        QuantityEndpointUnit,
        u(U::QuantityProvenanceMismatch),
        p(1_000_000)
    ),
    both!(
        ProvenanceCidr,
        p(1_000_000),
        u(U::QuantityProvenanceMismatch)
    ),
    both!(
        ProvenanceInventory,
        u(U::QuantityProvenanceMismatch),
        p(1_000_000)
    ),
    both!(SourceIpam, p(1_000_000), u(U::QuantityProvenanceMismatch)),
    both!(
        SourceEndpoint,
        u(U::QuantityProvenanceMismatch),
        p(1_000_000)
    ),
    both!(KindIpam, p(1_000_000), n(N::WrongKind)),
    both!(KindEndpoint, n(N::WrongKind), p(1_000_000)),
    both!(SubjectOther, p(1_000_000), p(1_000_000)),
    both!(DuplicateSubjectSame, p(1_000_000), p(1_000_000)),
    both!(ConflictingPrice, p(1_001_000), p(1_000_001)),
    both!(
        IntervalReversed,
        u(U::InvalidInterval),
        u(U::InvalidInterval)
    ),
    both!(
        QuantityMax,
        u(U::AmountOverflow),
        n(N::BelowQuantityThreshold)
    ),
    both!(
        ProtectedUnpriced,
        e(super::super::ExclusionReason::Protected),
        e(super::super::ExclusionReason::Protected)
    ),
];

#[test]
fn preserves_all_independent_controls() {
    assert_eq!(CONTROLS.len(), 160);
    for control in CONTROLS {
        assert_control(fixture(control.id, control.mutation), control.expected);
    }
}
