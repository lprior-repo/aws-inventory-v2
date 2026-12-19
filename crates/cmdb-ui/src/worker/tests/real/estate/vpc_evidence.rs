use super::*;

async fn insert_partial_and_independent_vpc_evidence(fixture: &Fixture) -> TestResult {
    let partial = Record::encode(&Value::Map(BTreeMap::from([(
        Key::Name("VpcId".to_owned()),
        Value::Text("vpc-default".to_owned()),
    )])))?
    .into_bytes();
    let independent = Record::encode(&Value::Map(BTreeMap::from([
        (
            Key::Name("VpcId".to_owned()),
            Value::Text("vpc-independent".to_owned()),
        ),
        (Key::Name("IsDefault".to_owned()), Value::Bool(true)),
    ])))?
    .into_bytes();
    let gateway = Record::encode(&Value::Map(BTreeMap::from([(
        Key::Name("Attachments".to_owned()),
        Value::List(vec![Value::Map(BTreeMap::from([(
            Key::Name("VpcId".to_owned()),
            Value::Text("vpc-independent".to_owned()),
        )]))]),
    )])))?
    .into_bytes();
    let pool = sqlx::PgPool::connect(fixture.url()).await?;
    insert_network_record(
        &pool,
        "AWS::EC2::VPC",
        "vpc-partial",
        &partial,
        "aws_ec2_vpc",
    )
    .await?;
    insert_network_record(
        &pool,
        "AWS::EC2::VPC",
        "vpc-independent",
        &independent,
        "aws_ec2_vpc",
    )
    .await?;
    insert_network_record(
        &pool,
        "AWS::EC2::InternetGateway",
        "igw-independent",
        &gateway,
        "aws_ec2_internet_gateway",
    )
    .await?;
    pool.close().await;
    Ok(())
}

async fn remove_partial_vpc_evidence(fixture: &Fixture) -> TestResult {
    let pool = sqlx::PgPool::connect(fixture.url()).await?;
    let mut transaction = pool.begin().await?;
    sqlx::query("DELETE FROM inventory.resources WHERE account=$1 AND region=$2 AND kind='AWS::EC2::VPC' AND id='vpc-partial'")
        .bind(ACCOUNT)
        .bind(REGION)
        .execute(&mut *transaction)
        .await?;
    sqlx::query(
        "DELETE FROM inventory.aws_ec2_vpc WHERE account=$1 AND region=$2 AND id='vpc-partial'",
    )
    .bind(ACCOUNT)
    .bind(REGION)
    .execute(&mut *transaction)
    .await?;
    transaction.commit().await?;
    pool.close().await;
    Ok(())
}

async fn assert_partial_vpc_evidence(worker: &DataWorker) -> TestResult {
    use inventory_assessment::evidence::estate::{EstateDisposition, EstateReason};

    let (_, rows, total) = snapshot(worker).await?;
    assert!(rows.is_empty());
    assert_eq!(total, 0);
    let (estate, error) = estate(worker).await?;
    assert_eq!(error, None);
    assert!(estate.nodes.is_empty());
    assert_eq!(estate.records.len(), 6);
    assert_eq!(
        (estate.excluded, estate.unclassified, estate.unreadable),
        (2, 4, 0)
    );
    for record in estate.records.iter().filter(|record| {
        matches!(
            record.id.as_str(),
            "vpc-default" | "vpc-partial" | "igw-default" | "rtb-default"
        )
    }) {
        assert_eq!(record.disposition, EstateDisposition::Unknown);
        assert_eq!(record.reason, EstateReason::IncompleteVpcEvidence);
        assert!(record.evidence.incomplete_vpc);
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
                .any(|source| source.id == "vpc-partial")
        );
    }
    for record in estate
        .records
        .iter()
        .filter(|record| matches!(record.id.as_str(), "vpc-independent" | "igw-independent"))
    {
        assert_eq!(record.disposition, EstateDisposition::Excluded);
        assert_eq!(record.reason, EstateReason::DefaultVpc);
        assert!(
            record
                .evidence
                .sources
                .iter()
                .any(|source| source.id == "vpc-independent")
        );
    }
    Ok(())
}

async fn assert_partial_vpc_recovered(worker: &DataWorker) -> TestResult {
    use inventory_assessment::evidence::estate::{EstateDisposition, EstateReason};

    let (_, rows, total) = snapshot(worker).await?;
    assert!(rows.is_empty());
    assert_eq!(total, 0);
    let (estate, error) = estate(worker).await?;
    assert_eq!(error, None);
    assert_eq!(estate.records.len(), 5);
    assert_eq!(
        (estate.excluded, estate.unclassified, estate.unreadable),
        (5, 0, 0)
    );
    assert!(
        estate
            .records
            .iter()
            .all(|record| record.disposition == EstateDisposition::Excluded)
    );
    assert!(
        estate
            .records
            .iter()
            .filter(|record| record.kind == "AWS::EC2::RouteTable")
            .all(|record| { record.reason == EstateReason::MainRouteTable })
    );
    assert!(
        estate
            .records
            .iter()
            .filter(|record| record.kind != "AWS::EC2::RouteTable")
            .all(|record| { record.reason == EstateReason::DefaultVpc })
    );
    Ok(())
}

#[test]
#[ignore = "requires INVENTORY_POSTGRES_URL"]
fn given_partial_same_vpc_evidence_when_refreshed_then_only_that_vpc_becomes_unknown_and_recovers()
-> TestResult {
    supervised_async(|| async {
        let fixture = Fixture::new().await?;
        seed_default_network(&fixture).await?;
        insert_partial_and_independent_vpc_evidence(&fixture).await?;
        let worker = start(&fixture, inventory_deployment::classify);
        assert_partial_vpc_evidence(&worker).await?;
        remove_partial_vpc_evidence(&fixture).await?;
        worker.refresh(Filter::default())?;
        assert_partial_vpc_recovered(&worker).await?;
        drop(worker);
        fixture.finish().await
    })
}
