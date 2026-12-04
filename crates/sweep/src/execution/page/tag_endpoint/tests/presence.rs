use super::*;
use inventory_core::record::Key;
use serde_json::json;

async fn sdk_decode(plan: &CallablePlan<'_>, body: &str) -> TestResult<Record> {
    let fields = crate::sdk_test_support::production_fields()?;
    let role_name = fields.id("RoleName").ok_or("RoleName field missing")?;
    let input = Record::encode(&Value::Map(std::collections::BTreeMap::from([(
        Key::Field(role_name),
        Value::Text("owner".to_owned()),
    )])))?;
    let mut headers = http::HeaderMap::new();
    headers.insert(
        http::header::CONTENT_TYPE,
        http::HeaderValue::from_static("text/xml"),
    );
    let replay =
        crate::sdk_test_support::SdkReplay::new([crate::sdk_test_support::ReplayResponse::new(
            http::StatusCode::OK,
            headers,
            bytes::Bytes::copy_from_slice(body.as_bytes()),
        )])
        .await?;
    let context = replay
        .context("us-east-1", plan.service_name(), plan.operation_name())
        .await?;
    Ok(crate::sdk_test_support::invoke(
        &context,
        plan.service_name(),
        plan.operation_name(),
        crate::sdk_test_support::value_from_record(&input)?,
    )
    .await?
    .record)
}

#[tokio::test]
async fn given_required_tag_collection_when_sdk_decodes_absent_tags_then_wire_absence_is_preserved()
-> TestResult {
    let compiled = iam()?;
    let catalog = RuntimeCatalog::from_bytes(&compiled.bytes)?;
    let plan = catalog
        .lookup("iam", "ListRoleTags")
        .ok_or("tag endpoint missing")?;
    let tags = compiled.fields.id("Tags").ok_or("Tags field missing")?;
    let truncated = compiled
        .fields
        .id("IsTruncated")
        .ok_or("IsTruncated field missing")?;
    let absent = "<ListRoleTagsResponse><ListRoleTagsResult/></ListRoleTagsResponse>";
    let sdk = sdk_decode(plan, absent).await?;
    assert!(matches!(sdk.root().get_field(tags)?, None));
    assert!(matches!(sdk.root().get_field(truncated)?, None));
    let present = sdk_decode(
        plan,
        "<ListRoleTagsResponse><ListRoleTagsResult><Tags/><IsTruncated>false</IsTruncated></ListRoleTagsResult></ListRoleTagsResponse>",
    )
    .await?;
    let Some(ValueRef::List(explicit_empty)) = present.root().get_field(tags)? else {
        return Err("explicit empty Tags was lost".into());
    };
    assert_eq!(explicit_empty.count()?, 0);
    assert!(matches!(
        present.root().get_field(truncated)?,
        Some(ValueRef::Bool(false))
    ));
    Ok(())
}

#[tokio::test]
#[ignore = "requires INVENTORY_POSTGRES_URL"]
async fn given_invalid_tag_pairs_or_missing_completion_when_decoded_then_known_snapshot_survives()
-> TestResult {
    let compiled = iam()?;
    let catalog = RuntimeCatalog::from_bytes(&compiled.bytes)?;
    let skip = [
        (
            "value",
            json!({"Tags":[{"Key":"Owner"}],"IsTruncated":false}),
        ),
        (
            "key",
            json!({"Tags":[{"Value":"value"}],"IsTruncated":false}),
        ),
    ];
    for (name, body) in skip {
        let (database, store, owner, sweep) = seeded(&compiled, &format!("missing-{name}")).await?;
        let lease = claim(&store, &sweep, 2).await?;
        let record = crate::sdk_test_support::record_from_json(&compiled.fields, &body)?;
        let response = call::DecodedResponse {
            http_version: None,
            record,
            headers: http::HeaderMap::new(),
        };
        let result = consume(&catalog, &lease, response, 10);
        assert!(
            matches!(result, Ok(PageParts { .. })),
            "malformed tag pair should be skipped, not fail: {name}"
        );
        store
            .finish_scope(lease, ScopeOutcome::Failed, 3, None)
            .await?;
        assert_eq!(
            tags(&store, &owner).await?,
            vec![("known".into(), "old".into())],
            "snapshot unchanged after skipped malformed pair: {name}"
        );
        store.close().await;
        database.finish().await?;
    }
    let plan = catalog
        .lookup("iam", "ListRoleTags")
        .ok_or("tag endpoint missing")?;
    let (database, store, owner, sweep) = seeded(&compiled, "missing-completion").await?;
    let lease = claim(&store, &sweep, 2).await?;
    let missing_completion = sdk_decode(
        plan,
        "<ListRoleTagsResponse><ListRoleTagsResult><Tags/><Marker>resume</Marker></ListRoleTagsResult></ListRoleTagsResponse>",
    )
    .await?;
    let response = call::DecodedResponse {
        http_version: None,
        record: missing_completion,
        headers: http::HeaderMap::new(),
    };
    let result = consume(&catalog, &lease, response, 10);
    assert!(
        matches!(result, Err(error) if error.to_string().contains(
            "tag response omitted explicit pagination completion evidence"
        )),
        "omitted completion must be rejected even when a Marker is present"
    );
    store
        .finish_scope(lease, ScopeOutcome::Failed, 3, None)
        .await?;
    assert_eq!(
        tags(&store, &owner).await?,
        vec![("known".into(), "old".into())]
    );
    store.close().await;
    database.finish().await?;

    let (database, store, owner, sweep) = seeded(&compiled, "explicit-false-completion").await?;
    let lease = claim(&store, &sweep, 2).await?;
    let record = sdk_decode(
        plan,
        "<ListRoleTagsResponse><ListRoleTagsResult><Tags/><Marker>resume</Marker><IsTruncated>false</IsTruncated></ListRoleTagsResult></ListRoleTagsResponse>",
    )
    .await?;
    let response = call::DecodedResponse {
        http_version: None,
        record,
        headers: http::HeaderMap::new(),
    };
    let parts = consume(&catalog, &lease, response, 10)?;
    assert!(
        parts.next.is_none(),
        "present false IsTruncated must complete even when Marker exists"
    );
    store
        .finish_scope(lease, ScopeOutcome::Failed, 3, None)
        .await?;
    assert_eq!(
        tags(&store, &owner).await?,
        vec![("known".into(), "old".into())]
    );
    store.close().await;
    database.finish().await?;
    Ok(())
}
