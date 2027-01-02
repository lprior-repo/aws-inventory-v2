use super::*;
use crate::consumer_fixture::{self, Compiled};
use inventory_core::{inventory::DiscoveryContext, record::Exclusions};
use std::collections::BTreeSet;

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
    let id = |name: &str| {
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
        &ReferenceScope {
            catalog,
            plan: catalog
                .lookup("lambda", operation)
                .ok_or("missing Lambda plan")?,
            home: &RegionId::parse("us-east-1")?,
            request: &typed_record([])?,
            parent: None,
        },
        rows,
        keys,
    )?)
}

#[test]
fn published_versions_link_to_their_function_without_reversing_the_edge() -> TestResult {
    let compiled = compiled()?;
    let catalog = RuntimeCatalog::from_bytes(&compiled.bytes)?;
    let published = format!("{FUNCTION}:7");
    let rows = [row(&compiled, &published)?];
    let keys = [key("AWS::Lambda::Version", &published)?];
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

fn bulk_page_response(
    compiled: &Compiled,
    arns: &[&str],
    next_marker: Option<&str>,
) -> Checked<Record> {
    let field = |name: &str| -> Checked<u32> {
        compiled
            .fields
            .id(name)
            .map(|field| field.value())
            .ok_or_else(|| format!("missing Lambda field {name}").into())
    };
    let functions = arns
        .iter()
        .map(|arn| Ok(ValueRef::Map(row(compiled, arn)?.root()).to_value()?))
        .collect::<Checked<Vec<_>>>()?;
    let mut fields = vec![(field("Functions")?, Value::List(functions))];
    if let Some(marker) = next_marker {
        fields.push((field("NextMarker")?, Value::Text(marker.to_owned())));
    }
    Ok(typed_record(fields)?)
}

async fn assemble_bulk_page(
    catalog: &RuntimeCatalog<'_>,
    plan: &CallablePlan<'_>,
    lease: &WorkLease,
    response: Record,
) -> Checked<crate::execution::page::PageParts> {
    let account = lease.scope().account().clone();
    let home = RegionId::parse("us-east-1")?;
    let executor = inventory_engine::limiter::ApiExecutor::new(Default::default())?;
    let consumers = crate::execution::page::consumer_index::ConsumerIndex::build(catalog)?;
    let context = crate::execution::page::assembly::Context {
        catalog,
        account: &account,
        home: &home,
        executor: &executor,
        consumers: &consumers,
        max_pages: 10,
    };
    let request = crate::execution::page::PageRequest {
        record: actual_request(plan, lease)?,
        region: home.clone(),
    };
    let ancestry = DiscoveryContext::empty();
    Ok(crate::execution::page::assembly::prepare(
        crate::execution::page::assembly::PageSource {
            context: &context,
            lease,
            plan,
            request: &request,
            ancestry: &ancestry,
        },
        crate::execution::page::cursor::Cursor::decode(lease.token())?,
        crate::call::DecodedResponse {
            record: response,
            headers: http::HeaderMap::new(),
            http_version: None,
        },
    )
    .await?)
}

fn assert_bulk_parts(parts: &crate::execution::page::PageParts, versions: &[String]) {
    let actual = parts
        .observations
        .iter()
        .map(|observation| {
            (
                observation.key().kind.as_str().to_owned(),
                observation.key().id.as_str().to_owned(),
            )
        })
        .collect::<BTreeSet<_>>();
    let mut expected = BTreeSet::from([("AWS::Lambda::Function".to_owned(), FUNCTION.to_owned())]);
    expected.extend(
        versions
            .iter()
            .map(|arn| ("AWS::Lambda::Version".to_owned(), arn.clone())),
    );
    assert_eq!(actual, expected, "assembled Lambda resource identities");
    let next_actual = parts
        .references
        .iter()
        .map(|reference| {
            (
                reference.from.id.as_str().to_owned(),
                reference.relation.as_str().to_owned(),
                reference.target.kind().as_str().to_owned(),
                reference.target.value().as_str().to_owned(),
            )
        })
        .collect::<BTreeSet<_>>();
    let next_expected = versions
        .iter()
        .map(|arn| {
            (
                arn.clone(),
                "VERSION_OF".to_owned(),
                "AWS::Lambda::Function".to_owned(),
                "example".to_owned(),
            )
        })
        .collect::<BTreeSet<_>>();
    assert_eq!(
        next_actual, next_expected,
        "assembled Lambda VERSION_OF references"
    );
}

async fn commit_bulk_page(
    store: &PgStore,
    lease: WorkLease,
    parts: crate::execution::page::PageParts,
    time: i64,
) -> TestResult {
    let next = parts.next;
    let done = next.is_none();
    let (next_token, continuation_digest) = next.map_or((None, None), |advance| {
        (
            Some(advance.cursor.into_bytes()),
            advance.continuation_digest,
        )
    });
    store
        .commit_page(PageCommit {
            lease,
            observations: parts.observations,
            unresolved: parts.references,
            edges: Vec::new(),
            tags: parts.tags,
            children: parts.children,
            next_token,
            continuation_digest,
            done,
            observed_at_ms: time,
        })
        .await?;
    Ok(())
}

async fn register_bulk_root(
    store: &PgStore,
    plan: &CallablePlan<'_>,
    account: &AccountId,
    home: &RegionId,
    sweep: &SweepId,
) -> TestResult {
    let mut roots = Vec::new();
    crate::execution::draining::append_plan_work(
        &crate::execution::draining::RootScopeInput {
            account,
            home,
            sweep,
            regions: &[Region::Regional(home.clone())],
        },
        plan,
        &mut roots,
    )?;
    let [root] = roots.as_mut_slice() else {
        return Err("ListFunctions did not register one root scope".into());
    };
    crate::execution::lambda::bind_all(root, crate::execution::lambda::version_field(plan)?)?;
    store.seed_works(&roots).await?;
    Ok(())
}

struct ApplyBulkPageFixture<'a> {
    catalog: &'a RuntimeCatalog<'a>,
    plan: &'a CallablePlan<'a>,
    compiled: &'a Compiled,
    sweep: &'a SweepId,
    claim_time: i64,
    arns: &'a [&'a str],
    marker: Option<&'a str>,
    expected_versions: &'a [String],
}

async fn apply_bulk_page(store: &PgStore, fixture: &ApplyBulkPageFixture<'_>) -> TestResult {
    let catalog = fixture.catalog;
    let plan = fixture.plan;
    let compiled = fixture.compiled;
    let sweep = fixture.sweep;
    let claim_time = fixture.claim_time;
    let arns = fixture.arns;
    let marker = fixture.marker;
    let expected_versions = fixture.expected_versions;
    let lease = store
        .claim(sweep, claim_time, 100_000)
        .await?
        .ok_or("Lambda listing page lease absent")?;
    let response = bulk_page_response(compiled, arns, marker)?;
    let parts = assemble_bulk_page(catalog, plan, &lease, response).await?;
    assert_bulk_parts(&parts, expected_versions);
    if parts.next.is_some() != marker.is_some() {
        return Err("assembled Lambda continuation disagrees with page marker".into());
    }
    let observed_at = claim_time
        .checked_add(1)
        .ok_or("Lambda observation time overflow")?;
    commit_bulk_page(store, lease, parts, observed_at).await
}

async fn assert_bulk_edges(
    store: &PgStore,
    first_versions: &[String],
    second_versions: &[String],
) -> TestResult {
    let function = key("AWS::Lambda::Function", FUNCTION)?;
    for arn in first_versions.iter().chain(second_versions) {
        let version = key("AWS::Lambda::Version", arn)?;
        let projection = crate::test_store::projection_edges_for(store, &version, None, 10).await?;
        let [edge] = projection.edges.as_slice() else {
            return Err(format!("expected one assembled VERSION_OF edge for {arn}").into());
        };
        assert_eq!(edge.from, version);
        assert_eq!(edge.to, function);
        assert_eq!(edge.relation.as_str(), "VERSION_OF");
    }
    Ok(())
}

#[tokio::test]
#[ignore = "requires INVENTORY_POSTGRES_URL"]
async fn bulk_registration_omits_latest_and_stores_published_versions_across_pages() -> TestResult {
    let compiled = compiled()?;
    let catalog = RuntimeCatalog::from_bytes(&compiled.bytes)?;
    let plan = catalog
        .lookup("lambda", "ListFunctions")
        .ok_or("ListFunctions plan absent")?;
    let registry = SchemaRegistry::new(&compiled.bytes, catalog.schemas().to_vec())?;
    let (database, store) = crate::test_store::create(registry).await?;
    let account = AccountId::parse("123456789012")?;
    let home = RegionId::parse("us-east-1")?;
    let sweep = SweepId::new("lambda-bulk-pages".to_owned())?;
    register_bulk_root(&store, plan, &account, &home, &sweep).await?;
    let first_versions: [String; 0] = [];
    apply_bulk_page(
        &store,
        &ApplyBulkPageFixture { catalog: &catalog, plan, compiled: &compiled, sweep: &sweep, claim_time: 1000, arns: &["arn:aws:lambda:us-east-1:123456789012:function:example:$LATEST"], marker: Some("page-two"), expected_versions: &first_versions },
    )
    .await?;
    let second_versions = [format!("{FUNCTION}:7"), format!("{FUNCTION}:8")];
    apply_bulk_page(
        &store,
        &ApplyBulkPageFixture { catalog: &catalog, plan, compiled: &compiled, sweep: &sweep, claim_time: 1002, arns: &["arn:aws:lambda:us-east-1:123456789012:function:example:$LATEST", "arn:aws:lambda:us-east-1:123456789012:function:example:7", "arn:aws:lambda:us-east-1:123456789012:function:example:8"], marker: None, expected_versions: &second_versions },
    )
    .await?;
    assert_bulk_edges(&store, &first_versions, &second_versions).await?;
    store.close().await;
    database.finish().await?;
    Ok(())
}

#[test]
fn latest_function_arn_reference_targets_the_unqualified_function() -> TestResult {
    let compiled = crate::consumer_fixture::compile(
        "lambda",
        "2015-03-31",
        &["ListFunctions", "ListFunctionEventInvokeConfigs"],
    )?;
    let catalog = RuntimeCatalog::from_bytes(&compiled.bytes)?;
    let latest = format!("{FUNCTION}:$LATEST");
    let config = key("AWS::ApiOnly::LambdaFunctionEventInvokeConfig", "config")?;
    let references = links(
        &catalog,
        "ListFunctionEventInvokeConfigs",
        &[row(&compiled, &latest)?],
        &[config.clone()],
    )?;
    let [reference] = references.as_slice() else {
        return Err("expected one function ARN reference".into());
    };
    assert_eq!(reference.target.kind().as_str(), "AWS::Lambda::Function");
    assert_eq!(reference.target.value().as_str(), FUNCTION);
    for qualified in [format!("{FUNCTION}:7"), format!("{FUNCTION}:live")] {
        let references = links(
            &catalog,
            "ListFunctionEventInvokeConfigs",
            &[row(&compiled, &qualified)?],
            &[config.clone()],
        )?;
        let [reference] = references.as_slice() else {
            return Err("expected one qualified function reference".into());
        };
        assert_eq!(reference.target.value().as_str(), qualified);
    }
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
