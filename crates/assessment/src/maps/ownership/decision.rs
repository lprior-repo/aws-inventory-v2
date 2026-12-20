#[cfg(flux)]
extern crate flux_alloc;
#[cfg(flux)]
extern crate flux_core;
#[cfg(inventory_verus)]
use vstd::prelude::*;

macro_rules! ownership_limits {
    ($($item:item)*) => {
        $(
            #[cfg(inventory_verus)]
            verus! { $item }
            #[cfg(not(inventory_verus))]
            $item
        )*
    };
}

ownership_limits! {
    pub const MAX_OWNERSHIP_EVIDENCE: usize = 16_384;
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(flux, flux::refined_by(code: int))]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub enum OwnershipStatus {
    #[cfg_attr(flux, flux::variant(OwnershipStatus[0]))]
    VerifiedOwner,
    #[cfg_attr(flux, flux::variant(OwnershipStatus[1]))]
    Unknown,
}

#[cfg(inventory_verus)]
verus! {
    pub open spec fn resource_owner_status_spec(
        resolved: bool,
        positive_owner_evidence: bool,
    ) -> OwnershipStatus {
        if resolved && positive_owner_evidence {
            OwnershipStatus::VerifiedOwner
        } else {
            OwnershipStatus::Unknown
        }
    }
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(
    flux,
    flux::sig(fn(resolved: bool, positive_owner_evidence: bool) -> OwnershipStatus[
        if resolved && positive_owner_evidence { 0 } else { 1 }
    ])
)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    result == resource_owner_status_spec(resolved, positive_owner_evidence),
    (result == OwnershipStatus::VerifiedOwner)
        == (resolved && positive_owner_evidence),
    (result == OwnershipStatus::Unknown)
        == !(resolved && positive_owner_evidence),
))]
pub(crate) fn resource_owner_status(
    resolved: bool,
    positive_owner_evidence: bool,
) -> OwnershipStatus {
    if resolved && positive_owner_evidence {
        OwnershipStatus::VerifiedOwner
    } else {
        OwnershipStatus::Unknown
    }
}

#[cfg(inventory_verus)]
verus! {
    pub open spec fn retain_owner_group_spec(evidence_present: bool, model_only: bool) -> bool {
        evidence_present && !model_only
    }
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(
    flux,
    flux::sig(fn(evidence_present: bool, model_only: bool) -> bool[evidence_present && !model_only])
)]
#[cfg_attr(inventory_verus, verus_spec(retain => ensures
    retain == retain_owner_group_spec(evidence_present, model_only),
    retain == (evidence_present && !model_only),
    retain ==> evidence_present,
    retain ==> !model_only,
    (!evidence_present || model_only) ==> !retain,
    (evidence_present && !model_only) ==> retain,
))]
pub(crate) fn retain_owner_group(evidence_present: bool, model_only: bool) -> bool {
    evidence_present && !model_only
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(flux, flux::refined_by(code: int))]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum GroupMembership {
    #[cfg_attr(flux, flux::variant(GroupMembership[0]))]
    OwnerGroup,
    #[cfg_attr(flux, flux::variant(GroupMembership[1]))]
    UnresolvedGroup,
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(
    flux,
    flux::sig(fn(resolved: bool, positive_owner_evidence: bool) -> GroupMembership[
        if resolved && positive_owner_evidence { 0 } else { 1 }
    ])
)]
#[cfg_attr(inventory_verus, verus_spec(membership => ensures
    (membership == GroupMembership::OwnerGroup) == (resolved && positive_owner_evidence),
    (membership == GroupMembership::UnresolvedGroup) == !(resolved && positive_owner_evidence),
))]
pub(crate) fn resource_group_membership(
    resolved: bool,
    positive_owner_evidence: bool,
) -> GroupMembership {
    match resource_owner_status(resolved, positive_owner_evidence) {
        OwnershipStatus::VerifiedOwner => GroupMembership::OwnerGroup,
        OwnershipStatus::Unknown => GroupMembership::UnresolvedGroup,
    }
}

#[cfg(not(flux))]
#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    match replacement {
        Ok(candidate) => match (result, *final(current)) {
            (Ok(()), Some(stored)) => stored == candidate,
            _ => false,
        },
        Err(candidate) => match (result, *final(current)) {
            (Err(returned), None) => returned == candidate,
            _ => false,
        },
    },
))]
pub(crate) fn replace_publication<T, E>(
    current: &mut Option<T>,
    replacement: Result<T, E>,
) -> Result<(), E> {
    *current = None;
    match replacement {
        Ok(view) => {
            *current = Some(view);
            Ok(())
        }
        Err(error) => Err(error),
    }
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(flux, flux::sig(fn(rows: usize) -> bool[rows <= 16384]))]
#[cfg_attr(inventory_verus, verus_spec(admitted => ensures
    admitted == (rows <= MAX_OWNERSHIP_EVIDENCE),
))]
pub(crate) fn evidence_count_admitted(rows: usize) -> bool {
    rows <= MAX_OWNERSHIP_EVIDENCE
}

#[cfg(inventory_verus)]
verus! {
    proof fn resource_status_classifies_all_inputs(
        resolved: bool,
        positive_owner_evidence: bool,
    )
        ensures
            (resolved && positive_owner_evidence)
                ==> resource_owner_status_spec(resolved, positive_owner_evidence)
                    == OwnershipStatus::VerifiedOwner,
            !resolved
                ==> resource_owner_status_spec(resolved, positive_owner_evidence)
                    == OwnershipStatus::Unknown,
            (resolved && !positive_owner_evidence)
                ==> resource_owner_status_spec(resolved, positive_owner_evidence)
                    == OwnershipStatus::Unknown,
    {
        if resolved {
            if positive_owner_evidence {
                assert(resource_owner_status_spec(resolved, positive_owner_evidence)
                    == OwnershipStatus::VerifiedOwner);
            } else {
                assert(resource_owner_status_spec(resolved, positive_owner_evidence)
                    == OwnershipStatus::Unknown);
            }
        } else {
            assert(resource_owner_status_spec(resolved, positive_owner_evidence)
                == OwnershipStatus::Unknown);
        }
    }

    proof fn owner_group_admission_classifies_all_inputs(
        evidence_present: bool,
        model_only: bool,
    )
        ensures
            (evidence_present && !model_only)
                ==> retain_owner_group_spec(evidence_present, model_only),
            !evidence_present
                ==> !retain_owner_group_spec(evidence_present, model_only),
            model_only ==> !retain_owner_group_spec(evidence_present, model_only),
    {
        if evidence_present {
            if model_only {
                assert(!retain_owner_group_spec(evidence_present, model_only));
            } else {
                assert(retain_owner_group_spec(evidence_present, model_only));
            }
        } else {
            assert(!retain_owner_group_spec(evidence_present, model_only));
        }
    }
}
