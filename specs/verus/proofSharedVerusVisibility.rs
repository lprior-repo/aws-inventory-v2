#![cfg_attr(inventory_verus, feature(proc_macro_hygiene))]

#[path = "../../crates/assessment/src/evidence/fact/decision.rs"]
mod fact_decision;

#[cfg(inventory_verus)]
use vstd::prelude::*;

#[cfg(inventory_verus)]
verus! {

fn fresh_model() {
    proof {
        let fresh = fact_decision::ordinary_fresh_model_witness();
        assert(fact_decision::ordinary_fresh_model(fresh));
    }
}

fn stale_model() {
    proof {
        let stale = fact_decision::ordinary_stale_model_witness();
        assert(fact_decision::ordinary_stale_model(stale));
    }
}

fn stale_near_miss() {
    proof {
        let stale = fact_decision::ordinary_stale_model_near_miss();
        assert(!fact_decision::ordinary_stale_model(stale));
    }
}

fn competing_recovery() {
    proof {
        let pair = fact_decision::competing_recovery_model_witness();
        assert(fact_decision::ordinary_stale_model(pair.0));
        assert(fact_decision::ordinary_fresh_model(pair.1));
        assert(fact_decision::competing_recovery_model(pair.0, pair.1));
    }
}

fn recovery_supersedes() {
    proof {
        let observed = fact_decision::recovery_supersedes_witness();
        assert(fact_decision::recovery_supersedes(observed, 21));
    }
}

fn main() {
    fresh_model();
    stale_model();
    stale_near_miss();
    competing_recovery();
    recovery_supersedes();
}

}
