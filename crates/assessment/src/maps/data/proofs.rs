use super::{relation, topology};

#[kani::proof]
fn complete_relation_free_store_isolated_only_without_uncertainty() {
    let coverage_complete: bool = kani::any();
    let uncertain: bool = kani::any();
    let isolated = topology::isolated_topology_admitted(coverage_complete, uncertain);
    assert_eq!(isolated, coverage_complete && !uncertain);
    kani::cover!(
        coverage_complete && !uncertain,
        "complete relation-free store is isolated"
    );
    kani::cover!(
        !coverage_complete && !uncertain,
        "partial relation-free store is unknown"
    );
    kani::cover!(
        coverage_complete && uncertain,
        "uncertainty prevents isolation"
    );
    kani::cover!(
        !coverage_complete && uncertain,
        "partial uncertain store remains unknown"
    );
}

#[kani::proof]
fn replication_requires_both_store_endpoints() {
    let source_store: bool = kani::any();
    let target_store: bool = kani::any();
    let admitted =
        relation::store_replication_admitted("REPLICATES_FROM", source_store, target_store);
    assert_eq!(admitted, source_store && target_store);
    assert_eq!(
        relation::classify_data_relation("REPLICATES_FROM", source_store, target_store)
            == relation::REPLICATION_RELATION,
        admitted,
    );
    kani::cover!(
        source_store && target_store,
        "both replication endpoints are stores"
    );
    kani::cover!(!source_store && target_store, "source is not a store");
    kani::cover!(source_store && !target_store, "target is not a store");
    kani::cover!(
        !source_store && !target_store,
        "neither endpoint is a store"
    );
}

#[kani::proof]
fn unobserved_data_relation_is_never_an_edge() {
    let source_store: bool = kani::any();
    let target_store: bool = kani::any();
    assert!(!relation::observed_data_edge_admitted(
        "ACCESSES",
        source_store,
        target_store,
        false,
    ));
    assert!(!relation::observed_data_edge_admitted(
        "REPLICATES_FROM",
        source_store,
        target_store,
        false,
    ));
    assert!(
        relation::observed_data_edge_admitted("ACCESSES", source_store, target_store, true,)
            == (source_store || target_store)
    );
    assert!(
        relation::observed_data_edge_admitted("REPLICATES_FROM", source_store, target_store, true,)
            == (source_store && target_store)
    );
    kani::cover!(
        source_store && target_store,
        "observed access and replication are admissible"
    );
    kani::cover!(
        source_store && !target_store,
        "observed access with non-store target"
    );
    kani::cover!(
        !source_store && target_store,
        "observed access with non-store source"
    );
}
