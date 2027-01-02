use super::*;
#[tokio::test]
#[ignore = "requires INVENTORY_POSTGRES_URL"]
async fn given_two_analyzers_with_identical_rule_names_when_later_pages_and_details_resume_then_keys_and_edges_keep_their_analyzer()
-> TestResult {
    let compiled = compile(
        "accessanalyzer",
        "2019-11-01",
        &["ListAnalyzers", "ListArchiveRules", "GetArchiveRule"],
    )?;
    let catalog = RuntimeCatalog::from_bytes(&compiled.bytes)?;
    let consumers = crate::execution::page::consumer_index::ConsumerIndex::build(&catalog)?;
    let parent = catalog
        .lookup("accessanalyzer", "ListAnalyzers")
        .ok_or("analyzer list absent")?;
    let list = catalog
        .lookup("accessanalyzer", "ListArchiveRules")
        .ok_or("archive list absent")?;
    let detail = catalog
        .lookup("accessanalyzer", "GetArchiveRule")
        .ok_or("archive detail absent")?;
    assert_eq!(list.kind().as_str(), "AWS::AccessAnalyzer::ArchiveRule");
    assert_eq!(list.kind(), detail.kind());
    let account = AccountId::parse("123456789012")?;
    let home = RegionId::parse("us-east-1")?;
    let region = Region::Regional(home.clone());
    let sweep = SweepId::new("archive-rule-correlation".to_owned())?;
    let scope = ScopeKey::new(
        account.clone(),
        region.clone(),
        ServiceId::parse("accessanalyzer")?,
        OperationId::parse("ListAnalyzers")?,
        None,
    )?;
    let root_request = input::root_bindings(parent, Some(&account), Some(&region))?;
    let response = fixture_record(&json!({"analyzers":[
        {"arn":"arn:aws:access-analyzer:us-east-1:123456789012:analyzer/analyzer-a","name":"analyzer-a","type":"ACCOUNT","status":"ACTIVE","createdAt":"2026-01-01T00:00:00Z"},
        {"arn":"arn:aws:access-analyzer:us-east-1:123456789012:analyzer/analyzer-b","name":"analyzer-b","type":"ACCOUNT","status":"ACTIVE","createdAt":"2026-01-01T00:00:00Z"}
    ]}))?;
    let context = child::Context::new(parent, &sweep, &account, &home, &consumers);
    let (analyzers, children) = child::policy_dfgk_tests::project_children(
        &catalog,
        &context,
        &scope,
        &root_request,
        &response,
        &DiscoveryContext::empty(),
    )?;
    assert_eq!(analyzers.len(), 2);
    assert_eq!(children.len(), 2);
    for work in &children {
        assert_eq!(work.scope().operation().as_str(), "ListArchiveRules");
        assert!(
            analyzers
                .iter()
                .any(|analyzer| Some(analyzer.key()) == work.scope().parent())
        );
    }
    let registry = SchemaRegistry::new(catalog.raw_bytes(), catalog.schemas().to_vec())?;
    let (database, mut store) = crate::test_store::create(registry).await?;
    store
        .seed_works(&[WorkSpec::new(
            sweep.clone(),
            scope,
            None,
            root_request.as_bytes().to_vec(),
        )?])
        .await?;
    let lease = store
        .claim(&sweep, 0, 10_000)
        .await?
        .ok_or("root lease absent")?;
    store
        .commit_page(PageCommit {
            lease,
            observations: analyzers,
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
    let mut keys = BTreeMap::<(String, String), ResourceKey>::new();
    let mut resumed_analyzers = Vec::new();
    let mut detail_count = 0_u32;
    for at in 1..=16 {
        let Some(present_lease) = store.claim(&sweep, at, 10_000).await? else {
            break;
        };
        let plan = catalog
            .lookup(
                present_lease.scope().service().as_str(),
                present_lease.scope().operation().as_str(),
            )
            .ok_or("leased plan absent")?;
        let base = Record::from_bytes(present_lease.bindings().to_vec())?;
        let ancestry = DiscoveryContext::decode(present_lease.context())?;
        let analyzer = text(&base, &compiled.fields, "analyzerName")?;
        assert!(matches!(analyzer.as_str(), "analyzer-a" | "analyzer-b"));
        let cursor = Cursor::decode(present_lease.token())?;
        let fields = cursor.request_fields(plan.pagination())?;
        let actual_request = input::merge_input(&base, &fields)?;
        let (name, response_body) = match plan.operation_name() {
            "ListArchiveRules" if present_lease.token().is_none() => {
                assert!(
                    present_lease
                        .scope()
                        .parent()
                        .ok_or("archive work lost analyzer parent")?
                        .id
                        .as_str()
                        .ends_with(&format!("/{analyzer}"))
                );
                (
                    "early".to_owned(),
                    json!({"archiveRules":[rule("early")],"nextToken":"later-rules"}),
                )
            }
            "ListArchiveRules" => {
                assert_eq!(
                    text(&actual_request, &compiled.fields, "nextToken")?,
                    "later-rules"
                );
                resumed_analyzers.push(analyzer.clone());
                (
                    "shared".to_owned(),
                    json!({"archiveRules":[rule("shared")]}),
                )
            }
            "GetArchiveRule" => {
                detail_count = detail_count.saturating_add(1);
                let name = text(&base, &compiled.fields, "ruleName")?;
                (name.clone(), json!({"archiveRule":rule(&name)}))
            }
            _ => return Err("unexpected archive child operation".into()),
        };
        let wire =
            super::super::sdk_request(&catalog, plan, &actual_request, &response_body).await?;
        let response_ref = &wire.record;
        assert!(
            wire.uri
                .path()
                .contains(&format!("/analyzer/{analyzer}/archive-rule"))
        );
        if plan.operation_name() == "ListArchiveRules" && present_lease.token().is_some() {
            assert!(
                wire.uri
                    .query()
                    .ok_or("later-page query absent")?
                    .contains("nextToken=later-rules")
            );
        }
        let next_context = child::Context::new(plan, &sweep, &account, &home, &consumers);
        let (observations, next_children) = child::policy_dfgk_tests::project_children(
            &catalog,
            &next_context,
            present_lease.scope(),
            &actual_request,
            &response_ref,
            &ancestry,
        )?;
        assert_eq!(observations.len(), 1);
        let selected = record::item_records(&response_ref, plan.items())?;
        let row = selected.first().ok_or("archive rule row absent")?;
        assert!(
            record::path_value(
                row.root(),
                &[compiled
                    .fields
                    .id("analyzerName")
                    .ok_or("analyzer request field absent")?]
            )?
            .is_none(),
            "parent fields must not be manufactured in selected rows"
        );
        assert!(
            record::resource_id_with_context(row, plan.identity(), None, &ancestry, &root_request)
                .is_err(),
            "ruleName-only fallback must fail"
        );
        let observation = observations.first().ok_or("archive observation absent")?;
        assert_eq!(
            observation.key().id.as_str(),
            format!("{}:{analyzer}|{}:{name}", analyzer.len(), name.len())
        );
        if let Some(previous) =
            keys.insert((analyzer.clone(), name.clone()), observation.key().clone())
        {
            assert_eq!(
                &previous,
                observation.key(),
                "list/detail identities diverged"
            );
        }
        let unresolved = rows::references(
            &rows::ReferenceScope {
                catalog: &catalog,
                plan,
                home: &home,
                request: &actual_request,
                parent: None,
            },
            &selected,
            &observations,
        )?;
        assert_eq!(unresolved.len(), 1);
        let reference = unresolved.first().ok_or("analyzer reference absent")?;
        assert_eq!(&reference.from, observation.key());
        assert_eq!(reference.relation.as_str(), "IN_ANALYZER");
        assert_eq!(
            reference.target.kind().as_str(),
            "AWS::AccessAnalyzer::Analyzer"
        );
        assert_eq!(reference.target.value().as_str(), analyzer);
        assert_eq!(reference.target.account(), &account);
        assert_eq!(reference.target.region(), &region);
        let next = cursor.next(
            plan.pagination(),
            &response_ref,
            &http::HeaderMap::new(),
            10,
        )?;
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
                observations,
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
        store = crate::test_store::open(&database).await?;
    }
    assert!(store.claim(&sweep, 17, 10_000).await?.is_none());
    resumed_analyzers.sort();
    assert_eq!(resumed_analyzers, ["analyzer-a", "analyzer-b"]);
    assert_eq!(detail_count, 4);
    assert_eq!(keys.len(), 4);
    assert_ne!(
        keys.get(&("analyzer-a".to_owned(), "shared".to_owned())),
        keys.get(&("analyzer-b".to_owned(), "shared".to_owned()))
    );
    let resources = crate::test_store::projection_resources(&store, None, 100).await?;
    assert_eq!(
        resources
            .iter()
            .filter(|resource| resource.key.kind == *list.kind())
            .count(),
        4
    );
    let edges = crate::test_store::projection_edges(&store, None, 100).await?;
    assert_eq!(edges.edges.len(), 4);
    for edge in edges.edges {
        assert_eq!(edge.relation.as_str(), "IN_ANALYZER");
        let analyzer = edge
            .to
            .id
            .as_str()
            .rsplit('/')
            .next()
            .ok_or("analyzer ARN suffix absent")?;
        assert!(
            edge.from
                .id
                .as_str()
                .starts_with(&format!("{}:{analyzer}|", analyzer.len()))
        );
    }
    store.close().await;
    database.finish().await?;
    Ok(())
}
