#![forbid(unsafe_code)]
#![cfg_attr(inventory_verus, feature(proc_macro_hygiene))]

#[path = "crates/assessment/src/prices/p08/decision.rs"]
mod p08_decision;

#[cfg(inventory_verus)]
use vstd::prelude::*;

#[cfg(inventory_verus)]
verus! {
    fn capacity_dimension_contract_matches_unit_projection() {
        assert(p08_decision::capacity_dimension_spec(p08_decision::IndexedUnit::Concurrency)
            == Some(p08_decision::CapacityDimension::Concurrency));
        assert(p08_decision::capacity_dimension_spec(p08_decision::IndexedUnit::Cache)
            == Some(p08_decision::CapacityDimension::Cache));
        assert(p08_decision::capacity_dimension_spec(p08_decision::IndexedUnit::Inference)
            == Some(p08_decision::CapacityDimension::Inference));
        assert(p08_decision::capacity_dimension_spec(p08_decision::IndexedUnit::DatabaseThroughput)
            == Some(p08_decision::CapacityDimension::DatabaseThroughput));
        assert(p08_decision::capacity_dimension_spec(p08_decision::IndexedUnit::Requests) == None);
        assert(p08_decision::capacity_dimension_spec(p08_decision::IndexedUnit::Other) == None);
    }

}

#[cfg_attr(inventory_verus, verus_verify)]
#[cfg_attr(inventory_verus, verus_spec(result => ensures result))]
fn production_capacity_decisions_hold() -> bool {
    let one_hour = p08_decision::capacity_quantity(3_600, 3_600, 1, 1);
    let doubled = p08_decision::capacity_quantity(7_200, 3_600, 1, 1);
    let fractional = p08_decision::capacity_quantity(3_600, 1_800, 2, 1);
    let exact_boundary = p08_decision::capacity_quantity(10_000_000_000, 1, 3_600, 1);
    let inexact = p08_decision::capacity_quantity(1, 1, 1, 3_600);
    let invalid_factor = p08_decision::capacity_quantity(3_600, 3_600, 0, 1);
    let recovered = p08_decision::capacity_quantity(3_600, 3_600, 1, 1);
    #[cfg(inventory_verus)]
    proof! {
        reveal_with_fuel(p08_decision::arithmetic::capacity_quantity_model, 1);
        assert(p08_decision::arithmetic::capacity_quantity_model(3_600int, 3_600int, 1int, 1int)
            == Ok(3_600));
        assert(p08_decision::arithmetic::capacity_quantity_model(7_200int, 3_600int, 1int, 1int)
            == Ok(7_200));
        assert(p08_decision::arithmetic::capacity_quantity_model(3_600int, 1_800int, 2int, 1int)
            == Ok(3_600));
        assert(p08_decision::arithmetic::capacity_quantity_model(10_000_000_000int, 1int, 3_600int, 1int)
            == Ok(10_000_000_000));
        assert(p08_decision::arithmetic::capacity_quantity_model(1int, 1int, 1int, 3600int)
            == Err(p08_decision::ConversionError::Inexact));
        assert(p08_decision::arithmetic::capacity_quantity_model(3_600int, 3_600int, 0int, 1int)
            == Err(p08_decision::ConversionError::InvalidFactor));
        assert(one_hour == Ok(3_600));
        assert(doubled == Ok(7_200));
        assert(fractional == Ok(3_600));
        assert(exact_boundary == Ok(10_000_000_000));
        assert(inexact == Err(p08_decision::ConversionError::Inexact));
        assert(invalid_factor == Err(p08_decision::ConversionError::InvalidFactor));
        assert(recovered == Ok(3_600));
    }
    true
}

