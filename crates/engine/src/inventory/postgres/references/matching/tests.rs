use super::*;
use inventory_core::inventory::{
    AccountId, EdgeSource, ReferenceTargetInput, Region, Relation, SqlName, UnresolvedReference,
};
use inventory_core::record::{Key, Record, Value};
use inventory_harness::postgres::{TestDatabase, admin_url};
use sqlx::PgPool;

type TestResult<T = ()> = Result<T, Box<dyn std::error::Error>>;

fn key(id: &str) -> TestResult<ResourceKey> {
    Ok(ResourceKey {
        account: AccountId::parse("123456789012")?,
        region: Region::parse("us-east-1")?,
        kind: Kind::parse("AWS::Fixture::Resource")?,
        id: ResourceId::parse(id)?,
    })
}

fn reference() -> TestResult<Reference> {
    let source = key("source")?;
    let target = ReferenceTarget::typed(ReferenceTargetInput {
        account: source.account.clone(),
        region: source.region.clone(),
        kind: source.kind.clone(),
        path: vec![FieldId::new(1)?],
        value: ResourceId::parse("needle")?,
        mode: RelationTargetMode::BoundContextFields,
    })?;
    Ok(Reference {
        value: UnresolvedReference {
            from: source,
            relation: Relation::parse("references")?,
            source: EdgeSource::ReviewedRule,
            target,
        },
        path: Vec::new(),
        scope: Vec::new(),
        grants: BTreeSet::from([None, Some(ResourceId::parse("b")?)]),
    })
}

fn context(value: &str) -> TestResult<Record> {
    Ok(Record::encode(&Value::Map(BTreeMap::from([(
        Key::Field(FieldId::new(1)?),
        Value::Text(value.to_owned()),
    )])))?)
}

#[test]
fn ambiguous_grant_preserves_independently_verified_edges() -> TestResult {
    let refs = [reference()?];
    let mut requests = requests(&refs)?;
    let [unconstrained, exact] = &mut requests[..] else {
        return Err("missing grants".into());
    };
    let expected = key("b")?;
    record(unconstrained, &expected.kind, "a")?;
    record(unconstrained, &expected.kind, "b")?;
    record(exact, &expected.kind, "b")?;
    let resolution = resolutions(1, requests)?
        .pop()
        .ok_or("missing resolution")?;
    assert_eq!(resolution.status(), Status::Ambiguous);
    assert_eq!(resolution.targets, BTreeSet::from([expected]));
    Ok(())
}

#[tokio::test]
#[ignore = "requires INVENTORY_POSTGRES_URL"]
async fn bound_matches_cross_facet_and_resource_page_boundaries() -> TestResult {
    let db = TestDatabase::create(&admin_url()?).await?;
    let pool = PgPool::connect(db.url()).await?;
    let result = check_bound(&pool).await;
    pool.close().await;
    db.finish().await?;
    result
}

async fn check_bound(pool: &PgPool) -> TestResult {
    let mut tx = pool.begin().await?;
    sqlx::raw_sql(
        "CREATE TEMP TABLE things(account text,region text,id text);
         INSERT INTO things VALUES('123456789012','us-east-1','a'),('123456789012','us-east-1','b');
         CREATE TEMP TABLE resource_facets(account text,region text,kind text,id text,service text,
            operation text,source_key bytea,source_authority bytea,bound_request bytea);",
    )
    .execute(&mut *tx)
    .await?;
    sqlx::query(
        "INSERT INTO resource_facets
         SELECT account,region,'AWS::Fixture::Resource',id,'svc','get',int8send(n),'x',
                CASE WHEN n>$1 THEN $2::bytea ELSE $3::bytea END
         FROM things CROSS JOIN generate_series(1::bigint,$1::bigint+1) AS n",
    )
    .bind(BOUND_PAGE)
    .bind(context("needle")?.as_bytes())
    .bind(context("hay")?.as_bytes())
    .execute(&mut *tx)
    .await?;
    let schema = KindSchema::new(key("a")?.kind, SqlName::parse("things")?, Vec::new())?;
    let refs = [reference()?];
    let mut requests = requests(&refs)?;
    resolve_group(&mut tx, &schema, &mut requests, vec![0, 1]).await?;
    let resolution = resolutions(1, requests)?
        .pop()
        .ok_or("missing resolution")?;
    assert_eq!(resolution.status(), Status::Ambiguous);
    assert_eq!(resolution.targets, BTreeSet::from([key("b")?]));
    tx.rollback().await?;
    Ok(())
}
