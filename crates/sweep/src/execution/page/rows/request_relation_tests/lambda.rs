use super::*;
use crate::consumer_fixture::{self, Compiled};
use inventory_core::record::Exclusions;

type Checked<T> = Result<T, Box<dyn std::error::Error>>;
const FUNCTION: &str = "arn:aws:lambda:us-east-1:123456789012:function:example";

fn compiled() -> Checked<Compiled> {
    consumer_fixture::compile(
        "lambda",
        "2015-03-31",
        &["ListFunctions", "ListVersionsByFunction"],
    )
}

fn key(kind: &str, arn: &str) -> Checked<ResourceKey> {
    Ok(ResourceKey {
        account: AccountId::parse("123456789012")?,
        region: Region::parse("us-east-1")?,
        kind: Kind::parse(kind)?,
        id: ResourceId::parse(arn)?,
    })
}

fn row(compiled: &Compiled, arn: &str) -> Checked<Record> {
    let id = |name| {
        compiled
            .fields
            .id(name)
            .map(|field| field.value())
            .ok_or("missing Lambda field")
    };
    typed_record([
        (id("FunctionArn")?, Value::Text(arn.into())),
        (id("FunctionName")?, Value::Text("example".into())),
    ])
}

fn links(
    catalog: &RuntimeCatalog<'_>,
    operation: &str,
    rows: &[Record],
    keys: &[ResourceKey],
) -> Checked<Vec<UnresolvedReference>> {
    Ok(super::super::references(
        catalog,
        catalog
            .lookup("lambda", operation)
            .ok_or("missing Lambda plan")?,
        &RegionId::parse("us-east-1")?,
        rows,
        keys,
        &typed_record([])?,
        None,
    )?)
}

#[test]
fn both_listing_paths_link_versions_without_reversing_the_edge() -> TestResult {
    let compiled = compiled()?;
    let catalog = RuntimeCatalog::from_bytes(&compiled.bytes)?;
    let latest = format!("{FUNCTION}:$LATEST");
    let published = format!("{FUNCTION}:7");
    let rows = [row(&compiled, &latest)?, row(&compiled, &published)?];
    let keys = [
        key("AWS::Lambda::Version", &latest)?,
        key("AWS::Lambda::Version", &published)?,
    ];
    for operation in ["ListFunctions", "ListVersionsByFunction"] {
        let references = links(&catalog, operation, &rows, &keys)?;
        assert_eq!(references.len(), keys.len());
        for (reference, version) in references.iter().zip(&keys) {
            assert_eq!(&reference.from, version);
            assert_eq!(reference.relation.as_str(), "VERSION_OF");
            assert_eq!(reference.target.kind().as_str(), "AWS::Lambda::Function");
            assert_eq!(reference.target.account(), &version.account);
            assert_eq!(reference.target.region(), &version.region);
            assert_eq!(reference.target.value().as_str(), "example");
        }
        assert!(
            links(
                &catalog,
                operation,
                &[typed_record([])?],
                std::slice::from_ref(keys.first().ok_or("empty versions")?)
            )?
            .is_empty()
        );
    }
    let function = key("AWS::Lambda::Function", FUNCTION)?;
    assert!(
        links(
            &catalog,
            "ListFunctions",
            &[row(&compiled, FUNCTION)?],
            &[function]
        )?
        .is_empty()
    );
    Ok(())
}

async fn commit_listing(
    store: &PgStore,
    compiled: &Compiled,
    time: i64,
    observations: Vec<Observation>,
    unresolved: Vec<UnresolvedReference>,
) -> TestResult {
    let sweep = SweepId::new(format!("lambda-version-{time}"))?;
    let owner = observations.first().ok_or("empty listing")?.key();
    let scope = ScopeKey::new(
        owner.account.clone(),
        owner.region.clone(),
        ServiceId::parse("lambda")?,
        OperationId::parse("ListFunctions")?,
        None,
    )?;
    let field = compiled
        .fields
        .id("FunctionVersion")
        .ok_or("missing bulk selector")?;
    let bindings = typed_record([(field.value(), Value::Text("ALL".into()))])?;
    store
        .seed_works(&[WorkSpec::new(
            sweep.clone(),
            scope,
            None,
            bindings.into_bytes(),
        )?])
        .await?;
    let lease = store
        .claim(&sweep, time, 1000)
        .await?
        .ok_or("no Lambda lease")?;
    store
        .commit_page(PageCommit {
            lease,
            observations,
            unresolved,
            edges: Vec::new(),
            tags: Vec::new(),
            children: Vec::new(),
            next_token: None,
            continuation_digest: None,
            done: true,
            observed_at_ms: time,
        })
        .await?;
    Ok(())
}

#[tokio::test]
#[ignore = "requires INVENTORY_POSTGRES_URL"]
async fn bulk_version_resolves_to_its_unqualified_parent_in_postgres() -> TestResult {
    let compiled = compiled()?;
    let catalog = RuntimeCatalog::from_bytes(&compiled.bytes)?;
    let registry = SchemaRegistry::new(&compiled.bytes, catalog.schemas().to_vec())?;
    let (database, store) = crate::test_store::create(registry).await?;
    let arn = format!("{FUNCTION}:7");
    let version = key("AWS::Lambda::Version", &arn)?;
    let function = key("AWS::Lambda::Function", FUNCTION)?;
    let exclusions = Exclusions::none();
    for (time, account, region) in [
        (1000, "210987654321", "us-east-1"),
        (1001, "123456789012", "us-west-2"),
    ] {
        let decoy_arn = format!("arn:aws:lambda:{region}:{account}:function:example");
        let decoy = ResourceKey {
            account: AccountId::parse(account)?,
            region: Region::parse(region)?,
            kind: function.kind.clone(),
            id: ResourceId::parse(&decoy_arn)?,
        };
        let observed = Observation::new(decoy, row(&compiled, &decoy_arn)?, &exclusions, None)?;
        commit_listing(&store, &compiled, time, vec![observed], Vec::new()).await?;
    }
    let item = row(&compiled, &arn)?;
    let unresolved = links(
        &catalog,
        "ListFunctions",
        std::slice::from_ref(&item),
        std::slice::from_ref(&version),
    )?;
    let observed = Observation::new(version.clone(), item, &exclusions, None)?;
    commit_listing(&store, &compiled, 1002, vec![observed], unresolved).await?;
    let absent = crate::test_store::projection_edges_for(&store, &version, None, 10).await?;
    assert!(absent.edges.is_empty());
    let parent = Observation::new(
        function.clone(),
        row(&compiled, FUNCTION)?,
        &exclusions,
        None,
    )?;
    commit_listing(&store, &compiled, 1003, vec![parent], Vec::new()).await?;
    let projection = crate::test_store::projection_edges_for(&store, &version, None, 10).await?;
    store.close().await;
    database.finish().await?;
    let [edge] = projection.edges.as_slice() else {
        return Err("expected exactly one version edge".into());
    };
    assert_eq!(edge.from, version);
    assert_eq!(edge.to, function);
    assert_eq!(edge.relation.as_str(), "VERSION_OF");
    assert_eq!(edge.source, "reviewed-rule");
    Ok(())
}
