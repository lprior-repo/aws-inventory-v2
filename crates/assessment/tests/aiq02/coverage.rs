use super::{TestResult, aws_scope, catalog, fixture};
use inventory_assessment::query::q01::{self, Scope};
use inventory_assessment::query::q02::{
    self, FieldState, FieldValue, MAPPING_V1, ProjectionError, ProjectionStatus, QueryRequest,
    ServiceKind,
};
use inventory_assessment::snapshot::SnapshotIdentity;
use inventory_assessment::snapshot::snap::{Snapshot, open};
use inventory_core::catalog::runtime::RuntimeCatalog;
use inventory_core::record::{FieldId, KeyRef, Record, RecordBuilder, Time, ValueRef};
use inventory_fleet_core::Partition;
use proptest::prelude::*;
use std::fmt::Display;
use tokio_util::sync::CancellationToken;

fn add_field(builder: &mut RecordBuilder, id: u32, value: ValueRef<'_>) -> TestResult {
    builder.scalar(Some(KeyRef::Field(FieldId::new(id)?)), value)?;
    Ok(())
}

pub(super) fn populated_record(kind: ServiceKind, identity_id: &str) -> TestResult<Record> {
    let mut builder = RecordBuilder::new(4096, 32, 8)?;
    builder.begin_map(None)?;
    match kind {
        ServiceKind::Ec2Instance => {
            add_field(&mut builder, 13214, ValueRef::Text(identity_id))?;
            add_field(&mut builder, 13296, ValueRef::Text("t3.micro"))?;
            builder.begin_map(Some(KeyRef::Field(FieldId::new(26130)?)))?;
            add_field(&mut builder, 17136, ValueRef::Text("running"))?;
            builder.end()?;
        }
        ServiceKind::Ec2Volume => {
            add_field(&mut builder, 30011, ValueRef::Text(identity_id))?;
            add_field(&mut builder, 25098, ValueRef::Int(42))?;
            add_field(&mut builder, 30036, ValueRef::Text("gp3"))?;
            add_field(&mut builder, 2406, ValueRef::Text("us-east-1a"))?;
        }
        ServiceKind::RdsInstance => {
            add_field(&mut builder, 6439, ValueRef::Text(identity_id))?;
            add_field(&mut builder, 6437, ValueRef::Text("db.t3.micro"))?;
            add_field(&mut builder, 6442, ValueRef::Text("available"))?;
            add_field(&mut builder, 9225, ValueRef::Text("postgres"))?;
        }
        ServiceKind::LambdaFunction => {
            add_field(&mut builder, 11194, ValueRef::Text("worker"))?;
            add_field(
                &mut builder,
                11174,
                ValueRef::Text("arn:aws:lambda:us-east-1:123456789012:function:worker"),
            )?;
            add_field(&mut builder, 23245, ValueRef::Text("python3.12"))?;
            add_field(&mut builder, 11731, ValueRef::Text("app.handler"))?;
        }
        ServiceKind::S3Bucket => {
            add_field(&mut builder, 17136, ValueRef::Text("archive"))?;
            add_field(&mut builder, 3222, ValueRef::Text("us-east-1"))?;
            add_field(
                &mut builder,
                5994,
                ValueRef::Time(Time::new(1_700_000_000, 123_456_789)?),
            )?;
        }
        ServiceKind::Vpc => {
            add_field(&mut builder, 30111, ValueRef::Text(identity_id))?;
            add_field(&mut builder, 26130, ValueRef::Text("available"))?;
            add_field(&mut builder, 4155, ValueRef::Text("10.0.0.0/16"))?;
            add_field(&mut builder, 13748, ValueRef::Bool(false))?;
        }
        ServiceKind::LoadBalancer => {
            add_field(
                &mut builder,
                15178,
                ValueRef::Text(
                    "arn:aws:elasticloadbalancing:us-east-1:123456789012:loadbalancer/app/lb-1",
                ),
            )?;
            add_field(&mut builder, 15183, ValueRef::Text("lb-1"))?;
            add_field(&mut builder, 6514, ValueRef::Text("lb-1.example.com"))?;
            add_field(&mut builder, 23875, ValueRef::Text("internet-facing"))?;
            add_field(&mut builder, 28770, ValueRef::Text("application"))?;
            add_field(&mut builder, 30111, ValueRef::Text("vpc-1"))?;
        }
    }
    builder.end()?;
    Ok(builder.finish()?)
}

fn assert_fields<'a>(row: &q02::ServiceRow<'a>, expected: &[(&str, FieldValue<'a>)]) -> TestResult {
    assert_eq!(row.fields.len(), expected.len());
    assert!(
        row.fields
            .iter()
            .all(|field| field.state == FieldState::Present)
    );
    for (name, value) in expected {
        assert_eq!(row.field(name).ok_or("mapped field missing")?.value, *value);
    }
    Ok(())
}

pub(super) fn assert_populated_service(row: &q02::ServiceRow<'_>, kind: ServiceKind) -> TestResult {
    match kind {
        ServiceKind::Ec2Instance => assert_fields(
            row,
            &[
                ("id", FieldValue::Text(Some(row.identity.id))),
                ("type", FieldValue::Text(Some("t3.micro"))),
                ("state", FieldValue::Text(Some("running"))),
            ],
        ),
        ServiceKind::Ec2Volume => assert_fields(
            row,
            &[
                ("id", FieldValue::Text(Some(row.identity.id))),
                ("size_gib", FieldValue::Integer(Some(42))),
                ("volume_type", FieldValue::Text(Some("gp3"))),
                ("availability_zone", FieldValue::Text(Some("us-east-1a"))),
            ],
        ),
        ServiceKind::RdsInstance => assert_fields(
            row,
            &[
                ("id", FieldValue::Text(Some(row.identity.id))),
                ("class", FieldValue::Text(Some("db.t3.micro"))),
                ("status", FieldValue::Text(Some("available"))),
                ("engine", FieldValue::Text(Some("postgres"))),
            ],
        ),
        ServiceKind::LambdaFunction => assert_fields(
            row,
            &[
                ("name", FieldValue::Text(Some("worker"))),
                (
                    "arn",
                    FieldValue::Text(Some(
                        "arn:aws:lambda:us-east-1:123456789012:function:worker",
                    )),
                ),
                ("runtime", FieldValue::Text(Some("python3.12"))),
                ("handler", FieldValue::Text(Some("app.handler"))),
            ],
        ),
        ServiceKind::S3Bucket => assert_fields(
            row,
            &[
                ("name", FieldValue::Text(Some("archive"))),
                ("region", FieldValue::Text(Some("us-east-1"))),
                (
                    "creation_date",
                    FieldValue::Timestamp(Some((1_700_000_000, 123_456_789))),
                ),
            ],
        ),
        ServiceKind::Vpc => assert_fields(
            row,
            &[
                ("id", FieldValue::Text(Some(row.identity.id))),
                ("state", FieldValue::Text(Some("available"))),
                ("cidr_block", FieldValue::Text(Some("10.0.0.0/16"))),
                ("is_default", FieldValue::Boolean(Some(false))),
            ],
        ),
        ServiceKind::LoadBalancer => assert_fields(
            row,
            &[
                (
                    "arn",
                    FieldValue::Text(Some(
                        "arn:aws:elasticloadbalancing:us-east-1:123456789012:loadbalancer/app/lb-1",
                    )),
                ),
                ("name", FieldValue::Text(Some("lb-1"))),
                ("dns_name", FieldValue::Text(Some("lb-1.example.com"))),
                ("scheme", FieldValue::Text(Some("internet-facing"))),
                ("type", FieldValue::Text(Some("application"))),
                ("vpc_id", FieldValue::Text(Some("vpc-1"))),
            ],
        ),
    }
}

fn request(scope: Scope<'_>, kind: ServiceKind, limit: usize) -> QueryRequest<'_> {
    QueryRequest {
        scope,
        kind,
        mapping_version: MAPPING_V1,
        limit,
        after: None,
    }
}

fn query_ec2<'a>(
    snapshot: &'a Snapshot<'_>,
    catalog: &'a RuntimeCatalog<'_>,
    scope: Scope<'a>,
) -> Result<q02::ServiceView<'a>, ProjectionError> {
    q02::query(
        snapshot,
        catalog,
        request(scope, ServiceKind::Ec2Instance, 10),
        &CancellationToken::new(),
    )
}

fn prop_try<T, E: Display>(
    result: std::result::Result<T, E>,
) -> std::result::Result<T, TestCaseError> {
    result.map_err(|error| TestCaseError::fail(error.to_string()))
}

#[test]
fn caller_query_populates_every_mapped_service_field() -> TestResult {
    let catalog = catalog()?;
    let identity = SnapshotIdentity::for_catalog(Partition::Aws, &catalog);
    let cases = [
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
    for (kind, source_kind, id, region) in cases {
        let record = populated_record(kind, id)?;
        let rows = [fixture::InventoryRow {
            kind: source_kind,
            id,
            record: &record,
        }];
        let bytes = fixture::snapshot_scoped(&catalog, 200, &rows, &[("123456789012", region)])?;
        let snapshot = open(&identity, &bytes)?;
        let scope = Scope {
            partition: "aws",
            account: Some("123456789012"),
            region: Some(region),
        };
        let view = q02::query(
            &snapshot,
            &catalog,
            request(scope, kind, 10),
            &CancellationToken::new(),
        )?;
        let row = view.rows.first().ok_or("service query row missing")?;
        assert_eq!(row.status, ProjectionStatus::Projected);
        assert_populated_service(row, kind)?;
    }
    Ok(())
}

#[test]
fn ec2_query_keeps_state_and_mixed_account_region_identity() -> TestResult {
    let catalog = catalog()?;
    let identity = SnapshotIdentity::for_catalog(Partition::Aws, &catalog);
    let east = super::ec2_record(&catalog, "i-east", "t3.micro", "running", None)?;
    let west = super::ec2_record(&catalog, "i-west", "m7i.large", "stopped", None)?;
    let other = super::ec2_record(&catalog, "i-other", "c7g.xlarge", "pending", None)?;
    let decoy = super::ec2_record(&catalog, "i-decoy", "t3.nano", "stopped", None)?;
    let rows = [
        fixture::InventoryRow {
            kind: "AWS::EC2::Instance",
            id: "i-east",
            record: &east,
        },
        fixture::InventoryRow {
            kind: "AWS::EC2::Instance",
            id: "i-west",
            record: &west,
        },
        fixture::InventoryRow {
            kind: "AWS::EC2::Instance",
            id: "i-other",
            record: &other,
        },
        fixture::InventoryRow {
            kind: "AWS::EC2::Instance",
            id: "i-decoy",
            record: &decoy,
        },
    ];
    let scopes = [
        ("123456789012", "us-east-1"),
        ("123456789012", "us-west-2"),
        ("210987654321", "us-east-1"),
        ("210987654321", "us-west-2"),
    ];
    let bytes = fixture::snapshot_scoped(&catalog, 200, &rows, &scopes)?;
    let snapshot = open(&identity, &bytes)?;
    for (scope, expected_id, expected_state) in [
        (
            Scope {
                partition: "aws",
                account: Some("123456789012"),
                region: Some("us-east-1"),
            },
            "i-east",
            "running",
        ),
        (
            Scope {
                partition: "aws",
                account: Some("123456789012"),
                region: Some("us-west-2"),
            },
            "i-west",
            "stopped",
        ),
        (
            Scope {
                partition: "aws",
                account: Some("210987654321"),
                region: Some("us-east-1"),
            },
            "i-other",
            "pending",
        ),
        (
            Scope {
                partition: "aws",
                account: Some("210987654321"),
                region: Some("us-west-2"),
            },
            "i-decoy",
            "stopped",
        ),
    ] {
        let filtered = query_ec2(&snapshot, &catalog, scope)?;
        assert_eq!(filtered.rows.len(), 1);
        assert_eq!(filtered.as_of_ms, 200);
        assert_eq!(filtered.coverage, q01::ScopeCoverageState::Complete);
        let row = filtered.rows.first().ok_or("scoped EC2 row missing")?;
        assert_eq!(row.identity.id, expected_id);
        assert_eq!(row.as_of_ms, 200);
        assert_eq!(row.confidence, q01::Confidence::Unknown);
        assert!(row.provenance.is_empty());
        assert_eq!(
            row.field("state").and_then(|field| field.as_text()),
            Some(expected_state)
        );
    }
    let account_only = query_ec2(
        &snapshot,
        &catalog,
        Scope {
            partition: "aws",
            account: Some("123456789012"),
            region: None,
        },
    )?;
    assert_eq!(account_only.rows.len(), 2);
    assert!(
        account_only
            .rows
            .iter()
            .all(|row| row.identity.account == "123456789012")
    );
    assert!(
        account_only
            .rows
            .iter()
            .any(|row| row.identity.region == "us-east-1")
    );
    assert!(
        account_only
            .rows
            .iter()
            .any(|row| row.identity.region == "us-west-2")
    );

    let region_only = query_ec2(
        &snapshot,
        &catalog,
        Scope {
            partition: "aws",
            account: None,
            region: Some("us-west-2"),
        },
    )?;
    assert_eq!(region_only.rows.len(), 2);
    assert!(
        region_only
            .rows
            .iter()
            .all(|row| row.identity.region == "us-west-2")
    );
    assert!(
        region_only
            .rows
            .iter()
            .any(|row| row.identity.id == "i-west")
    );
    assert!(
        region_only
            .rows
            .iter()
            .any(|row| row.identity.id == "i-decoy")
    );
    let excluded = query_ec2(
        &snapshot,
        &catalog,
        Scope {
            partition: "aws",
            account: Some("999999999999"),
            region: Some("us-west-2"),
        },
    )?;
    assert!(excluded.rows.is_empty());
    Ok(())
}

fn malformed_ec2_record() -> TestResult<Record> {
    let mut builder = RecordBuilder::new(1024, 16, 8)?;
    builder.begin_map(None)?;
    add_field(&mut builder, 13214, ValueRef::Text("i-expected"))?;
    add_field(&mut builder, 13296, ValueRef::Int(42))?;
    builder.end()?;
    Ok(builder.finish()?)
}

proptest! {
    #![proptest_config(ProptestConfig {
        cases: 32,
        rng_seed: proptest::test_runner::RngSeed::Fixed(20261218),
        ..ProptestConfig::default()
    })]

    #[test]
    fn generated_scope_projects_only_matching_ec2_resources(
        suffix in "[a-z0-9]{2,12}",
        instance_type in prop::sample::select(&["t3.micro", "m7i.large", "c7g.xlarge"]),
        state in prop::sample::select(&["running", "stopped", "pending"]),
        use_second_account in any::<bool>(),
        use_west_region in any::<bool>(),
    ) {
        let catalog = prop_try(catalog())?;
        let identity = SnapshotIdentity::for_catalog(Partition::Aws, &catalog);
        let target_id = format!("i-{suffix}");
        let target_account = if use_second_account { "210987654321" } else { "123456789012" };
        let target_region = if use_west_region { "us-west-2" } else { "us-east-1" };
        let target = prop_try(super::ec2_record(&catalog, &target_id, instance_type, state, None))?;
        let other_account = if use_second_account { "123456789012" } else { "210987654321" };
        let other_region = if use_west_region { "us-east-1" } else { "us-west-2" };
        let other_a = prop_try(super::ec2_record(&catalog, "i-decoy-a", "t3.small", "stopped", None))?;
        let other_b = prop_try(super::ec2_record(&catalog, "i-decoy-b", "m7i.large", "pending", None))?;
        let other_c = prop_try(super::ec2_record(&catalog, "i-decoy-c", "c7g.xlarge", "running", None))?;
        let rows = [
            fixture::InventoryRow { kind: "AWS::EC2::Instance", id: &target_id, record: &target },
            fixture::InventoryRow { kind: "AWS::EC2::Instance", id: "i-decoy-a", record: &other_a },
            fixture::InventoryRow { kind: "AWS::EC2::Instance", id: "i-decoy-b", record: &other_b },
            fixture::InventoryRow { kind: "AWS::EC2::Instance", id: "i-decoy-c", record: &other_c },
        ];
        let mut scoped_rows = vec![
            ((target_account, target_region), rows[0]),
            ((target_account, other_region), rows[1]),
            ((other_account, target_region), rows[2]),
            ((other_account, other_region), rows[3]),
        ];
        scoped_rows.sort_unstable_by_key(|((account, region), row)| {
            (*account, *region, row.kind, row.id)
        });
        let scopes = scoped_rows.iter().map(|(scope, _)| *scope).collect::<Vec<_>>();
        let rows_iter = scoped_rows.iter().map(|(_, row)| *row).collect::<Vec<_>>();
        let bytes = prop_try(fixture::snapshot_scoped(&catalog, 200, &rows_iter, &scopes))?;
        let snapshot = prop_try(open(&identity, &bytes))?;
        let scope = Scope { partition: "aws", account: Some(target_account), region: Some(target_region) };
        let view = query_ec2(&snapshot, &catalog, scope)?;
        prop_assert_eq!(view.rows.len(), 1);
        let row = view.rows.first().ok_or_else(|| TestCaseError::fail("matching EC2 resource missing"))?;
        prop_assert_eq!(row.identity.id, target_id.as_str());
        prop_assert_eq!(row.identity.account, target_account);
        prop_assert_eq!(row.identity.region, target_region);
        prop_assert_eq!(row.field("type").and_then(|field| field.as_text()), Some(instance_type));
        prop_assert_eq!(row.field("state").and_then(|field| field.as_text()), Some(state));
        prop_assert_eq!(row.confidence, q01::Confidence::Unknown);
        prop_assert!(row.provenance.is_empty());
        prop_assert_eq!(view.as_of_ms, 200);
        prop_assert_eq!(view.coverage, q01::ScopeCoverageState::Complete);
        prop_assert!(!view.rows.iter().any(|candidate| candidate.identity.id.starts_with("i-decoy-")));

        let account_only = query_ec2(&snapshot, &catalog, Scope { partition: "aws", account: Some(target_account), region: None })?;
        prop_assert_eq!(account_only.rows.len(), 2);
        prop_assert!(account_only.rows.iter().all(|candidate| candidate.identity.account == target_account));
        prop_assert!(account_only.rows.iter().any(|candidate| candidate.identity.region == target_region));
        prop_assert!(account_only.rows.iter().any(|candidate| candidate.identity.region == other_region));

        let region_only = query_ec2(&snapshot, &catalog, Scope { partition: "aws", account: None, region: Some(target_region) })?;
        prop_assert_eq!(region_only.rows.len(), 2);
        prop_assert!(region_only.rows.iter().all(|candidate| candidate.identity.region == target_region));
        prop_assert!(region_only.rows.iter().any(|candidate| candidate.identity.account == target_account));
        prop_assert!(region_only.rows.iter().any(|candidate| candidate.identity.account == other_account));

        let no_match = query_ec2(&snapshot, &catalog, Scope { partition: "aws", account: Some("999999999999"), region: Some(target_region) })?;
        prop_assert!(no_match.rows.is_empty());
    }
}

#[test]
fn caller_query_rejects_identity_and_malformed_values_then_recovers() -> TestResult {
    let catalog = catalog()?;
    let identity = SnapshotIdentity::for_catalog(Partition::Aws, &catalog);
    let wrong = super::ec2_record(&catalog, "i-other", "t3.micro", "running", None)?;
    let malformed = malformed_ec2_record()?;
    let valid = super::ec2_record(&catalog, "i-expected", "t3.micro", "running", None)?;
    let records = [wrong, malformed, valid];
    let errors = [
        Some(ProjectionError::KindMismatch),
        Some(ProjectionError::MalformedRecord),
        None,
    ];
    for (index, expected) in errors.into_iter().enumerate() {
        let record = records.get(index).ok_or("recovery record missing")?;
        let rows = [fixture::InventoryRow {
            kind: "AWS::EC2::Instance",
            id: "i-expected",
            record,
        }];
        let as_of = 200_i64
            .checked_add(i64::try_from(index)?)
            .ok_or("timestamp overflow")?;
        let bytes =
            fixture::snapshot_scoped(&catalog, as_of, &rows, &[("123456789012", "us-east-1")])?;
        let snapshot = open(&identity, &bytes)?;
        let result = q02::query(
            &snapshot,
            &catalog,
            request(aws_scope(), ServiceKind::Ec2Instance, 1),
            &CancellationToken::new(),
        );
        match expected {
            Some(error) => assert_eq!(result, Err(error)),
            None => {
                let view = result?;
                let row = view.rows.first().ok_or("recovered row missing")?;
                assert_eq!(row.status, ProjectionStatus::Projected);
                assert_eq!(
                    row.field("id").and_then(|field| field.as_text()),
                    Some("i-expected")
                );
            }
        }
    }
    Ok(())
}

#[test]
fn ec2_query_matches_independent_values_for_running_stopped_and_pending() -> TestResult {
    let catalog = catalog()?;
    let identity = SnapshotIdentity::for_catalog(Partition::Aws, &catalog);
    let cases = [
        ("i-running", "t3.micro", "running"),
        ("i-stopped", "m7i.large", "stopped"),
        ("i-pending", "c7g.xlarge", "pending"),
    ];
    for (id, instance_type, state) in cases {
        let record = super::ec2_record(&catalog, id, instance_type, state, None)?;
        let rows = [fixture::InventoryRow {
            kind: "AWS::EC2::Instance",
            id,
            record: &record,
        }];
        let bytes =
            fixture::snapshot_scoped(&catalog, 200, &rows, &[("123456789012", "us-east-1")])?;
        let snapshot = open(&identity, &bytes)?;
        let view = query_ec2(&snapshot, &catalog, aws_scope())?;
        let row = view.rows.first().ok_or("oracle row missing")?;
        assert_fields(
            row,
            &[
                ("id", FieldValue::Text(Some(id))),
                ("type", FieldValue::Text(Some(instance_type))),
                ("state", FieldValue::Text(Some(state))),
            ],
        )?;
    }
    Ok(())
}

fn volume_with_size(size: Option<i64>) -> TestResult<Record> {
    let mut builder = RecordBuilder::new(1024, 16, 8)?;
    builder.begin_map(None)?;
    add_field(&mut builder, 30011, ValueRef::Text("vol-1"))?;
    if let Some(present_size) = size {
        add_field(&mut builder, 25098, ValueRef::Int(present_size))?;
    }
    add_field(&mut builder, 30036, ValueRef::Text("gp3"))?;
    add_field(&mut builder, 2406, ValueRef::Text("us-east-1a"))?;
    builder.end()?;
    Ok(builder.finish()?)
}

fn query_volume_size(
    catalog: &RuntimeCatalog<'_>,
    identity: &SnapshotIdentity,
    record: &Record,
    as_of: i64,
) -> TestResult<(FieldState, Option<i64>)> {
    let rows = [fixture::InventoryRow {
        kind: "AWS::EC2::Volume",
        id: "vol-1",
        record,
    }];
    let bytes = fixture::snapshot_scoped(catalog, as_of, &rows, &[("123456789012", "us-east-1")])?;
    let snapshot = open(identity, &bytes)?;
    let view = q02::query(
        &snapshot,
        catalog,
        request(aws_scope(), ServiceKind::Ec2Volume, 1),
        &CancellationToken::new(),
    )?;
    let field = view
        .rows
        .first()
        .and_then(|row| row.field("size_gib"))
        .ok_or("volume size missing")?;
    let FieldValue::Integer(value) = field.value else {
        return Err("volume size has wrong type".into());
    };
    Ok((field.state, value))
}

#[test]
fn caller_query_distinguishes_absent_volume_size_from_present_zero() -> TestResult {
    let catalog = catalog()?;
    let identity = SnapshotIdentity::for_catalog(Partition::Aws, &catalog);
    let absent = volume_with_size(None)?;
    let zero = volume_with_size(Some(0))?;
    assert_eq!(
        query_volume_size(&catalog, &identity, &absent, 200)?,
        (FieldState::Absent, None)
    );
    assert_eq!(
        query_volume_size(&catalog, &identity, &zero, 201)?,
        (FieldState::Present, Some(0))
    );
    Ok(())
}

#[test]
fn changed_snapshot_content_invalidates_service_cursor() -> TestResult {
    let catalog = catalog()?;
    let identity = SnapshotIdentity::for_catalog(Partition::Aws, &catalog);
    let first = super::ec2_record(&catalog, "i-1", "t3.micro", "running", None)?;
    let second = super::ec2_record(&catalog, "i-2", "t3.small", "stopped", None)?;
    let changed = super::ec2_record(&catalog, "i-2", "t3.large", "running", None)?;
    let first_row = fixture::InventoryRow {
        kind: "AWS::EC2::Instance",
        id: "i-1",
        record: &first,
    };
    let second_row = fixture::InventoryRow {
        kind: "AWS::EC2::Instance",
        id: "i-2",
        record: &second,
    };
    let rows = [first_row, second_row];
    let changed_rows = [
        first_row,
        fixture::InventoryRow {
            record: &changed,
            ..second_row
        },
    ];
    let scopes = [("123456789012", "us-east-1"), ("123456789012", "us-east-1")];
    let bytes = fixture::snapshot_scoped(&catalog, 200, &rows, &scopes)?;
    let snapshot = open(&identity, &bytes)?;
    let view = q02::query(
        &snapshot,
        &catalog,
        request(aws_scope(), ServiceKind::Ec2Instance, 1),
        &CancellationToken::new(),
    )?;
    let cursor = view.next.ok_or("service cursor missing")?;
    let changed_bytes = fixture::snapshot_scoped(&catalog, 200, &changed_rows, &scopes)?;
    let changed_snapshot = open(&identity, &changed_bytes)?;
    let continued = QueryRequest {
        after: Some(cursor),
        ..request(aws_scope(), ServiceKind::Ec2Instance, 1)
    };
    assert_eq!(
        q02::query(
            &changed_snapshot,
            &catalog,
            continued,
            &CancellationToken::new()
        ),
        Err(ProjectionError::Query(q01::QueryError::InvalidCursor))
    );
    Ok(())
}
