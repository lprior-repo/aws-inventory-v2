#[cfg(test)]
mod proof_tests {
    #[test]
    fn id_specific_verus_source_is_linked_to_the_real_waste_module() {
        let path = concat!(env!("CARGO_MANIFEST_DIR"), "/../../specs/verus/proofAiwRds01.rs");
        let source = std::fs::read_to_string(path).expect("wrds01 Verus proof source");
        assert!(source.contains("#[path = \"../../crates/assessment/src/waste/wrds01.rs\"]"));
        assert!(source.contains("fn witness_price_scope_is_bound_before_publication()"));
        assert!(source.contains("fn witness_price_authority_is_production_bound()"));
        assert!(source.contains("fn witness_low_cpu_headroom_only()"));
        assert!(source.contains("fn witness_missing_evidence_and_rate_are_not_assessed()"));
        assert!(source.contains("fn witness_active_counterexamples_and_boundaries()"));
    }
}
