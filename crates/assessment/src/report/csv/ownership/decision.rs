#[cfg(inventory_verus)]
use vstd::prelude::*;

#[cfg(inventory_verus)]
verus! {
    pub const RESOLUTION_UNKNOWN: u8 = 0;
    pub const RESOLUTION_UNRESOLVED: u8 = 1;
    pub const RESOLUTION_RESOLVED: u8 = 2;
    pub const RESOLUTION_UNVERIFIED: u8 = 3;
    pub const RESOLUTION_WITHHELD: u8 = 4;

    pub open spec fn owner_length_valid_spec(length: usize) -> bool {
        length > 0
    }

    pub open spec fn resolution_code_spec(
        known: bool,
        assigned: bool,
        verified: bool,
        visible: bool,
    ) -> u8 {
        if !known {
            RESOLUTION_UNKNOWN
        } else if !assigned {
            RESOLUTION_UNRESOLVED
        } else if !verified {
            RESOLUTION_UNVERIFIED
        } else if visible {
            RESOLUTION_RESOLVED
        } else {
            RESOLUTION_WITHHELD
        }
    }

    pub open spec fn owner_cell_decision_spec(
        known: bool,
        assigned: bool,
        verified: bool,
        exposure_requested: bool,
        owner_present: bool,
    ) -> (u8, bool) {
        let visible = known && assigned && verified && exposure_requested && owner_present;
        (resolution_code_spec(known, assigned, verified, visible), visible)
    }

    pub open spec fn safe_owner_cell_spec(
        known: bool,
        verified: bool,
        assigned: bool,
        owner_present: bool,
        output_identity_present: bool,
    ) -> (u8, bool) {
        owner_cell_decision_spec(
            known,
            assigned,
            verified,
            output_identity_present,
            owner_present,
        )
    }

    pub open spec fn safe_owner_resolution_spec(
        known: bool,
        verified: bool,
        assigned: bool,
        owner_present: bool,
        output_identity_present: bool,
    ) -> u8 {
        safe_owner_cell_spec(
            known,
            verified,
            assigned,
            owner_present,
            output_identity_present,
        ).0
    }

    pub open spec fn assignment_resolved_spec(assignment_present: bool) -> bool {
        assignment_present
    }

    pub open spec fn owner_value_visible_spec(assignment_present: bool, owner_visible: bool) -> bool {
        assignment_present && owner_visible
    }
}

#[cfg(not(inventory_verus))]
pub const RESOLUTION_UNKNOWN: u8 = 0;
#[cfg(not(inventory_verus))]
pub const RESOLUTION_UNRESOLVED: u8 = 1;
#[cfg(not(inventory_verus))]
pub const RESOLUTION_RESOLVED: u8 = 2;
#[cfg(not(inventory_verus))]
pub const RESOLUTION_UNVERIFIED: u8 = 3;
#[cfg(not(inventory_verus))]
pub const RESOLUTION_WITHHELD: u8 = 4;

#[cfg_attr(flux, flux::sig(fn(length: usize) -> bool[length > 0]))]
#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(valid => ensures valid == owner_length_valid_spec(length)))]
pub(crate) fn owner_length_valid(length: usize) -> bool {
    length > 0
}

#[cfg_attr(flux, flux::sig(fn(known: bool, resolved: bool, verified: bool, visible: bool) -> u8[
    if !known { RESOLUTION_UNKNOWN }
    else if !resolved { RESOLUTION_UNRESOLVED }
    else if !verified { RESOLUTION_UNVERIFIED }
    else if visible { RESOLUTION_RESOLVED }
    else { RESOLUTION_WITHHELD }
]))]
#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(code => ensures
    code == resolution_code_spec(known, resolved, verified, visible),
))]
pub(crate) fn resolution_code(known: bool, resolved: bool, verified: bool, visible: bool) -> u8 {
    match (known, resolved, verified, visible) {
        (false, ..) => RESOLUTION_UNKNOWN,
        (_, false, ..) => RESOLUTION_UNRESOLVED,
        (_, _, false, _) => RESOLUTION_UNVERIFIED,
        (_, _, _, true) => RESOLUTION_RESOLVED,
        _ => RESOLUTION_WITHHELD,
    }
}

#[cfg_attr(flux, flux::sig(fn(assignment_present: bool, owner_visible: bool) -> bool[assignment_present && owner_visible]))]
#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    result == owner_value_visible_spec(assignment_present, owner_visible),
))]
pub(crate) fn owner_value_visible(assignment_present: bool, owner_visible: bool) -> bool {
    assignment_present && owner_visible
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    result == owner_cell_decision_spec(
        known,
        assigned,
        verified,
        exposure_requested,
        owner_present,
    ),
))]
pub(crate) fn owner_cell_decision(
    known: bool,
    assigned: bool,
    verified: bool,
    exposure_requested: bool,
    owner_present: bool,
) -> (u8, bool) {
    let visible = owner_value_visible(
        assigned,
        known && verified && exposure_requested && owner_present,
    );
    (resolution_code(known, assigned, verified, visible), visible)
}

#[cfg(inventory_verus)]
verus! {
    #[derive(Clone, Copy)]
    pub struct OwnerCell<'a> {
        pub resolution: u8,
        pub value: Option<&'a str>,
    }
}

#[cfg(not(inventory_verus))]
#[derive(Clone, Copy)]
pub(crate) struct OwnerCell<'a> {
    pub(crate) resolution: u8,
    pub(crate) value: Option<&'a str>,
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    result == safe_owner_cell_spec(
        known,
        verified,
        assigned,
        owner_present,
        output_identity_present,
    ),
))]
pub(crate) fn safe_owner_state(
    known: bool,
    verified: bool,
    assigned: bool,
    owner_present: bool,
    output_identity_present: bool,
) -> (u8, bool) {
    owner_cell_decision(
        known,
        assigned,
        verified,
        output_identity_present,
        owner_present,
    )
}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures
    result.resolution == safe_owner_cell_spec(
        known,
        verified,
        assigned,
        owner.is_some(),
        output_id.is_some(),
    ).0,
    result.value.is_some() == safe_owner_cell_spec(
        known,
        verified,
        assigned,
        owner.is_some(),
        output_id.is_some(),
    ).1,
    result.value.is_some() ==> result.value == owner,
    result.value.is_some() ==> output_id.is_some(),
))]
pub(crate) fn safe_owner_cell<'a>(
    known: bool,
    verified: bool,
    assigned: bool,
    owner: Option<&'a str>,
    output_id: Option<&str>,
) -> OwnerCell<'a> {
    let (resolution, visible) = safe_owner_state(
        known,
        verified,
        assigned,
        owner.is_some(),
        output_id.is_some(),
    );
    OwnerCell {
        resolution,
        value: if visible { owner } else { None },
    }
}

#[cfg_attr(flux, flux::sig(fn(assignment_present: bool) -> bool[assignment_present]))]
#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(resolved => ensures resolved == assignment_present))]
pub(crate) fn assignment_resolved(assignment_present: bool) -> bool {
    assignment_present
}
#[cfg(inventory_verus)]
verus! {
    proof fn owner_value_visibility_matches_its_decision(
        assignment_present: bool,
        owner_visible: bool,
    )
        ensures
            owner_value_visible_spec(assignment_present, owner_visible)
                == (assignment_present && owner_visible),
    {
    }

    proof fn owner_cell_decision_excludes_unresolved_owners(
        known: bool,
        assigned: bool,
        verified: bool,
        exposure_requested: bool,
        owner_present: bool,
    )
        ensures
            owner_cell_decision_spec(known, assigned, verified, exposure_requested, owner_present).1
                == (known && assigned && verified && exposure_requested && owner_present),
            (owner_cell_decision_spec(known, false, verified, exposure_requested, owner_present).0
                == RESOLUTION_UNRESOLVED) == known,
            owner_cell_decision_spec(known, false, verified, exposure_requested, owner_present).1
                == false,
    {
    }

    proof fn owner_validation_rejects_only_empty_values(length: usize)
        ensures owner_length_valid_spec(length) == (length > 0),
    {
    }
    proof fn assignment_resolution_matches_presence(assignment_present: bool)
        ensures assignment_resolved_spec(assignment_present) == assignment_present,
    {
    }

    proof fn resolution_code_separates_assignment_and_visibility(
        known: bool,
        resolved: bool,
        verified: bool,
        visible: bool,
    )
        ensures
            (resolution_code_spec(known, resolved, verified, visible) == RESOLUTION_UNKNOWN) == !known,
            (resolution_code_spec(known, resolved, verified, visible) == RESOLUTION_UNRESOLVED)
                == (known && !resolved),
            (resolution_code_spec(known, resolved, verified, visible) == RESOLUTION_UNVERIFIED)
                == (known && resolved && !verified),
            (resolution_code_spec(known, resolved, verified, visible) == RESOLUTION_RESOLVED)
                == (known && resolved && verified && visible),
            (resolution_code_spec(known, resolved, verified, visible) == RESOLUTION_WITHHELD)
                == (known && resolved && verified && !visible),
    {
    }

}
