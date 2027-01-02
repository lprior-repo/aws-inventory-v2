use super::*;
pub(super) async fn consume_family(family: &Family) -> TestResult {
    let excluded: &[&str] = match family.service {
        "api-gateway" => &[
            "GetIntegration",
            "GetMethod",
            "GetModel",
            "GetExport",
            "GetSdk",
            "PutRestApi",
        ],
        "apigatewayv2" => &["GetIntegrations", "GetModels", "CreateRoute"],
        "batch" => &["DescribeJobDefinitions", "DescribeJobs", "SubmitJob"],
        _ => return Err("unreviewed child fixture family".into()),
    };
    let operations = std::iter::once(family.root)
        .chain(family.children.iter().map(|case| case.operation))
        .chain(excluded.iter().copied())
        .collect::<Vec<_>>();
    let compiled = compile(family.service, family.date, &operations)?;
    let catalog = RuntimeCatalog::from_bytes(&compiled.bytes)?;
    for operation in excluded {
        assert!(
            catalog.lookup(family.service, operation).is_none(),
            "content or write plan became callable: {operation}"
        );
    }
    let consumers = ConsumerIndex::build(&catalog)?;
    let parent = catalog
        .lookup(family.service, family.root)
        .ok_or("parent plan absent")?;
    let account = AccountId::parse("123456789012")?;
    let home = RegionId::parse("us-east-1")?;
    let region = Region::Regional(home.clone());
    let sweep = SweepId::new(format!("{}-safe-children", family.service))?;
    let scope = ScopeKey::new(
        account.clone(),
        region.clone(),
        ServiceId::parse(family.service)?,
        OperationId::parse(family.root)?,
        None,
    )?;
    let root_request = input::root_bindings(parent, Some(&account), Some(&region))?;
    let body = json!({family.root_items:[{family.root_key:parent_id(family,"a")},{family.root_key:parent_id(family,"b")}]});
    let response = fixture_record(&body)?;
    let context = child::Context::new(parent, &sweep, &account, &home, &consumers);
    let (observations, children) = child::policy_dfgk_tests::project_children(
        &catalog,
        &context,
        &scope,
        &root_request,
        &response,
        &DiscoveryContext::empty(),
    )?;
    assert_eq!(observations.len(), 2);
    let (root_kind, relation) = match family.service {
        "api-gateway" => ("AWS::ApiGateway::RestApi", "IN_REST_API"),
        "apigatewayv2" => ("AWS::ApiGatewayV2::Api", "IN_API"),
        "batch" => ("AWS::Batch::JobQueue", "IN_JOB_QUEUE"),
        _ => return Err("unreviewed native root kind".into()),
    };
    assert_eq!(parent.kind().as_str(), root_kind);
    let expected_roots = ["a", "b"]
        .into_iter()
        .map(|suffix| resource_key(&account, &region, root_kind, &parent_id(family, suffix)))
        .collect::<TestResult<BTreeSet<_>>>()?;
    assert_eq!(
        observations
            .iter()
            .map(|row| row.key().clone())
            .collect::<BTreeSet<_>>(),
        expected_roots
    );
    let mut expected_resources = expected_roots.clone();
    let mut expected_edges = BTreeSet::new();
    for suffix in ["a", "b"] {
        let owner = parent_id(family, suffix);
        collect_expected_children(
            family,
            &owner,
            root_kind,
            relation,
            &account,
            &region,
            &mut expected_resources,
            &mut expected_edges,
        )?;
    }
    assert_eq!(
        children.len(),
        family
            .children
            .len()
            .checked_mul(2)
            .ok_or("child count overflow")?
    );
    let registry = SchemaRegistry::new(catalog.raw_bytes(), catalog.schemas().to_vec())?;
    let (database, mut store) = crate::test_store::create(registry).await?;
    store
        .seed_works(&[WorkSpec::new(
            sweep.clone(),
            scope,
            None,
            root_request.into_bytes(),
        )?])
        .await?;
    let lease = store
        .claim(&sweep, 0, 10_000)
        .await?
        .ok_or("parent lease absent")?;
    store
        .commit_page(PageCommit {
            lease,
            observations,
            children,
            unresolved: Vec::new(),
            edges: Vec::new(),
            tags: Vec::new(),
            next_token: None,
            continuation_digest: None,
            done: true,
            observed_at_ms: 0,
        })
        .await?;
    let mut seen = expected_roots;
    for at in 1..=32 {
        let Some(present_lease) = store.claim(&sweep, at, 10_000).await? else {
            break;
        };
        let context = ChildContext {
            family,
            catalog: &catalog,
            fields: &compiled.fields,
            consumers: &consumers,
            sweep: &sweep,
            account: &account,
            home: &home,
            region: &region,
        };
        store =
            consume_child_page(&context, store, &database, &mut seen, present_lease, at).await?;
    }
    assert!(store.claim(&sweep, 33, 10_000).await?.is_none());
    let resources = crate::test_store::projection_resources(&store, None, 100).await?;
    assert_eq!(seen, expected_resources);
    assert_eq!(resources.len(), expected_resources.len());
    assert_eq!(
        resources
            .into_iter()
            .map(|resource| resource.key)
            .collect::<BTreeSet<_>>(),
        expected_resources
    );
    let edges = crate::test_store::projection_edges(&store, None, 100).await?;
    assert_eq!(edges.edges.len(), expected_edges.len());
    let actual_edges = edges
        .edges
        .into_iter()
        .map(|edge| {
            assert_eq!(edge.source, "reviewed-rule");
            assert_eq!(edge.from.account, account);
            assert_eq!(edge.to.account, account);
            assert_eq!(edge.from.region, region);
            assert_eq!(edge.to.region, region);
            (
                edge.from.kind.to_string(),
                edge.from.id.to_string(),
                edge.to.kind.to_string(),
                edge.to.id.to_string(),
                edge.relation.to_string(),
            )
        })
        .collect::<BTreeSet<_>>();
    assert_eq!(actual_edges, expected_edges);
    store.close().await;
    database.finish().await?;
    Ok(())
}

#[derive(Clone, Copy)]
struct ChildContext<'a, 'catalog> {
    family: &'a Family,
    catalog: &'a RuntimeCatalog<'catalog>,
    fields: &'a catalog_tool::smithy::Registry,
    consumers: &'a ConsumerIndex<'a, 'catalog>,
    sweep: &'a SweepId,
    account: &'a AccountId,
    home: &'a RegionId,
    region: &'a Region,
}

async fn consume_child_page(
    context: &ChildContext<'_, '_>,
    store: inventory_engine::inventory::PgStore,
    database: &inventory_harness::postgres::TestDatabase,
    seen: &mut BTreeSet<inventory_core::inventory::ResourceKey>,
    present_lease: inventory_engine::inventory::WorkLease,
    at: i64,
) -> TestResult<inventory_engine::inventory::PgStore> {
    let ChildContext {
        family,
        catalog,
        fields,
        consumers,
        sweep,
        account,
        home,
        region,
    } = *context;
    let plan = catalog
        .lookup(family.service, present_lease.scope().operation().as_str())
        .ok_or("child plan absent")?;
    let case = family
        .children
        .iter()
        .find(|case| case.operation == plan.operation_name())
        .ok_or("unexpected child scheduled")?;
    assert_eq!(plan.kind().as_str(), case.kind);
    let base = Record::from_bytes(present_lease.bindings().to_vec())?;
    let parent_value = text(&base, fields, family.input_key)?;
    assert!([parent_id(family, "a"), parent_id(family, "b")].contains(&parent_value));
    assert_eq!(
        present_lease
            .scope()
            .parent()
            .ok_or("child lost durable parent")?
            .id
            .as_str(),
        parent_value
    );
    let cursor = Cursor::decode(present_lease.token())?;
    let cursor_fields = cursor.request_fields(plan.pagination())?;
    let actual = input::merge_input(&base, &cursor_fields)?;
    let resumed = present_lease.token().is_some();
    let native = child_body(family, case, &parent_value, resumed)?;
    let wire = super::super::sdk_request(catalog, plan, &actual, &native).await?;
    assert_wire(family, case, &wire, &parent_value, resumed)?;
    assert_resumed_token(family, fields, &actual, resumed)?;
    let expected_page = page_keys(case, &parent_value, &native, account, region)?;
    let ancestry = DiscoveryContext::decode(present_lease.context())?;
    let response_ref = &wire.record;
    let next_context = child::Context::new(plan, sweep, account, home, consumers);
    let (next_observations, next_children) = child::policy_dfgk_tests::project_children(
        catalog,
        &next_context,
        present_lease.scope(),
        &actual,
        response_ref,
        &ancestry,
    )?;
    assert!(next_children.is_empty());
    assert_eq!(next_observations.len(), expected_page.len());
    assert_eq!(
        next_observations
            .iter()
            .map(|row| row.key().clone())
            .collect::<BTreeSet<_>>(),
        expected_page
    );
    for observation in &next_observations {
        assert!(
            seen.insert(observation.key().clone()),
            "duplicate projected native key"
        );
    }
    let unresolved = child::policy_dfgk_tests::projected_references(
        catalog,
        &next_context,
        present_lease.scope(),
        &actual,
        response_ref,
        &next_observations,
    )?;
    assert_eq!(unresolved.len(), next_observations.len());
    assert!(
        unresolved
            .iter()
            .all(|reference| reference.target.value().as_str() == parent_value)
    );
    let next = cursor.next(plan.pagination(), response_ref, &http::HeaderMap::new(), 10)?;
    assert_eq!(next.is_some(), !resumed);
    let done = next.is_none();
    let (next_token, continuation_digest) = next.map_or((None, None), |inner_next| {
        (
            Some(inner_next.cursor.into_bytes()),
            inner_next.continuation_digest,
        )
    });
    store
        .commit_page(PageCommit {
            lease: present_lease,
            observations: next_observations,
            children: next_children,
            unresolved,
            edges: Vec::new(),
            tags: Vec::new(),
            next_token,
            continuation_digest,
            done,
            observed_at_ms: at,
        })
        .await?;
    store.close().await;
    crate::test_store::open(database).await
}

fn assert_resumed_token(
    family: &Family,
    fields: &catalog_tool::smithy::Registry,
    actual: &Record,
    resumed: bool,
) -> TestResult {
    if !resumed {
        return Ok(());
    }
    assert_eq!(
        text(
            actual,
            fields,
            if family.token == "position" {
                "position"
            } else if family.service == "apigatewayv2" {
                "NextToken"
            } else {
                "nextToken"
            }
        )?,
        "later"
    );
    Ok(())
}

fn collect_expected_children(
    family: &Family,
    owner: &str,
    root_kind: &str,
    relation: &str,
    account: &AccountId,
    region: &Region,
    expected_resources: &mut BTreeSet<inventory_core::inventory::ResourceKey>,
    expected_edges: &mut BTreeSet<(String, String, String, String, String)>,
) -> TestResult {
    for case in family.children {
        collect_case_children(
            family,
            case,
            owner,
            root_kind,
            relation,
            account,
            region,
            expected_resources,
            expected_edges,
        )?;
    }
    Ok(())
}

fn collect_case_children(
    family: &Family,
    case: &ChildCase,
    owner: &str,
    root_kind: &str,
    relation: &str,
    account: &AccountId,
    region: &Region,
    expected_resources: &mut BTreeSet<inventory_core::inventory::ResourceKey>,
    expected_edges: &mut BTreeSet<(String, String, String, String, String)>,
) -> TestResult {
    for resumed in [false, true] {
        let native = child_body(family, case, owner, resumed)?;
        for key in page_keys(case, owner, &native, account, region)? {
            expected_edges.insert((
                key.kind.to_string(),
                key.id.to_string(),
                root_kind.to_owned(),
                owner.to_owned(),
                relation.to_owned(),
            ));
            assert!(
                expected_resources.insert(key),
                "duplicate native fixture identity"
            );
        }
    }
    Ok(())
}
