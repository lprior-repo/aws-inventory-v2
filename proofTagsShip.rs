#![cfg_attr(inventory_verus, feature(proc_macro_hygiene))]

#[path = "crates/assessment/src/snapshot/s17/decision.rs"]
mod decision;

fn main() {}

#[cfg(inventory_verus)]
mod proof_driver {
    use super::decision::{
        self, EvidenceCoverage, EvidenceSelection, ProvenancedObservation, Source,
        TagReconciliation,
    };
    use vstd::prelude::*;

    verus! {
        pub fn strictly_newer_cross_sweep_selection_is_dedicated() {
            let selected = decision::select_evidence_in_sweep(
                true, true, true, false, 100, 101,
            );
            assert(selected == EvidenceSelection::Dedicated);
        }

        pub fn equal_time_dedicated_selection_requires_same_sweep(
            same_sweep: bool,
        ) {
            let selected = decision::select_evidence_in_sweep(
                true, true, true, same_sweep, 100, 100,
            );
            if same_sweep {
                assert(selected == EvidenceSelection::Dedicated);
            } else {
                assert(selected == EvidenceSelection::Listing);
            }
        }

        pub fn older_equal_time_selection_keeps_listing() {
            let selected = decision::select_evidence_in_sweep(
                true, true, true, false, 100, 100,
            );
            assert(selected == EvidenceSelection::Listing);
        }

        pub fn failed_tag_coverage_is_denied() {
            let selected = ProvenancedObservation {
                observation: 7_u64,
                provenance: decision::provenance(Source::Dedicated),
                coverage: EvidenceCoverage::Failed,
            };
            let result = decision::reconcile_observation(
                selected,
                EvidenceCoverage::Failed,
                None,
            );
            assert(match result {
                TagReconciliation::Denied(value) => value == 7_u64,
                _ => false,
            });
        }
    }
}
