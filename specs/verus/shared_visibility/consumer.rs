#![cfg_attr(inventory_verus, feature(proc_macro_hygiene))]

#[cfg(inventory_verus)]
use vstd::prelude::*;

#[cfg(inventory_verus)]
verus! {
    extern crate shared_visibility;
    use shared_visibility::fact_decision::{
        competing_recovery_model, competing_recovery_model_witness, ordinary_fresh_model,
        ordinary_fresh_model_witness, ordinary_stale_model, ordinary_stale_model_near_miss,
        ordinary_stale_model_witness, recovery_supersedes, recovery_supersedes_witness,
    };

    fn recovery_contract_is_visible() {
        proof {
            let fresh = ordinary_fresh_model_witness();
            assert(ordinary_fresh_model(fresh));

            let stale = ordinary_stale_model_witness();
            assert(ordinary_stale_model(stale));

            let pair = competing_recovery_model_witness();
            assert(ordinary_stale_model(pair.0));
            assert(ordinary_fresh_model(pair.1));
            assert(competing_recovery_model(pair.0, pair.1));

            let observed = recovery_supersedes_witness();
            assert(recovery_supersedes(observed, 21));

            let stale_near_miss = ordinary_stale_model_near_miss();
            assert(!ordinary_stale_model(stale_near_miss));
        }
    }
}
