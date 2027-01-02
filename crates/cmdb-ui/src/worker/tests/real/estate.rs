use super::*;
use crate::data::Estate;
use crate::worker::projection::graph_node_key;
use fixtures::{await_event, everything_deployed, ui_edge};
use inventory_core::record::{FieldId, Key, Record, Value};
use sqlx::{Connection, PgConnection};
use std::collections::BTreeMap;

#[path = "estate/vpc_evidence.rs"]
mod vpc_evidence;

async fn estate(worker: &DataWorker) -> TestResult<(Estate, Option<String>)> {
    let waited = tokio::time::timeout(Duration::from_secs(20), async {
        loop {
            if let Some(event) = worker.test_estate()? {
                return Ok::<_, String>(event);
            }
            tokio::task::yield_now().await;
        }
    })
    .await
    .map_err(|_| "real worker published no estate map")??;
    match waited {
        WorkerEvent::Estate { estate, error } => Ok((estate, error)),
        other => Err(format!("expected the estate map, got {other:?}").into()),
    }
}

#[test]
#[ignore = "requires INVENTORY_POSTGRES_URL"]
fn estate_relationship_read_retries_after_a_transient_table_lock_without_restarting_worker()
-> TestResult {
    supervised_async(|| async {
        let fixture = Fixture::new().await?;
        let relation = edge(
            &root(),
            &node(ACCOUNT, REGION, KIND, "neighbor"),
            "references",
            "model",
        );
        fixture
            .commit(
                "seed",
                ACCOUNT,
                REGION,
                &[("shared", "root"), ("neighbor", "neighbor")],
                std::slice::from_ref(&relation),
                1,
            )
            .await?;
        let worker = DataWorker::start(
            WorkerConfig {
                database: Some(fixture.url().to_owned()),
                deployment: everything_deployed,
                timeouts: RefreshTimeouts {
                    refresh: Duration::from_secs(1),
                    classify: Duration::from_secs(2),
                },
                ..WorkerConfig::default()
            },
            SignalToUI::default(),
        );
        let (_, initial_rows, _) = snapshot(&worker).await?;
        assert_eq!(initial_rows.len(), 2);
        let (initial_estate, initial_error) = estate(&worker).await?;
        assert_eq!(initial_error, None);
        assert_eq!(initial_estate.edges.len(), 1);
        fixture
            .commit(
                "changed",
                ACCOUNT,
                REGION,
                &[
                    ("shared", "renamed"),
                    ("neighbor", "neighbor"),
                    ("extra", "extra"),
                ],
                &[relation],
                2,
            )
            .await?;

        let mut connection = PgConnection::connect(fixture.url()).await?;
        let mut transaction = connection.begin().await?;
        sqlx::query("LOCK TABLE inventory.edges IN ACCESS EXCLUSIVE MODE")
            .execute(&mut *transaction)
            .await?;
        worker.refresh(Filter::default())?;
        let failed = await_event(&worker, true).await?;
        assert!(matches!(
            failed,
            WorkerEvent::Snapshot { error: Some(_), .. }
        ));
        transaction.rollback().await?;

        worker.refresh(Filter::default())?;
        let (_, recovered_rows, _) = snapshot(&worker).await?;
        assert_eq!(recovered_rows.len(), 3);
        assert!(recovered_rows.iter().any(|row| row.id == "extra"));
        let (recovered_estate, recovered_error) = estate(&worker).await?;
        assert_eq!(recovered_error, None);
        assert_eq!(recovered_estate.edges.len(), 1);
        drop(worker);
        fixture.finish().await
    })
}

#[test]
#[ignore = "requires INVENTORY_POSTGRES_URL"]
fn given_kinds_the_deployment_rule_does_not_know_when_worker_starts_then_nothing_is_listed_and_all_are_counted_unclassified()
-> TestResult {
    supervised_async(|| async {
        let fixture = Fixture::new().await?;
        fixture
            .commit(
                "seed",
                ACCOUNT,
                REGION,
                &[("shared", "root"), ("b", "neighbor")],
                &[],
                1,
            )
            .await?;
        let worker = DataWorker::start(
            WorkerConfig {
                database: Some(fixture.url().to_owned()),
                ..WorkerConfig::default()
            },
            SignalToUI::default(),
        );
        let (counts, rows, total) = snapshot(&worker).await?;
        assert_eq!((counts, rows, total), (Counts::default(), Vec::new(), 0));
        let (estate, error) = estate(&worker).await?;
        assert_eq!(error, None);
        assert!(estate.nodes.is_empty());
        assert_eq!(estate.edges, Vec::new());
        assert_eq!(estate.excluded, 0);
        assert_eq!(estate.unclassified, 2);
        assert_eq!(estate.unreadable, 0);
        assert_eq!(estate.records.len(), 2);
        assert!(estate.records.iter().all(|record| {
            record.disposition == inventory_assessment::evidence::estate::EstateDisposition::Unknown
                && record.reason
                    == inventory_assessment::evidence::estate::EstateReason::NoDeploymentRule
                && record.account == ACCOUNT
                && record.region == REGION
                && record.kind == KIND
        }));
        assert_eq!(
            estate
                .records
                .iter()
                .map(|record| record.id.as_str())
                .collect::<Vec<_>>(),
            vec!["b", "shared"]
        );
        drop(worker);
        fixture.finish().await
    })
}

fn deployed_unless_hidden(
    stored: inventory_deployment::Stored<'_>,
    _catalog: inventory_core::catalog::Catalog<'_>,
    _evidence: &inventory_deployment::Evidence,
) -> Result<inventory_deployment::Deployment, inventory_deployment::ClassifyError> {
    Ok(
        if stored.record.windows(6).any(|window| window == b"hidden") {
            inventory_deployment::Deployment::Excluded
        } else {
            inventory_deployment::Deployment::Deployed
        },
    )
}

#[test]
#[ignore = "requires INVENTORY_POSTGRES_URL"]
fn given_a_relationship_to_an_excluded_record_when_estate_is_built_then_only_edges_between_deployed_resources_remain()
-> TestResult {
    supervised_async(|| async {
        let fixture = Fixture::new().await?;
        let a = root();
        let b = node(ACCOUNT, REGION, KIND, "b");
        let c = node(ACCOUNT, REGION, KIND, "c");
        let kept = edge(&b, &a, "references", "model");
        let rows = fixture
            .commit(
                "seed",
                ACCOUNT,
                REGION,
                &[("shared", "root"), ("b", "neighbor"), ("c", "hidden")],
                &[kept.clone(), edge(&c, &a, "references", "model")],
                1,
            )
            .await?;
        let worker = DataWorker::start(
            WorkerConfig {
                database: Some(fixture.url().to_owned()),
                deployment: deployed_unless_hidden,
                ..WorkerConfig::default()
            },
            SignalToUI::default(),
        );
        let (counts, listed, total) = snapshot(&worker).await?;
        assert_eq!((counts.resources, total), (2, 2));
        let (estate, error) = estate(&worker).await?;
        assert_eq!(error, None);
        let mut deployed: Vec<_> = rows.into_iter().filter(|row| row.id != "c").collect();
        deployed.sort_by(|left, right| left.id.cmp(&right.id));
        assert_eq!(listed, deployed);
        assert_eq!(estate.nodes.as_slice(), deployed.as_slice());
        assert_eq!((estate.excluded, estate.unclassified), (1, 0));
        let resolved_kept = ui_edge(&kept)?;
        assert!(!estate.edges.is_empty());
        assert!(
            estate
                .edges
                .iter()
                .all(|edge| (edge.from.as_str(), edge.to.as_str())
                    == (resolved_kept.from.as_str(), resolved_kept.to.as_str())),
            "estate kept an edge to an excluded record: {:?}",
            estate.edges
        );
        drop(worker);
        fixture.finish().await
    })
}

#[test]
#[ignore = "requires INVENTORY_POSTGRES_URL"]
fn given_a_reversed_edge_and_duplicate_parents_then_each_directed_relation_is_drawn_once()
-> TestResult {
    supervised_async(|| async {
        let fixture = Fixture::new().await?;
        let a = root();
        let b = node(ACCOUNT, REGION, KIND, "b");
        let c = node(ACCOUNT, REGION, KIND, "c");
        let d = node(ACCOUNT, REGION, KIND, "d");
        let relationship = edge(&b, &a, "references", "model");
        fixture
            .commit(
                "seed",
                ACCOUNT,
                REGION,
                &[
                    ("shared", "root"),
                    ("b", "neighbor"),
                    ("c", "hidden"),
                    ("d", "child"),
                ],
                std::slice::from_ref(&relationship),
                1,
            )
            .await?;
        let pool = sqlx::PgPool::connect(fixture.url()).await?;
        let inserted = sqlx::query(
            "INSERT INTO inventory.edges \
             SELECT to_account, to_region, to_kind, to_id, \
                    from_account, from_region, from_kind, from_id, relation, source \
             FROM inventory.edges WHERE from_id = $1 AND to_id = $2",
        )
        .bind(&b.id)
        .bind(&a.id)
        .execute(&pool)
        .await?;
        assert_eq!(inserted.rows_affected(), 1, "reverse relationship fixture");
        for (child, parent, scope) in [
            (&d, &b, b"one".as_slice()),
            (&d, &b, b"two".as_slice()),
            (&b, &a, b"one".as_slice()),
            (&c, &a, b"one".as_slice()),
            (&a, &a, b"one".as_slice()),
        ] {
            sqlx::query(
                "INSERT INTO inventory.resource_parents \
                 (parent_account,parent_region,parent_kind,parent_id,\
                  child_account,child_region,child_kind,child_id,scope_key) \
                 VALUES ($1,$2,$3,$4,$5,$6,$7,$8,$9)",
            )
            .bind(&parent.account)
            .bind(&parent.region)
            .bind(&parent.kind)
            .bind(&parent.id)
            .bind(&child.account)
            .bind(&child.region)
            .bind(&child.kind)
            .bind(&child.id)
            .bind(scope)
            .execute(&pool)
            .await?;
        }
        pool.close().await;
        let worker = DataWorker::start(
            WorkerConfig {
                database: Some(fixture.url().to_owned()),
                deployment: deployed_unless_hidden,
                ..WorkerConfig::default()
            },
            SignalToUI::default(),
        );
        snapshot(&worker).await?;
        let (estate, error) = estate(&worker).await?;
        assert_eq!(error, None);
        let mut edges: Vec<_> = estate
            .edges
            .iter()
            .map(|edge| {
                let (from, to) = (edge.from.as_str(), edge.to.as_str());
                (from, to, edge.label.as_str())
            })
            .collect();
        let resolved_a = graph_node_key(&a)?;
        let resolved_b = graph_node_key(&b)?;
        let resolved_d = graph_node_key(&d)?;
        let (inner_a, inner_b, inner_d) = (
            resolved_a.as_str(),
            resolved_b.as_str(),
            resolved_d.as_str(),
        );
        let mut expected = [
            (inner_b, inner_a, "references"),
            (inner_a, inner_b, "references"),
            (inner_d, inner_b, "IN"),
            (inner_b, inner_a, "IN"),
        ];
        edges.sort_unstable();
        expected.sort_unstable();
        assert_eq!(edges, expected);
        assert!(!estate.edges_truncated);
        drop(worker);
        fixture.finish().await
    })
}

#[test]
#[ignore = "requires INVENTORY_POSTGRES_URL"]
fn given_a_record_rewritten_from_excluded_to_deployed_with_the_same_count_when_refreshed_then_its_row_appears()
-> TestResult {
    supervised_async(|| async {
        let fixture = Fixture::new().await?;
        fixture
            .commit(
                "seed",
                ACCOUNT,
                REGION,
                &[("shared", "root"), ("c", "hidden")],
                &[],
                1,
            )
            .await?;
        let worker = DataWorker::start(
            WorkerConfig {
                database: Some(fixture.url().to_owned()),
                deployment: deployed_unless_hidden,
                ..WorkerConfig::default()
            },
            SignalToUI::default(),
        );
        let (_, listed, total) = snapshot(&worker).await?;
        assert_eq!(total, 1);
        assert_eq!(
            listed.iter().map(|row| row.id.as_str()).collect::<Vec<_>>(),
            ["shared"]
        );
        let rewritten = fixture
            .commit(
                "rewrite",
                ACCOUNT,
                REGION,
                &[("shared", "root"), ("c", "shown")],
                &[],
                2,
            )
            .await?;
        worker.refresh(Filter::default())?;
        match fixtures::await_event(&worker, true).await? {
            WorkerEvent::Snapshot {
                counts,
                rows,
                total: next_total,
                error,
                ..
            } => {
                assert_eq!(error, None);
                assert_eq!((counts.resources, next_total), (2, 2));
                let mut expected = rewritten;
                expected.sort_by(|left, right| left.id.cmp(&right.id));
                assert_eq!(rows, expected);
            }
            other => return Err(format!("expected the refreshed snapshot, got {other:?}").into()),
        }
        drop(worker);
        fixture.finish().await
    })
}

fn start(fixture: &Fixture, deployment: DeploymentRule) -> DataWorker {
    DataWorker::start(
        WorkerConfig {
            database: Some(fixture.url().to_owned()),
            deployment,
            ..WorkerConfig::default()
        },
        SignalToUI::default(),
    )
}

async fn seed(fixture: &Fixture) -> TestResult<Vec<Row>> {
    fixture
        .commit(
            "seed",
            ACCOUNT,
            REGION,
            &[("shared", "root"), ("b", "neighbor")],
            &[],
            1,
        )
        .await
}

async fn seed_default_network(fixture: &Fixture) -> TestResult<Vec<u8>> {
    let vpc = Record::encode(&Value::Map(BTreeMap::from([
        (
            Key::Name("VpcId".to_owned()),
            Value::Text("vpc-default".to_owned()),
        ),
        (Key::Name("IsDefault".to_owned()), Value::Bool(true)),
    ])))?
    .into_bytes();
    let gateway = Record::encode(&Value::Map(BTreeMap::from([(
        Key::Name("Attachments".to_owned()),
        Value::List(vec![Value::Map(BTreeMap::from([(
            Key::Name("VpcId".to_owned()),
            Value::Text("vpc-default".to_owned()),
        )]))]),
    )])))?
    .into_bytes();
    let route_table = Record::encode(&Value::Map(BTreeMap::from([
        (
            Key::Name("VpcId".to_owned()),
            Value::Text("vpc-default".to_owned()),
        ),
        (
            Key::Name("Associations".to_owned()),
            Value::List(vec![Value::Map(BTreeMap::from([(
                Key::Name("Main".to_owned()),
                Value::Bool(true),
            )]))]),
        ),
    ])))?
    .into_bytes();
    let pool = sqlx::PgPool::connect(fixture.url()).await?;
    sqlx::raw_sql(
        "CREATE TABLE inventory.aws_ec2_vpc(account text NOT NULL,region text NOT NULL,id text NOT NULL,content_hash bytea NOT NULL,first_seen bigint NOT NULL,last_changed bigint NOT NULL,record bytea NOT NULL,PRIMARY KEY(account,region,id)); \
         CREATE TABLE inventory.aws_ec2_internet_gateway(account text NOT NULL,region text NOT NULL,id text NOT NULL,content_hash bytea NOT NULL,first_seen bigint NOT NULL,last_changed bigint NOT NULL,record bytea NOT NULL,PRIMARY KEY(account,region,id)); \
         CREATE TABLE inventory.aws_ec2_route_table(account text NOT NULL,region text NOT NULL,id text NOT NULL,content_hash bytea NOT NULL,first_seen bigint NOT NULL,last_changed bigint NOT NULL,record bytea NOT NULL,PRIMARY KEY(account,region,id)); \
         INSERT INTO inventory.kinds(kind,table_name) VALUES('AWS::EC2::VPC','aws_ec2_vpc'),('AWS::EC2::InternetGateway','aws_ec2_internet_gateway'),('AWS::EC2::RouteTable','aws_ec2_route_table')",
    )
    .execute(&pool)
    .await?;
    for (kind, id, record, table) in [
        (
            "AWS::EC2::VPC",
            "vpc-default",
            vpc.as_slice(),
            "aws_ec2_vpc",
        ),
        (
            "AWS::EC2::InternetGateway",
            "igw-default",
            gateway.as_slice(),
            "aws_ec2_internet_gateway",
        ),
        (
            "AWS::EC2::RouteTable",
            "rtb-default",
            route_table.as_slice(),
            "aws_ec2_route_table",
        ),
    ] {
        insert_network_record(&pool, kind, id, record, table).await?;
    }
    pool.close().await;
    Ok(vpc)
}

async fn insert_network_record(
    pool: &sqlx::PgPool,
    kind: &str,
    id: &str,
    record: &[u8],
    table: &str,
) -> TestResult {
    sqlx::query(
        "INSERT INTO inventory.resources(account,region,kind,id,name,content_hash,first_seen,last_changed) \
         VALUES($1,$2,$3,$4,$4,sha256($5),1,1)",
    )
    .bind(ACCOUNT)
    .bind(REGION)
    .bind(kind)
    .bind(id)
    .bind(record)
    .execute(pool)
    .await?;
    let statement = match table {
        "aws_ec2_vpc" => {
            "INSERT INTO inventory.aws_ec2_vpc(account,region,id,content_hash,first_seen,last_changed,record) VALUES($1,$2,$3,sha256($4),1,1,$4)"
        }
        "aws_ec2_internet_gateway" => {
            "INSERT INTO inventory.aws_ec2_internet_gateway(account,region,id,content_hash,first_seen,last_changed,record) VALUES($1,$2,$3,sha256($4),1,1,$4)"
        }
        "aws_ec2_route_table" => {
            "INSERT INTO inventory.aws_ec2_route_table(account,region,id,content_hash,first_seen,last_changed,record) VALUES($1,$2,$3,sha256($4),1,1,$4)"
        }
        _ => return Err("unsupported network inventory table".into()),
    };
    sqlx::query(statement)
        .bind(ACCOUNT)
        .bind(REGION)
        .bind(id)
        .bind(record)
        .execute(pool)
        .await?;
    Ok(())
}

async fn replace_default_route_table(fixture: &Fixture, record: &[u8]) -> TestResult {
    let pool = sqlx::PgPool::connect(fixture.url()).await?;
    let mut transaction = pool.begin().await?;
    sqlx::query("UPDATE inventory.aws_ec2_route_table SET record=$1,content_hash=sha256($1) WHERE account=$2 AND region=$3 AND id='rtb-default'")
        .bind(record)
        .bind(ACCOUNT)
        .bind(REGION)
        .execute(&mut *transaction)
        .await?;
    sqlx::query("UPDATE inventory.resources SET content_hash=sha256($1) WHERE account=$2 AND region=$3 AND kind='AWS::EC2::RouteTable' AND id='rtb-default'")
        .bind(record)
        .bind(ACCOUNT)
        .bind(REGION)
        .execute(&mut *transaction)
        .await?;
    transaction.commit().await?;
    pool.close().await;
    Ok(())
}

async fn assert_malformed_route_table(worker: &DataWorker) -> TestResult {
    use inventory_assessment::evidence::estate::{EstateDisposition, EstateReason};

    let (_, rows, total) = snapshot(worker).await?;
    assert_eq!(rows.len(), 2);
    assert_eq!(total, 2);
    let (estate, error) = estate(worker).await?;
    assert_eq!(error, None);
    assert_eq!(estate.nodes.len(), 2);
    assert_eq!(estate.records.len(), 3);
    assert_eq!(estate.excluded, 0);
    assert_eq!(estate.unclassified, 1);
    assert_eq!(estate.unreadable, 0);
    let route_table = estate
        .records
        .iter()
        .find(|record| record.kind == "AWS::EC2::RouteTable")
        .ok_or("missing malformed route-table classification")?;
    assert_eq!(route_table.disposition, EstateDisposition::Unknown);
    assert_eq!(route_table.reason, EstateReason::IncompleteResource);
    assert!(route_table.evidence.owner_created_vpc);
    assert!(route_table.evidence.incomplete_resource);
    assert!(
        route_table
            .evidence
            .sources
            .iter()
            .any(|source| source.id == "vpc-default")
    );
    let model = crate::dag::estate::model::EstateModel::build(&estate);
    let service = model
        .services()
        .iter()
        .find(|service| service.name == "EC2")
        .ok_or("missing EC2 estate service")?;
    assert_eq!(
        (
            service.count,
            service.excluded,
            service.unknown,
            service.unreadable
        ),
        (2, 0, 1, 0)
    );
    assert!(service.explanations.iter().any(|line| {
        line.contains("rtb-default")
            && line.contains("incomplete resource")
            && line.contains("vpc-default")
    }));
    Ok(())
}

async fn assert_unresolved_route_table(worker: &DataWorker) -> TestResult {
    use inventory_assessment::evidence::estate::{EstateDisposition, EstateReason};

    let (_, rows, total) = snapshot(worker).await?;
    assert_eq!(rows.len(), 2);
    assert_eq!(total, 2);
    let (estate, error) = estate(worker).await?;
    assert_eq!(error, None);
    assert_eq!(estate.nodes.len(), 2);
    assert_eq!(estate.records.len(), 3);
    assert_eq!(estate.excluded, 0);
    assert_eq!(estate.unclassified, 0);
    assert_eq!(estate.unreadable, 1);
    let route_table = estate
        .records
        .iter()
        .find(|record| record.kind == "AWS::EC2::RouteTable")
        .ok_or("missing unresolved route-table classification")?;
    assert_eq!(route_table.disposition, EstateDisposition::Unreadable);
    assert_eq!(route_table.reason, EstateReason::UnresolvedField);
    assert!(route_table.evidence.unresolved_field);
    let model = crate::dag::estate::model::EstateModel::build(&estate);
    let service = model
        .services()
        .iter()
        .find(|service| service.name == "EC2")
        .ok_or("missing EC2 estate service")?;
    assert_eq!(
        (
            service.count,
            service.excluded,
            service.unknown,
            service.unreadable
        ),
        (2, 0, 0, 1)
    );
    assert!(
        service
            .explanations
            .iter()
            .any(|line| { line.contains("rtb-default") && line.contains("unresolved field") })
    );
    Ok(())
}
async fn replace_default_vpc(fixture: &Fixture, record: &[u8]) -> TestResult {
    let pool = sqlx::PgPool::connect(fixture.url()).await?;
    let mut transaction = pool.begin().await?;
    sqlx::query("UPDATE inventory.aws_ec2_vpc SET record=$1,content_hash=sha256($1) WHERE account=$2 AND region=$3 AND id='vpc-default'")
        .bind(record)
        .bind(ACCOUNT)
        .bind(REGION)
        .execute(&mut *transaction)
        .await?;
    sqlx::query("UPDATE inventory.resources SET content_hash=sha256($1) WHERE account=$2 AND region=$3 AND kind='AWS::EC2::VPC' AND id='vpc-default'")
        .bind(record)
        .bind(ACCOUNT)
        .bind(REGION)
        .execute(&mut *transaction)
        .await?;
    transaction.commit().await?;
    pool.close().await;
    Ok(())
}

async fn insert_conflicting_owner_vpc(fixture: &Fixture) -> TestResult {
    let record = Record::encode(&Value::Map(BTreeMap::from([
        (
            Key::Name("VpcId".to_owned()),
            Value::Text("vpc-default".to_owned()),
        ),
        (Key::Name("IsDefault".to_owned()), Value::Bool(false)),
    ])))?
    .into_bytes();
    let pool = sqlx::PgPool::connect(fixture.url()).await?;
    insert_network_record(
        &pool,
        "AWS::EC2::VPC",
        "vpc-owner-record",
        &record,
        "aws_ec2_vpc",
    )
    .await?;
    pool.close().await;
    Ok(())
}

async fn remove_conflicting_owner_vpc(fixture: &Fixture) -> TestResult {
    let pool = sqlx::PgPool::connect(fixture.url()).await?;
    let mut transaction = pool.begin().await?;
    sqlx::query("DELETE FROM inventory.resources WHERE account=$1 AND region=$2 AND kind='AWS::EC2::VPC' AND id='vpc-owner-record'")
        .bind(ACCOUNT)
        .bind(REGION)
        .execute(&mut *transaction)
        .await?;
    sqlx::query("DELETE FROM inventory.aws_ec2_vpc WHERE account=$1 AND region=$2 AND id='vpc-owner-record'")
        .bind(ACCOUNT)
        .bind(REGION)
        .execute(&mut *transaction)
        .await?;
    transaction.commit().await?;
    pool.close().await;
    Ok(())
}

async fn assert_ambiguous_network(worker: &DataWorker) -> TestResult<Estate> {
    use inventory_assessment::evidence::estate::{EstateDisposition, EstateReason};

    let (_, rows, total) = snapshot(worker).await?;
    assert!(rows.is_empty());
    assert_eq!(total, 0);
    let (estate, error) = estate(worker).await?;
    assert_eq!(error, None);
    assert!(estate.nodes.is_empty());
    assert_eq!(estate.records.len(), 4);
    assert_eq!(
        (estate.excluded, estate.unclassified, estate.unreadable),
        (0, 4, 0)
    );
    for record in estate.records.iter() {
        assert_eq!(record.disposition, EstateDisposition::Unknown);
        assert_eq!(record.reason, EstateReason::AmbiguousVpcEvidence);
        assert!(record.evidence.ambiguous);
        assert_eq!(record.account, ACCOUNT);
        assert_eq!(record.region, REGION);
        assert!(
            record
                .evidence
                .sources
                .iter()
                .any(|source| source.id == "vpc-default")
        );
        assert!(
            record
                .evidence
                .sources
                .iter()
                .any(|source| source.id == "vpc-owner-record")
        );
    }
    let route_table = estate
        .records
        .iter()
        .find(|record| record.kind == "AWS::EC2::RouteTable")
        .ok_or("missing ambiguous route table")?;
    assert!(route_table.evidence.main_route_table);
    assert_eq!(route_table.reason, EstateReason::AmbiguousVpcEvidence);
    Ok(estate)
}

async fn assert_default_network(
    worker: &DataWorker,
    expected: inventory_assessment::evidence::estate::EstateDisposition,
) -> TestResult<Estate> {
    let (counts, rows, total) = snapshot(worker).await?;
    assert!(rows.is_empty());
    assert_eq!(total, 0);
    assert_eq!(counts.resources, 0);
    assert_eq!(counts.accounts, 0);
    assert_eq!(counts.regions, 0);
    assert_eq!(counts.services, 0);
    let (estate, error) = estate(worker).await?;
    assert_eq!(error, None);
    assert!(estate.nodes.is_empty());
    assert_eq!(estate.edges, Vec::new());
    assert_eq!(estate.records.len(), 3);
    let vpc = estate
        .records
        .iter()
        .find(|record| record.kind == "AWS::EC2::VPC")
        .ok_or("missing VPC classification")?;
    let gateway = estate
        .records
        .iter()
        .find(|record| record.kind == "AWS::EC2::InternetGateway")
        .ok_or("missing gateway classification")?;
    let route_table = estate
        .records
        .iter()
        .find(|record| record.kind == "AWS::EC2::RouteTable")
        .ok_or("missing route-table classification")?;
    assert_eq!(vpc.id, "vpc-default");
    assert_eq!(gateway.id, "igw-default");
    assert_eq!(route_table.id, "rtb-default");
    assert_eq!(
        estate.excluded,
        if expected == inventory_assessment::evidence::estate::EstateDisposition::Excluded {
            3
        } else {
            0
        }
    );
    assert_eq!(estate.unclassified, 0);
    assert_eq!(
        estate.unreadable,
        if expected == inventory_assessment::evidence::estate::EstateDisposition::Unreadable {
            3
        } else {
            0
        }
    );
    assert!(
        estate
            .records
            .iter()
            .all(|record| record.disposition == expected)
    );
    if expected == inventory_assessment::evidence::estate::EstateDisposition::Excluded {
        use inventory_assessment::evidence::estate::EstateReason;
        assert_eq!(vpc.reason, EstateReason::DefaultVpc);
        assert_eq!(gateway.reason, EstateReason::DefaultVpc);
        assert_eq!(route_table.reason, EstateReason::MainRouteTable);
        assert!(vpc.evidence.default_vpc);
        assert!(gateway.evidence.default_vpc);
        assert!(route_table.evidence.main_route_table);
        assert!(
            vpc.evidence
                .sources
                .iter()
                .any(|source| source.id == "vpc-default")
        );
        assert!(
            gateway
                .evidence
                .sources
                .iter()
                .any(|source| source.id == "vpc-default")
        );
        assert!(
            route_table
                .evidence
                .sources
                .iter()
                .any(|source| source.id == "vpc-default")
        );
    } else {
        use inventory_assessment::evidence::estate::EstateReason;
        assert_eq!(vpc.reason, EstateReason::InvalidRecord);
        assert_eq!(gateway.reason, EstateReason::IncompleteEvidence);
        assert_eq!(route_table.reason, EstateReason::IncompleteEvidence);
        assert!(gateway.evidence.missing);
        assert!(route_table.evidence.missing);
        assert!(route_table.evidence.main_route_table);
        assert!(gateway.evidence.sources.is_empty());
        assert!(route_table.evidence.sources.is_empty());
    }
    Ok(estate)
}

async fn assert_ambiguous_vpc_refresh(fixture: &Fixture, worker: &DataWorker) -> TestResult {
    insert_conflicting_owner_vpc(fixture).await?;
    worker.refresh(Filter::default())?;
    let ambiguous = assert_ambiguous_network(worker).await?;
    let model = crate::dag::estate::model::EstateModel::build(&ambiguous);
    let service = model
        .services()
        .iter()
        .find(|service| service.name == "EC2")
        .ok_or("missing EC2 estate service")?;
    assert_eq!(service.unknown, 4);
    assert!(service.explanations.iter().any(|line| {
        line.contains("rtb-default")
            && line.contains("ambiguous VPC evidence")
            && line.contains("vpc-default")
            && line.contains("vpc-owner-record")
    }));
    remove_conflicting_owner_vpc(fixture).await?;
    worker.refresh(Filter::default())?;
    assert_default_network(
        worker,
        inventory_assessment::evidence::estate::EstateDisposition::Excluded,
    )
    .await?;
    Ok(())
}

async fn assert_route_table_refresh(
    fixture: &Fixture,
    worker: &DataWorker,
    valid_vpc: &[u8],
) -> TestResult {
    let owner_vpc = Record::encode(&Value::Map(BTreeMap::from([
        (
            Key::Name("VpcId".to_owned()),
            Value::Text("vpc-default".to_owned()),
        ),
        (Key::Name("IsDefault".to_owned()), Value::Bool(false)),
    ])))?
    .into_bytes();
    replace_default_vpc(fixture, &owner_vpc).await?;
    let malformed_associations = Record::encode(&Value::Map(BTreeMap::from([
        (
            Key::Name("VpcId".to_owned()),
            Value::Text("vpc-default".to_owned()),
        ),
        (
            Key::Name("Associations".to_owned()),
            Value::Text("not a list".to_owned()),
        ),
    ])))?
    .into_bytes();
    replace_default_route_table(fixture, &malformed_associations).await?;
    worker.refresh(Filter::default())?;
    assert_malformed_route_table(worker).await?;
    let unresolved_associations = Value::Map(BTreeMap::from([(
        Key::Field(FieldId::new(65_534)?),
        Value::Bool(true),
    )]));
    let unresolved_route_table = Record::encode(&Value::Map(BTreeMap::from([
        (
            Key::Name("VpcId".to_owned()),
            Value::Text("vpc-default".to_owned()),
        ),
        (
            Key::Name("Associations".to_owned()),
            Value::List(vec![unresolved_associations]),
        ),
    ])))?
    .into_bytes();
    replace_default_route_table(fixture, &unresolved_route_table).await?;
    worker.refresh(Filter::default())?;
    assert_unresolved_route_table(worker).await?;
    replace_default_vpc(fixture, valid_vpc).await?;
    let recovered_route_table = Record::encode(&Value::Map(BTreeMap::from([
        (
            Key::Name("VpcId".to_owned()),
            Value::Text("vpc-default".to_owned()),
        ),
        (
            Key::Name("Associations".to_owned()),
            Value::List(vec![Value::Map(BTreeMap::from([(
                Key::Name("Main".to_owned()),
                Value::Bool(true),
            )]))]),
        ),
    ])))?
    .into_bytes();
    replace_default_route_table(fixture, &recovered_route_table).await?;
    worker.refresh(Filter::default())?;
    assert_default_network(
        worker,
        inventory_assessment::evidence::estate::EstateDisposition::Excluded,
    )
    .await?;
    Ok(())
}

#[test]
#[ignore = "requires INVENTORY_POSTGRES_URL"]
fn given_default_vpc_evidence_becomes_unreadable_when_refreshed_then_estate_rejects_and_recovers()
-> TestResult {
    supervised_async(|| async {
        let fixture = Fixture::new().await?;
        let valid_vpc = seed_default_network(&fixture).await?;
        let worker = start(&fixture, inventory_deployment::classify);
        let recovered_default = assert_default_network(
            &worker,
            inventory_assessment::evidence::estate::EstateDisposition::Excluded,
        )
        .await?;
        let model = crate::dag::estate::model::EstateModel::build(&recovered_default);
        let service = model
            .services()
            .iter()
            .find(|service| service.name == "EC2")
            .ok_or("missing EC2 estate service")?;
        assert_eq!(service.excluded, 3);
        assert!(service.explanations.iter().any(|line| {
            line.contains("rtb-default")
                && line.contains("main route table")
                && line.contains("vpc-default")
        }));
        assert_ambiguous_vpc_refresh(&fixture, &worker).await?;
        assert_route_table_refresh(&fixture, &worker, &valid_vpc).await?;
        replace_default_vpc(&fixture, b"\xff").await?;
        worker.refresh(Filter::default())?;
        assert_default_network(
            &worker,
            inventory_assessment::evidence::estate::EstateDisposition::Unreadable,
        )
        .await?;
        replace_default_vpc(&fixture, &valid_vpc).await?;
        worker.refresh(Filter::default())?;
        assert_default_network(
            &worker,
            inventory_assessment::evidence::estate::EstateDisposition::Excluded,
        )
        .await?;
        drop(worker);
        fixture.finish().await
    })
}

async fn replace_catalog_with_garbage(fixture: &Fixture) -> TestResult {
    let pool = sqlx::PgPool::connect(fixture.url()).await?;
    sqlx::query(
        "UPDATE inventory.metadata SET value=CASE key \
           WHEN 'reviewed_catalog' THEN '\\x00ff'::bytea \
           ELSE sha256('\\x00ff'::bytea) END \
         WHERE key IN ('reviewed_catalog','catalog_digest')",
    )
    .execute(&pool)
    .await?;
    pool.close().await;
    Ok(())
}

async fn assert_nothing_shown(worker: &DataWorker, message: &str) -> TestResult {
    let (counts, rows, total) = snapshot(worker).await?;
    assert_eq!((counts, rows, total), (Counts::default(), Vec::new(), 0));
    let (estate, error) = estate(worker).await?;
    assert_eq!(estate, Estate::default());
    assert_eq!(error.as_deref(), Some(message));
    Ok(())
}

#[test]
#[ignore = "requires INVENTORY_POSTGRES_URL"]
fn given_no_reviewed_catalog_when_worker_starts_then_nothing_is_listed_and_the_estate_says_why()
-> TestResult {
    supervised_async(|| async {
        let fixture = Fixture::new().await?;
        seed(&fixture).await?;
        let pool = sqlx::PgPool::connect(fixture.url()).await?;
        sqlx::query("DELETE FROM inventory.metadata WHERE key='reviewed_catalog'")
            .execute(&pool)
            .await?;
        pool.close().await;
        let worker = start(&fixture, deployed_unless_hidden);
        assert_nothing_shown(&worker, crate::worker::estate::NO_CATALOG).await?;
        drop(worker);
        fixture.finish().await
    })
}

#[test]
#[ignore = "requires INVENTORY_POSTGRES_URL"]
fn given_an_unreadable_reviewed_catalog_when_worker_starts_then_nothing_is_listed_and_the_estate_says_why()
-> TestResult {
    supervised_async(|| async {
        let fixture = Fixture::new().await?;
        seed(&fixture).await?;
        replace_catalog_with_garbage(&fixture).await?;
        let worker = start(&fixture, deployed_unless_hidden);
        assert_nothing_shown(&worker, crate::worker::estate::UNREADABLE_CATALOG).await?;
        drop(worker);
        fixture.finish().await
    })
}

fn deployed_unless_broken(
    stored: inventory_deployment::Stored<'_>,
    _catalog: inventory_core::catalog::Catalog<'_>,
    _evidence: &inventory_deployment::Evidence,
) -> Result<inventory_deployment::Deployment, inventory_deployment::ClassifyError> {
    if stored.record.windows(6).any(|window| window == b"broken") {
        return match inventory_core::catalog::Catalog::borrow(&[]) {
            Err(error) => Err(error.into()),
            Ok(_) => Ok(inventory_deployment::Deployment::Unclassified),
        };
    }
    Ok(inventory_deployment::Deployment::Deployed)
}

#[test]
#[ignore = "requires INVENTORY_POSTGRES_URL"]
fn given_a_record_the_rule_cannot_read_when_estate_is_built_then_it_is_counted_unreadable_and_not_listed()
-> TestResult {
    supervised_async(|| async {
        let fixture = Fixture::new().await?;
        fixture
            .commit(
                "seed",
                ACCOUNT,
                REGION,
                &[("shared", "root"), ("c", "broken")],
                &[],
                1,
            )
            .await?;
        let worker = start(&fixture, deployed_unless_broken);
        let (_, listed, total) = snapshot(&worker).await?;
        assert_eq!(total, 1);
        assert_eq!(
            listed.iter().map(|row| row.id.as_str()).collect::<Vec<_>>(),
            ["shared"]
        );
        let (estate, error) = estate(&worker).await?;
        assert_eq!(error, None);
        assert_eq!(
            (
                estate.nodes.len(),
                estate.excluded,
                estate.unclassified,
                estate.unreadable
            ),
            (1, 0, 0, 1)
        );
        drop(worker);
        fixture.finish().await
    })
}

#[test]
fn given_only_the_reviewed_catalog_changed_when_refreshed_then_the_inventory_is_reclassified()
-> TestResult {
    crate::worker::tests::isolation::postgres_supervised_async(|| async {
        let fixture = Fixture::new().await?;
        seed(&fixture).await?;
        let worker = start(&fixture, deployed_unless_hidden);
        let (_, _, total) = snapshot(&worker).await?;
        assert_eq!(total, 2);
        let (estate_before, error) = estate(&worker).await?;
        assert_eq!((estate_before.nodes.len(), error), (2, None));
        replace_catalog_with_garbage(&fixture).await?;
        worker.refresh(Filter::default())?;
        assert_nothing_shown(&worker, crate::worker::estate::UNREADABLE_CATALOG).await?;
        drop(worker);
        fixture.finish().await
    })
}

static SLOW_ONCE: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);
const STALL: Duration = Duration::from_millis(2_500);

fn deployed_after_one_stall(
    stored: inventory_deployment::Stored<'_>,
    _catalog: inventory_core::catalog::Catalog<'_>,
    _evidence: &inventory_deployment::Evidence,
) -> Result<inventory_deployment::Deployment, inventory_deployment::ClassifyError> {
    if stored.id == "shared" && !SLOW_ONCE.swap(true, std::sync::atomic::Ordering::SeqCst) {
        std::thread::sleep(STALL);
    }
    Ok(inventory_deployment::Deployment::Deployed)
}

#[test]
#[ignore = "requires INVENTORY_POSTGRES_URL"]
fn given_a_refresh_abandoned_after_classifying_when_refreshed_again_then_the_estate_map_is_still_sent()
-> TestResult {
    supervised_async(|| async {
        let fixture = Fixture::new().await?;
        seed(&fixture).await?;
        let worker = DataWorker::start(
            WorkerConfig {
                database: Some(fixture.url().to_owned()),
                deployment: deployed_after_one_stall,
                timeouts: crate::worker::RefreshTimeouts {
                    refresh: Duration::from_secs(10),
                    classify: Duration::from_secs(2),
                },
                ..WorkerConfig::default()
            },
            SignalToUI::default(),
        );
        match fixtures::await_event(&worker, true).await? {
            WorkerEvent::Snapshot { rows, error, .. } => {
                assert!(rows.is_empty());
                let inner_error = error.unwrap_or_default();
                assert!(
                    inner_error.contains("timed out"),
                    "unexpected error: {inner_error}"
                );
            }
            other => return Err(format!("expected the timed-out snapshot, got {other:?}").into()),
        }
        assert!(worker.test_estate()?.is_none());
        worker.refresh(Filter::default())?;
        let (_, _, total) = snapshot(&worker).await?;
        assert_eq!(total, 2);
        let (estate, error) = estate(&worker).await?;
        assert_eq!((estate.nodes.len(), error), (2, None));
        drop(worker);
        fixture.finish().await
    })
}

#[test]
#[ignore = "requires INVENTORY_POSTGRES_URL"]
fn filter_reuses_the_loaded_snapshot_until_an_explicit_refresh() -> TestResult {
    supervised_async(|| async {
        let fixture = Fixture::new().await?;
        fixture
            .commit("seed", ACCOUNT, REGION, &[("shared", "first")], &[], 1)
            .await?;
        let worker = DataWorker::start(
            WorkerConfig {
                database: Some(fixture.url().to_owned()),
                deployment: everything_deployed,
                ..WorkerConfig::default()
            },
            SignalToUI::default(),
        );
        let (_, rows, _) = snapshot(&worker).await?;
        assert_eq!(rows.len(), 1);
        let (initial, error) = estate(&worker).await?;
        assert_eq!(error, None);
        assert_eq!(initial.nodes.len(), 1);
        fixture
            .commit(
                "update",
                ACCOUNT,
                REGION,
                &[("shared", "first"), ("fresh", "second")],
                &[],
                2,
            )
            .await?;
        let filter = Filter {
            query: "second".into(),
            ..Filter::default()
        };
        worker.filter_rows(filter.clone())?;
        let (_, filtered, total) = snapshot(&worker).await?;
        assert_eq!(total, 0);
        assert!(filtered.is_empty());
        worker.refresh(filter)?;
        let (_, refreshed, resolved_total) = snapshot(&worker).await?;
        assert_eq!(resolved_total, 1);
        assert_eq!(refreshed.first().map(|row| row.id.as_str()), Some("fresh"));
        let (current, resolved_error) = estate(&worker).await?;
        assert_eq!(resolved_error, None);
        assert_eq!(current.nodes.len(), 2);
        drop(worker);
        fixture.finish().await
    })
}
