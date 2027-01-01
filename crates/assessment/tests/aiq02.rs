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

use inventory_assessment::query::q01::{self, Confidence, KindState, Scope};
use inventory_assessment::query::q02::{
    self, FieldState, FieldValue, MAPPING_V1, ProjectionError, ProjectionStatus, QueryRequest,
    ServiceKind, ServiceProvenance,
};
use inventory_assessment::snapshot::SnapshotIdentity;
use inventory_assessment::snapshot::snap::open;
use inventory_core::catalog::runtime::RuntimeCatalog;
use inventory_core::record::{FieldId, KeyRef, RecordBuilder, ValueRef};
use inventory_fleet_core::Partition;
use std::error::Error;
use tokio_util::sync::CancellationToken;

#[path = "aiq01/fixture.rs"]
mod fixture;

type TestResult<T = ()> = Result<T, Box<dyn Error>>;

fn catalog() -> TestResult<RuntimeCatalog<'static>> {
    Ok(RuntimeCatalog::from_bytes(fixture::CATALOG)?)
}

fn aws_scope() -> Scope<'static> {
    Scope {
        partition: "aws",
        account: Some("123456789012"),
        region: Some("us-east-1"),
    }
}

#[path = "aiq02/coverage.rs"]
mod coverage;
#[path = "aiq02/service_view.rs"]
mod service_view;

fn ec2_record(
    catalog: &RuntimeCatalog<'_>,
    id: &str,
    instance_type: &str,
    state: &str,
    image_id: Option<&str>,
) -> TestResult<inventory_core::record::Record> {
    let field = |name: &str| -> TestResult<FieldId> {
        let (field_id, expected_name) = match name {
            "InstanceId" => (13_214, "InstanceId"),
            "InstanceType" => (13_296, "InstanceType"),
            "State" => (26_130, "State"),
            _ => return Err(std::io::Error::other("unknown pinned EC2 field").into()),
        };
        let resolved_field_id = FieldId::new(field_id)?;
        if catalog.catalog().field_name(resolved_field_id).ok() != Some(expected_name) {
            return Err(std::io::Error::other("pinned EC2 field ID mismatch").into());
        }
        Ok(resolved_field_id)
    };
    let mut builder = RecordBuilder::new(4096, 64, 10)?;
    builder.begin_map(None)?;
    builder.scalar(
        Some(KeyRef::Field(field("InstanceId")?)),
        ValueRef::Text(id),
    )?;
    builder.scalar(
        Some(KeyRef::Field(field("InstanceType")?)),
        ValueRef::Text(instance_type),
    )?;
    let state_id = field("State")?;
    let state_name_id = FieldId::new(17_136)?;
    if catalog.catalog().field_name(state_name_id).ok() != Some("Name") {
        return Err(std::io::Error::other("EC2 state field missing").into());
    }
    builder.begin_map(Some(KeyRef::Field(state_id)))?;
    builder.scalar(Some(KeyRef::Field(state_name_id)), ValueRef::Text(state))?;
    builder.end()?;
    if let Some(image) = image_id {
        builder.scalar(
            Some(KeyRef::Field(FieldId::new(12_471)?)),
            ValueRef::Text(image),
        )?;
    }
    builder.end()?;
    Ok(builder.finish()?)
}

fn project_direct<'a>(
    kind: ServiceKind,
    identity: q01::ResourceIdentity<'a>,
    scope: Scope<'a>,
    record: &'a [u8],
    catalog: &RuntimeCatalog<'_>,
) -> Result<q02::ServiceRow<'a>, ProjectionError> {
    q02::project_service_view(
        q02::ServiceViewRequest {
            kind,
            identity,
            scope,
            as_of_ms: 200,
            confidence: Confidence::Unknown,
            provenance: &[],
            record,
            mapping_version: MAPPING_V1,
        },
        catalog,
    )
}

#[test]
fn ec2_query_rejects_a_pinned_field_outside_its_kind_path_then_recovers() -> TestResult {
    let catalog = catalog()?;
    let mut builder = RecordBuilder::new(4096, 32, 8)?;
    builder.begin_map(None)?;
    builder.scalar(
        Some(KeyRef::Field(inventory_core::record::FieldId::new(13214)?)),
        ValueRef::Text("i-123"),
    )?;
    builder.scalar(
        Some(KeyRef::Field(inventory_core::record::FieldId::new(13296)?)),
        ValueRef::Text("t3.micro"),
    )?;
    builder.scalar(
        Some(KeyRef::Field(inventory_core::record::FieldId::new(17136)?)),
        ValueRef::Text("wrong-kind Name"),
    )?;
    builder.end()?;
    let misplaced = builder.finish()?;
    let identity = SnapshotIdentity::for_catalog(Partition::Aws, &catalog);
    let request = QueryRequest {
        scope: aws_scope(),
        kind: ServiceKind::Ec2Instance,
        mapping_version: MAPPING_V1,
        limit: 1,
        after: None,
    };
    let rows = [fixture::InventoryRow {
        kind: "AWS::EC2::Instance",
        id: "i-123",
        record: &misplaced,
    }];
    let bytes = fixture::snapshot_scoped(&catalog, 200, &rows, &[("123456789012", "us-east-1")])?;
    let snapshot = open(&identity, &bytes)?;
    assert_eq!(
        q02::query(&snapshot, &catalog, request, &CancellationToken::new()),
        Err(ProjectionError::KindMismatch)
    );

    let correct = ec2_record(&catalog, "i-123", "t3.micro", "running", None)?;
    let next_rows = [fixture::InventoryRow {
        kind: "AWS::EC2::Instance",
        id: "i-123",
        record: &correct,
    }];
    let resolved_bytes =
        fixture::snapshot_scoped(&catalog, 201, &next_rows, &[("123456789012", "us-east-1")])?;
    let resolved_snapshot = open(&identity, &resolved_bytes)?;
    let view = q02::query(
        &resolved_snapshot,
        &catalog,
        request,
        &CancellationToken::new(),
    )?;
    let row = view.rows.first().ok_or("corrected EC2 query row missing")?;
    assert_eq!(row.status, ProjectionStatus::Projected);
    assert_eq!(
        row.field("id").and_then(|field| field.as_text()),
        Some("i-123")
    );
    assert_eq!(
        row.field("type").and_then(|field| field.as_text()),
        Some("t3.micro")
    );
    assert_eq!(
        row.field("state").and_then(|field| field.as_text()),
        Some("running")
    );
    Ok(())
}

#[test]
fn running_ec2_query_projects_identity_type_and_verified_provenance() -> TestResult {
    let catalog = catalog()?;
    let record = ec2_record(&catalog, "i-123", "t3.micro", "running", None)?;
    let rows = [fixture::InventoryRow {
        kind: "AWS::EC2::Instance",
        id: "i-123",
        record: &record,
    }];
    let history = [fixture::HistorySpec {
        kind: "AWS::EC2::Instance",
        id: "i-123",
        first_seen: 100,
        last_changed: 150,
        provenance: "ec2-query-fixture",
        content_hash: None,
    }];
    let bytes = fixture::snapshot_scoped_with_evidence(
        &catalog,
        200,
        &rows,
        &[("123456789012", "us-east-1")],
        &history,
        &[],
    )?;
    let identity = SnapshotIdentity::for_catalog(Partition::Aws, &catalog);
    let snapshot = open(&identity, &bytes)?;
    let view = q02::query(
        &snapshot,
        &catalog,
        QueryRequest {
            scope: aws_scope(),
            kind: ServiceKind::Ec2Instance,
            mapping_version: MAPPING_V1,
            limit: 10,
            after: None,
        },
        &CancellationToken::new(),
    )?;

    assert_eq!(view.as_of_ms, 200);
    assert_eq!(view.rows.len(), 1);
    let row = view.rows.first().ok_or("EC2 view row missing")?;
    assert_eq!(row.identity.account, "123456789012");
    assert_eq!(row.identity.region, "us-east-1");
    assert_eq!(row.identity.id, "i-123");
    assert_eq!(row.scope, aws_scope());
    assert_eq!(row.confidence, Confidence::Verified);
    assert_eq!(row.as_of_ms, 200);
    assert_eq!(view.coverage, q01::ScopeCoverageState::Complete);
    assert_eq!(row.mapping_version, MAPPING_V1);
    assert_eq!(row.status, ProjectionStatus::Projected);
    assert_eq!(
        row.field("id").and_then(|field| field.as_text()),
        Some("i-123")
    );
    assert_eq!(
        row.field("type").and_then(|field| field.as_text()),
        Some("t3.micro")
    );
    assert_eq!(
        row.field("state").and_then(|field| field.as_text()),
        Some("running")
    );
    assert!(row.provenance.iter().any(|item| matches!(
        item,
        ServiceProvenance::Source(q01::Provenance::ObservationHistory {
            source: "ec2-query-fixture",
            first_seen: 100,
            last_changed: 150,
            ..
        })
    )));
    Ok(())
}

#[test]
fn direct_projection_accepts_global_s3_and_rejects_cross_partition_scopes() -> TestResult {
    let catalog = catalog()?;
    let mut builder = RecordBuilder::new(1024, 16, 8)?;
    builder.begin_map(None)?;
    builder.end()?;
    let empty_record = builder.finish()?;
    let s3_scope = Scope {
        partition: "aws",
        account: Some("123456789012"),
        region: Some("global"),
    };
    let s3_identity = q01::ResourceIdentity {
        account: "123456789012",
        region: "global",
        kind: KindState::Known("AWS::S3::Bucket"),
        id: "bucket-1",
    };
    let global_row = project_direct(
        ServiceKind::S3Bucket,
        s3_identity,
        s3_scope,
        empty_record.as_bytes(),
        &catalog,
    )?;
    assert_eq!(global_row.identity, s3_identity);
    assert_eq!(global_row.scope, s3_scope);
    assert_eq!(global_row.status, ProjectionStatus::Partial);

    let ec2_record = ec2_record(&catalog, "i-123", "t3.micro", "running", None)?;
    let identity = q01::ResourceIdentity {
        account: "123456789012",
        region: "us-east-1",
        kind: KindState::Known("AWS::EC2::Instance"),
        id: "i-123",
    };
    let wrong_partition_name = Scope {
        partition: "aws-unknown",
        account: Some(identity.account),
        region: Some(identity.region),
    };
    assert_eq!(
        project_direct(
            ServiceKind::Ec2Instance,
            identity,
            wrong_partition_name,
            ec2_record.as_bytes(),
            &catalog,
        ),
        Err(ProjectionError::MissingIdentity),
    );
    let foreign_partition_region = Scope {
        partition: "aws-cn",
        account: Some(identity.account),
        region: Some(identity.region),
    };
    let global_ec2_scope = Scope {
        partition: "aws",
        account: Some(identity.account),
        region: Some("global"),
    };
    let global_ec2_identity = q01::ResourceIdentity {
        region: "global",
        ..identity
    };
    assert_eq!(
        project_direct(
            ServiceKind::Ec2Instance,
            global_ec2_identity,
            global_ec2_scope,
            ec2_record.as_bytes(),
            &catalog,
        ),
        Err(ProjectionError::KindMismatch),
    );
    assert_eq!(
        project_direct(
            ServiceKind::Ec2Instance,
            identity,
            foreign_partition_region,
            ec2_record.as_bytes(),
            &catalog,
        ),
        Err(ProjectionError::KindMismatch),
    );
    Ok(())
}

#[test]
fn absent_volume_size_remains_absent_instead_of_zero() -> TestResult {
    let catalog = catalog()?;
    let record = record_with_volume_size("vol-1", None)?;
    let identity = q01::ResourceIdentity {
        account: "123456789012",
        region: "us-east-1",
        kind: KindState::Known("AWS::EC2::Volume"),
        id: "vol-1",
    };
    let scope = Scope {
        partition: "aws",
        account: Some(identity.account),
        region: Some(identity.region),
    };
    let row = project_direct(
        ServiceKind::Ec2Volume,
        identity,
        scope,
        record.as_bytes(),
        &catalog,
    )?;
    let size = row.field("size_gib").ok_or("size field missing")?;
    assert_eq!(size.state, FieldState::Absent);
    assert_eq!(size.value, FieldValue::Integer(None));

    let zero_record = record_with_volume_size("vol-1", Some(0))?;
    let zero_row = project_direct(
        ServiceKind::Ec2Volume,
        identity,
        scope,
        zero_record.as_bytes(),
        &catalog,
    )?;
    let zero_size = zero_row
        .field("size_gib")
        .ok_or("zero size field missing")?;
    assert_eq!(zero_size.state, FieldState::Present);
    assert_eq!(zero_size.value, FieldValue::Integer(Some(0)));
    Ok(())
}

#[test]
fn unknown_kind_evidence_preserves_resource_scope_and_provenance() -> TestResult {
    let catalog = catalog()?;
    let mut builder = RecordBuilder::new(1024, 16, 8)?;
    builder.begin_map(None)?;
    builder.end()?;
    let record = builder.finish()?;
    let rows = [fixture::InventoryRow {
        kind: "vendor::new::resource",
        id: "opaque-1",
        record: &record,
    }];
    let history = [fixture::HistorySpec {
        kind: "vendor::new::resource",
        id: "opaque-1",
        first_seen: 100,
        last_changed: 150,
        provenance: "opaque-query-fixture",
        content_hash: None,
    }];
    let scope = Scope {
        partition: "aws",
        account: Some("123456789012"),
        region: Some("global"),
    };
    let bytes = fixture::snapshot_scoped_with_evidence(
        &catalog,
        200,
        &rows,
        &[("123456789012", "global")],
        &history,
        &[],
    )?;
    let identity = SnapshotIdentity::for_catalog(Partition::Aws, &catalog);
    let snapshot = open(&identity, &bytes)?;
    let view = q02::query(
        &snapshot,
        &catalog,
        QueryRequest {
            scope,
            kind: ServiceKind::S3Bucket,
            mapping_version: MAPPING_V1,
            limit: 1,
            after: None,
        },
        &CancellationToken::new(),
    )?;
    assert_eq!(view.as_of_ms, 200);
    assert_eq!(view.rows.len(), 0);
    assert_eq!(view.coverage, q01::ScopeCoverageState::Partial);
    assert_eq!(view.unknown_kinds.len(), 1);
    let evidence = view
        .unknown_kinds
        .first()
        .ok_or("unknown resource evidence missing")?;
    assert_eq!(
        evidence.identity.kind,
        KindState::Unknown("vendor::new::resource")
    );
    assert_eq!(evidence.identity.account, "123456789012");
    assert_eq!(evidence.identity.region, "global");
    assert_eq!(evidence.identity.id, "opaque-1");
    assert_eq!(evidence.as_of_ms, 200);
    assert_eq!(evidence.confidence, Confidence::Unknown);
    assert_eq!(evidence.record, record.as_bytes());
    assert!(evidence.provenance.iter().any(|item| matches!(
        item,
        q01::Provenance::ObservationHistory {
            source: "opaque-query-fixture",
            first_seen: 100,
            last_changed: 150,
            ..
        }
    )));
    Ok(())
}

#[test]
fn caller_query_validates_every_supported_mapping_schema() -> TestResult {
    let catalog = catalog()?;
    let mappings = [
        (
            ServiceKind::Ec2Instance,
            "AWS::EC2::Instance",
            "i-1",
            "us-east-1",
        ),
        (
            ServiceKind::Ec2Volume,
            "AWS::EC2::Volume",
            "vol-1",
            "us-east-1",
        ),
        (
            ServiceKind::RdsInstance,
            "AWS::RDS::DBInstance",
            "db-1",
            "us-east-1",
        ),
        (
            ServiceKind::LambdaFunction,
            "AWS::Lambda::Function",
            "function-1",
            "us-east-1",
        ),
        (
            ServiceKind::S3Bucket,
            "AWS::S3::Bucket",
            "bucket-1",
            "global",
        ),
        (ServiceKind::Vpc, "AWS::EC2::VPC", "vpc-1", "us-east-1"),
        (
            ServiceKind::LoadBalancer,
            "AWS::ElasticLoadBalancingV2::LoadBalancer",
            "lb-1",
            "us-east-1",
        ),
    ];
    let identity = SnapshotIdentity::for_catalog(Partition::Aws, &catalog);
    for (service_kind, resource_kind, resource_id, region) in mappings {
        let record = coverage::populated_record(service_kind, resource_id)?;
        let rows = [fixture::InventoryRow {
            kind: resource_kind,
            id: resource_id,
            record: &record,
        }];
        let snapshot_bytes =
            fixture::snapshot_scoped(&catalog, 200, &rows, &[("123456789012", region)])?;
        let snapshot = open(&identity, &snapshot_bytes)?;
        let scope = Scope {
            partition: "aws",
            account: Some("123456789012"),
            region: Some(region),
        };
        let view = q02::query(
            &snapshot,
            &catalog,
            QueryRequest {
                scope,
                kind: service_kind,
                mapping_version: MAPPING_V1,
                limit: 10,
                after: None,
            },
            &CancellationToken::new(),
        )?;
        assert_eq!(view.rows.len(), 1, "{resource_kind}");
        assert_eq!(
            view.rows
                .first()
                .ok_or("mapped query row missing")?
                .identity
                .kind,
            KindState::Known(resource_kind)
        );
        let row = view.rows.first().ok_or("mapped query row missing")?;
        assert_eq!(row.status, ProjectionStatus::Projected);
        coverage::assert_populated_service(row, service_kind)?;
    }
    Ok(())
}

#[test]
fn unknown_kind_evidence_downgrades_query_coverage() -> TestResult {
    let catalog = catalog()?;
    let mut builder = RecordBuilder::new(1024, 16, 8)?;
    builder.begin_map(None)?;
    builder.end()?;
    let record = builder.finish()?;
    let rows = [fixture::InventoryRow {
        kind: "vendor::new::resource",
        id: "opaque-1",
        record: &record,
    }];
    let snapshot_bytes =
        fixture::snapshot_scoped(&catalog, 200, &rows, &[("123456789012", "global")])?;
    let identity = SnapshotIdentity::for_catalog(Partition::Aws, &catalog);
    let snapshot = open(&identity, &snapshot_bytes)?;
    let scope = Scope {
        partition: "aws",
        account: Some("123456789012"),
        region: Some("global"),
    };
    let view = q02::query(
        &snapshot,
        &catalog,
        QueryRequest {
            scope,
            kind: ServiceKind::S3Bucket,
            mapping_version: MAPPING_V1,
            limit: 1,
            after: None,
        },
        &CancellationToken::new(),
    )?;
    assert!(view.rows.is_empty());
    assert_eq!(view.unknown_kinds.len(), 1);
    assert_eq!(view.coverage, q01::ScopeCoverageState::Partial);
    assert!(matches!(
        view.unknown_kinds
            .first()
            .map(|evidence| evidence.identity.kind),
        Some(KindState::Unknown("vendor::new::resource"))
    ));
    Ok(())
}

#[test]
fn continuation_keeps_exact_rows_scope_evidence_and_cursor_kind() -> TestResult {
    let catalog = catalog()?;
    let mut unknown_builder = RecordBuilder::new(1024, 16, 8)?;
    unknown_builder.begin_map(None)?;
    unknown_builder.end()?;
    let unknown_record = unknown_builder.finish()?;
    let first = ec2_record(&catalog, "i-1", "t3.micro", "running", None)?;
    let second = ec2_record(&catalog, "i-2", "t3.small", "stopped", None)?;
    let third = ec2_record(&catalog, "i-3", "t3.large", "running", None)?;
    let rows = [
        fixture::InventoryRow {
            kind: "A::B::Unknown",
            id: "opaque-1",
            record: &unknown_record,
        },
        fixture::InventoryRow {
            kind: "AWS::EC2::Instance",
            id: "i-1",
            record: &first,
        },
        fixture::InventoryRow {
            kind: "AWS::EC2::Instance",
            id: "i-2",
            record: &second,
        },
        fixture::InventoryRow {
            kind: "AWS::EC2::Instance",
            id: "i-3",
            record: &third,
        },
    ];
    let scopes = [
        ("123456789012", "us-east-1"),
        ("123456789012", "us-east-1"),
        ("123456789012", "us-east-1"),
        ("123456789012", "us-east-1"),
    ];
    let snapshot_bytes = fixture::snapshot_scoped(&catalog, 200, &rows, &scopes)?;
    let identity = SnapshotIdentity::for_catalog(Partition::Aws, &catalog);
    let snapshot = open(&identity, &snapshot_bytes)?;
    let request = QueryRequest {
        scope: aws_scope(),
        kind: ServiceKind::Ec2Instance,
        mapping_version: MAPPING_V1,
        limit: 1,
        after: None,
    };
    let first_page = q02::query(&snapshot, &catalog, request, &CancellationToken::new())?;
    assert_eq!(first_page.rows.len(), 1);
    assert_eq!(first_page.coverage, q01::ScopeCoverageState::Partial);
    assert_eq!(first_page.unknown_kinds.len(), 1);
    let first_id = first_page
        .rows
        .first()
        .ok_or("first page row missing")?
        .identity
        .id;
    let cursor = first_page.next.ok_or("first page cursor missing")?;
    let second_page = q02::query(
        &snapshot,
        &catalog,
        QueryRequest {
            after: Some(cursor),
            ..request
        },
        &CancellationToken::new(),
    )?;
    assert_eq!(second_page.rows.len(), 1);
    assert_eq!(second_page.coverage, q01::ScopeCoverageState::Partial);
    assert_eq!(second_page.unknown_kinds.len(), 1);
    let second_id = second_page
        .rows
        .first()
        .ok_or("second page row missing")?
        .identity
        .id;
    assert_ne!(first_id, second_id);
    let second_cursor = second_page.next.ok_or("second page cursor missing")?;
    let third_page = q02::query(
        &snapshot,
        &catalog,
        QueryRequest {
            after: Some(second_cursor),
            ..request
        },
        &CancellationToken::new(),
    )?;
    assert_eq!(third_page.rows.len(), 1);
    assert_eq!(
        third_page
            .rows
            .first()
            .ok_or("third page row missing")?
            .identity
            .id,
        "i-3"
    );
    assert!(third_page.next.is_none());
    let all_ids = [first_id, second_id, "i-3"];
    assert_eq!(all_ids, ["i-1", "i-2", "i-3"]);
    let mismatched_kind = q02::query(
        &snapshot,
        &catalog,
        QueryRequest {
            kind: ServiceKind::Vpc,
            after: Some(cursor),
            ..request
        },
        &CancellationToken::new(),
    );
    assert_eq!(
        mismatched_kind,
        Err(ProjectionError::Query(q01::QueryError::InvalidCursor))
    );
    let mismatched_mapping_version = q02::query(
        &snapshot,
        &catalog,
        QueryRequest {
            mapping_version: 2,
            after: Some(cursor),
            ..request
        },
        &CancellationToken::new(),
    );
    assert_eq!(
        mismatched_mapping_version,
        Err(ProjectionError::InvalidMappingVersion {
            requested: 2,
            supported: MAPPING_V1,
        })
    );
    let mismatched_service_mapping = q02::query(
        &snapshot,
        &catalog,
        QueryRequest {
            kind: ServiceKind::Vpc,
            mapping_version: MAPPING_V1,
            after: Some(cursor),
            ..request
        },
        &CancellationToken::new(),
    );
    assert_eq!(
        mismatched_service_mapping,
        Err(ProjectionError::Query(q01::QueryError::InvalidCursor))
    );
    let changed_page_size = q02::query(
        &snapshot,
        &catalog,
        QueryRequest {
            limit: 2,
            after: Some(cursor),
            ..request
        },
        &CancellationToken::new(),
    )?;
    assert_eq!(changed_page_size.rows.len(), 2);
    assert_eq!(
        changed_page_size
            .rows
            .first()
            .ok_or("continued row missing")?
            .identity
            .id,
        "i-2"
    );
    assert_eq!(
        changed_page_size
            .rows
            .get(1)
            .ok_or("third continued row missing")?
            .identity
            .id,
        "i-3"
    );
    let mismatched_mapping = q02::query(
        &snapshot,
        &catalog,
        QueryRequest {
            mapping_version: MAPPING_V1,
            kind: ServiceKind::Ec2Volume,
            after: Some(cursor),
            ..request
        },
        &CancellationToken::new(),
    );
    assert_eq!(
        mismatched_mapping,
        Err(ProjectionError::Query(q01::QueryError::InvalidCursor))
    );
    let changed_scope = Scope {
        partition: "aws",
        account: Some("123456789012"),
        region: Some("us-west-2"),
    };
    let mismatched_scope = q02::query(
        &snapshot,
        &catalog,
        QueryRequest {
            scope: changed_scope,
            after: Some(cursor),
            ..request
        },
        &CancellationToken::new(),
    );
    assert_eq!(
        mismatched_scope,
        Err(ProjectionError::Query(q01::QueryError::InvalidCursor))
    );
    Ok(())
}

#[test]
fn named_source_key_is_reported_as_name_segment() -> TestResult {
    let catalog = catalog()?;
    let mut builder = RecordBuilder::new(1024, 8, 4)?;
    builder.begin_map(None)?;
    builder.scalar(
        Some(KeyRef::Field(inventory_core::record::FieldId::new(13214)?)),
        ValueRef::Text("i-name"),
    )?;
    builder.scalar(
        Some(KeyRef::Field(inventory_core::record::FieldId::new(13296)?)),
        ValueRef::Text("t3.micro"),
    )?;
    builder.begin_map(Some(KeyRef::Field(inventory_core::record::FieldId::new(
        26130,
    )?)))?;
    builder.scalar(
        Some(KeyRef::Field(inventory_core::record::FieldId::new(17136)?)),
        ValueRef::Text("running"),
    )?;
    builder.end()?;
    builder.scalar(Some(KeyRef::Name("extra")), ValueRef::Text("value"))?;
    builder.end()?;
    let record = builder.finish()?;
    let identity = q01::ResourceIdentity {
        account: "123456789012",
        region: "us-east-1",
        kind: KindState::Known("AWS::EC2::Instance"),
        id: "i-name",
    };
    let row = project_direct(
        ServiceKind::Ec2Instance,
        identity,
        aws_scope(),
        record.as_bytes(),
        &catalog,
    )?;
    assert_eq!(row.status, ProjectionStatus::Partial);
    assert_eq!(
        row.field("id").and_then(|field| field.as_text()),
        Some("i-name")
    );
    assert_eq!(
        row.field("type").and_then(|field| field.as_text()),
        Some("t3.micro")
    );
    assert_eq!(
        row.field("state").and_then(|field| field.as_text()),
        Some("running")
    );
    assert!(row.provenance.iter().any(|item| matches!(
        item,
        ServiceProvenance::UnmappedSourceField { path, catalog_known: false }
            if matches!(path.as_slice(), [q02::SourcePathSegment::Name(name)] if name == "extra")
    )));
    Ok(())
}

fn record_with_volume_size(
    id: &str,
    size: Option<i64>,
) -> TestResult<inventory_core::record::Record> {
    let mut builder = RecordBuilder::new(1024, 16, 8)?;
    builder.begin_map(None)?;
    builder.scalar(
        Some(inventory_core::record::KeyRef::Field(
            inventory_core::record::FieldId::new(30011)?,
        )),
        inventory_core::record::ValueRef::Text(id),
    )?;
    if let Some(present_size) = size {
        builder.scalar(
            Some(inventory_core::record::KeyRef::Field(
                inventory_core::record::FieldId::new(25098)?,
            )),
            inventory_core::record::ValueRef::Int(present_size),
        )?;
    }
    builder.end()?;
    Ok(builder.finish()?)
}

#[test]
fn additive_source_field_is_reported_without_changing_mapped_values() -> TestResult {
    let catalog = catalog()?;
    let mut builder = RecordBuilder::new(1024, 16, 8)?;
    builder.begin_map(None)?;
    builder.scalar(
        Some(inventory_core::record::KeyRef::Field(
            inventory_core::record::FieldId::new(13214)?,
        )),
        inventory_core::record::ValueRef::Text("i-added"),
    )?;
    builder.scalar(
        Some(inventory_core::record::KeyRef::Field(
            inventory_core::record::FieldId::new(13296)?,
        )),
        inventory_core::record::ValueRef::Text("t3.micro"),
    )?;
    builder.begin_map(Some(inventory_core::record::KeyRef::Field(
        inventory_core::record::FieldId::new(26130)?,
    )))?;
    builder.scalar(
        Some(inventory_core::record::KeyRef::Field(
            inventory_core::record::FieldId::new(17136)?,
        )),
        inventory_core::record::ValueRef::Text("running"),
    )?;
    builder.end()?;
    builder.scalar(
        Some(inventory_core::record::KeyRef::Field(
            inventory_core::record::FieldId::new(60000)?,
        )),
        inventory_core::record::ValueRef::Text("new-field"),
    )?;
    builder.scalar(
        Some(inventory_core::record::KeyRef::Name("newField")),
        inventory_core::record::ValueRef::Text("named-addition"),
    )?;
    builder.end()?;
    let record = builder.finish()?;
    let identity = q01::ResourceIdentity {
        account: "123456789012",
        region: "us-east-1",
        kind: KindState::Known("AWS::EC2::Instance"),
        id: "i-added",
    };
    let row = project_direct(
        ServiceKind::Ec2Instance,
        identity,
        aws_scope(),
        record.as_bytes(),
        &catalog,
    )?;

    assert_eq!(row.status, ProjectionStatus::Partial);
    assert_eq!(
        row.field("id").and_then(|field| field.as_text()),
        Some("i-added")
    );
    let rows = [fixture::InventoryRow {
        kind: "AWS::EC2::Instance",
        id: "i-added",
        record: &record,
    }];
    let history = [fixture::HistorySpec {
        kind: "AWS::EC2::Instance",
        id: "i-added",
        first_seen: 100,
        last_changed: 150,
        provenance: "ec2-additive-fixture",
        content_hash: None,
    }];
    let snapshot_bytes = fixture::snapshot_scoped_with_evidence(
        &catalog,
        200,
        &rows,
        &[("123456789012", "us-east-1")],
        &history,
        &[],
    )?;
    let next_identity = SnapshotIdentity::for_catalog(Partition::Aws, &catalog);
    let snapshot = open(&next_identity, &snapshot_bytes)?;
    let view = q02::query(
        &snapshot,
        &catalog,
        QueryRequest {
            scope: aws_scope(),
            kind: ServiceKind::Ec2Instance,
            mapping_version: MAPPING_V1,
            limit: 10,
            after: None,
        },
        &CancellationToken::new(),
    )?;
    assert_eq!(view.rows.len(), 1);
    let projected = view.rows.first().ok_or("additive caller row missing")?;
    assert_eq!(projected.status, ProjectionStatus::Partial);
    assert!(projected.provenance.iter().any(|item| matches!(
        item,
        ServiceProvenance::UnmappedSourceField { path, catalog_known: false }
            if path == &[q02::SourcePathSegment::Field(60000)]
    )));
    assert_eq!(
        projected.field("id").and_then(|field| field.as_text()),
        Some("i-added")
    );
    assert_eq!(
        projected.field("type").and_then(|field| field.as_text()),
        Some("t3.micro")
    );
    assert_eq!(
        projected.field("state").and_then(|field| field.as_text()),
        Some("running")
    );
    assert!(projected.provenance.iter().any(|item| matches!(
        item,
        ServiceProvenance::UnmappedSourceField { path, catalog_known: false }
            if path == &[q02::SourcePathSegment::Field(60000)]
    )));
    assert!(projected.provenance.iter().any(|item| matches!(
        item,
        ServiceProvenance::UnmappedSourceField { path, catalog_known: false }
            if matches!(path.as_slice(), [q02::SourcePathSegment::Name(name)] if name == "newField")
    )));
    Ok(())
}
