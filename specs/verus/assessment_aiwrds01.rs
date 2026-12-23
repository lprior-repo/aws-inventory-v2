#[cfg(inventory_verus)]
use vstd::prelude::*;

#[cfg(test)]
mod proof_tests {
    #[test]
    fn id_specific_verus_source_is_linked_to_the_real_waste_module() {
        let path = concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/../../specs/verus/proofAiwRds01.rs"
        );
        let source = std::fs::read_to_string(path).expect("wrds01 Verus proof source");
        assert!(source.contains("#[path = \"../../crates/assessment/src/waste/wrds01.rs\"]"));
        assert!(source.contains("fn witness_low_cpu_headroom_only()"));
        assert!(source.contains("fn witness_low_cpu_cpu_p95_boundary_is_eligible()"));
        assert!(source.contains("fn witness_scalar_classifier_uses_unbound_test_rate()"));
        assert!(source.contains("fn witness_missing_evidence_and_rate_are_not_assessed()"));
        assert!(source.contains("fn witness_active_counterexamples_and_boundaries()"));
        assert!(source.contains("fn witness_conflicting_evidence_is_detected()"));
    }
}
