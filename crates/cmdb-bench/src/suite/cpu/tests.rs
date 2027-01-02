use super::{
    Case, CatalogOperation, Order, Position, Profile, RecordOperation, Shape, SuiteResult, cases,
    fixtures, graph, records, semantic,
};
use crate::suite::check;
use inventory_core::record::{MapRef, ValueRef};
use std::collections::BTreeSet;

#[test]
fn cpu_profiles_have_unique_stable_scenario_ids() -> SuiteResult {
    for profile in [
        Profile::Smoke,
        Profile::Standard,
        Profile::Full,
        Profile::Soak,
    ] {
        let first = cases(profile);
        check(
            first == cases(profile),
            "CPU case ordering changed on replay",
        )?;
        let ids = first
            .iter()
            .map(|case| case.metadata().id)
            .collect::<BTreeSet<_>>();
        check(ids.len() == first.len(), "duplicate CPU scenario IDs")?;
    }
    check(
        cases(Profile::Full).len() >= 1000,
        "full CPU matrix is too small",
    )?;
    check(
        cases(Profile::Soak).len() > cases(Profile::Full).len(),
        "soak must add CPU workloads",
    )?;
    Ok(())
}

#[test]
fn cpu_cases_roundtrip_without_accepting_unknown_fields() -> SuiteResult {
    for case in cases(Profile::Full) {
        let encoded = serde_json::to_vec(&case)?;
        check(
            case == serde_json::from_slice::<Case>(&encoded)?,
            "CPU case JSON did not roundtrip",
        )?;
    }
    check(
        serde_json::from_str::<Case>(r#"{"kind":"key_digest","id_bytes":32,"injected":true}"#)
            .is_err(),
        "CPU case accepted an unknown parameter",
    )?;
    Ok(())
}

#[test]
fn record_workloads_verify_every_operation_and_shape() -> SuiteResult {
    for shape in [Shape::Text, Shape::Mixed, Shape::Nested] {
        verify_record_shape(shape)?;
    }
    Ok(())
}

fn verify_record_shape(shape: Shape) -> SuiteResult {
    for fields in [1, 4, 64] {
        for payload in [0, 16] {
            verify_record_payload(shape, fields, payload)?;
        }
    }
    Ok(())
}

fn verify_record_payload(shape: Shape, fields: u16, payload: u16) -> SuiteResult {
    for operation in super::record_operations() {
        let result = records::run(operation, fields, payload, shape, 71)?;
        check(
            result.operations > 0 && result.checks > 0,
            "record workload omitted work or correctness checks",
        )?;
        check(
            result.latencies_ns.is_empty(),
            "record batches must not become request latency observations",
        )?;
    }
    Ok(())
}

#[test]
fn fixture_seed_changes_content_and_replays_exactly() -> SuiteResult {
    let first = fixtures::record(8, 32, Shape::Nested, 7)?;
    let replay = fixtures::record(8, 32, Shape::Nested, 7)?;
    let changed = fixtures::record(8, 32, Shape::Nested, 8)?;
    check(
        first.record.as_bytes() == replay.record.as_bytes(),
        "fixture seed replay changed record bytes",
    )?;
    check(
        first.record.as_bytes() != changed.record.as_bytes(),
        "different seeds produced identical record bytes",
    )?;
    let map = MapRef::from_bytes_bounded(first.record.as_bytes())?;
    check(
        ValueRef::Map(map).to_value()? == first.value,
        "fixture record differs from independently built value",
    )?;
    Ok(())
}

#[test]
fn record_builder_and_lookup_match_independent_owned_values() -> SuiteResult {
    for fields in [1, 8, 128] {
        records::builder(fields, 32, 17)?;
        for position in [
            Position::First,
            Position::Middle,
            Position::Last,
            Position::Missing,
        ] {
            records::lookup(fields, 32, position, 17)?;
        }
    }
    Ok(())
}

#[test]
fn invalid_cpu_inputs_fail_before_unbounded_work() {
    assert!(records::run(RecordOperation::Encode, 0, 16, Shape::Text, 0).is_err());
    assert!(records::run(RecordOperation::Hash, 513, 16, Shape::Text, 0).is_err());
    assert!(records::run(RecordOperation::Validate, 4, 4097, Shape::Nested, 0).is_err());
    assert!(semantic::run(&Case::KeyDigest { id_bytes: 0 }, 0).is_err());
    assert!(
        semantic::run(
            &Case::Tags {
                count: 101,
                value_chars: 0,
                order: Order::Sorted,
                unicode: false
            },
            0
        )
        .is_err()
    );
    assert!(
        semantic::run(
            &Case::Trust {
                statements: 65,
                principals: 4,
                encoded: true
            },
            0
        )
        .is_err()
    );
    assert!(
        graph::run(
            &Case::GraphEdges {
                edges: 1001,
                id_bytes: 32
            },
            0
        )
        .is_err()
    );
    #[cfg(feature = "desktop")]
    assert!(
        graph::run(
            &Case::Hierarchy {
                nodes: 4_000_001,
                accounts: 1,
                regions: 1
            },
            0
        )
        .is_err()
    );
}

#[test]
fn semantic_smoke_and_largest_policy_cases_pass_oracles() -> SuiteResult {
    for case in semantic::cases(Profile::Smoke) {
        let result = semantic::run(&case, 31)?;
        check(
            result.checks > 0,
            "semantic workload omitted correctness checks",
        )?;
    }
    for encoded in [false, true] {
        semantic::run(
            &Case::Trust {
                statements: 64,
                principals: 4,
                encoded,
            },
            31,
        )?;
    }
    Ok(())
}

#[test]
fn graph_queries_and_hierarchy_pass_independent_oracles() -> SuiteResult {
    for case in graph::cases(Profile::Smoke) {
        check(
            graph::run(&case, 19)?.checks > 0,
            "graph workload omitted correctness checks",
        )?;
    }
    graph::run(
        &Case::GraphEdges {
            edges: 1000,
            id_bytes: 16,
        },
        19,
    )?;
    #[cfg(feature = "desktop")]
    graph::run(
        &Case::Hierarchy {
            nodes: 4096,
            accounts: 16,
            regions: 3,
        },
        19,
    )?;
    graph::run(
        &Case::GraphNode {
            id_bytes: 1024,
            name_chars: 1024,
            escaping: true,
        },
        19,
    )?;
    Ok(())
}

#[test]
fn fast_cpu_batches_do_not_claim_request_latency_samples() -> SuiteResult {
    let result = super::measure(
        4,
        8,
        || Ok(7_u64),
        |result| {
            check(*result == 7, "CPU batch returned the wrong final value")?;
            Ok(1)
        },
    )?;
    check(result.operations == 4, "CPU batch operation count mismatch")?;
    check(result.bytes == 32, "CPU batch byte count mismatch")?;
    check(result.checks == 1, "CPU batch check count mismatch")?;
    check(
        result.latencies_ns.is_empty(),
        "CPU batch invented request latencies",
    )?;
    check(
        super::measure(0, 8, || Ok(()), |_| Ok(1)).is_err(),
        "CPU batch accepted zero iterations",
    )?;
    Ok(())
}

#[test]
fn catalogue_cpu_measurements_are_explicitly_whole_catalogue_batches() {
    for operation in [
        CatalogOperation::Decode,
        CatalogOperation::ExecutionIndex,
        CatalogOperation::LookupAll,
        CatalogOperation::LookupMisses,
        CatalogOperation::ConsumersByName,
        CatalogOperation::ConsumersById,
    ] {
        assert_eq!(Case::Catalog { operation }.metadata().unit, "batches");
    }
}
