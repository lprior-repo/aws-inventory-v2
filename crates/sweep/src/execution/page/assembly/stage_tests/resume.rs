use super::*;
use inventory_engine::inventory::PgStore;

#[tokio::test]
#[ignore = "requires INVENTORY_POSTGRES_URL"]
async fn given_native_proton_stages_when_rooted_projected_and_reopened_per_page_then_only_minors_emit_and_each_cursor_keeps_its_real_parent()
-> TestResult {
    let bytes = crate::record::policy_lp_tests::fixture::compiled(
        "proton",
        "2020-07-20",
        &["ListServiceTemplates", "ListServiceTemplateVersions"],
        TEMPLATE_KIND,
    )?;
    let catalog = RuntimeCatalog::from_bytes(&bytes)?;
    let admin = admin_url()?;
    let database = inventory_harness::postgres::TestDatabase::create(&admin).await?;
    let registry = SchemaRegistry::new(catalog.raw_bytes(), catalog.schemas().to_vec())?;
    let store = PgStore::create(
        &DatabaseUrl::parse(database.url())?,
        registry,
        PgWriteConfig::default(),
    )
    .await?;
    let account = AccountId::parse("123456789012")?;
    let home = RegionId::parse("us-east-1")?;
    let sweep = SweepId::new("production-proton-stages".to_owned())?;
    store
        .seed_works(&root_work(&catalog, &account, &home, &sweep)?)
        .await?;
    let consumers = ConsumerIndex::build(&catalog)?;
    let executor = inventory_engine::limiter::ApiExecutor::new(Default::default())?;
    let context = Context {
        catalog: &catalog,
        account: &account,
        home: &home,
        executor: &executor,
        consumers: &consumers,
        max_pages: 10,
    };
    let mut seen = BTreeSet::new();
    for _ in 0..16 {
        let Some(lease) = store.claim(&sweep, now_ms()?, 3_600_000).await? else {
            break;
        };
        let plan = catalog
            .lookup(
                lease.scope().service().as_str(),
                lease.scope().operation().as_str(),
            )
            .ok_or("persisted reviewed plan absent")?;
        let request = wire_request(plan, &lease, &home)?;
        let request_name = field_text(&request.record, "templateName")?.map(str::to_owned);
        let major = field_text(&request.record, "majorVersion")?.map(str::to_owned);
        assert!(
            seen.insert((
                plan.operation_name().to_owned(),
                lease.scope().branch().map(str::to_owned),
                request_name,
                major,
                lease.token().is_some()
            )),
            "duplicate or cross-stage work admitted"
        );
        let body = native_page(plan, &lease, &request.record)?;
        apply_page(ApplyPage {
            store: &store,
            context: &context,
            plan,
            lease,
            request,
            response: body,
        })
        .await?;
    }
    assert_eq!(seen.len(), 14);
    let summary = store.sweep_summary(&sweep).await?;
    assert_eq!(summary.work_pending, 0);
    assert_eq!(summary.complete_scopes, 7);

    let resources = crate::test_store::projection_resources(&store, None, 100).await?;
    let versions: BTreeSet<String> = resources
        .iter()
        .filter(|r| r.key.kind.as_str() == VERSION_KIND)
        .map(|r| r.key.id.as_str().to_owned())
        .collect();
    let expected: BTreeSet<String> = ["one", "two"]
        .into_iter()
        .flat_map(|name| {
            ["1", "2"].into_iter().flat_map(move |major| {
                ["1", "2"]
                    .into_iter()
                    .map(move |minor| format!("{}:{major}.{minor}", template_arn(name)))
            })
        })
        .collect();
    assert_eq!(
        versions, expected,
        "major latest-minor summaries are discovery context, not resource observations"
    );

    let edges = crate::test_store::projection_edges(&store, None, 100).await?;
    assert!(edges.next.is_none());
    let parents: Vec<_> = edges
        .edges
        .iter()
        .filter(|edge| edge.from.kind.as_str() == VERSION_KIND)
        .map(|edge| {
            assert_eq!(edge.to.kind.as_str(), TEMPLATE_KIND);
            assert_eq!(edge.relation.as_str(), "VERSION_OF");
            (edge.to.id.as_str(), edge.from.id.as_str())
        })
        .collect();
    assert_eq!(parents.len(), 8);
    for (parent, child) in parents {
        assert!(
            child
                .strip_prefix(parent)
                .is_some_and(|version| version.starts_with(':'))
        );
    }
    store.close().await;
    database.finish().await?;
    Ok(())
}
