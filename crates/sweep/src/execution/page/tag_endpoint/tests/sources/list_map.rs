use super::*;
use crate::test_store::PlannedSeed;
#[tokio::test]
#[ignore = "requires INVENTORY_POSTGRES_URL"]
async fn given_reviewed_list_and_map_sources_when_consumed_then_only_trusted_parent_keys_receive_tags()
-> TestResult {
    let sources = [
        Source {
            service: "acm",
            version: "2015-12-08",
            parents: &["ListCertificates"],
            operation: "ListTagsForCertificate",
            input: "CertificateArn",
            member: Some("CertificateArn"),
            map: false,
        },
        Source {
            service: "global-accelerator",
            version: "2018-08-08",
            parents: &["ListAccelerators", "ListCustomRoutingAccelerators"],
            operation: "ListTagsForResource",
            input: "ResourceArn",
            member: Some("AcceleratorArn"),
            map: false,
        },
        Source {
            service: "license-manager",
            version: "2018-08-01",
            parents: &["ListLicenseConfigurations"],
            operation: "ListTagsForResource",
            input: "ResourceArn",
            member: Some("LicenseConfigurationArn"),
            map: false,
        },
        Source {
            service: "medical-imaging",
            version: "2023-07-19",
            parents: &["ListDatastores"],
            operation: "ListTagsForResource",
            input: "resourceArn",
            member: None,
            map: true,
        },
    ];
    for source in sources {
        let operations = source
            .parents
            .iter()
            .copied()
            .chain(std::iter::once(source.operation))
            .collect::<Vec<_>>();
        let compiled = fixture::compile(source.service, source.version, &operations)?;
        let complete_catalog = RuntimeCatalog::from_bytes(&compiled.bytes)?;
        let catalog = complete_catalog
            .selected_services(&[format!("{}:{}", source.service, source.operation)])?;
        let tag_plan = catalog
            .lookup(source.service, source.operation)
            .ok_or("tag endpoint missing")?;
        assert!(matches!(tag_plan.purpose(), PlanPurpose::TagEndpoint(_)));
        let (database, mut store) = crate::test_store::create(SchemaRegistry::new(
            &compiled.bytes,
            catalog.schemas().to_vec(),
        )?)
        .await?;
        for (index, operation) in source.parents.iter().enumerate() {
            let sweep = SweepId::new(format!("{}-{index}", source.service))?;
            let parent_plan = complete_catalog
                .lookup(source.service, operation)
                .ok_or("reviewed parent missing")?;
            let PlanPurpose::TagEndpoint(endpoint) = tag_plan.purpose() else {
                return Err("tag endpoint purpose missing".into());
            };
            let parent_source = endpoint
                .parents
                .iter()
                .find(|parent| parent.operation.as_ref() == *operation)
                .ok_or("reviewed parent source missing")?;
            assert!(parent_source.accepts_kind(parent_plan.kind()));
            if let Some(classification) = parent_plan.classification() {
                for (_, kind) in classification.variants.iter() {
                    assert!(parent_source.accepts_kind(kind));
                }
            }
            let owner_id = format!(
                "arn:aws:{}:us-east-1:123456789012:resource/parent-{index}",
                source.service
            );
            let key = ResourceKey {
                account: AccountId::parse("123456789012")?,
                region: Region::parse("us-east-1")?,
                kind: parent_plan.kind().clone(),
                id: ResourceId::parse(&owner_id)?,
            };
            let row = Record::encode(&Value::Map(
                source
                    .member
                    .map(|member| -> TestResult<_> {
                        Ok((
                            Key::Field(compiled.fields.id(member).ok_or("parent member missing")?),
                            Value::Text(owner_id.clone()),
                        ))
                    })
                    .transpose()?
                    .into_iter()
                    .collect(),
            ))?;
            let sentinel_id = format!("{owner_id}-sentinel");
            let sentinel = ResourceKey {
                id: ResourceId::parse(&sentinel_id)?,
                ..key.clone()
            };
            let sentinel_row = Record::encode(&Value::Map(
                source
                    .member
                    .map(|member| -> TestResult<_> {
                        Ok((
                            Key::Field(compiled.fields.id(member).ok_or("parent member missing")?),
                            Value::Text(sentinel_id.clone()),
                        ))
                    })
                    .transpose()?
                    .into_iter()
                    .collect(),
            ))?;
            let sentinel_observation = Observation::new(
                sentinel.clone(),
                sentinel_row.clone(),
                &Exclusions::none(),
                None,
            )?;
            let observation =
                Observation::new(key.clone(), row.clone(), &Exclusions::none(), None)?;
            let branch = parent_plan.branches().first();
            let request = input::root_bindings_branch(
                parent_plan,
                branch,
                Some(&key.account),
                Some(&key.region),
            )?;
            let context = ChildContext {
                parent_plan,
                plan: tag_plan,
                request: &request,
                sweep: &sweep,
                discovery: &bytes::Bytes::new(),
                discovery_digest: inventory_core::record::ContentHash::from_bytes([0; 32]),
                branch: None,
            };
            let mut budget = crate::execution::page::child::PageContextBudget::new(
                &DiscoveryContext::empty(),
                0,
            )?;
            let mut work = child_work(&context, &row, &observation, &mut budget)?
                .ok_or("reviewed source was not scheduled")?;
            work.mark_scope_member(key.id.clone());
            if source.member.is_some() {
                assert!(
                    child_work(&context, &empty()?, &observation, &mut budget)?.is_none(),
                    "missing reviewed request source must not schedule an invented identifier"
                );
            }
            let mut scope = ScopeKey::new(
                key.account.clone(),
                key.region.clone(),
                ServiceId::parse(source.service)?,
                OperationId::parse(operation)?,
                None,
            )?;
            if let Some(present_branch) = branch {
                scope = scope.with_branch(present_branch.discriminator.clone())?;
            }
            store
                .seed_planned(&[WorkSpec::new(
                    sweep.clone(),
                    scope,
                    None,
                    request.as_bytes().to_vec(),
                )?])
                .await?;
            let parent_lease = claim(&store, &sweep, 0).await?;
            store
                .commit_page(PageCommit {
                    lease: parent_lease,
                    observations: vec![observation, sentinel_observation],
                    edges: vec![],
                    unresolved: vec![],
                    tags: vec![TagObservation::new(
                        sentinel.clone(),
                        TagCoverage::Complete,
                        vec![Tag::new("sentinel", "untouched")?],
                    )?],
                    next_token: None,
                    continuation_digest: None,
                    children: vec![work],
                    done: true,
                    observed_at_ms: 1,
                })
                .await?;
            let lease = claim(&store, &sweep, 2).await?;
            let bindings = Record::from_bytes(lease.bindings().to_vec())?;
            assert!(
                matches!(bindings.root().get_field(compiled.fields.id(source.input).ok_or("request member missing")?)?, Some(ValueRef::Text(value)) if value == owner_id)
            );
            let body = if source.map {
                json!({"tags":{"environment":"production","empty":""},"resourceArn":"attacker-owner"})
            } else {
                json!({"Tags":[{"Key":"environment","Value":"production"},{"Key":"empty","Value":""}],"ResourceArn":"attacker-owner"})
            };
            let parts = prepare_page(
                &catalog,
                &key.account,
                10,
                &lease,
                tag_plan,
                decode_cursor(lease.token())?,
                decode(&compiled.fields, &body, source.map)?,
            )?;
            assert!(parts.observations.is_empty());
            assert!(parts.next.is_none());
            let snapshot = pair(&parts.tags)?;
            assert_eq!(snapshot.resource(), &key);
            assert_eq!(
                snapshot.coverage(),
                TagCoverage::Complete,
                "{}",
                source.service
            );
            assert_eq!(
                snapshot
                    .tags()
                    .iter()
                    .map(|pair| (pair.key(), pair.value()))
                    .collect::<Vec<_>>(),
                vec![("empty", ""), ("environment", "production")]
            );
            if source.map {
                let absent = prepare_page(
                    &catalog,
                    &key.account,
                    10,
                    &lease,
                    tag_plan,
                    decode_cursor(lease.token())?,
                    decode(&compiled.fields, &json!({}), source.map)?,
                )?;
                assert_eq!(pair(&absent.tags)?.coverage(), TagCoverage::Unobserved);
                let explicit_empty = prepare_page(
                    &catalog,
                    &key.account,
                    10,
                    &lease,
                    tag_plan,
                    decode_cursor(lease.token())?,
                    decode(&compiled.fields, &json!({"tags":{}}), source.map)?,
                )?;
                assert_eq!(
                    pair(&explicit_empty.tags)?.coverage(),
                    TagCoverage::Complete
                );
                assert!(pair(&explicit_empty.tags)?.tags().is_empty());
                assert!(
                    decode(
                        &compiled.fields,
                        &json!({"tags":{"known":null}}),
                        source.map
                    )
                    .is_err()
                );
            }
            commit(&store, lease, parts, 3).await?;
            assert_eq!(
                tags(&store, &key).await?,
                vec![
                    ("empty".into(), "".into()),
                    ("environment".into(), "production".into())
                ]
            );
            for (suffix, current_body, expected, committed_at) in [
                (
                    "absent",
                    json!({}),
                    vec![
                        ("empty".to_owned(), "".to_owned()),
                        ("environment".to_owned(), "production".to_owned()),
                    ],
                    5,
                ),
                (
                    "empty",
                    if source.map {
                        json!({"tags":{}})
                    } else {
                        json!({"Tags":[]})
                    },
                    Vec::new(),
                    7,
                ),
            ] {
                let attempt = SweepId::new(format!("{}-{index}-{suffix}", source.service))?;
                let attempt_context = ChildContext {
                    parent_plan,
                    plan: tag_plan,
                    request: &request,
                    sweep: &attempt,
                    discovery: &bytes::Bytes::new(),
                    discovery_digest: inventory_core::record::ContentHash::from_bytes([0; 32]),
                    branch: None,
                };
                let mut attempt_budget = crate::execution::page::child::PageContextBudget::new(
                    &DiscoveryContext::empty(),
                    0,
                )?;
                let mut attempt_child = child_work(
                    &attempt_context,
                    &row,
                    &Observation::new(key.clone(), row.clone(), &Exclusions::none(), None)?,
                    &mut attempt_budget,
                )?
                .ok_or("reviewed source was not rescheduled")?;
                attempt_child.mark_scope_member(key.id.clone());
                let mut attempt_root = ScopeKey::new(
                    key.account.clone(),
                    key.region.clone(),
                    ServiceId::parse(source.service)?,
                    OperationId::parse(operation)?,
                    None,
                )?;
                if let Some(present_branch) = branch {
                    attempt_root =
                        attempt_root.with_branch(present_branch.discriminator.clone())?;
                }
                store
                    .seed_planned(&[WorkSpec::new(
                        attempt.clone(),
                        attempt_root,
                        None,
                        request.as_bytes().to_vec(),
                    )?])
                    .await?;
                let listing = claim(&store, &attempt, committed_at - 2).await?;
                store
                    .commit_page(PageCommit {
                        lease: listing,
                        observations: vec![
                            Observation::new(key.clone(), row.clone(), &Exclusions::none(), None)?,
                            Observation::new(
                                sentinel.clone(),
                                sentinel_row.clone(),
                                &Exclusions::none(),
                                None,
                            )?,
                        ],
                        edges: vec![],
                        unresolved: vec![],
                        tags: vec![],
                        next_token: None,
                        continuation_digest: None,
                        children: vec![attempt_child],
                        done: true,
                        observed_at_ms: committed_at - 2,
                    })
                    .await?;
                store.close().await;
                store = crate::test_store::open(&database).await?;
                let resolved_lease = claim(&store, &attempt, committed_at - 1).await?;
                let next_parts = prepare_page(
                    &catalog,
                    &key.account,
                    10,
                    &resolved_lease,
                    tag_plan,
                    decode_cursor(resolved_lease.token())?,
                    decode(&compiled.fields, &current_body, source.map)?,
                )?;
                commit(&store, resolved_lease, next_parts, committed_at).await?;
                store.close().await;
                store = crate::test_store::open(&database).await?;
                assert_eq!(tags(&store, &key).await?, expected);
                assert_eq!(
                    tags(&store, &sentinel).await?,
                    vec![("sentinel".into(), "untouched".into())]
                );
            }
        }
        store.close().await;
        database.finish().await?;
    }
    Ok(())
}
