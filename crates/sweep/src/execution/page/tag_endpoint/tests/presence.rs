#![allow(
    warnings,
    clippy::all,
    clippy::panic_in_result_fn,
    clippy::indexing_slicing,
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::arithmetic_side_effects,
    clippy::as_conversions,
    clippy::string_slice,
    clippy::panic,
    clippy::let_underscore_must_use,
    reason = "integration tests are checked for behavior, not production lint policy"
)]

use super::*;
use crate::test_store::PlannedSeed;
use inventory_core::record::Key;
use serde_json::json;

async fn sdk_decode(
    catalog: &RuntimeCatalog<'_>,
    plan: &CallablePlan<'_>,
    body: &str,
) -> TestResult<Record> {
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
    let context = replay.context("us-east-1").await?;
    Ok(crate::sdk_test_support::invoke(
        catalog,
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
    let sdk = sdk_decode(&catalog, plan, absent).await?;
    assert!(matches!(sdk.root().get_field(tags)?, None));
    assert!(matches!(sdk.root().get_field(truncated)?, None));
    let present = sdk_decode(
        &catalog,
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
        &catalog,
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

    let (resolved_database, resolved_store, resolved_owner, resolved_sweep) =
        seeded(&compiled, "explicit-false-completion").await?;
    let resolved_lease = claim(&resolved_store, &resolved_sweep, 2).await?;
    let record = sdk_decode(
        &catalog,
        plan,
        "<ListRoleTagsResponse><ListRoleTagsResult><Tags/><Marker>resume</Marker><IsTruncated>false</IsTruncated></ListRoleTagsResult></ListRoleTagsResponse>",
    )
    .await?;
    let next_response = call::DecodedResponse {
        http_version: None,
        record,
        headers: http::HeaderMap::new(),
    };
    let parts = consume(&catalog, &resolved_lease, next_response, 10)?;
    assert!(
        parts.next.is_none(),
        "present false IsTruncated must complete even when Marker exists"
    );
    resolved_store
        .finish_scope(resolved_lease, ScopeOutcome::Failed, 3, None)
        .await?;
    assert_eq!(
        tags(&resolved_store, &resolved_owner).await?,
        vec![("known".into(), "old".into())]
    );
    resolved_store.close().await;
    resolved_database.finish().await?;
    Ok(())
}

#[tokio::test]
#[ignore = "requires INVENTORY_POSTGRES_URL"]
async fn failed_tag_refresh_preserves_last_complete_snapshot_until_recovery() -> TestResult {
    use inventory_engine::inventory::WorkSpec;
    use sqlx::{Connection, PgConnection};

    let compiled = iam()?;
    let catalog = RuntimeCatalog::from_bytes(&compiled.bytes)?;
    let plan = catalog
        .lookup("iam", "ListRoleTags")
        .ok_or("tag endpoint missing")?;
    let (database, store, owner, sweep) = seeded(&compiled, "tag-refresh-failed").await?;
    let lease = claim(&store, &sweep, 2).await?;
    let recovery = SweepId::new("tag-refresh-recovery".to_owned())?;
    let older = SweepId::new("tag-refresh-late-failure".to_owned())?;
    store
        .finish_scope(
            lease,
            ScopeOutcome::Inaccessible,
            3,
            Some("tag read denied"),
        )
        .await?;

    let mut connection = PgConnection::connect(database.url()).await?;
    let observation = "SELECT coverage,observed_at,last_complete_at FROM inventory.tag_observations WHERE (account,region,kind,id)=($1,$2,$3,$4)";
    let read = || {
        sqlx::query_as::<_, (String, i64, Option<i64>)>(observation)
            .bind(owner.account.as_str())
            .bind(owner.region.as_str())
            .bind(owner.kind.as_str())
            .bind(owner.id.as_str())
    };
    assert_eq!(
        read().fetch_one(&mut connection).await?,
        ("failed".to_owned(), 3, Some(1))
    );
    assert_eq!(
        tags(&store, &owner).await?,
        vec![("known".into(), "old".into())]
    );

    seed_sweep(&store, &compiled, &catalog, &recovery).await?;
    let resolved_lease = claim(&store, &recovery, 4).await?;
    let response = xml(&catalog, plan, Some(&[]), None).await?;
    let parts = consume(&catalog, &resolved_lease, response, 10)?;
    commit(&store, resolved_lease, parts, 5).await?;
    assert_eq!(
        read().fetch_one(&mut connection).await?,
        ("complete".to_owned(), 5, Some(5))
    );
    assert!(tags(&store, &owner).await?.is_empty());

    seed_sweep(&store, &compiled, &catalog, &older).await?;
    let late_lease = claim(&store, &older, 3).await?;
    store
        .finish_scope(late_lease, ScopeOutcome::Failed, 4, None)
        .await?;
    assert_eq!(
        read().fetch_one(&mut connection).await?,
        ("complete".to_owned(), 5, Some(5))
    );
    assert!(tags(&store, &owner).await?.is_empty());

    let enumeration = SweepId::new("tag-refresh-unrelated-failure".to_owned())?;
    let root = ScopeKey::new(
        owner.account.clone(),
        owner.region.clone(),
        ServiceId::parse("iam")?,
        OperationId::parse("ListRoles")?,
        None,
    )?;
    store
        .seed_planned(&[WorkSpec::new(
            enumeration.clone(),
            root,
            None,
            empty()?.into_bytes(),
        )?])
        .await?;
    let unrelated = claim(&store, &enumeration, 6).await?;
    store
        .finish_scope(unrelated, ScopeOutcome::Failed, 7, None)
        .await?;
    assert_eq!(
        read().fetch_one(&mut connection).await?,
        ("complete".to_owned(), 5, Some(5))
    );
    connection.close().await?;
    store.close().await;
    database.finish().await?;
    Ok(())
}
