#![forbid(unsafe_code)]
#[cfg(inventory_verus)]
use vstd::prelude::*;
#[path = "../../../crates/assessment/src/ownership/app/decision.rs"]
pub mod app_decision;
#[path = "../../../crates/assessment/src/ownership/u04/decision.rs"]
pub mod u04_decision;

mod ownership {
    pub mod app {
        pub use crate::app_decision::mapping_authorized;
        #[cfg(inventory_verus)]
        pub use crate::app_decision::mapping_authorized_spec;
    }
    pub mod u04 {
        pub use crate::u04_decision as decision;
    }
}

#[cfg(inventory_verus)]
verus! {

proof fn mapping_authority_is_production_linked(valid: bool, same: bool, verified: bool)
    ensures
        ownership::u04::decision::trusted_mapping_spec(valid, same, verified)
            == ownership::app::mapping_authorized_spec(valid, same, verified),
{
    assert(ownership::u04::decision::trusted_mapping_spec(valid, same, verified)
        == ownership::app::mapping_authorized_spec(valid, same, verified));
}

proof fn verified_mapping_precedes_verified_stack()
    ensures
        ownership::u04::decision::EvidenceClass::evidence_class_rank_spec(
            ownership::u04::decision::EvidenceClass::VerifiedMapping,
        ) < ownership::u04::decision::EvidenceClass::evidence_class_rank_spec(
            ownership::u04::decision::EvidenceClass::VerifiedStack,
        ),
{
    assert(ownership::u04::decision::EvidenceClass::evidence_class_rank_spec(
        ownership::u04::decision::EvidenceClass::VerifiedMapping,
    ) == 0);
    assert(ownership::u04::decision::EvidenceClass::evidence_class_rank_spec(
        ownership::u04::decision::EvidenceClass::VerifiedStack,
    ) == 1);
}

proof fn accepted_classes_are_verified(mapping: bool, stack: bool, tag: bool, author: bool)
    ensures
        ownership::u04::decision::assignment_admitted_spec(
            ownership::u04::decision::evidence_class_spec(mapping, stack, tag, author),
        ) ==> (mapping || stack),
{
    if !mapping && !stack {
        let class = ownership::u04::decision::evidence_class_spec(mapping, stack, tag, author);
        assert(ownership::u04::decision::EvidenceClass::evidence_class_rank_spec(class) == if tag {
            2u8
        } else if author {
            3u8
        } else {
            4u8
        });
        let class_rank = ownership::u04::decision::EvidenceClass::evidence_class_rank_spec(class);
        let verified_stack_rank = ownership::u04::decision::EvidenceClass::evidence_class_rank_spec(
            ownership::u04::decision::EvidenceClass::VerifiedStack,
        );
        assert(class_rank > verified_stack_rank);
        assert(!ownership::u04::decision::assignment_admitted_spec(class));
    }
}

proof fn every_evidence_rank_is_bounded(class: ownership::u04::decision::EvidenceClass)
    ensures
        ownership::u04::decision::EvidenceClass::evidence_class_rank_spec(class) <= 4,
{
    let rank = ownership::u04::decision::EvidenceClass::evidence_class_rank_spec(class);
    assert(rank <= 4);
}

proof fn missing_class_is_the_typed_missing_rank()
    ensures
        ownership::u04::decision::EvidenceClass::evidence_class_rank_spec(
            ownership::u04::decision::evidence_class_spec(false, false, false, false),
        ) == 4,
{
    let missing_class = ownership::u04::decision::evidence_class_spec(false, false, false, false);
    assert(missing_class == ownership::u04::decision::EvidenceClass::Missing);
    let missing_rank = ownership::u04::decision::EvidenceClass::evidence_class_rank_spec(
        ownership::u04::decision::EvidenceClass::Missing,
    );
    assert(missing_rank == 4);
}

fn main() {
}

} // verus!
