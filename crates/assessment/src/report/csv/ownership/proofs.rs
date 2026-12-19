use super::decision::{RESOLUTION_RESOLVED, safe_owner_cell_spec, resolution_code_spec};

#[cfg(inventory_verus)]
use vstd::prelude::*;

#[cfg(inventory_verus)]
verus! {
    proof fn safe_owner_cell_requires_selected_identity(
        known: bool,
        verified: bool,
        assigned: bool,
        owner_present: bool,
    )
        ensures
            safe_owner_cell_spec(known, verified, assigned, owner_present, false).1 == false,
            safe_owner_cell_spec(known, verified, assigned, owner_present, false).0
                == resolution_code_spec(known, assigned, verified, false),
    {
    }

    proof fn safe_owner_cell_resolves_only_visible_verified_owners(
        known: bool,
        verified: bool,
        assigned: bool,
        owner_present: bool,
        output_identity_present: bool,
    )
        ensures
            (safe_owner_cell_spec(
                known,
                verified,
                assigned,
                owner_present,
                output_identity_present,
            ).0 == RESOLUTION_RESOLVED)
                == (known && verified && assigned && owner_present && output_identity_present),
    {
    }
}
