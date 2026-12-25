#[cfg(inventory_verus)]
use vstd::prelude::*;

#[cfg(any(inventory_verus, flux))]
#[path = "src/query/q10_proof_driver.rs"]
mod q10_proof_driver;

#[cfg(inventory_verus)]
verus! {
    exec fn invoke_q10_proof_driver() {
        q10_proof_driver::q10_production_intent_and_plan_exec_witness();
    }
}
