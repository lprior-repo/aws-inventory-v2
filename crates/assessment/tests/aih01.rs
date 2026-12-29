#![allow(
    warnings,
    clippy::all,
    clippy::panic_in_result_fn,
    clippy::indexing_slicing,
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::arithmetic_side_effects,
    clippy::as_conversions,
    clippy::string_slice,
    clippy::panic,
    clippy::let_underscore_must_use,
    reason = "integration tests are checked for behavior, not production lint policy"
)]

#[path = "aih01/support.rs"]
mod support;

use inventory_assessment::history::h01::{
    Change, Comparability, Completeness, FieldChange, HistoryComparison, HistoryComparisonError,
    IdentityMismatch, MAX_HISTORY_OBSERVATIONS, SemanticValue, compare_snapshot_history,
    compare_snapshots, publish_snapshot_history,
};
use inventory_core::{
    catalog::runtime::RuntimeCatalog,
    inventory::{
        AccountId, Edge, EdgeSource, Observation, OperationId, Region, ScopeKey, ScopeOutcome,
        ServiceId,
    },
    record::{FieldId, ValueKind, selected_content_hash},
};
use inventory_fleet_core::Partition;
use minicbor::Decoder;
use std::collections::{BTreeMap, BTreeSet};
use support::{
    branch_scope, catalog, key, key_in, observation, observation_with_key, scope,
    scope_for_operation, scope_with_service, snapshot,
};

type TestResult = Result<(), Box<dyn std::error::Error>>;

fn semantic_text(value: &str) -> Result<SemanticValue, Box<dyn std::error::Error>> {
    let fingerprint = selected_content_hash(inventory_core::record::ValueRef::Text(value))?;
    Ok(SemanticValue {
        kind: ValueKind::Text,
        fingerprint: *fingerprint.as_bytes(),
    })
}

fn edge(
    from: &inventory_core::inventory::ResourceKey,
    to: &inventory_core::inventory::ResourceKey,
) -> Result<Edge, Box<dyn std::error::Error>> {
    Ok(Edge {
        from: from.clone(),
        to: to.clone(),
        relation: inventory_core::inventory::Relation::parse("attached-to")?,
        source: EdgeSource::Model,
    })
}

fn scope_in_region(region: &str) -> Result<ScopeKey, Box<dyn std::error::Error>> {
    Ok(ScopeKey::new(
        AccountId::parse("123456789012")?,
        Region::parse(region)?,
        ServiceId::parse("ec2")?,
        OperationId::parse("DescribeInstances")?,
        None,
    )?)
}

fn empty_complete_snapshot<'a>(
    partition: Partition,
    catalog: &RuntimeCatalog<'_>,
    region: &str,
    observations: &'a [Observation],
    edges: &'a [Edge],
) -> Result<inventory_assessment::history::h01::Snapshot<'a>, Box<dyn std::error::Error>> {
    snapshot(
        partition,
        catalog,
        BTreeSet::from([scope_in_region(region)?]),
        ScopeOutcome::Complete,
        observations,
        edges,
        Completeness::Complete,
        BTreeMap::new(),
        Completeness::Complete,
    )
}

fn changed_field_comparison(
    resource: inventory_core::inventory::ResourceKey,
    field: FieldId,
    before: &str,
    after: &str,
    scope: ScopeKey,
) -> Result<HistoryComparison, Box<dyn std::error::Error>> {
    Ok(HistoryComparison {
        comparability: Comparability::Comparable,
        resources: Vec::new(),
        fields: vec![FieldChange {
            resource,
            field,
            change: Change::Changed(semantic_text(before)?, semantic_text(after)?),
        }],
        edges: Vec::new(),
        fields_compared: BTreeSet::from([field]),
        scope_fields_compared: BTreeMap::from([(scope, BTreeSet::from([field]))]),
    })
}

fn assert_history_publication_sequence(
    catalog: &RuntimeCatalog<'_>,
    snapshots: &[inventory_assessment::history::h01::Snapshot<'_>],
    first_pair: &[inventory_assessment::history::h01::Snapshot<'_>],
    recovery_pair: &[inventory_assessment::history::h01::Snapshot<'_>],
    expected_first: &HistoryComparison,
    expected_recovery: &HistoryComparison,
) -> TestResult {
    let mut published = None;
    publish_snapshot_history(first_pair, catalog, &mut published)?;
    assert_eq!(published, Some(vec![expected_first.clone()]));
    assert!(matches!(
        publish_snapshot_history(snapshots, catalog, &mut published),
        Err(HistoryComparisonError::IncompatiblePair {
            base_index: 1,
            reason: IdentityMismatch::Partition,
        })
    ));
    assert_eq!(published, None);
    assert_eq!(
        compare_snapshot_history(first_pair, catalog)?,
        vec![expected_first.clone()]
    );
    assert_eq!(
        compare_snapshot_history(recovery_pair, catalog)?,
        vec![expected_recovery.clone()]
    );
    publish_snapshot_history(recovery_pair, catalog, &mut published)?;
    assert_eq!(published, Some(vec![expected_recovery.clone()]));
    Ok(())
}

fn assert_history_comparison_results(
    catalog: &RuntimeCatalog<'_>,
    first: &inventory_assessment::history::h01::Snapshot<'_>,
    second: &inventory_assessment::history::h01::Snapshot<'_>,
    recovery: &[inventory_assessment::history::h01::Snapshot<'_>; 2],
    common_field: FieldId,
    expected_first: &HistoryComparison,
    expected_recovery: &HistoryComparison,
) -> TestResult {
    let first_projection = compare_snapshot_history(&[first.clone(), second.clone()], catalog)?;
    let published_pair = first_projection
        .first()
        .ok_or("missing accepted adjacent comparison")?;
    assert_eq!(published_pair, expected_first);
    assert_eq!(
        first_projection.first().map(|comparison| comparison
            .fields_compared
            .iter()
            .copied()
            .collect::<Vec<_>>()),
        Some(vec![common_field])
    );
    assert_eq!(
        first_projection
            .first()
            .and_then(|comparison| comparison.fields.first()),
        Some(&FieldChange {
            resource: key_in("123456789012", "us-east-1", "AWS::EC2::Instance", "stable",)?,
            field: common_field,
            change: Change::Changed(semantic_text("first")?, semantic_text("second")?),
        })
    );
    let recovery_projection = compare_snapshot_history(recovery, catalog)?;
    let published_recovery = recovery_projection
        .first()
        .ok_or("missing recovered adjacent comparison")?;
    assert_eq!(published_recovery, expected_recovery);
    assert_eq!(
        published_recovery.fields.first(),
        Some(&FieldChange {
            resource: key_in(
                "123456789012",
                "us-gov-west-1",
                "AWS::EC2::Instance",
                "stable",
            )?,
            field: common_field,
            change: Change::Changed(semantic_text("third")?, semantic_text("fourth")?),
        })
    );
    Ok(())
}

fn empty_comparison(reason: IdentityMismatch) -> HistoryComparison {
    HistoryComparison {
        comparability: Comparability::Incompatible(reason),
        resources: Vec::new(),
        fields: Vec::new(),
        edges: Vec::new(),
        fields_compared: BTreeSet::new(),
        scope_fields_compared: BTreeMap::new(),
    }
}

fn alternate_runtime_catalog_bytes(
    catalog: &RuntimeCatalog<'_>,
) -> Result<Vec<u8>, Box<dyn std::error::Error>> {
    let source = catalog.raw_bytes();
    let mut decoder = Decoder::new(source);
    let root_fields = decoder.map()?.ok_or("runtime catalog root is indefinite")?;
    let mut digest_offset = None;
    for _ in 0..root_fields {
        if decoder.u32()? != 60_000 {
            decoder.skip()?;
            continue;
        }
        let extension_fields = decoder.map()?.ok_or("runtime extension is indefinite")?;
        for _ in 0..extension_fields {
            if decoder.u32()? != 7 {
                decoder.skip()?;
                continue;
            }
            let provenance_fields = decoder.map()?.ok_or("runtime provenance is indefinite")?;
            for _ in 0..provenance_fields {
                if decoder.u32()? != 4 {
                    decoder.skip()?;
                    continue;
                }
                let digest = decoder.bytes()?;
                if digest.len() != 32 {
                    return Err("runtime catalog fixture has an invalid source digest".into());
                }
                digest_offset = Some(
                    decoder
                        .position()
                        .checked_sub(digest.len())
                        .ok_or("runtime catalog source digest offset underflow")?,
                );
            }
        }
    }
    let mut alternate = source.to_vec();
    let digest_byte = alternate
        .get_mut(digest_offset.ok_or("runtime catalog source digest is missing")?)
        .ok_or("runtime catalog source digest offset is invalid")?;
    *digest_byte = u8::from(*digest_byte == 0);
    Ok(alternate)
}

#[test]
fn aggregate_field_comparison_limit_accepts_boundary_and_rejects_overflow() -> TestResult {
    let catalog = catalog()?;
    let selected_scope = scope()?;
    let mut observations = Vec::with_capacity(MAX_HISTORY_OBSERVATIONS);
    let before_fields = (2..=17).map(|field| (field, "before")).collect::<Vec<_>>();
    for index in 0..MAX_HISTORY_OBSERVATIONS {
        let id = format!("resource-{index:05}");
        let current_fields = if index == 0 {
            before_fields.as_slice()
        } else {
            &[]
        };
        observations.push(observation(&id, current_fields)?);
    }
    let no_observations: [Observation; 0] = [];
    let no_edges: [Edge; 0] = [];
    let mut sixteen_fields = BTreeMap::new();
    let mut seventeen_fields = BTreeMap::new();
    for value in 2..=18 {
        let field = FieldId::new(value)?;
        seventeen_fields.insert(field, Completeness::Complete);
        if value <= 17 {
            sixteen_fields.insert(field, Completeness::Complete);
        }
    }
    let absent_field = FieldId::new(19)?;
    sixteen_fields.insert(absent_field, Completeness::Complete);
    let mut base = snapshot(
        Partition::Aws,
        &catalog,
        BTreeSet::from([selected_scope.clone()]),
        ScopeOutcome::Complete,
        &observations,
        &no_edges,
        Completeness::Complete,
        sixteen_fields.clone(),
        Completeness::Complete,
    )?;
    let mut head = snapshot(
        Partition::Aws,
        &catalog,
        BTreeSet::from([selected_scope.clone()]),
        ScopeOutcome::Complete,
        &no_observations,
        &no_edges,
        Completeness::Complete,
        sixteen_fields,
        Completeness::Complete,
    )?;
    base.scope_field_completeness
        .values_mut()
        .for_each(|fields| {
            fields.remove(&absent_field);
        });
    head.scope_field_completeness
        .values_mut()
        .for_each(|fields| {
            fields.remove(&absent_field);
        });
    let over_limit_base = snapshot(
        Partition::Aws,
        &catalog,
        BTreeSet::from([selected_scope.clone()]),
        ScopeOutcome::Complete,
        &observations,
        &no_edges,
        Completeness::Complete,
        seventeen_fields.clone(),
        Completeness::Complete,
    )?;
    let over_limit_head = snapshot(
        Partition::Aws,
        &catalog,
        BTreeSet::from([selected_scope]),
        ScopeOutcome::Complete,
        &no_observations,
        &no_edges,
        Completeness::Complete,
        seventeen_fields,
        Completeness::Complete,
    )?;

    let accepted = compare_snapshots(&base, &head, &catalog, &catalog);
    assert_eq!(accepted.comparability, Comparability::Comparable);
    assert_eq!(accepted.fields_compared.len(), 16);
    assert_eq!(
        accepted.fields,
        (2..=17)
            .map(|value| {
                Ok(FieldChange {
                    resource: key("resource-00000")?,
                    field: FieldId::new(value)?,
                    change: Change::Removed(semantic_text("before")?),
                })
            })
            .collect::<Result<Vec<_>, Box<dyn std::error::Error>>>()?
    );
    assert_eq!(accepted.resources.len(), MAX_HISTORY_OBSERVATIONS);
    assert_eq!(
        accepted.resources.first(),
        Some(&Change::Removed(key("resource-00000")?))
    );
    assert_eq!(
        accepted.resources.last(),
        Some(&Change::Removed(key("resource-16383")?))
    );
    assert!(accepted.edges.is_empty());

    assert_eq!(
        compare_snapshots(&over_limit_base, &over_limit_head, &catalog, &catalog),
        empty_comparison(IdentityMismatch::Limit)
    );
    assert_eq!(
        compare_snapshots(&base, &head, &catalog, &catalog),
        accepted
    );
    Ok(())
}

#[test]
fn complete_scope_compares_deltas_and_rejects_partition_then_replays_exactly() -> TestResult {
    let catalog = catalog()?;
    let selected_scope = scope()?;
    let field = FieldId::new(2)?;
    let base_shared = observation("i-shared", &[(2, "before")])?;
    let head_shared = observation("i-shared", &[(2, "after")])?;
    let base_removed = observation("z-removed", &[])?;
    let head_added = observation("a-added", &[])?;
    let base_observations = [base_shared, base_removed];
    let head_observations = [head_shared, head_added];
    let base_edges = [edge(
        base_observations[0].key(),
        base_observations[1].key(),
    )?];
    let head_edges = [edge(
        head_observations[0].key(),
        head_observations[1].key(),
    )?];
    let fields = BTreeMap::from([(field, Completeness::Complete)]);
    let base = snapshot(
        Partition::Aws,
        &catalog,
        BTreeSet::from([selected_scope.clone()]),
        ScopeOutcome::Complete,
        &base_observations,
        &base_edges,
        Completeness::Complete,
        fields.clone(),
        Completeness::Complete,
    )?;
    let head = snapshot(
        Partition::Aws,
        &catalog,
        BTreeSet::from([selected_scope]),
        ScopeOutcome::Complete,
        &head_observations,
        &head_edges,
        Completeness::Complete,
        fields,
        Completeness::Complete,
    )?;

    let accepted = compare_snapshots(&base, &head, &catalog, &catalog);
    assert_eq!(accepted.comparability, Comparability::Comparable);
    assert_eq!(
        compare_snapshot_history(&[base.clone(), head.clone()], &catalog)?,
        vec![accepted.clone()]
    );
    assert_eq!(
        accepted.resources,
        vec![
            Change::Added(key("a-added")?),
            Change::Removed(key("z-removed")?),
        ]
    );
    assert_eq!(
        accepted.fields,
        vec![FieldChange {
            resource: key("i-shared")?,
            field,
            change: Change::Changed(semantic_text("before")?, semantic_text("after")?),
        }]
    );
    assert_eq!(
        accepted.edges,
        vec![
            Change::Removed(base_edges[0].clone()),
            Change::Added(head_edges[0].clone()),
        ]
    );
    assert_eq!(accepted.fields_compared, BTreeSet::from([field]));

    let mut different_partition = head.clone();
    different_partition.partition = Partition::AwsUsGov;
    assert_eq!(
        compare_snapshots(&base, &different_partition, &catalog, &catalog),
        empty_comparison(IdentityMismatch::Partition)
    );
    assert_eq!(
        compare_snapshots(&base, &head, &catalog, &catalog),
        accepted
    );

    Ok(())
}

#[test]
fn distinct_runtime_catalogs_reject_matching_snapshot_digests_without_deltas() -> TestResult {
    let catalog = catalog()?;
    let alternate_bytes = alternate_runtime_catalog_bytes(&catalog)?;
    let alternate_catalog = RuntimeCatalog::from_bytes(&alternate_bytes)?;
    assert_ne!(catalog.source_digest(), alternate_catalog.source_digest());

    let selected_scope = scope()?;
    let no_observations: [Observation; 0] = [];
    let no_edges: [Edge; 0] = [];
    let head_observations = [observation("added", &[])?];
    let base = snapshot(
        Partition::Aws,
        &catalog,
        BTreeSet::from([selected_scope.clone()]),
        ScopeOutcome::Complete,
        &no_observations,
        &no_edges,
        Completeness::Complete,
        BTreeMap::new(),
        Completeness::Complete,
    )?;
    let head = snapshot(
        Partition::Aws,
        &catalog,
        BTreeSet::from([selected_scope.clone()]),
        ScopeOutcome::Complete,
        &head_observations,
        &no_edges,
        Completeness::Complete,
        BTreeMap::new(),
        Completeness::Complete,
    )?;
    let alternate_head = snapshot(
        Partition::Aws,
        &alternate_catalog,
        BTreeSet::from([selected_scope]),
        ScopeOutcome::Complete,
        &head_observations,
        &no_edges,
        Completeness::Complete,
        BTreeMap::new(),
        Completeness::Complete,
    )?;
    assert_eq!(base.catalog_digest, *catalog.source_digest());
    assert_eq!(head.catalog_digest, *catalog.source_digest());
    assert_eq!(
        alternate_head.catalog_digest,
        *alternate_catalog.source_digest()
    );

    let accepted = compare_snapshots(&base, &head, &catalog, &catalog);
    let rejected = compare_snapshots(&base, &alternate_head, &catalog, &alternate_catalog);
    assert_eq!(accepted.comparability, Comparability::Comparable);
    assert_eq!(accepted.resources, vec![Change::Added(key("added")?)]);
    assert!(accepted.fields.is_empty());
    assert!(accepted.edges.is_empty());
    assert_eq!(rejected, empty_comparison(IdentityMismatch::Catalog));
    assert_eq!(
        compare_snapshots(&base, &head, &catalog, &catalog),
        accepted
    );
    Ok(())
}

#[test]
fn out_of_scope_observations_are_rejected_and_valid_comparison_recovers() -> TestResult {
    let catalog = catalog()?;
    let selected_scope = scope()?;
    let edges: [Edge; 0] = [];
    let no_observations: [Observation; 0] = [];
    let base = snapshot(
        Partition::Aws,
        &catalog,
        BTreeSet::from([selected_scope.clone()]),
        ScopeOutcome::Complete,
        &no_observations,
        &edges,
        Completeness::Complete,
        BTreeMap::new(),
        Completeness::Complete,
    )?;
    let valid_observations = [observation("i-valid", &[])?];
    let valid = snapshot(
        Partition::Aws,
        &catalog,
        BTreeSet::from([selected_scope]),
        ScopeOutcome::Complete,
        &valid_observations,
        &edges,
        Completeness::Complete,
        BTreeMap::new(),
        Completeness::Complete,
    )?;
    let accepted = compare_snapshots(&base, &valid, &catalog, &catalog);
    assert_eq!(accepted.comparability, Comparability::Comparable);
    assert_eq!(accepted.resources, vec![Change::Added(key("i-valid")?)]);

    for outside in [
        key_in(
            "210987654321",
            "us-east-1",
            "AWS::EC2::Instance",
            "i-other-account",
        )?,
        key_in(
            "123456789012",
            "us-west-2",
            "AWS::EC2::Instance",
            "i-other-region",
        )?,
        key_in(
            "123456789012",
            "us-east-1",
            "AWS::S3::Bucket",
            "bucket-other-service",
        )?,
    ] {
        let observations = [observation_with_key(outside, &[])?];
        let mut invalid_head = valid.clone();
        invalid_head.observations = &observations;
        assert_eq!(
            compare_snapshots(&base, &invalid_head, &catalog, &catalog),
            empty_comparison(IdentityMismatch::ScopeSelection)
        );
        let mut invalid_base = base.clone();
        invalid_base.observations = &observations;
        assert_eq!(
            compare_snapshots(&invalid_base, &valid, &catalog, &catalog),
            empty_comparison(IdentityMismatch::ScopeSelection)
        );
        assert_eq!(
            compare_snapshots(&base, &valid, &catalog, &catalog),
            accepted
        );
    }
    Ok(())
}

#[test]
fn edge_sources_must_be_in_scope_but_cross_account_targets_remain_valid() -> TestResult {
    let catalog = catalog()?;
    let selected_scope = scope()?;
    let no_edges: [Edge; 0] = [];
    let observations = [observation("i-source", &[])?];
    let valid = snapshot(
        Partition::Aws,
        &catalog,
        BTreeSet::from([selected_scope.clone()]),
        ScopeOutcome::Complete,
        &observations,
        &no_edges,
        Completeness::Complete,
        BTreeMap::new(),
        Completeness::Complete,
    )?;
    let empty_observations: [Observation; 0] = [];
    let base = snapshot(
        Partition::Aws,
        &catalog,
        BTreeSet::from([selected_scope.clone()]),
        ScopeOutcome::Complete,
        &empty_observations,
        &no_edges,
        Completeness::Complete,
        BTreeMap::new(),
        Completeness::Complete,
    )?;
    let accepted = compare_snapshots(&base, &valid, &catalog, &catalog);
    assert_eq!(accepted.comparability, Comparability::Comparable);

    for outside_source in [
        key_in(
            "210987654321",
            "us-east-1",
            "AWS::EC2::Instance",
            "i-other-account",
        )?,
        key_in(
            "123456789012",
            "us-west-2",
            "AWS::EC2::Instance",
            "i-other-region",
        )?,
        key_in(
            "123456789012",
            "us-east-1",
            "AWS::S3::Bucket",
            "bucket-other-service",
        )?,
    ] {
        let outside_source_edges = [edge(&outside_source, observations[0].key())?];
        let mut invalid_head = valid.clone();
        invalid_head.edges = &outside_source_edges;
        assert_eq!(
            compare_snapshots(&base, &invalid_head, &catalog, &catalog),
            empty_comparison(IdentityMismatch::ScopeSelection)
        );
        let mut invalid_base = base.clone();
        invalid_base.edges = &outside_source_edges;
        assert_eq!(
            compare_snapshots(&invalid_base, &valid, &catalog, &catalog),
            empty_comparison(IdentityMismatch::ScopeSelection)
        );
        assert_eq!(
            compare_snapshots(&base, &valid, &catalog, &catalog),
            accepted
        );
    }

    let cross_account_target = key_in(
        "210987654321",
        "us-east-1",
        "AWS::EC2::Instance",
        "i-cross-account-target",
    )?;
    let cross_account_edges = [edge(observations[0].key(), &cross_account_target)?];
    let cross_account_head = snapshot(
        Partition::Aws,
        &catalog,
        BTreeSet::from([selected_scope]),
        ScopeOutcome::Complete,
        &observations,
        &cross_account_edges,
        Completeness::Complete,
        BTreeMap::new(),
        Completeness::Complete,
    )?;
    let cross_account = compare_snapshots(&base, &cross_account_head, &catalog, &catalog);
    assert_eq!(cross_account.comparability, Comparability::Comparable);
    assert_eq!(
        cross_account.edges,
        vec![Change::Added(cross_account_edges[0].clone())]
    );
    Ok(())
}

#[test]
fn partial_base_does_not_invent_additions_and_reversal_reports_uncertain_removal() -> TestResult {
    let catalog = catalog()?;
    let selected_scope = scope()?;
    let field = FieldId::new(2)?;
    let base_shared = observation("i-shared", &[(2, "before")])?;
    let head_shared = observation("i-shared", &[(2, "after")])?;
    let possibly_added = observation("i-possibly-added", &[(2, "unobserved-before")])?;
    let base_observations = [base_shared];
    let head_observations = [head_shared, possibly_added];
    let edges: [Edge; 0] = [];
    let fields = BTreeMap::from([(field, Completeness::Complete)]);
    let base = snapshot(
        Partition::Aws,
        &catalog,
        BTreeSet::from([selected_scope.clone()]),
        ScopeOutcome::Partial,
        &base_observations,
        &edges,
        Completeness::Partial,
        fields.clone(),
        Completeness::Partial,
    )?;
    let head = snapshot(
        Partition::Aws,
        &catalog,
        BTreeSet::from([selected_scope]),
        ScopeOutcome::Complete,
        &head_observations,
        &edges,
        Completeness::Complete,
        fields,
        Completeness::Complete,
    )?;

    let forward = compare_snapshots(&base, &head, &catalog, &catalog);
    assert_eq!(forward.comparability, Comparability::Comparable);
    assert!(
        !forward
            .resources
            .iter()
            .any(|change| { matches!(change, Change::Added(_) | Change::Removed(_)) })
    );
    assert_eq!(
        forward.fields,
        vec![FieldChange {
            resource: key("i-shared")?,
            field,
            change: Change::Changed(semantic_text("before")?, semantic_text("after")?),
        }]
    );
    assert!(forward.edges.is_empty());

    let reversed = compare_snapshots(&head, &base, &catalog, &catalog);
    assert_eq!(reversed.comparability, Comparability::Comparable);
    assert_eq!(
        reversed.resources,
        vec![Change::UncertainRemoval(key("i-possibly-added")?)]
    );
    assert!(
        !reversed
            .fields
            .iter()
            .any(|change| { matches!(&change.change, Change::Added(_) | Change::Removed(_)) })
    );
    assert!(reversed.fields.contains(&FieldChange {
        resource: key("i-possibly-added")?,
        field,
        change: Change::UncertainRemoval(semantic_text("unobserved-before")?),
    }));
    assert!(reversed.fields.contains(&FieldChange {
        resource: key("i-shared")?,
        field,
        change: Change::Changed(semantic_text("after")?, semantic_text("before")?),
    }));
    Ok(())
}

#[test]
fn resource_deltas_follow_base_and_head_completeness_directions() -> TestResult {
    let catalog = catalog()?;
    let selected_scope = scope()?;
    let field = FieldId::new(2)?;
    let removed_field = FieldId::new(3)?;
    let added_field = FieldId::new(4)?;
    let base_observations = [
        observation("a-base-only", &[(2, "removed")])?,
        observation("c-unchanged", &[(2, "same")])?,
        observation("d-changed", &[(2, "before"), (3, "field-removed")])?,
    ];
    let head_observations = [
        observation("b-head-only", &[(2, "added")])?,
        observation("c-unchanged", &[(2, "same")])?,
        observation("d-changed", &[(2, "after"), (4, "field-added")])?,
    ];
    let edges: [Edge; 0] = [];
    let field_completeness = BTreeMap::from([
        (field, Completeness::Complete),
        (removed_field, Completeness::Complete),
        (added_field, Completeness::Complete),
    ]);
    let completeness = [
        Completeness::Complete,
        Completeness::Partial,
        Completeness::Unavailable,
    ];

    for base_status in completeness {
        for head_status in completeness {
            let base_scope = if base_status == Completeness::Partial {
                ScopeOutcome::Partial
            } else {
                ScopeOutcome::Complete
            };
            let head_scope = if head_status == Completeness::Partial {
                ScopeOutcome::Partial
            } else {
                ScopeOutcome::Complete
            };
            let base = snapshot(
                Partition::Aws,
                &catalog,
                BTreeSet::from([selected_scope.clone()]),
                base_scope,
                &base_observations,
                &edges,
                base_status,
                field_completeness.clone(),
                Completeness::Complete,
            )?;
            let head = snapshot(
                Partition::Aws,
                &catalog,
                BTreeSet::from([selected_scope.clone()]),
                head_scope,
                &head_observations,
                &edges,
                head_status,
                field_completeness.clone(),
                Completeness::Complete,
            )?;

            let comparison = compare_snapshots(&base, &head, &catalog, &catalog);
            if base_status == Completeness::Unavailable || head_status == Completeness::Unavailable
            {
                assert_eq!(
                    comparison,
                    empty_comparison(IdentityMismatch::SnapshotCompleteness)
                );
                continue;
            }

            assert_eq!(comparison.comparability, Comparability::Comparable);
            let base_complete = base_status == Completeness::Complete;
            let head_complete = head_status == Completeness::Complete;
            let mut expected_resources = if head_complete {
                vec![Change::Removed(key("a-base-only")?)]
            } else {
                vec![Change::UncertainRemoval(key("a-base-only")?)]
            };
            if base_complete {
                expected_resources.push(Change::Added(key("b-head-only")?));
            }
            assert_eq!(comparison.resources, expected_resources);

            let mut expected_fields = vec![FieldChange {
                resource: key("a-base-only")?,
                field,
                change: if head_complete {
                    Change::Removed(semantic_text("removed")?)
                } else {
                    Change::UncertainRemoval(semantic_text("removed")?)
                },
            }];
            expected_fields.push(FieldChange {
                resource: key("d-changed")?,
                field,
                change: Change::Changed(semantic_text("before")?, semantic_text("after")?),
            });
            expected_fields.push(FieldChange {
                resource: key("d-changed")?,
                field: removed_field,
                change: Change::Removed(semantic_text("field-removed")?),
            });
            expected_fields.push(FieldChange {
                resource: key("d-changed")?,
                field: added_field,
                change: Change::Added(semantic_text("field-added")?),
            });
            assert_eq!(comparison.fields, expected_fields);
        }
    }
    Ok(())
}

#[test]
fn empty_base_is_distinct_from_partial_or_unavailable_evidence() -> TestResult {
    let catalog = catalog()?;
    let selected_scope = scope()?;
    let observations: [Observation; 0] = [];
    let head_observations = [observation("i-present", &[])?];
    let edges: [Edge; 0] = [];
    let completeness = [
        Completeness::Complete,
        Completeness::Partial,
        Completeness::Unavailable,
    ];

    for base_status in completeness {
        let scope_outcome = if base_status == Completeness::Partial {
            ScopeOutcome::Partial
        } else {
            ScopeOutcome::Complete
        };
        let base = snapshot(
            Partition::Aws,
            &catalog,
            BTreeSet::from([selected_scope.clone()]),
            scope_outcome,
            &observations,
            &edges,
            base_status,
            BTreeMap::new(),
            Completeness::Complete,
        )?;
        let head = snapshot(
            Partition::Aws,
            &catalog,
            BTreeSet::from([selected_scope.clone()]),
            ScopeOutcome::Complete,
            &head_observations,
            &edges,
            Completeness::Complete,
            BTreeMap::new(),
            Completeness::Complete,
        )?;

        let comparison = compare_snapshots(&base, &head, &catalog, &catalog);
        match base_status {
            Completeness::Complete => {
                assert_eq!(comparison.comparability, Comparability::Comparable);
                assert_eq!(comparison.resources, vec![Change::Added(key("i-present")?)]);
            }
            Completeness::Partial => {
                assert_eq!(comparison.comparability, Comparability::Comparable);
                assert!(comparison.resources.is_empty());
            }
            Completeness::Unavailable => assert_eq!(
                comparison,
                empty_comparison(IdentityMismatch::SnapshotCompleteness)
            ),
        }
        assert!(comparison.fields.is_empty());
        assert!(comparison.edges.is_empty());
    }
    Ok(())
}

#[test]
fn field_and_edge_deltas_require_complete_evidence_in_both_directions() -> TestResult {
    let catalog = catalog()?;
    let selected_scope = scope()?;
    let field = FieldId::new(2)?;
    let stable_field = FieldId::new(3)?;
    let base_observations = [observation(
        "i-shared",
        &[(2, "before"), (3, "stable-before")],
    )?];
    let head_observations = [observation(
        "i-shared",
        &[(2, "after"), (3, "stable-after")],
    )?];
    let no_edges: [Edge; 0] = [];
    let base_edges = [
        edge(&key("i-base-from")?, &key("i-base-to")?)?,
        edge(&key("i-stable-from")?, &key("i-stable-to")?)?,
    ];
    let head_edges = [
        edge(&key("i-head-from")?, &key("i-head-to")?)?,
        edge(&key("i-stable-from")?, &key("i-stable-to")?)?,
    ];
    let completeness = [
        Completeness::Complete,
        Completeness::Partial,
        Completeness::Unavailable,
    ];

    for base_status in completeness {
        for head_status in completeness {
            let base = snapshot(
                Partition::Aws,
                &catalog,
                BTreeSet::from([selected_scope.clone()]),
                ScopeOutcome::Complete,
                &base_observations,
                &no_edges,
                Completeness::Complete,
                BTreeMap::from([(field, base_status), (stable_field, Completeness::Complete)]),
                Completeness::Complete,
            )?;
            let head = snapshot(
                Partition::Aws,
                &catalog,
                BTreeSet::from([selected_scope.clone()]),
                ScopeOutcome::Complete,
                &head_observations,
                &no_edges,
                Completeness::Complete,
                BTreeMap::from([(field, head_status), (stable_field, Completeness::Complete)]),
                Completeness::Complete,
            )?;
            let comparison = compare_snapshots(&base, &head, &catalog, &catalog);
            assert_eq!(comparison.comparability, Comparability::Comparable);
            assert_eq!(
                comparison.fields_compared,
                if base_status == Completeness::Complete && head_status == Completeness::Complete {
                    BTreeSet::from([field, stable_field])
                } else {
                    BTreeSet::from([stable_field])
                }
            );
            let mut expected_fields = Vec::new();
            if base_status == Completeness::Complete && head_status == Completeness::Complete {
                expected_fields.push(FieldChange {
                    resource: key("i-shared")?,
                    field,
                    change: Change::Changed(semantic_text("before")?, semantic_text("after")?),
                });
            }
            expected_fields.push(FieldChange {
                resource: key("i-shared")?,
                field: stable_field,
                change: Change::Changed(
                    semantic_text("stable-before")?,
                    semantic_text("stable-after")?,
                ),
            });
            assert_eq!(comparison.fields, expected_fields);

            let base_with_edges = snapshot(
                Partition::Aws,
                &catalog,
                BTreeSet::from([selected_scope.clone()]),
                ScopeOutcome::Complete,
                &base_observations,
                &base_edges,
                Completeness::Complete,
                BTreeMap::from([(stable_field, Completeness::Complete)]),
                base_status,
            )?;
            let head_with_edges = snapshot(
                Partition::Aws,
                &catalog,
                BTreeSet::from([selected_scope.clone()]),
                ScopeOutcome::Complete,
                &head_observations,
                &head_edges,
                Completeness::Complete,
                BTreeMap::from([(stable_field, Completeness::Complete)]),
                head_status,
            )?;
            let edge_comparison =
                compare_snapshots(&base_with_edges, &head_with_edges, &catalog, &catalog);
            assert_eq!(edge_comparison.comparability, Comparability::Comparable);
            assert_eq!(
                edge_comparison.fields_compared,
                BTreeSet::from([stable_field])
            );
            assert_eq!(
                edge_comparison.fields,
                vec![FieldChange {
                    resource: key("i-shared")?,
                    field: stable_field,
                    change: Change::Changed(
                        semantic_text("stable-before")?,
                        semantic_text("stable-after")?,
                    ),
                }]
            );
            if base_status == Completeness::Complete && head_status == Completeness::Complete {
                assert_eq!(
                    edge_comparison.edges,
                    vec![
                        Change::Removed(base_edges[0].clone()),
                        Change::Added(head_edges[0].clone()),
                    ]
                );
            } else {
                assert!(edge_comparison.edges.is_empty());
            }
        }
    }
    Ok(())
}

#[test]
fn unknown_scope_outcomes_are_rejected_from_either_snapshot() -> TestResult {
    let catalog = catalog()?;
    let selected_scope = scope()?;
    let observations: [Observation; 0] = [];
    let edges: [Edge; 0] = [];
    let unknown_outcomes = [
        ScopeOutcome::Inaccessible,
        ScopeOutcome::Unsupported,
        ScopeOutcome::Failed,
        ScopeOutcome::Unobserved,
    ];
    let complete = snapshot(
        Partition::Aws,
        &catalog,
        BTreeSet::from([selected_scope.clone()]),
        ScopeOutcome::Complete,
        &observations,
        &edges,
        Completeness::Complete,
        BTreeMap::new(),
        Completeness::Complete,
    )?;

    for outcome in unknown_outcomes {
        let unknown = snapshot(
            Partition::Aws,
            &catalog,
            BTreeSet::from([selected_scope.clone()]),
            outcome,
            &observations,
            &edges,
            Completeness::Complete,
            BTreeMap::new(),
            Completeness::Complete,
        )?;
        assert_eq!(
            compare_snapshots(&unknown, &complete, &catalog, &catalog),
            empty_comparison(IdentityMismatch::SnapshotCompleteness)
        );
        assert_eq!(
            compare_snapshots(&complete, &unknown, &catalog, &catalog),
            empty_comparison(IdentityMismatch::SnapshotCompleteness)
        );
        assert_eq!(
            compare_snapshots(&unknown, &unknown, &catalog, &catalog),
            empty_comparison(IdentityMismatch::SnapshotCompleteness)
        );
    }
    Ok(())
}

#[test]
fn field_comparison_intersects_complete_fields_at_adjacent_and_maximum_ids() -> TestResult {
    let catalog = catalog()?;
    let selected_scope = scope()?;
    let adjacent = FieldId::new(u32::MAX - 1)?;
    let maximum = FieldId::new(u32::MAX)?;
    let base_only = FieldId::new(1)?;
    let head_only = FieldId::new(2)?;
    let incomplete = FieldId::new(u32::MAX - 2)?;
    let base_observations = [observation(
        "i-shared",
        &[
            (adjacent.value(), "adjacent-before"),
            (maximum.value(), "maximum-before"),
            (base_only.value(), "base-only"),
            (incomplete.value(), "incomplete-before"),
        ],
    )?];
    let head_observations = [observation(
        "i-shared",
        &[
            (adjacent.value(), "adjacent-after"),
            (maximum.value(), "maximum-after"),
            (head_only.value(), "head-only"),
            (incomplete.value(), "incomplete-after"),
        ],
    )?];
    let edges: [Edge; 0] = [];
    let base_fields = BTreeMap::from([
        (adjacent, Completeness::Complete),
        (maximum, Completeness::Complete),
        (base_only, Completeness::Complete),
        (incomplete, Completeness::Partial),
    ]);
    let head_fields = BTreeMap::from([
        (adjacent, Completeness::Complete),
        (maximum, Completeness::Complete),
        (head_only, Completeness::Complete),
        (incomplete, Completeness::Complete),
    ]);
    let base = snapshot(
        Partition::Aws,
        &catalog,
        BTreeSet::from([selected_scope.clone()]),
        ScopeOutcome::Complete,
        &base_observations,
        &edges,
        Completeness::Complete,
        base_fields,
        Completeness::Complete,
    )?;
    let head = snapshot(
        Partition::Aws,
        &catalog,
        BTreeSet::from([selected_scope]),
        ScopeOutcome::Complete,
        &head_observations,
        &edges,
        Completeness::Complete,
        head_fields,
        Completeness::Complete,
    )?;

    let comparison = compare_snapshots(&base, &head, &catalog, &catalog);
    assert_eq!(comparison.comparability, Comparability::Comparable);
    assert_eq!(
        compare_snapshot_history(&[base.clone(), head.clone()], &catalog)?,
        vec![comparison.clone()]
    );
    assert_eq!(
        comparison.fields_compared,
        BTreeSet::from([adjacent, maximum])
    );
    assert_eq!(
        comparison.fields,
        vec![
            FieldChange {
                resource: key("i-shared")?,
                field: adjacent,
                change: Change::Changed(
                    semantic_text("adjacent-before")?,
                    semantic_text("adjacent-after")?,
                ),
            },
            FieldChange {
                resource: key("i-shared")?,
                field: maximum,
                change: Change::Changed(
                    semantic_text("maximum-before")?,
                    semantic_text("maximum-after")?,
                ),
            },
        ]
    );
    Ok(())
}

#[test]
fn absent_field_completeness_keys_are_excluded_from_comparison_and_recovery() -> TestResult {
    let catalog = catalog()?;
    let selected_scope = scope()?;
    let common = FieldId::new(2)?;
    let base_only = FieldId::new(3)?;
    let head_only = FieldId::new(4)?;
    let base_observations = [observation(
        "i-shared",
        &[(2, "before"), (3, "base-only"), (4, "base-side-head-only")],
    )?];
    let head_observations = [observation(
        "i-shared",
        &[(2, "after"), (3, "head-side-base-only"), (4, "head-only")],
    )?];
    let edges: [Edge; 0] = [];
    let base_fields = BTreeMap::from([
        (common, Completeness::Complete),
        (base_only, Completeness::Complete),
    ]);
    let head_fields = BTreeMap::from([
        (common, Completeness::Complete),
        (head_only, Completeness::Complete),
    ]);
    let base = snapshot(
        Partition::Aws,
        &catalog,
        BTreeSet::from([selected_scope.clone()]),
        ScopeOutcome::Complete,
        &base_observations,
        &edges,
        Completeness::Complete,
        base_fields,
        Completeness::Complete,
    )?;
    let head = snapshot(
        Partition::Aws,
        &catalog,
        BTreeSet::from([selected_scope]),
        ScopeOutcome::Complete,
        &head_observations,
        &edges,
        Completeness::Complete,
        head_fields,
        Completeness::Complete,
    )?;

    let accepted = compare_snapshots(&base, &head, &catalog, &catalog);
    assert_eq!(accepted.comparability, Comparability::Comparable);
    assert_eq!(accepted.fields_compared, BTreeSet::from([common]));
    assert_eq!(
        accepted.fields,
        vec![FieldChange {
            resource: key("i-shared")?,
            field: common,
            change: Change::Changed(semantic_text("before")?, semantic_text("after")?),
        }]
    );

    let mut absent_common_field = head.clone();
    absent_common_field.field_completeness.remove(&common);
    let without_shared_field = compare_snapshots(&base, &absent_common_field, &catalog, &catalog);
    assert_eq!(
        without_shared_field.comparability,
        Comparability::Comparable
    );
    assert!(without_shared_field.fields_compared.is_empty());
    assert!(without_shared_field.fields.is_empty());
    assert_eq!(
        compare_snapshots(&base, &head, &catalog, &catalog),
        accepted
    );
    assert_eq!(
        accepted.fields,
        vec![FieldChange {
            resource: key("i-shared")?,
            field: common,
            change: Change::Changed(semantic_text("before")?, semantic_text("after")?),
        }]
    );
    Ok(())
}

fn same_region_emitter_observations(
    instance_value: &str,
    interface_value: &str,
) -> Result<[Observation; 2], Box<dyn std::error::Error>> {
    Ok([
        observation_with_key(
            key_in("123456789012", "us-east-1", "AWS::EC2::Instance", "i-1")?,
            &[(2, instance_value)],
        )?,
        observation_with_key(
            key_in(
                "123456789012",
                "us-east-1",
                "AWS::EC2::NetworkInterface",
                "eni-1",
            )?,
            &[(2, interface_value)],
        )?,
    ])
}

fn snapshot_with_emitter_coverage<'a>(
    catalog: &RuntimeCatalog<'_>,
    scopes: &BTreeSet<inventory_core::inventory::ScopeKey>,
    observations: &'a [Observation],
    instance_scope: &inventory_core::inventory::ScopeKey,
    interface_scope: &inventory_core::inventory::ScopeKey,
    field: FieldId,
) -> Result<inventory_assessment::history::h01::Snapshot<'a>, Box<dyn std::error::Error>> {
    let mut snapshot = snapshot(
        Partition::Aws,
        catalog,
        scopes.clone(),
        ScopeOutcome::Complete,
        observations,
        &[],
        Completeness::Complete,
        BTreeMap::from([(field, Completeness::Complete)]),
        Completeness::Complete,
    )?;
    snapshot.scope_field_completeness.insert(
        instance_scope.clone(),
        BTreeMap::from([(field, Completeness::Complete)]),
    );
    snapshot.scope_field_completeness.insert(
        interface_scope.clone(),
        BTreeMap::from([(field, Completeness::Partial)]),
    );
    Ok(snapshot)
}

fn assert_emitter_scoped_comparison(
    comparison: &HistoryComparison,
    instances_scope: &inventory_core::inventory::ScopeKey,
    interfaces_scope: &inventory_core::inventory::ScopeKey,
    instance: &Observation,
    interface: &Observation,
    field: FieldId,
) -> TestResult {
    assert_eq!(comparison.comparability, Comparability::Comparable);
    assert_eq!(comparison.fields.len(), 1);
    assert_eq!(comparison.fields[0].resource, instance.key().clone());
    assert_eq!(comparison.fields[0].field, field);
    assert_eq!(
        comparison.fields[0].change,
        Change::Changed(
            semantic_text("instance-before")?,
            semantic_text("instance-after")?
        )
    );
    assert_eq!(comparison.fields_compared, BTreeSet::from([field]));
    assert_eq!(
        comparison.scope_fields_compared,
        BTreeMap::from([
            (instances_scope.clone(), BTreeSet::from([field])),
            (interfaces_scope.clone(), BTreeSet::new()),
        ])
    );
    assert!(
        !comparison
            .fields
            .iter()
            .any(|change| { change.resource == *interface.key() && change.field == field })
    );
    Ok(())
}

#[test]
fn same_region_resource_fields_require_their_actual_emitting_scope_coverage() -> TestResult {
    let catalog = catalog()?;
    let instances_scope = scope_for_operation("ec2", "DescribeInstances", "us-east-1")?;
    let interfaces_scope = scope_for_operation("ec2", "DescribeNetworkInterfaces", "us-east-1")?;
    let selected = BTreeSet::from([instances_scope.clone(), interfaces_scope.clone()]);
    let before = same_region_emitter_observations("instance-before", "interface-before")?;
    let after = same_region_emitter_observations("instance-after", "interface-after")?;
    let field = FieldId::new(2)?;
    let base = snapshot_with_emitter_coverage(
        &catalog,
        &selected,
        &before,
        &instances_scope,
        &interfaces_scope,
        field,
    )?;
    let head = snapshot_with_emitter_coverage(
        &catalog,
        &selected,
        &after,
        &instances_scope,
        &interfaces_scope,
        field,
    )?;
    let comparison = compare_snapshots(&base, &head, &catalog, &catalog);
    assert_emitter_scoped_comparison(
        &comparison,
        &instances_scope,
        &interfaces_scope,
        &before[0],
        &before[1],
        field,
    )?;

    let reverse_selected = BTreeSet::from([interfaces_scope.clone(), instances_scope.clone()]);
    let reverse_base = snapshot_with_emitter_coverage(
        &catalog,
        &reverse_selected,
        &before,
        &instances_scope,
        &interfaces_scope,
        field,
    )?;
    let reverse_head = snapshot_with_emitter_coverage(
        &catalog,
        &reverse_selected,
        &after,
        &instances_scope,
        &interfaces_scope,
        field,
    )?;
    let reversed = compare_snapshots(&reverse_base, &reverse_head, &catalog, &catalog);
    assert_eq!(reversed.fields, comparison.fields);
    assert_eq!(
        reversed.scope_fields_compared,
        comparison.scope_fields_compared
    );
    Ok(())
}

#[test]
fn per_scope_field_coverage_excludes_incomplete_scope_field_delta() -> TestResult {
    let catalog = catalog()?;
    let east = scope_in_region("us-east-1")?;
    let west = scope_in_region("us-west-2")?;
    let field = FieldId::new(2)?;
    let observations_before = [
        observation_with_key(
            key_in("123456789012", "us-east-1", "AWS::EC2::Instance", "east")?,
            &[(2, "east-before")],
        )?,
        observation_with_key(
            key_in("123456789012", "us-west-2", "AWS::EC2::Instance", "west")?,
            &[(2, "west-before")],
        )?,
    ];
    let observations_after = [
        observation_with_key(
            key_in("123456789012", "us-east-1", "AWS::EC2::Instance", "east")?,
            &[(2, "east-after")],
        )?,
        observation_with_key(
            key_in("123456789012", "us-west-2", "AWS::EC2::Instance", "west")?,
            &[(2, "west-after")],
        )?,
    ];
    let edges: [Edge; 0] = [];
    let selected = BTreeSet::from([east.clone(), west.clone()]);
    let complete_fields = BTreeMap::from([(field, Completeness::Complete)]);
    let mut base = snapshot(
        Partition::Aws,
        &catalog,
        selected.clone(),
        ScopeOutcome::Complete,
        &observations_before,
        &edges,
        Completeness::Complete,
        complete_fields.clone(),
        Completeness::Complete,
    )?;
    let mut head = snapshot(
        Partition::Aws,
        &catalog,
        selected,
        ScopeOutcome::Complete,
        &observations_after,
        &edges,
        Completeness::Complete,
        complete_fields,
        Completeness::Complete,
    )?;
    base.scope_field_completeness.insert(
        east.clone(),
        BTreeMap::from([(field, Completeness::Complete)]),
    );
    head.scope_field_completeness.insert(
        east.clone(),
        BTreeMap::from([(field, Completeness::Complete)]),
    );
    base.scope_field_completeness.insert(
        west.clone(),
        BTreeMap::from([(field, Completeness::Complete)]),
    );
    head.scope_field_completeness.insert(
        west.clone(),
        BTreeMap::from([(field, Completeness::Partial)]),
    );

    let comparison = compare_snapshots(&base, &head, &catalog, &catalog);
    assert_eq!(comparison.comparability, Comparability::Comparable);
    assert_eq!(comparison.fields_compared, BTreeSet::from([field]));
    assert_eq!(comparison.fields.len(), 1);
    assert_eq!(
        comparison.scope_fields_compared,
        BTreeMap::from([
            (east.clone(), BTreeSet::from([field])),
            (west.clone(), BTreeSet::new()),
        ])
    );
    assert_eq!(
        comparison.fields[0].resource,
        observations_before[0].key().clone()
    );
    assert_eq!(comparison.fields[0].field, field);
    assert_eq!(
        comparison.fields[0].change,
        Change::Changed(semantic_text("east-before")?, semantic_text("east-after")?)
    );
    assert!(!comparison.fields.iter().any(|change| {
        change.resource == *observations_before[1].key() && change.field == field
    }));
    let history = compare_snapshot_history(&[base.clone(), head.clone()], &catalog)?;
    let recovered_pair = history.first().ok_or("missing adjacent comparison")?;
    assert_eq!(recovered_pair.fields, comparison.fields);
    assert_eq!(
        recovered_pair.scope_fields_compared,
        comparison.scope_fields_compared
    );

    head.scope_field_completeness.insert(
        east.clone(),
        BTreeMap::from([(field, Completeness::Partial)]),
    );
    head.scope_field_completeness.insert(
        west.clone(),
        BTreeMap::from([(field, Completeness::Complete)]),
    );
    let reversed = compare_snapshots(&base, &head, &catalog, &catalog);
    assert_eq!(reversed.fields_compared, BTreeSet::from([field]));
    assert_eq!(
        reversed.scope_fields_compared,
        BTreeMap::from([
            (east.clone(), BTreeSet::new()),
            (west.clone(), BTreeSet::from([field])),
        ])
    );
    assert_eq!(reversed.fields.len(), 1);
    assert_eq!(
        reversed.fields[0].resource,
        observations_before[1].key().clone()
    );
    assert_eq!(
        reversed.fields[0].change,
        Change::Changed(semantic_text("west-before")?, semantic_text("west-after")?)
    );
    Ok(())
}

#[test]
fn partial_scope_reports_only_common_complete_fields_and_uncertain_removals() -> TestResult {
    let catalog = catalog()?;
    let selected_scope = scope()?;
    let left_only = FieldId::new(1)?;
    let common = FieldId::new(2)?;
    let right_only = FieldId::new(3)?;
    let incomplete = FieldId::new(4)?;
    let base_shared = observation(
        "i-shared",
        &[(1, "left"), (2, "before"), (4, "base-partial")],
    )?;
    let head_shared = observation(
        "i-shared",
        &[(2, "after"), (3, "right"), (4, "head-complete")],
    )?;
    let head_unseen_before = observation("a-possibly-added", &[(2, "present-now")])?;
    let base_removed = observation("z-uncertain", &[(2, "removed")])?;
    let base_observations = [base_shared, base_removed];
    let head_observations = [head_shared, head_unseen_before];
    let base_edges = [edge(
        base_observations[0].key(),
        base_observations[1].key(),
    )?];
    let head_edges = [edge(
        head_observations[0].key(),
        head_observations[0].key(),
    )?];
    let base_fields = BTreeMap::from([
        (left_only, Completeness::Complete),
        (common, Completeness::Complete),
        (incomplete, Completeness::Partial),
    ]);
    let head_fields = BTreeMap::from([
        (common, Completeness::Complete),
        (right_only, Completeness::Complete),
        (incomplete, Completeness::Complete),
    ]);
    let base = snapshot(
        Partition::Aws,
        &catalog,
        BTreeSet::from([selected_scope.clone()]),
        ScopeOutcome::Partial,
        &base_observations,
        &base_edges,
        Completeness::Partial,
        base_fields,
        Completeness::Partial,
    )?;
    let head = snapshot(
        Partition::Aws,
        &catalog,
        BTreeSet::from([selected_scope]),
        ScopeOutcome::Partial,
        &head_observations,
        &head_edges,
        Completeness::Partial,
        head_fields,
        Completeness::Partial,
    )?;

    let comparison = compare_snapshots(&base, &head, &catalog, &catalog);
    assert_eq!(comparison.comparability, Comparability::Comparable);
    assert_eq!(
        compare_snapshot_history(&[base.clone(), head.clone()], &catalog)?,
        vec![comparison.clone()]
    );
    assert_eq!(comparison.fields_compared, BTreeSet::from([common]));
    let mut published = None;
    publish_snapshot_history(&[base.clone(), head.clone()], &catalog, &mut published)?;
    assert_eq!(published, Some(vec![comparison.clone()]));
    assert!(
        !comparison
            .resources
            .iter()
            .any(|change| { matches!(change, Change::Added(_) | Change::Removed(_)) })
    );
    assert_eq!(
        comparison.resources,
        vec![Change::UncertainRemoval(key("z-uncertain")?)]
    );
    assert_eq!(
        comparison.fields,
        vec![
            FieldChange {
                resource: key("i-shared")?,
                field: common,
                change: Change::Changed(semantic_text("before")?, semantic_text("after")?),
            },
            FieldChange {
                resource: key("z-uncertain")?,
                field: common,
                change: Change::UncertainRemoval(semantic_text("removed")?),
            },
        ]
    );
    assert!(comparison.edges.is_empty());
    Ok(())
}

#[test]
fn identity_and_catalog_mismatch_after_publication_do_not_leak_prior_output() -> TestResult {
    let catalog = catalog()?;
    let selected_scope = scope()?;
    let field = FieldId::new(2)?;
    let base_observations = [observation("i-stable", &[(field.value(), "before")])?];
    let head_observations = [
        observation("i-stable", &[(field.value(), "after")])?,
        observation("i-added", &[])?,
    ];
    let base_edges: [Edge; 0] = [];
    let head_edges = [edge(
        head_observations[0].key(),
        head_observations[1].key(),
    )?];
    let fields = BTreeMap::from([(field, Completeness::Complete)]);
    let base = snapshot(
        Partition::Aws,
        &catalog,
        BTreeSet::from([selected_scope.clone()]),
        ScopeOutcome::Complete,
        &base_observations,
        &base_edges,
        Completeness::Complete,
        fields.clone(),
        Completeness::Complete,
    )?;
    let head = snapshot(
        Partition::Aws,
        &catalog,
        BTreeSet::from([selected_scope.clone()]),
        ScopeOutcome::Complete,
        &head_observations,
        &head_edges,
        Completeness::Complete,
        fields.clone(),
        Completeness::Complete,
    )?;
    let accepted = compare_snapshots(&base, &head, &catalog, &catalog);
    assert_eq!(accepted.comparability, Comparability::Comparable);
    assert_eq!(accepted.resources, vec![Change::Added(key("i-added")?)]);
    assert_eq!(
        accepted.fields,
        vec![FieldChange {
            resource: key("i-stable")?,
            field,
            change: Change::Changed(semantic_text("before")?, semantic_text("after")?),
        }]
    );
    assert_eq!(accepted.edges, vec![Change::Added(head_edges[0].clone())]);
    assert_eq!(accepted.fields_compared, BTreeSet::from([field]));

    let mut different_identity = head.clone();
    different_identity.identity_schema.identity_fields = BTreeSet::from([FieldId::new(3)?]);
    assert_eq!(
        different_identity.identity_schema.version,
        base.identity_schema.version
    );
    let rejected_identity = compare_snapshots(&base, &different_identity, &catalog, &catalog);
    assert_eq!(
        rejected_identity,
        empty_comparison(IdentityMismatch::IdentitySchema)
    );

    let stale_base = inventory_assessment::history::h01::Snapshot {
        catalog_digest: [0; 32],
        ..base.clone()
    };
    assert_eq!(
        compare_snapshots(&stale_base, &head, &catalog, &catalog),
        empty_comparison(IdentityMismatch::Catalog)
    );

    let alternate_bytes = alternate_runtime_catalog_bytes(&catalog)?;
    let alternate_catalog = RuntimeCatalog::from_bytes(&alternate_bytes)?;
    assert_ne!(catalog.source_digest(), alternate_catalog.source_digest());
    let alternate_head = snapshot(
        Partition::Aws,
        &alternate_catalog,
        BTreeSet::from([selected_scope]),
        ScopeOutcome::Complete,
        &head_observations,
        &head_edges,
        Completeness::Complete,
        fields,
        Completeness::Complete,
    )?;
    assert_eq!(
        compare_snapshots(&base, &alternate_head, &catalog, &alternate_catalog),
        empty_comparison(IdentityMismatch::Catalog)
    );
    assert_eq!(
        compare_snapshots(&base, &head, &catalog, &catalog),
        accepted
    );
    Ok(())
}
#[test]
fn partial_snapshots_report_field_deltas_only_for_shared_resources() -> TestResult {
    let catalog = catalog()?;
    let selected_scope = scope()?;
    let added_field = FieldId::new(2)?;
    let removed_field = FieldId::new(3)?;
    let base_observations = [
        observation("a-base-only", &[(3, "resource-removal-is-uncertain")])?,
        observation("i-shared", &[(3, "shared-field-removed")])?,
    ];
    let head_observations = [
        observation("i-shared", &[(2, "shared-field-added")])?,
        observation("z-head-only", &[(2, "resource-addition-is-uncertain")])?,
    ];
    let edges: [Edge; 0] = [];
    let field_completeness = BTreeMap::from([
        (added_field, Completeness::Complete),
        (removed_field, Completeness::Complete),
    ]);
    let base = snapshot(
        Partition::Aws,
        &catalog,
        BTreeSet::from([selected_scope.clone()]),
        ScopeOutcome::Partial,
        &base_observations,
        &edges,
        Completeness::Partial,
        field_completeness.clone(),
        Completeness::Partial,
    )?;
    let head = snapshot(
        Partition::Aws,
        &catalog,
        BTreeSet::from([selected_scope]),
        ScopeOutcome::Partial,
        &head_observations,
        &edges,
        Completeness::Partial,
        field_completeness,
        Completeness::Partial,
    )?;

    let comparison = compare_snapshots(&base, &head, &catalog, &catalog);
    assert_eq!(comparison.comparability, Comparability::Comparable);
    assert_eq!(
        comparison.fields_compared,
        BTreeSet::from([added_field, removed_field])
    );
    assert_eq!(
        comparison.resources,
        vec![Change::UncertainRemoval(key("a-base-only")?)]
    );
    assert_eq!(
        comparison.fields,
        vec![
            FieldChange {
                resource: key("a-base-only")?,
                field: removed_field,
                change: Change::UncertainRemoval(semantic_text("resource-removal-is-uncertain")?),
            },
            FieldChange {
                resource: key("i-shared")?,
                field: added_field,
                change: Change::Added(semantic_text("shared-field-added")?),
            },
            FieldChange {
                resource: key("i-shared")?,
                field: removed_field,
                change: Change::Removed(semantic_text("shared-field-removed")?),
            },
        ]
    );
    assert!(comparison.edges.is_empty());
    Ok(())
}

#[test]
fn effective_branch_emissions_restrict_resource_evidence() -> TestResult {
    let catalog = catalog()?;
    let plan = catalog
        .lookup("proton", "ListServiceTemplateVersions")
        .ok_or("Proton template-version plan is missing")?;
    let kind = plan
        .resource_emissions()
        .iter()
        .next()
        .ok_or("Proton template-version emission is missing")?
        .kind()
        .as_str()
        .to_owned();
    let observations = [observation_with_key(
        key_in("123456789012", "us-east-1", &kind, "version")?,
        &[],
    )?];
    let edges: [Edge; 0] = [];
    let accepted_scope = branch_scope("proton", "ListServiceTemplateVersions", "minors")?;
    let accepted = snapshot(
        Partition::Aws,
        &catalog,
        BTreeSet::from([accepted_scope]),
        ScopeOutcome::Complete,
        &observations,
        &edges,
        Completeness::Complete,
        BTreeMap::new(),
        Completeness::Complete,
    )?;
    let accepted_comparison = compare_snapshots(&accepted, &accepted, &catalog, &catalog);
    assert_eq!(accepted_comparison.comparability, Comparability::Comparable);

    let discovery_scope = branch_scope("proton", "ListServiceTemplateVersions", "majors")?;
    let discovery = snapshot(
        Partition::Aws,
        &catalog,
        BTreeSet::from([discovery_scope]),
        ScopeOutcome::Complete,
        &observations,
        &edges,
        Completeness::Complete,
        BTreeMap::new(),
        Completeness::Complete,
    )?;
    assert_eq!(
        compare_snapshots(&discovery, &discovery, &catalog, &catalog),
        empty_comparison(IdentityMismatch::ScopeSelection)
    );

    let unregistered_scope = branch_scope("proton", "ListServiceTemplateVersions", "unknown")?;
    let unregistered = snapshot(
        Partition::Aws,
        &catalog,
        BTreeSet::from([unregistered_scope]),
        ScopeOutcome::Complete,
        &observations,
        &edges,
        Completeness::Complete,
        BTreeMap::new(),
        Completeness::Complete,
    )?;
    assert_eq!(
        compare_snapshots(&unregistered, &unregistered, &catalog, &catalog),
        empty_comparison(IdentityMismatch::ScopeSelection)
    );
    Ok(())
}

#[test]
fn edge_deltas_preserve_duplicate_edge_multiplicity() -> TestResult {
    let catalog = catalog()?;
    let selected_scope = scope()?;
    let observations = [observation("source", &[])?, observation("target", &[])?];
    let link = edge(observations[0].key(), observations[1].key())?;
    let one_edge = [link.clone()];
    let two_edges = [link.clone(), link.clone()];
    let single = snapshot(
        Partition::Aws,
        &catalog,
        BTreeSet::from([selected_scope.clone()]),
        ScopeOutcome::Complete,
        &observations,
        &one_edge,
        Completeness::Complete,
        BTreeMap::new(),
        Completeness::Complete,
    )?;
    let repeated = snapshot(
        Partition::Aws,
        &catalog,
        BTreeSet::from([selected_scope]),
        ScopeOutcome::Complete,
        &observations,
        &two_edges,
        Completeness::Complete,
        BTreeMap::new(),
        Completeness::Complete,
    )?;

    assert_eq!(
        compare_snapshots(&repeated, &single, &catalog, &catalog).edges,
        vec![Change::Removed(link.clone())]
    );
    assert_eq!(
        compare_snapshots(&single, &repeated, &catalog, &catalog).edges,
        vec![Change::Added(link)]
    );
    Ok(())
}

#[test]
fn empty_snapshots_reject_unregistered_selected_scopes() -> TestResult {
    let catalog = catalog()?;
    let selected_scopes = BTreeSet::from([scope()?, scope_with_service("s3")?]);
    let observations: [Observation; 0] = [];
    let edges: [Edge; 0] = [];
    let base = snapshot(
        Partition::Aws,
        &catalog,
        selected_scopes.clone(),
        ScopeOutcome::Complete,
        &observations,
        &edges,
        Completeness::Complete,
        BTreeMap::new(),
        Completeness::Complete,
    )?;
    let head = snapshot(
        Partition::Aws,
        &catalog,
        selected_scopes,
        ScopeOutcome::Complete,
        &observations,
        &edges,
        Completeness::Complete,
        BTreeMap::new(),
        Completeness::Complete,
    )?;

    assert_eq!(
        compare_snapshots(&base, &head, &catalog, &catalog),
        empty_comparison(IdentityMismatch::ScopeSelection)
    );
    Ok(())
}

#[test]
fn selected_scope_regions_must_match_partition_without_resource_rows() -> TestResult {
    let catalog = catalog()?;
    let observations: [Observation; 0] = [];
    let edges: [Edge; 0] = [];
    let accepted_base =
        empty_complete_snapshot(Partition::Aws, &catalog, "us-east-1", &observations, &edges)?;
    let accepted_head = accepted_base.clone();
    let accepted = compare_snapshots(&accepted_base, &accepted_head, &catalog, &catalog);
    assert_eq!(accepted.comparability, Comparability::Comparable);

    let incompatible_base = empty_complete_snapshot(
        Partition::Aws,
        &catalog,
        "us-gov-west-1",
        &observations,
        &edges,
    )?;
    let incompatible_head = incompatible_base.clone();
    assert_eq!(
        compare_snapshots(&incompatible_base, &incompatible_head, &catalog, &catalog),
        empty_comparison(IdentityMismatch::Partition)
    );
    assert_eq!(
        compare_snapshots(&accepted_base, &accepted_head, &catalog, &catalog),
        accepted
    );

    for (partition, region, admitted) in [
        (Partition::Aws, "us-east-1", true),
        (Partition::Aws, "cn-north-1", false),
        (Partition::Aws, "us-gov-west-1", false),
        (Partition::AwsCn, "cn-north-1", true),
        (Partition::AwsCn, "us-east-1", false),
        (Partition::AwsCn, "us-gov-west-1", false),
        (Partition::AwsUsGov, "us-gov-west-1", true),
        (Partition::AwsUsGov, "us-east-1", false),
        (Partition::AwsUsGov, "cn-north-1", false),
        (Partition::Aws, "global", true),
        (Partition::AwsCn, "global", true),
        (Partition::AwsUsGov, "global", true),
    ] {
        let base = empty_complete_snapshot(partition, &catalog, region, &observations, &edges)?;
        let head = base.clone();
        let result = compare_snapshots(&base, &head, &catalog, &catalog);
        if admitted {
            assert_eq!(result.comparability, Comparability::Comparable);
        } else {
            assert_eq!(result, empty_comparison(IdentityMismatch::Partition));
        }
    }
    Ok(())
}

#[test]
fn identity_selection_catalog_and_unavailable_evidence_are_not_comparable() -> TestResult {
    let catalog = catalog()?;
    let selected_scope = scope()?;
    let observations: [Observation; 0] = [];
    let edges: [Edge; 0] = [];
    let base = snapshot(
        Partition::Aws,
        &catalog,
        BTreeSet::from([selected_scope.clone()]),
        ScopeOutcome::Complete,
        &observations,
        &edges,
        Completeness::Complete,
        BTreeMap::new(),
        Completeness::Complete,
    )?;
    let head = base.clone();

    let accepted = compare_snapshots(&base, &head, &catalog, &catalog);
    assert_eq!(accepted.comparability, Comparability::Comparable);
    assert_eq!(
        compare_snapshot_history(&[base.clone(), head.clone()], &catalog)?,
        vec![accepted.clone()]
    );
    let mut published = Some(vec![accepted.clone()]);
    assert!(
        publish_snapshot_history(&[base.clone(), head.clone()], &catalog, &mut published).is_ok()
    );
    assert_eq!(published, Some(vec![accepted.clone()]));
    let mut partition_publication = Some(vec![accepted.clone()]);
    let mut different_partition = head.clone();
    different_partition.partition = Partition::AwsUsGov;
    assert!(
        publish_snapshot_history(
            &[base.clone(), different_partition],
            &catalog,
            &mut partition_publication,
        )
        .is_err()
    );
    assert_eq!(partition_publication, None);
    assert!(accepted.resources.is_empty());
    assert!(accepted.fields.is_empty());
    assert!(accepted.edges.is_empty());
    assert!(accepted.fields_compared.is_empty());

    let mut different_identity_fields = head.clone();
    different_identity_fields.identity_schema.identity_fields = BTreeSet::from([FieldId::new(2)?]);
    let mut identity_fields_publication = Some(vec![accepted.clone()]);
    assert!(
        publish_snapshot_history(
            &[base.clone(), different_identity_fields.clone()],
            &catalog,
            &mut identity_fields_publication,
        )
        .is_err()
    );
    assert_eq!(identity_fields_publication, None);
    assert_eq!(
        different_identity_fields.identity_schema.version,
        base.identity_schema.version
    );
    assert_eq!(
        compare_snapshots(&base, &different_identity_fields, &catalog, &catalog),
        empty_comparison(IdentityMismatch::IdentitySchema)
    );
    assert_eq!(
        compare_snapshot_history(&[base.clone(), different_identity_fields.clone()], &catalog),
        Err(HistoryComparisonError::IncompatiblePair {
            base_index: 0,
            reason: IdentityMismatch::IdentitySchema,
        })
    );
    let mut different_schema = head.clone();
    different_schema.identity_schema.version += 1;
    assert_eq!(
        compare_snapshots(&base, &different_schema, &catalog, &catalog),
        empty_comparison(IdentityMismatch::IdentitySchema)
    );
    let mut schema_publication = Some(vec![accepted.clone()]);
    assert!(
        publish_snapshot_history(
            &[base.clone(), different_schema.clone()],
            &catalog,
            &mut schema_publication,
        )
        .is_err()
    );
    assert_eq!(schema_publication, None);

    let accepted_with_identity_fields = compare_snapshots(&base, &head, &catalog, &catalog);
    assert_eq!(accepted_with_identity_fields, accepted);

    let another_scope = scope()?.with_branch("alternate".to_owned())?;
    let mut different_selection = head.clone();
    different_selection.selected_scopes = BTreeSet::from([another_scope.clone()]);
    different_selection.scopes = BTreeMap::from([(another_scope.clone(), ScopeOutcome::Complete)]);
    different_selection.scope_field_completeness = BTreeMap::from([(
        another_scope,
        different_selection.field_completeness.clone(),
    )]);
    assert_eq!(
        compare_snapshots(&base, &different_selection, &catalog, &catalog),
        empty_comparison(IdentityMismatch::ScopeSelection)
    );
    let mut scope_publication = Some(vec![accepted.clone()]);
    assert!(
        publish_snapshot_history(
            &[base.clone(), different_selection.clone()],
            &catalog,
            &mut scope_publication,
        )
        .is_err()
    );
    assert_eq!(scope_publication, None);
    assert_eq!(
        compare_snapshot_history(&[base.clone(), different_selection.clone()], &catalog),
        Err(HistoryComparisonError::IncompatiblePair {
            base_index: 0,
            reason: IdentityMismatch::ScopeSelection,
        })
    );

    let mut different_catalog = head.clone();
    different_catalog.catalog_digest = [0xff; 32];
    assert_eq!(
        compare_snapshots(&base, &different_catalog, &catalog, &catalog),
        empty_comparison(IdentityMismatch::Catalog)
    );
    let mut catalog_publication = Some(vec![accepted.clone()]);
    assert!(
        publish_snapshot_history(
            &[base.clone(), different_catalog.clone()],
            &catalog,
            &mut catalog_publication,
        )
        .is_err()
    );
    assert_eq!(catalog_publication, None);
    let mut stale_base = base.clone();
    let mut stale_head = head.clone();
    stale_base.catalog_digest = [0x5a; 32];
    stale_head.catalog_digest = [0x5a; 32];
    assert_eq!(
        compare_snapshots(&stale_base, &stale_head, &catalog, &catalog),
        empty_comparison(IdentityMismatch::Catalog)
    );

    let mut unavailable_base_catalog = base.clone();
    unavailable_base_catalog.catalog_digest = [0; 32];
    assert_eq!(
        compare_snapshots(&unavailable_base_catalog, &head, &catalog, &catalog),
        empty_comparison(IdentityMismatch::Catalog)
    );

    let mut unavailable_head_catalog = head.clone();
    unavailable_head_catalog.catalog_digest = [0; 32];
    assert_eq!(
        compare_snapshots(&base, &unavailable_head_catalog, &catalog, &catalog),
        empty_comparison(IdentityMismatch::Catalog)
    );

    assert_eq!(
        compare_snapshots(&base, &head, &catalog, &catalog),
        accepted
    );

    let mut unavailable = head;
    unavailable.snapshot_complete = Completeness::Unavailable;
    let mut unavailable_publication = Some(vec![accepted.clone()]);
    assert!(
        publish_snapshot_history(
            &[base.clone(), unavailable.clone()],
            &catalog,
            &mut unavailable_publication,
        )
        .is_err()
    );
    assert_eq!(unavailable_publication, None);
    assert_eq!(
        compare_snapshots(&base, &unavailable, &catalog, &catalog),
        empty_comparison(IdentityMismatch::SnapshotCompleteness)
    );
    assert_eq!(
        compare_snapshot_history(&[base.clone(), unavailable.clone()], &catalog),
        Err(HistoryComparisonError::IncompatiblePair {
            base_index: 0,
            reason: IdentityMismatch::SnapshotCompleteness,
        })
    );
    assert!(
        publish_snapshot_history(&[base.clone(), unavailable], &catalog, &mut published).is_err()
    );
    assert_eq!(published, None);
    assert!(publish_snapshot_history(&[], &catalog, &mut published).is_ok());
    assert_eq!(published, Some(Vec::new()));
    Ok(())
}

#[test]
fn ordered_history_rejects_middle_partition_mismatch_without_partial_results() -> TestResult {
    let catalog = catalog()?;
    let common_field = FieldId::new(2)?;
    let base_only_field = FieldId::new(1)?;
    let head_only_field = FieldId::new(3)?;
    let base_fields = BTreeMap::from([
        (base_only_field, Completeness::Complete),
        (common_field, Completeness::Complete),
    ]);
    let head_fields = BTreeMap::from([
        (common_field, Completeness::Complete),
        (head_only_field, Completeness::Complete),
    ]);
    let east_scope = BTreeSet::from([scope_in_region("us-east-1")?]);
    let gov_scope = BTreeSet::from([scope_in_region("us-gov-west-1")?]);
    let no_edges: [Edge; 0] = [];
    let first_observations = [observation("stable", &[(2, "first")])?];
    let second_observations = [observation("stable", &[(2, "second")])?];
    let third_observations = [observation_with_key(
        key_in(
            "123456789012",
            "us-gov-west-1",
            "AWS::EC2::Instance",
            "stable",
        )?,
        &[(2, "third")],
    )?];
    let fourth_observations = [observation_with_key(
        key_in(
            "123456789012",
            "us-gov-west-1",
            "AWS::EC2::Instance",
            "stable",
        )?,
        &[(2, "fourth")],
    )?];
    let first = snapshot(
        Partition::Aws,
        &catalog,
        east_scope.clone(),
        ScopeOutcome::Complete,
        &first_observations,
        &no_edges,
        Completeness::Complete,
        base_fields.clone(),
        Completeness::Complete,
    )?;
    let second = snapshot(
        Partition::Aws,
        &catalog,
        east_scope,
        ScopeOutcome::Complete,
        &second_observations,
        &no_edges,
        Completeness::Complete,
        head_fields.clone(),
        Completeness::Complete,
    )?;
    let third = snapshot(
        Partition::AwsUsGov,
        &catalog,
        gov_scope.clone(),
        ScopeOutcome::Complete,
        &third_observations,
        &no_edges,
        Completeness::Complete,
        head_fields.clone(),
        Completeness::Complete,
    )?;
    let fourth = snapshot(
        Partition::AwsUsGov,
        &catalog,
        gov_scope,
        ScopeOutcome::Complete,
        &fourth_observations,
        &no_edges,
        Completeness::Complete,
        base_fields,
        Completeness::Complete,
    )?;

    let ordered = [first.clone(), second.clone(), third.clone(), fourth.clone()];
    assert_eq!(
        compare_snapshot_history(&ordered, &catalog),
        Err(HistoryComparisonError::IncompatiblePair {
            base_index: 1,
            reason: IdentityMismatch::Partition,
        })
    );
    let mut published = Some(vec![changed_field_comparison(
        key("stale")?,
        common_field,
        "old",
        "new",
        scope_in_region("us-east-1")?,
    )?]);
    assert!(publish_snapshot_history(&ordered, &catalog, &mut published).is_err());
    assert_eq!(published, None);
    let expected_first = changed_field_comparison(
        key("stable")?,
        common_field,
        "first",
        "second",
        scope_in_region("us-east-1")?,
    )?;
    let expected_recovery = changed_field_comparison(
        key_in(
            "123456789012",
            "us-gov-west-1",
            "AWS::EC2::Instance",
            "stable",
        )?,
        common_field,
        "third",
        "fourth",
        scope_in_region("us-gov-west-1")?,
    )?;
    let recovery = [third.clone(), fourth.clone()];
    assert_history_publication_sequence(
        &catalog,
        &ordered,
        &[first.clone(), second.clone()],
        &recovery,
        &expected_first,
        &expected_recovery,
    )?;
    let actual_publication =
        publish_snapshot_history(&[first.clone(), second.clone()], &catalog, &mut published);
    assert_eq!(actual_publication, Ok(()));
    assert_eq!(published, Some(vec![expected_first.clone()]));
    assert_history_comparison_results(
        &catalog,
        &first,
        &second,
        &recovery,
        common_field,
        &expected_first,
        &expected_recovery,
    )?;
    assert_eq!(
        compare_snapshot_history(&[], &catalog)?,
        Vec::<HistoryComparison>::new()
    );
    Ok(())
}

#[test]
fn history_comparison_enforces_snapshot_bound_before_publishing() -> TestResult {
    let catalog = catalog()?;
    let observations: [Observation; 0] = [];
    let edges: [Edge; 0] = [];
    let one =
        empty_complete_snapshot(Partition::Aws, &catalog, "us-east-1", &observations, &edges)?;
    let too_many = vec![one; inventory_assessment::history::h01::MAX_HISTORY_SNAPSHOTS + 1];
    assert_eq!(
        compare_snapshot_history(&too_many, &catalog),
        Err(HistoryComparisonError::TooManySnapshots)
    );
    let mut published = Some(Vec::new());
    assert!(publish_snapshot_history(&too_many, &catalog, &mut published).is_err());
    assert_eq!(published, None);
    Ok(())
}
