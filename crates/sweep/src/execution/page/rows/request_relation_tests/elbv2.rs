use super::*;
use crate::consumer_fixture;

type Checked<T> = Result<T, Box<dyn std::error::Error>>;

const TARGET_GROUP: &str =
    "arn:aws:elasticloadbalancing:us-east-1:123456789012:targetgroup/example/abc123";
const VPC: &str = "vpc-0abc1234";

fn compiled() -> Checked<consumer_fixture::Compiled> {
    crate::consumer_fixture::compile_many_with_generated_relations(
        &[
            (
                "elastic-load-balancing-v2",
                "2015-12-01",
                &["DescribeTargetGroups"],
            ),
            ("ec2", "2016-11-15", &["DescribeVpcs"]),
        ],
        &[("AWS::ElasticLoadBalancingV2::TargetGroup", "AWS::EC2::VPC")],
    )
}

fn production_record(
    compiled: &consumer_fixture::Compiled,
    fields: &[(&str, Value)],
) -> Checked<Record> {
    let values = fields
        .iter()
        .map(|(name, value)| {
            let id = compiled
                .fields
                .id(name)
                .ok_or_else(|| format!("missing production field {name}"))?;
            Ok((id.value(), value.clone()))
        })
        .collect::<Checked<Vec<_>>>()?;
    Ok(typed_record(values)?)
}

fn production_observation(
    catalog: &RuntimeCatalog<'_>,
    service: &str,
    operation: &str,
    row: Record,
    home: &RegionId,
) -> Checked<Observation> {
    let plan = catalog
        .lookup(service, operation)
        .ok_or("production relation plan missing")?;
    let account = AccountId::parse("123456789012")?;
    Ok(super::super::observation(
        IdentityScope {
            catalog,
            identity_context: record::IdentityContext {
                account: &account,
                region: home,
            },
            plan,
            region: &Region::Regional(home.clone()),
            request: &typed_record([])?,
        },
        row,
        &DiscoveryContext::empty(),
    )?)
}

struct CommitFixture<'a> {
    registry: &'a SchemaRegistry,
    service: &'a str,
    operation: &'a str,
    observation: Observation,
    request: Record,
    references: Vec<UnresolvedReference>,
    time: i64,
}

async fn commit(store: &PgStore, fixture: &CommitFixture<'_>) -> TestResult {
    let registry = fixture.registry;
    let service = fixture.service;
    let operation = fixture.operation;
    let observation = fixture.observation;
    let request = fixture.request;
    let references = fixture.references;
    let time = fixture.time;
    let key = observation.key();
    let sweep = SweepId::new(format!("delayed-vpc-{time}"))?;
    let scope = ScopeKey::new(
        key.account.clone(),
        Region::Regional(RegionId::parse(key.region.as_str())?),
        ServiceId::parse(service)?,
        OperationId::parse(operation)?,
        None,
    )?;
    store
        .seed_works(&[WorkSpec::new(
            sweep.clone(),
            scope,
            None,
            request.into_bytes(),
        )?])
        .await?;
    let lease = store
        .claim(&sweep, time, 1000)
        .await?
        .ok_or("production relation lease absent")?;
    let page = PageCommit {
        lease,
        observations: vec![observation],
        unresolved: references,
        edges: Vec::new(),
        tags: Vec::new(),
        children: Vec::new(),
        next_token: None,
        continuation_digest: None,
        done: true,
        observed_at_ms: time,
    };
    registry.admit_page(&page).map_err(|error| {
        std::io::Error::other(format!("admit {service}.{operation} page failed: {error}"))
    })?;
    store.commit_page(page).await.map_err(|error| {
        std::io::Error::other(format!("commit {service}.{operation} failed: {error}"))
    })?;
    Ok(())
}

#[tokio::test]
#[ignore = "requires INVENTORY_POSTGRES_URL"]
async fn given_target_group_reference_precedes_vpc_identity_then_late_vpc_resolves_in_vpc_edge()
-> TestResult {
    let compiled = compiled()?;
    let catalog = RuntimeCatalog::from_bytes(&compiled.bytes)?;
    let registry = SchemaRegistry::new(&compiled.bytes, catalog.schemas().to_vec())?;
    let (database, store) = crate::test_store::create(registry.clone()).await?;
    let home = RegionId::parse("us-east-1")?;
    let target_group_row = production_record(
        &compiled,
        &[
            ("TargetGroupArn", Value::Text(TARGET_GROUP.into())),
            ("VpcId", Value::Text(VPC.into())),
        ],
    )?;
    let target_group = production_observation(
        &catalog,
        "elastic-load-balancing-v2",
        "DescribeTargetGroups",
        target_group_row.clone(),
        &home,
    )?;
    let source_key = target_group.key().clone();
    let plan = catalog
        .lookup("elastic-load-balancing-v2", "DescribeTargetGroups")
        .ok_or("target-group plan missing")?;
    let references = super::super::references(
        &ReferenceScope {
            catalog: &catalog,
            plan,
            home: &home,
            request: &typed_record([])?,
            parent: None,
        },
        std::slice::from_ref(&target_group_row),
        std::slice::from_ref(&source_key),
    )?;
    assert_eq!(references.len(), 1);
    let reference = references
        .first()
        .ok_or("target-group VPC reference absent")?;
    assert_eq!(reference.relation.as_str(), "IN_VPC");
    assert_eq!(reference.target.kind().as_str(), "AWS::EC2::VPC");
    assert_eq!(reference.target.value().as_str(), VPC);
    commit(
        &store,
        &CommitFixture { registry: &registry, service: "elastic-load-balancing-v2", operation: "DescribeTargetGroups", observation: target_group, request: production_record(&compiled, &[("PageSize", Value::Int(400))])?, references, time: 1000 },
    )
    .await?;
    assert!(
        crate::test_store::projection_edges_for(&store, &source_key, None, 10)
            .await?
            .edges
            .is_empty()
    );
    let vpc_row = production_record(&compiled, &[("VpcId", Value::Text(VPC.into()))])?;
    let vpc = production_observation(&catalog, "ec2", "DescribeVpcs", vpc_row, &home)?;
    let target_key = vpc.key().clone();
    commit(
        &store,
        &CommitFixture { registry: &registry, service: "ec2", operation: "DescribeVpcs", observation: vpc, request: typed_record([])?, references: Vec::new(), time: 1002 },
    )
    .await?;
    let projection = crate::test_store::projection_edges_for(&store, &source_key, None, 10).await?;
    store.close().await;
    database.finish().await?;
    let [edge] = projection.edges.as_slice() else {
        return Err("late VPC identity did not resolve the target-group edge".into());
    };
    assert_eq!(edge.from, source_key);
    assert_eq!(edge.to, target_key);
    assert_eq!(edge.relation.as_str(), "IN_VPC");
    Ok(())
}
