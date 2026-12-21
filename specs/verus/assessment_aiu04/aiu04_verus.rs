#![forbid(unsafe_code)]
#[cfg(inventory_verus)]
use vstd::prelude::*;
#[path = "../../../crates/assessment/src/ownership/app/decision.rs"]
pub mod app_decision;
#[path = "../../../crates/assessment/src/ownership/u04/decision.rs"]
pub mod u04_decision;

mod ownership {
    pub mod app {
        pub use crate::app_decision as decision;
        pub use crate::app_decision::mapping_authorized;
    }
    pub mod u04 {
        pub use crate::u04_decision as decision;
    }
}

#[cfg(inventory_verus)]
verus! {
    proof fn mapping_authority_is_production_linked(valid: bool, same: bool, verified: bool)
        ensures ownership::u04::decision::trusted_mapping(valid, same, verified)
            == ownership::app::mapping_authorized(valid, same, verified),
    {
        assert(ownership::u04::decision::trusted_mapping(valid, same, verified)
            == ownership::app::mapping_authorized(valid, same, verified));
    }

    proof fn accepted_classes_are_verified(mapping: bool, stack: bool, tag: bool, author: bool)
        ensures ownership::u04::decision::assignment_admitted(
            ownership::u04::decision::evidence_class(mapping, stack, tag, author)
        ) ==> (mapping || stack),
    {
        if !mapping && !stack {
            assert(ownership::u04::decision::evidence_class(mapping, stack, tag, author) >= 2);
            assert(!ownership::u04::decision::assignment_admitted(
                ownership::u04::decision::evidence_class(mapping, stack, tag, author)
            ));
        }
    }

    proof fn missing_class_is_the_typed_missing_rank()
        ensures ownership::u04::decision::evidence_class(false, false, false, false)
            == ownership::u04::decision::EvidenceClass::Missing.rank(),
    {
        assert(ownership::u04::decision::evidence_class(false, false, false, false) == 4);
        assert(ownership::u04::decision::EvidenceClass::Missing.rank() == 4);
    }

    fn main() {}
}
