#[cfg(inventory_verus)]
use vstd::{prelude::*, string::StringSliceAdditionalSpecFns};

#[cfg_attr(inventory_verus, verus_verify)]
pub const SHARED_OWNERSHIP_MARKER: &'static str = "shared";
#[cfg_attr(inventory_verus, verus_verify)]
pub const UNKNOWN_OWNERSHIP_MARKER: &'static str = "unknown";

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(flux, flux::refined_by(code: int))]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum OwnershipState {
    #[cfg_attr(flux, flux::variant(OwnershipState[0]))]
    ExplicitShared,
    #[cfg_attr(flux, flux::variant(OwnershipState[1]))]
    SubstantiatedOwner,
    #[cfg_attr(flux, flux::variant(OwnershipState[2]))]
    NoEvidence,
    #[cfg_attr(flux, flux::variant(OwnershipState[3]))]
    Incomplete,
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(flux, flux::refined_by(code: int))]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SharedCostClass {
    #[cfg_attr(flux, flux::variant(SharedCostClass[0]))]
    Shared,
    #[cfg_attr(flux, flux::variant(SharedCostClass[1]))]
    Exclusive,
    #[cfg_attr(flux, flux::variant(SharedCostClass[2]))]
    Unallocated,
    #[cfg_attr(flux, flux::variant(SharedCostClass[3]))]
    Unknown,
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(flux, flux::refined_by(ownership: int, amount: int))]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct DecisionInput {
    #[cfg_attr(flux, flux::field(OwnershipState[ownership]))]
    pub ownership: OwnershipState,
    #[cfg_attr(flux, flux::field(i128[amount]))]
    pub amount: i128,
}

#[cfg(inventory_verus)]
verus! {

pub open spec fn ownership_marker_state_spec(marker: &str, blank: bool) -> OwnershipState {
    if blank {
        OwnershipState::Incomplete
    } else if marker@ == SHARED_OWNERSHIP_MARKER@ {
        OwnershipState::ExplicitShared
    } else if marker@ == UNKNOWN_OWNERSHIP_MARKER@ || marker@ == ""@ {
        OwnershipState::Incomplete
    } else {
        OwnershipState::SubstantiatedOwner
    }
}

pub open spec fn shared_cost_class_spec(evidence: OwnershipState) -> SharedCostClass {
    match evidence {
        OwnershipState::ExplicitShared => SharedCostClass::Shared,
        OwnershipState::SubstantiatedOwner => SharedCostClass::Exclusive,
        OwnershipState::NoEvidence => SharedCostClass::Unallocated,
        OwnershipState::Incomplete => SharedCostClass::Unknown,
    }
}

} // verus!

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    result == ownership_marker_state_spec(marker, blank),
))]
pub fn classify_owner_value(marker: &str, blank: bool) -> OwnershipState {
    if blank {
        OwnershipState::Incomplete
    } else {
        classify_owner_marker(marker)
    }
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    result == (candidate@ == expected@),
))]
fn text_matches(candidate: &str, expected: &str) -> bool {
    let candidate_bytes = candidate.as_bytes();
    let expected_bytes = expected.as_bytes();
    if candidate_bytes.len() != expected_bytes.len() {
        #[cfg(inventory_verus)]
        proof! {
            vstd::utf8::encode_utf8_valid_utf8(candidate@);
            vstd::utf8::encode_utf8_valid_utf8(expected@);
            assert(candidate.spec_bytes() != expected.spec_bytes());
            assert(candidate@ != expected@);
        }
        return false;
    }
    let mut index = 0usize;
    #[cfg_attr(inventory_verus, verus_spec(
        invariant
            index <= candidate_bytes.len(),
            candidate_bytes.len() == expected_bytes.len(),
            forall|i: int| 0 <= i < index ==> candidate_bytes@[i] == expected_bytes@[i],
            candidate_bytes@ =~= candidate.spec_bytes(),
            expected_bytes@ =~= expected.spec_bytes(),
        decreases candidate_bytes.len() - index,
    ))]
    while index < candidate_bytes.len() {
        if candidate_bytes.get(index) != expected_bytes.get(index) {
            #[cfg(inventory_verus)]
            proof! {
                assert(candidate_bytes[index as int] != expected_bytes[index as int]);
                assert(candidate_bytes@ != expected_bytes@);
                assert(candidate.spec_bytes() != expected.spec_bytes());
                assert(candidate@ != expected@);
            }
            return false;
        }
        index = index.saturating_add(1);
    }
    #[cfg(inventory_verus)]
    proof! {
        vstd::utf8::encode_utf8_valid_utf8(candidate@);
        assert(candidate.spec_bytes() =~= expected.spec_bytes());
        vstd::utf8::decode_utf8_encode_utf8(candidate.spec_bytes());
        assert(vstd::utf8::decode_utf8(vstd::utf8::encode_utf8(candidate@))
            == vstd::utf8::decode_utf8(vstd::utf8::encode_utf8(expected@)));
        vstd::utf8::encode_utf8_decode_utf8(candidate@);
        vstd::utf8::encode_utf8_decode_utf8(expected@);
        assert(candidate@ == expected@);
    }
    true
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    result == ownership_marker_state_spec(marker, marker@ == ""@),
))]
pub fn classify_owner_marker(marker: &str) -> OwnershipState {
    #[cfg(inventory_verus)]
    proof! {
        reveal_strlit("");
        reveal_strlit("shared");
        reveal_strlit("unknown");
        vstd::string::is_ascii_spec_bytes("");
        vstd::string::is_ascii_spec_bytes("shared");
        vstd::string::is_ascii_spec_bytes("unknown");
        assert(SHARED_OWNERSHIP_MARKER@ == "shared"@);
        assert(UNKNOWN_OWNERSHIP_MARKER@ == "unknown"@);
        assert("shared"@.len() != ""@.len());
        assert("unknown"@.len() != ""@.len());
        assert("shared"@ != ""@);
        assert("unknown"@ != ""@);
        assert(SHARED_OWNERSHIP_MARKER@ != ""@);
        assert(UNKNOWN_OWNERSHIP_MARKER@ != ""@);
        if marker@.len() == 0 {
            assert(marker@ =~= ""@);
        } else {
            assert(marker@ != ""@);
        }
        assert(marker@.len() == 0 <==> marker@ == ""@);
    }
    if text_matches(marker, SHARED_OWNERSHIP_MARKER) {
        OwnershipState::ExplicitShared
    } else if text_matches(marker, UNKNOWN_OWNERSHIP_MARKER) || marker.is_empty() {
        OwnershipState::Incomplete
    } else {
        OwnershipState::SubstantiatedOwner
    }
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    result.0 == shared_cost_class_spec(input.ownership),
    result.1 == input.amount,
))]
#[cfg_attr(flux, flux::sig(fn(input: DecisionInput[@ownership, @amount]) -> (SharedCostClass[if ownership == 0 { 0 } else if ownership == 1 { 1 } else if ownership == 2 { 2 } else { 3 }], i128[amount])))]
pub fn classify_decision(input: DecisionInput) -> (SharedCostClass, i128) {
    (classify(input.ownership), input.amount)
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(flux, flux::sig(fn(evidence: OwnershipState[@ownership]) -> SharedCostClass[if ownership == 0 { 0 } else if ownership == 1 { 1 } else if ownership == 2 { 2 } else { 3 }]))]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    result == shared_cost_class_spec(evidence),
))]
pub fn classify(evidence: OwnershipState) -> SharedCostClass {
    match evidence {
        OwnershipState::ExplicitShared => SharedCostClass::Shared,
        OwnershipState::SubstantiatedOwner => SharedCostClass::Exclusive,
        OwnershipState::NoEvidence => SharedCostClass::Unallocated,
        OwnershipState::Incomplete => SharedCostClass::Unknown,
    }
}

#[cfg(kani)]
mod verification {
    use super::{
        DecisionInput, OwnershipState, SHARED_OWNERSHIP_MARKER, SharedCostClass,
        UNKNOWN_OWNERSHIP_MARKER, classify, classify_decision, classify_owner_marker,
        classify_owner_value,
    };

    const MAX_MARKER_BYTES: usize = 8;

    fn bounded_marker(byte: u8) -> &'static str {
        match byte % 9 {
            0 => "",
            1 => SHARED_OWNERSHIP_MARKER,
            2 => UNKNOWN_OWNERSHIP_MARKER,
            3 => "team",
            4 => " shared",
            5 => "shared ",
            6 => "SHARED",
            7 => "owner-team",
            _ => "team-blue",
        }
    }

    #[kani::proof]
    #[kani::unwind(12)]
    fn shared_marker_is_shared_and_exclusive_owner_is_not() {
        let selector: u8 = kani::any();
        let blank: bool = kani::any();
        let amount: i128 = kani::any();
        kani::assume(selector < 9);
        let marker = bounded_marker(selector);
        assert!(marker.len() <= MAX_MARKER_BYTES);
        let state = classify_owner_value(marker, blank);
        let (class, preserved) = classify_decision(DecisionInput {
            ownership: state,
            amount,
        });
        assert_eq!(preserved, amount);
        if !blank && marker == SHARED_OWNERSHIP_MARKER {
            kani::cover!(state == OwnershipState::ExplicitShared, "shared marker");
            assert_eq!(state, OwnershipState::ExplicitShared);
            assert_eq!(class, SharedCostClass::Shared);
        } else if blank || marker == UNKNOWN_OWNERSHIP_MARKER || marker.is_empty() {
            kani::cover!(state == OwnershipState::Incomplete, "incomplete evidence");
            assert_eq!(state, OwnershipState::Incomplete);
            assert_eq!(class, SharedCostClass::Unknown);
            assert_ne!(class, SharedCostClass::Shared);
        } else {
            kani::cover!(
                state == OwnershipState::SubstantiatedOwner,
                "exclusive owner"
            );
            assert_eq!(state, OwnershipState::SubstantiatedOwner);
            assert_eq!(class, SharedCostClass::Exclusive);
            assert_ne!(class, SharedCostClass::Shared);
        }
        assert_eq!(
            classify_owner_marker(marker),
            classify_owner_value(marker, false)
        );
    }

    #[kani::proof]
    #[kani::unwind(8)]
    fn no_ownership_evidence_is_unallocated_not_shared() {
        let amount: i128 = kani::any();
        let evidence: u8 = kani::any();
        kani::assume(evidence < 4);
        let state = match evidence {
            0 => OwnershipState::ExplicitShared,
            1 => OwnershipState::SubstantiatedOwner,
            2 => OwnershipState::NoEvidence,
            _ => OwnershipState::Incomplete,
        };
        let (class, preserved) = classify_decision(DecisionInput {
            ownership: state,
            amount,
        });
        assert_eq!(preserved, amount);
        kani::cover!(class == SharedCostClass::Unallocated, "no evidence");
        assert_eq!(class, classify(state));
        match state {
            OwnershipState::NoEvidence => {
                assert_eq!(class, SharedCostClass::Unallocated);
                assert_ne!(class, SharedCostClass::Shared);
            }
            OwnershipState::Incomplete => {
                assert_eq!(class, SharedCostClass::Unknown);
                assert_ne!(class, SharedCostClass::Shared);
            }
            OwnershipState::ExplicitShared => assert_eq!(class, SharedCostClass::Shared),
            OwnershipState::SubstantiatedOwner => {
                assert_eq!(class, SharedCostClass::Exclusive);
                assert_ne!(class, SharedCostClass::Shared);
            }
        }
    }
}
