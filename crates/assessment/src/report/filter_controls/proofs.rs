#[cfg(inventory_verus)]
use vstd::prelude::*;

#[cfg(inventory_verus)]
verus! {
    proof fn selected_unavailable_is_not_reportable() {
        let reportable = super::decision::all_selections_available(true, true, false, true);
        assert(!reportable);
    }

    proof fn unfiltered_state_is_explicit() {
        let state = super::decision::selection_state(false, false);
        assert(state == 0);
    }

    proof fn matching_selected_value_is_available() {
        let state = super::decision::selection_state(true, true);
        assert(state == 1);
    }
}
