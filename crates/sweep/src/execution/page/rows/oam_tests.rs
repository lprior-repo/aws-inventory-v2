use super::*;
use crate::record::policy_lp_tests::fixture as oam_fixture;
use inventory_core::record::FieldId;
use inventory_engine::inventory::PgStore;
#[path = "oam_tests/authority.rs"]
mod authority;
#[path = "oam_tests/contracts.rs"]
mod contracts;

const LINK: &str = "arn:aws:oam:us-east-1:123456789012:link/00000000-0000-0000-0000-000000000002";
const SINK: &str = "arn:aws:oam:us-east-1:210987654321:sink/00000000-0000-0000-0000-000000000001";

#[path = "oam_tests/namespace.rs"]
mod namespace;

async fn oam_page(
    store: &PgStore,
    catalog: &RuntimeCatalog<'_>,
    operation: &str,
    account: &str,
    at: i64,
) -> TestResult<PageCommit> {
    oam_page_in_scope(
        store,
        &OamPageFixture { catalog, operation, account, at, home: "us-east-1", link: LINK, sink: SINK },
    )
    .await
}

struct OamPageFixture<'a> {
    catalog: &'a RuntimeCatalog<'a>,
    operation: &'a str,
    account: &'a str,
    at: i64,
    home: &'a str,
    link: &'a str,
    sink: &'a str,
}

async fn oam_page_in_scope(store: &PgStore, fixture: &OamPageFixture<'_>) -> TestResult<PageCommit> {
    let catalog = fixture.catalog;
    let operation = fixture.operation;
    let account = fixture.account;
    let at = fixture.at;
    let home = fixture.home;
    let link = fixture.link;
    let sink = fixture.sink;
    oam_page_in_sweep(
        store,
        &OamPageInSweepFixture {
            catalog,
            operation,
            account,
            at,
            home,
            link,
            sink,
            sweep: SweepId::new(format!("oam-{at}"))?,
        },
    )
    .await
}

struct OamPageInSweepFixture<'a> {
    catalog: &'a RuntimeCatalog<'a>,
    operation: &'a str,
    account: &'a str,
    at: i64,
    home: &'a str,
    link: &'a str,
    sink: &'a str,
    sweep: SweepId,
}

async fn oam_page_in_sweep(
    store: &PgStore,
    fixture: &OamPageInSweepFixture<'_>,
) -> TestResult<PageCommit> {
    let catalog = fixture.catalog;
    let operation = fixture.operation;
    let account = fixture.account;
    let at = fixture.at;
    let home = fixture.home;
    let link = fixture.link;
    let sink = fixture.sink;
    let sweep = &fixture.sweep;
    let plan = catalog.lookup("oam", operation).ok_or("OAM plan absent")?;
    let body = if operation == "ListLinks" {
        serde_json::json!({"Items":[{"Arn":link,"SinkArn":sink}]})
    } else {
        serde_json::json!({"Items":[{"Arn":sink,"Id":"00000000-0000-0000-0000-000000000001"}]})
    };
    let rows = oam_fixture::invoke_rows(catalog, plan, serde_json::json!({}), body).await?;
    let parsed_home = RegionId::parse(home)?;
    let parsed_account = AccountId::parse(account)?;
    let request = Record::encode(&Value::Map(BTreeMap::new()))?;
    let observations = rows
        .iter()
        .map(|row| {
            observation(
                IdentityScope {
                    catalog,
                    identity_context: record::IdentityContext {
                        account: &parsed_account,
                        region: &parsed_home,
                    },
                    plan,
                    region: &Region::Regional(parsed_home.clone()),
                    request: &request,
                },
                row.clone(),
                &DiscoveryContext::default(),
            )
        })
        .collect::<Result<Vec<_>, _>>()?;
    let unresolved = references(
        &ReferenceScope {
            catalog,
            plan,
            home: &parsed_home,
            request: &request,
            parent: None,
        },
        &rows,
        &observations,
    )?;
    let scope = ScopeKey::new(
        parsed_account,
        Region::Regional(parsed_home),
        ServiceId::parse("oam")?,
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
        .claim(sweep, at, 10_000)
        .await?
        .ok_or("OAM lease absent")?;
    Ok(PageCommit {
        lease,
        observations,
        unresolved,
        edges: Vec::new(),
        tags: Vec::new(),
        children: Vec::new(),
        next_token: None,
        continuation_digest: None,
        done: true,
        observed_at_ms: at,
    })
}

async fn persist_oam(
    store: &PgStore,
    catalog: &RuntimeCatalog<'_>,
    operation: &str,
    account: &str,
    at: i64,
) -> TestResult {
    store
        .commit_page(oam_page(store, catalog, operation, account, at).await?)
        .await?;
    Ok(())
}
