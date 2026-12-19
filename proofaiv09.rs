#![forbid(unsafe_code)]

#[path = "crates/assessment/src/maps/data/decision.rs"]
mod decision;
#[path = "crates/assessment/src/maps/data/relation.rs"]
mod relation;
#[path = "crates/assessment/src/maps/data/topology.rs"]
mod topology;

#[cfg(inventory_verus)]
use vstd::prelude::*;

#[cfg(inventory_verus)]
verus! {
    fn complete_relation_free_store_is_admitted() -> (result: bool)
        ensures result,
    {
        topology::isolated_topology_admitted(true, false)
    }

    fn partial_or_uncertain_relation_free_store_is_not_isolated() -> (result: bool)
        ensures result,
    {
        !topology::isolated_topology_admitted(false, false)
            && !topology::isolated_topology_admitted(true, true)
    }

    fn production_replication_projection_preserves_direction() -> (result: bool)
        ensures result,
    {
        let source_store = decision::is_data_store_kind("aws::efs::filesystem");
        let target_store = decision::is_data_store_kind("aws::efs::filesystem");
        let non_store = decision::is_data_store_kind(
            "aws::apionly::efsreplicationconfiguration"
        );
        let forward = relation::project_replication_edge(
            "REPLICATES_FROM", source_store, target_store, Some((11u8, 29u8))
        );
        let reversed = relation::project_replication_edge(
            "REPLICATES_FROM", source_store, target_store, Some((29u8, 11u8))
        );
        forward == Some((11u8, 29u8))
            && reversed == Some((29u8, 11u8))
            && relation::project_replication_edge(
                "REPLICATES_FROM", non_store, target_store, Some((11u8, 29u8))
            ).is_none()
            && relation::project_replication_edge(
                "REPLICATES_FROM", source_store, non_store, Some((11u8, 29u8))
            ).is_none()
            && relation::project_replication_edge(
                "REPLICATES_FROM", source_store, target_store, None::<(u8, u8)>
            ).is_none()
    }

    fn only_store_to_store_replication_is_admitted() -> (result: bool)
        ensures result,
    {
        relation::store_replication_admitted("REPLICATES_FROM", true, true)
            && !relation::store_replication_admitted("REPLICATES_FROM", false, true)
            && !relation::store_replication_admitted("REPLICATES_FROM", true, false)
            && !relation::store_replication_admitted("ACCESSES", true, true)
            && !relation::observed_data_edge_admitted("ACCESSES", true, true, false)
            && relation::observed_data_edge_admitted("ACCESSES", true, true, true)
            && relation::project_replication_edge(
                "REPLICATES_FROM", true, true, Some(17u8)
            ) == Some(17u8)
            && relation::project_replication_edge(
                "REPLICATES_FROM", false, true, Some(17u8)
            ).is_none()
            && relation::project_replication_edge(
                "REPLICATES_FROM", true, false, Some(17u8)
            ).is_none()
            && relation::project_replication_edge(
                "REPLICATES_FROM", true, true, None::<u8>
            ).is_none()
    }

    fn relation_classification_keeps_access_separate() -> (result: bool)
        ensures result,
    {
        relation::classify_data_relation("ACCESSES", true, false)
            == relation::ACCESS_RELATION
            && relation::classify_data_relation("REPLICATES_FROM", true, true)
                == relation::REPLICATION_RELATION
            && relation::classify_data_relation("USES_VOLUME", true, true) == 0
    }

    fn known_data_store_kinds_match_domain_classification() -> (result: bool)
        ensures result,
    {
        decision::is_data_store_kind("aws::efs::filesystem")
            && !decision::is_data_store_kind("aws::apionly::efsreplicationconfiguration")
    }

    fn only_observed_supported_edges_are_admitted(
        relation_name: &str,
        source_store: bool,
        target_store: bool,
        observed_edge: bool,
    ) -> (admitted: bool)
        ensures admitted == relation::observed_data_edge_admitted_spec(
            relation_name,
            source_store,
            target_store,
            observed_edge,
        ),
    {
        relation::observed_data_edge_admitted(
            relation_name,
            source_store,
            target_store,
            observed_edge,
        )
    }

    fn main() {
        let _ = complete_relation_free_store_is_admitted();
        let _ = partial_or_uncertain_relation_free_store_is_not_isolated();
        let _ = only_store_to_store_replication_is_admitted();
        let _ = production_replication_projection_preserves_direction();
        let _ = relation_classification_keeps_access_separate();
        let _ = known_data_store_kinds_match_domain_classification();
        let _ = only_observed_supported_edges_are_admitted(
            "ACCESSES",
            true,
            true,
            false,
        );
        let _ = only_observed_supported_edges_are_admitted(
            "ACCESSES",
            true,
            true,
            true,
        );
        let _ = only_observed_supported_edges_are_admitted(
            "REPLICATES_FROM",
            true,
            true,
            false,
        );
        let _ = only_observed_supported_edges_are_admitted(
            "REPLICATES_FROM",
            true,
            true,
            true,
        );
    }
}

#[cfg(flux)]
#[flux::sig(fn(coverage_complete: bool, uncertain: bool) -> bool[coverage_complete && !uncertain])]
fn production_isolation_decision(coverage_complete: bool, uncertain: bool) -> bool {
    topology::isolated_topology_admitted(coverage_complete, uncertain)
}

#[cfg(not(inventory_verus))]
fn main() {
    let _decisions = (
        topology::isolated_topology_admitted(true, false),
        topology::isolated_topology_admitted(false, false),
        topology::isolated_topology_admitted(true, true),
        relation::store_replication_admitted("REPLICATES_FROM", true, true),
        relation::store_replication_admitted("REPLICATES_FROM", false, true),
        relation::store_replication_admitted("REPLICATES_FROM", true, false),
        relation::classify_data_relation("ACCESSES", true, false),
        relation::classify_data_relation("USES_VOLUME", true, true),
        decision::is_data_store_kind("aws::efs::filesystem"),
        decision::is_data_store_kind("aws::apionly::efsreplicationconfiguration"),
        relation::observed_data_edge_admitted("ACCESSES", true, true, false),
        relation::observed_data_edge_admitted("ACCESSES", true, true, true),
        relation::observed_data_edge_admitted("REPLICATES_FROM", true, true, false),
        relation::observed_data_edge_admitted("REPLICATES_FROM", true, true, true),
    );
}
