use super::*;
pub(super) async fn consume(
    service: &str,
    date: &str,
    roots: &[&str],
    kinds: &[(&str, &str)],
    excluded: &[&str],
    mut pages: Vec<Page>,
) -> TestResult {
    let operations = pages
        .iter()
        .map(|page| page.operation)
        .chain(excluded.iter().copied())
        .collect::<BTreeSet<_>>();
    let compiled = compile(service, date, &operations.into_iter().collect::<Vec<_>>())?;
    let catalog = RuntimeCatalog::from_bytes(&compiled.bytes)?;
    verify_catalog(&catalog, service, kinds, excluded)?;
    let expected = pages
        .iter()
        .flat_map(|page| page.ids.iter().map(|id| (page.operation, id)))
        .map(|(operation, id)| -> TestResult<_> {
            Ok((
                catalog
                    .lookup(service, operation)
                    .ok_or("fixture plan absent")?
                    .kind()
                    .as_str()
                    .to_owned(),
                id.clone(),
            ))
        })
        .collect::<TestResult<BTreeSet<_>>>()?;
    let target_ids = collect_target_ids(&catalog, &compiled.fields, service, &pages)?;
    let expected_edges = collect_expected_edges(&catalog, service, &pages, &target_ids)?;
    let consumers = crate::execution::page::consumer_index::ConsumerIndex::build(&catalog)?;
    let registry = SchemaRegistry::new(catalog.raw_bytes(), catalog.schemas().to_vec())?;
    let (database, mut store) = crate::test_store::create(registry).await?;
    let sweep = SweepId::new(format!("ac-children-{service}"))?;
    let account = AccountId::parse("123456789012")?;
    let home = RegionId::parse("us-east-1")?;
    let region = Region::Regional(home.clone());
    for operation in roots {
        let plan = catalog
            .lookup(service, operation)
            .ok_or("root plan absent")?;
        let scope = ScopeKey::new(
            account.clone(),
            region.clone(),
            ServiceId::parse(service)?,
            OperationId::parse(operation)?,
            None,
        )?;
        let bindings = input::root_bindings(plan, Some(&account), Some(&region))?;
        store
            .seed_works(&[WorkSpec::new(
                sweep.clone(),
                scope,
                None,
                bindings.into_bytes(),
            )?])
            .await?;
    }
    let page_count = i64::try_from(pages.len())?;
    for at in 0..page_count {
        let lease = store
            .claim(&sweep, at, 10_000)
            .await?
            .ok_or("inventory stopped before all fixture pages")?;
        assert_eq!(lease.scope().account(), &account);
        assert_eq!(lease.scope().region(), &region);
        let plan = catalog
            .lookup(service, lease.scope().operation().as_str())
            .ok_or("queued plan absent")?;
        let base = Record::from_bytes(lease.bindings().to_vec())?;
        let ancestry = DiscoveryContext::decode(lease.context())?;
        let cursor = Cursor::decode(lease.token())?;
        let fields = cursor.request_fields(plan.pagination())?;
        let actual_request = input::merge_input(&base, &fields)?;
        let actual_json = request_json(&actual_request, &compiled.fields)?;
        let index = pages
            .iter()
            .position(|page| page.operation == plan.operation_name() && page.request == actual_json)
            .ok_or_else(|| {
                format!(
                    "unexpected or cross-parent request: {} {actual_json}",
                    plan.operation_name()
                )
            })?;
        let page = pages.remove(index);
        assert_eq!(
            lease.scope().parent().map(|key| key.id.as_str()),
            page.parent.as_deref(),
            "{} parent",
            page.operation
        );
        let wire =
            super::super::sdk_request(&catalog, plan, &actual_request, &page.response).await?;
        assert_wire(&page, &wire)?;
        let response = &wire.record;
        assert_rows(&page, plan, response, &compiled.fields)?;
        let context = child::Context::new(plan, &sweep, &account, &home, &consumers);
        let (observations, children) = child::policy_dfgk_tests::project_children(
            &catalog,
            &context,
            lease.scope(),
            &actual_request,
            &response,
            &ancestry,
        )?;
        assert_eq!(
            observations
                .iter()
                .map(|row| row.key().id.as_str())
                .collect::<Vec<_>>(),
            page.ids.iter().map(String::as_str).collect::<Vec<_>>(),
            "{} identities",
            page.operation
        );
        for work in &children {
            assert!(
                observations
                    .iter()
                    .any(|row| Some(row.key()) == work.scope().parent()),
                "child lost its selected parent"
            );
        }
        let unresolved = child::policy_dfgk_tests::projected_references(
            &catalog,
            &context,
            lease.scope(),
            &actual_request,
            &response,
            &observations,
        )?;
        assert_references(&page, &observations, &unresolved, &account, &region)?;
        let next = cursor.next(plan.pagination(), &response, &http::HeaderMap::new(), 10)?;
        let done = next.is_none();
        let (next_token, continuation_digest) = next.map_or((None, None), |inner_next| {
            (
                Some(inner_next.cursor.into_bytes()),
                inner_next.continuation_digest,
            )
        });
        store
            .commit_page(PageCommit {
                lease,
                observations,
                children,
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
        store = crate::test_store::open(&database).await?;
    }
    assert_eq!(pages.len(), 0);
    assert!(
        store.claim(&sweep, page_count, 10_000).await?.is_none(),
        "unexpected executable operation remained"
    );
    let resources = crate::test_store::projection_resources(&store, None, 100).await?;
    for row in &resources {
        assert_eq!(row.key.account, account);
        assert_eq!(row.key.region, region);
    }
    let actual = resources
        .iter()
        .map(|row| {
            (
                row.key.kind.as_str().to_owned(),
                row.key.id.as_str().to_owned(),
            )
        })
        .collect::<BTreeSet<_>>();
    assert_eq!(actual, expected);
    let joined_kinds = kinds
        .iter()
        .filter(|(operation, _)| parent_reference(operation).is_some())
        .map(|(_, kind)| *kind)
        .collect::<BTreeSet<_>>();
    let edges = crate::test_store::projection_edges(&store, None, 100).await?;
    let mut actual_edges = BTreeSet::new();
    let mut edge_count = 0_usize;
    for edge in edges
        .edges
        .into_iter()
        .filter(|edge| joined_kinds.contains(edge.from.kind.as_str()))
    {
        edge_count = edge_count.checked_add(1).ok_or("edge count overflow")?;
        assert_eq!(edge.source, "reviewed-rule");
        assert_eq!(edge.from.account, account);
        assert_eq!(edge.to.account, account);
        assert_eq!(edge.from.region, region);
        assert_eq!(edge.to.region, region);
        actual_edges.insert((
            edge.from.kind.to_string(),
            edge.from.id.to_string(),
            edge.to.kind.to_string(),
            edge.to.id.to_string(),
            edge.relation.to_string(),
        ));
    }
    assert_eq!(edge_count, expected_edges.len());
    assert_eq!(actual_edges, expected_edges);
    store.close().await;
    database.finish().await?;
    Ok(())
}

fn target_field(kind: &str) -> Option<&'static str> {
    match kind {
        "AWS::APS::Workspace" => Some("workspaceId"),
        "AWS::AppMesh::Mesh" => Some("meshName"),
        "AWS::Backup::BackupPlan" => Some("BackupPlanId"),
        "AWS::Backup::RestoreTestingPlan" => Some("RestoreTestingPlanName"),
        "AWS::Bedrock::KnowledgeBase" => Some("knowledgeBaseId"),
        "AWS::Bedrock::Agent" => Some("agentId"),
        "AWS::Athena::WorkGroup" => Some("Name"),
        "AWS::AppFabric::Ingestion" => Some("arn"),
        "AWS::CodeArtifact::Domain" => Some("name"),
        _ => None,
    }
}

fn collect_target_ids(
    catalog: &RuntimeCatalog<'_>,
    fields: &catalog_tool::smithy::Registry,
    service: &str,
    pages: &[Page],
) -> TestResult<BTreeMap<(String, String), String>> {
    let mut target_ids = BTreeMap::new();
    for page in pages {
        let plan = catalog
            .lookup(service, page.operation)
            .ok_or("fixture plan absent")?;
        let Some(field) = target_field(plan.kind().as_str()) else {
            continue;
        };
        let response = fixture_record(&page.response)?;
        let rows = record::item_records(&response, plan.items())?;
        assert_eq!(rows.len(), page.ids.len());
        for (row, id) in rows.iter().zip(&page.ids) {
            let inner_field = fields.id(field).ok_or("target fixture field absent")?;
            let Some(ValueRef::Text(value)) = record::path_value(row.root(), &[inner_field])?
            else {
                return Err("target fixture value absent".into());
            };
            target_ids.insert((plan.kind().to_string(), value.to_owned()), id.clone());
        }
    }
    Ok(target_ids)
}

fn collect_expected_edges(
    catalog: &RuntimeCatalog<'_>,
    service: &str,
    pages: &[Page],
    target_ids: &BTreeMap<(String, String), String>,
) -> TestResult<BTreeSet<(String, String, String, String, String)>> {
    let mut expected_edges = BTreeSet::new();
    for page in pages {
        let Some((input, target_kind, relation)) = parent_reference(page.operation) else {
            continue;
        };
        let value = page
            .request
            .get(input)
            .and_then(Value::as_str)
            .ok_or("fixture parent input absent")?;
        let target_id = target_ids
            .get(&(target_kind.to_owned(), value.to_owned()))
            .ok_or("exact target fixture absent")?;
        let kind = catalog
            .lookup(service, page.operation)
            .ok_or("fixture source plan absent")?
            .kind();
        for id in &page.ids {
            expected_edges.insert((
                kind.to_string(),
                id.clone(),
                target_kind.to_owned(),
                target_id.clone(),
                relation.to_owned(),
            ));
        }
    }
    Ok(expected_edges)
}

fn assert_references(
    page: &Page,
    observations: &[inventory_core::inventory::Observation],
    unresolved: &[inventory_core::inventory::UnresolvedReference],
    account: &AccountId,
    region: &Region,
) -> TestResult {
    let Some((input, target_kind, relation)) = parent_reference(page.operation) else {
        return Ok(());
    };
    let expected_parent = page
        .request
        .get(input)
        .and_then(Value::as_str)
        .ok_or("fixture parent request missing")?;
    assert_eq!(unresolved.len(), observations.len());
    for reference in unresolved {
        assert!(observations.iter().any(|row| row.key() == &reference.from));
        assert_eq!(
            reference.source,
            inventory_core::inventory::EdgeSource::ReviewedRule
        );
        assert_eq!(reference.target.kind().as_str(), target_kind);
        assert_eq!(reference.target.value().as_str(), expected_parent);
        assert_eq!(reference.relation.as_str(), relation);
        assert_eq!(reference.target.account(), account);
        assert_eq!(reference.target.region(), region);
    }
    Ok(())
}
