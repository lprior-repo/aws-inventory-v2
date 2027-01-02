use super::*;

fn projected_work(
    sweep: &SweepId,
    ordinal: u32,
    branch: Option<&str>,
    volatile: &str,
) -> TestResult<WorkSpec> {
    let mut request =
        BTreeMap::from([(Key::Field(FieldId::new(5)?), Value::Text(PORTAL.to_owned()))]);
    if let Some(present_branch) = branch {
        request.insert(
            Key::Field(FieldId::new(11)?),
            Value::Text(present_branch.to_owned()),
        );
    }
    let bound = Record::encode(&Value::Map(request))?;
    let projected = |namespace: &str| -> TestResult<Record> {
        Ok(Record::encode(&Value::Map(BTreeMap::from([(
            Key::Field(FieldId::new(3)?),
            Value::Text(format!("{namespace}-{volatile}")),
        )])))?)
    };
    let path = vec![vec![FieldId::new(3)?].into_boxed_slice()].into_boxed_slice();
    let projection = ContextProjectionPlan {
        selected: path.clone(),
        response: path.clone(),
        request: path,
    };
    let context = DiscoveryContext::empty().push(DiscoveryFrame::project(
        &inventory_core::inventory::DiscoveryFrameIdentity {
            service: ServiceId::parse("workspaces-web")?,
            operation: OperationId::parse("ListPortals")?,
            ordinal,
            branch: None,
        },
        &projection,
        &projected("selected")?,
        &projected("response")?,
        &projected("request")?,
    )?)?;
    let scope = ScopeKey::new(
        AccountId::parse("123456789012")?,
        Region::parse("us-east-1")?,
        ServiceId::parse("workspaces-web")?,
        OperationId::parse("GetPortal")?,
        None,
    )?;
    let inner_scope = if let Some(present_branch) = branch {
        scope.with_branch(present_branch.to_owned())?
    } else {
        scope
    };
    Ok(WorkSpec::new(
        sweep.clone(),
        inner_scope.with_context(context.discriminator()?),
        None,
        bound.into_bytes(),
    )?
    .with_context(context.encode()?)?)
}

async fn projected_page(
    store: &PgStore,
    work: WorkSpec,
    observations: Vec<Observation>,
    at: i64,
) -> TestResult<Vec<u8>> {
    projected_page_with_writer(store, None, work, observations, at).await
}

async fn legacy_projected_page(
    store: &PgStore,
    pool: &PgPool,
    work: WorkSpec,
    observations: Vec<Observation>,
    at: i64,
) -> TestResult<Vec<u8>> {
    projected_page_with_writer(store, Some(pool), work, observations, at).await
}

async fn projected_page_with_writer(
    store: &PgStore,
    legacy_pool: Option<&PgPool>,
    work: WorkSpec,
    observations: Vec<Observation>,
    at: i64,
) -> TestResult<Vec<u8>> {
    let sweep = work.sweep().clone();
    let work_key = inventory_engine::inventory::encode_scope_key(work.scope())?;
    crate::test_store::seed_under_root(store, vec![work]).await?;
    if let Some(pool) = legacy_pool {
        let updated = sqlx::query(
            "UPDATE work_queue SET authority_key=NULL WHERE sweep_id=$1 AND scope_key=$2",
        )
        .bind(sweep.as_str())
        .bind(work_key)
        .execute(pool)
        .await?
        .rows_affected();
        assert_eq!(updated, 1, "legacy writer work absent");
    }
    let lease = store
        .claim(&sweep, at, 100)
        .await?
        .ok_or("projected work absent")?;
    let bindings = lease.bindings().to_vec();
    page(store, lease, observations, Vec::new(), at.saturating_add(1)).await?;
    Ok(bindings)
}

struct MixedWriterPhaseFixture<'a> {
    catalog: &'a RuntimeCatalog<'a>,
    sweep: &'a str,
    work_key: &'a [u8],
    legacy: bool,
    positive: bool,
    at: i64,
}

async fn mixed_writer_phase(store: &PgStore, pool: &PgPool, fixture: &MixedWriterPhaseFixture<'_>) -> TestResult {
    let catalog = fixture.catalog;
    let sweep = fixture.sweep;
    let work_key = fixture.work_key;
    let legacy = fixture.legacy;
    let positive = fixture.positive;
    let at = fixture.at;
    let work = projected_work(&SweepId::new(sweep.to_owned())?, 33, None, "shared")?;
    let actual_key = inventory_engine::inventory::encode_scope_key(work.scope())?;
    assert_eq!(actual_key.as_slice(), work_key);
    let observations = if positive {
        vec![portal_observation(catalog, "GetPortal", PORTAL, "stable")?]
    } else {
        Vec::new()
    };
    if legacy {
        legacy_projected_page(store, pool, work, observations, at).await?;
    } else {
        projected_page(store, work, observations, at).await?;
    }
    Ok(())
}

async fn projected_member_page(
    store: &PgStore,
    catalog: &RuntimeCatalog<'_>,
    work: WorkSpec,
    at: i64,
) -> TestResult<Vec<u8>> {
    let observations = vec![portal_observation(catalog, "GetPortal", PORTAL, "stable")?];
    projected_member_page_with(store, work, at, "member-one", observations).await
}

async fn projected_member_page_with(
    store: &PgStore,
    work: WorkSpec,
    at: i64,
    member_id: &str,
    observations: Vec<Observation>,
) -> TestResult<Vec<u8>> {
    let sweep = work.sweep().clone();
    crate::test_store::seed_under_root(store, vec![work]).await?;
    let owner = store
        .claim(&sweep, at, 100)
        .await?
        .ok_or("member owner work absent")?;
    let bindings = owner.bindings().to_vec();
    let member_scope = ScopeKey::new(
        AccountId::parse("123456789012")?,
        Region::parse("us-east-1")?,
        ServiceId::parse("workspaces-web")?,
        OperationId::parse("GetPortalServiceProviderMetadata")?,
        Some(key()?),
    )?;
    let member_bindings = Record::encode(&Value::Map(BTreeMap::from([(
        Key::Field(FieldId::new(5)?),
        Value::Text(PORTAL.to_owned()),
    )])))?;
    let mut member = WorkSpec::new(
        sweep.clone(),
        member_scope,
        None,
        member_bindings.into_bytes(),
    )?;
    member.mark_scope_member(ResourceId::parse(member_id)?);
    page(
        store,
        owner,
        observations,
        vec![member],
        at.saturating_add(1),
    )
    .await?;
    let next_member = store
        .claim(&sweep, at.saturating_add(2), 100)
        .await?
        .ok_or("member child work absent")?;
    page(
        store,
        next_member,
        Vec::new(),
        Vec::new(),
        at.saturating_add(3),
    )
    .await?;
    Ok(bindings)
}

struct OwnerScopeIdentity {
    account: String,
    region: String,
    kind: String,
    id: String,
    scope_key: Vec<u8>,
}

async fn load_owner_scope_identity(pool: &PgPool) -> TestResult<OwnerScopeIdentity> {
    let key = key()?;
    let row = sqlx::query(
        "SELECT account,region,kind,id,scope_key FROM resource_scopes \
         WHERE account=$1 AND region=$2 AND kind=$3 AND id=$4",
    )
    .bind(key.account.as_str())
    .bind(key.region.as_str())
    .bind(key.kind.as_str())
    .bind(key.id.as_str())
    .fetch_one(pool)
    .await?;
    Ok(OwnerScopeIdentity {
        account: row.try_get("account")?,
        region: row.try_get("region")?,
        kind: row.try_get("kind")?,
        id: row.try_get("id")?,
        scope_key: row.try_get("scope_key")?,
    })
}

async fn owner_scope_exists(pool: &PgPool, identity: &OwnerScopeIdentity) -> TestResult<bool> {
    Ok(sqlx::query_scalar(
        "SELECT EXISTS(SELECT 1 FROM resource_scopes WHERE account=$1 AND region=$2 \
         AND kind=$3 AND id=$4 AND scope_key=$5)",
    )
    .bind(&identity.account)
    .bind(&identity.region)
    .bind(&identity.kind)
    .bind(&identity.id)
    .bind(&identity.scope_key)
    .fetch_one(pool)
    .await?)
}

struct MemberIdentity {
    account: String,
    region: String,
    scope_key: Vec<u8>,
    child_scope: Vec<u8>,
    member_id: String,
    work_scope_key: Vec<u8>,
    missing_complete: i64,
}

fn member_identity_from_row(row: &sqlx::postgres::PgRow) -> TestResult<MemberIdentity> {
    Ok(MemberIdentity {
        account: row.try_get("account")?,
        region: row.try_get("region")?,
        scope_key: row.try_get("scope_key")?,
        child_scope: row.try_get("child_scope")?,
        member_id: row.try_get("member_id")?,
        work_scope_key: row.try_get("work_scope_key")?,
        missing_complete: row.try_get("missing_complete")?,
    })
}

async fn load_member_identity(pool: &PgPool, member_id: &str) -> TestResult<MemberIdentity> {
    let row = sqlx::query(
        "SELECT account,region,scope_key,child_scope,member_id,work_scope_key,missing_complete \
         FROM inventory.scope_members WHERE member_id=$1",
    )
    .bind(member_id)
    .fetch_one(pool)
    .await?;
    member_identity_from_row(&row)
}

async fn member_identity_by_key(
    pool: &PgPool,
    identity: &MemberIdentity,
) -> TestResult<Option<MemberIdentity>> {
    let row = sqlx::query(
        "SELECT account,region,scope_key,child_scope,member_id,work_scope_key,missing_complete \
         FROM inventory.scope_members WHERE account=$1 AND region=$2 AND scope_key=$3 \
         AND child_scope=$4 AND member_id=$5",
    )
    .bind(&identity.account)
    .bind(&identity.region)
    .bind(&identity.scope_key)
    .bind(&identity.child_scope)
    .bind(&identity.member_id)
    .fetch_optional(pool)
    .await?;
    row.map(|item_row| member_identity_from_row(&item_row))
        .transpose()
}

async fn member_count(pool: &PgPool) -> TestResult<i64> {
    Ok(
        sqlx::query_scalar("SELECT count(*) FROM inventory.scope_members")
            .fetch_one(pool)
            .await?,
    )
}

async fn member_miss_and_work_scope(
    pool: &PgPool,
    member_id: &str,
) -> TestResult<(i64, Vec<u8>, Vec<u8>, i64)> {
    let row = sqlx::query(
        "SELECT missing_complete,work_scope_key,child_scope,count(*) OVER() AS members FROM inventory.scope_members WHERE member_id=$1",
    )
    .bind(member_id)
    .fetch_one(pool)
    .await?;
    Ok((
        row.try_get("missing_complete")?,
        row.try_get("work_scope_key")?,
        row.try_get("child_scope")?,
        row.try_get("members")?,
    ))
}

#[tokio::test]
#[ignore = "requires INVENTORY_POSTGRES_URL"]
async fn given_scope_member_on_contextual_owner_when_work_key_drifts_then_only_distinct_complete_misses_advance_member_once()
-> TestResult {
    let bytes = compiled()?;
    let catalog = RuntimeCatalog::from_bytes(&bytes)?;
    for reverse in [false, true] {
        let (database, store, pool) = store_with_reader(&catalog).await?;
        let owners = if reverse {
            [
                ("member-positive-two", 9, "new"),
                ("member-positive-one", 1, "old"),
            ]
        } else {
            [
                ("member-positive-one", 1, "old"),
                ("member-positive-two", 9, "new"),
            ]
        };
        let mut observed_work_scopes = Vec::new();
        for (sweep, ordinal, volatile) in owners {
            let work = projected_work(&SweepId::new(sweep.to_owned())?, ordinal, None, volatile)?;
            projected_member_page(&store, &catalog, work, i64::from(ordinal)).await?;
            let member = member_miss_and_work_scope(&pool, "member-one").await?;
            assert_eq!(member.0, 0);
            assert_eq!(member.3, 1);
            let scopes = owner_work_scopes(&pool).await?;
            assert_eq!(scopes.len(), 1);
            observed_work_scopes.push(
                scopes
                    .into_iter()
                    .next()
                    .ok_or("physical owner scope absent")?,
            );
        }
        let mut drift = observed_work_scopes.iter();
        let first_scope = drift.next().ok_or("first physical owner scope absent")?;
        let second_scope = drift.next().ok_or("second physical owner scope absent")?;
        assert_ne!(first_scope, second_scope);
        let latest_member = member_miss_and_work_scope(&pool, "member-one").await?;
        assert_eq!(owner_miss_counts(&pool).await?, vec![0]);
        assert_eq!(member_count(&pool).await?, 1);
        let miss_one = projected_work(
            &SweepId::new("member-miss-one".to_owned())?,
            18,
            None,
            "miss-one",
        )?;
        projected_member_page_with(&store, miss_one, 20, "member-two", Vec::new()).await?;
        let member_miss_one = member_miss_and_work_scope(&pool, "member-one").await?;
        assert_eq!(member_miss_one.0, 1);
        assert_eq!(member_miss_one.3, 1);
        let peer_miss_one = member_miss_and_work_scope(&pool, "member-two").await?;
        assert_eq!(peer_miss_one.0, 0);
        assert_eq!(peer_miss_one.3, 1);
        assert_eq!(member_count(&pool).await?, 2);
        assert_eq!(owner_miss_counts(&pool).await?, vec![1]);
        let retiring = load_member_identity(&pool, "member-one").await?;
        let surviving = load_member_identity(&pool, "member-two").await?;
        assert_eq!(&retiring.child_scope, &surviving.child_scope);
        assert_eq!(&retiring.work_scope_key, &latest_member.1);
        assert_eq!(retiring.missing_complete, 1);
        assert_eq!(surviving.missing_complete, 0);
        let owner = load_owner_scope_identity(&pool).await?;
        store.close().await;
        pool.close().await;
        let reopened = crate::test_store::open(&database).await?;
        let resolved_pool = crate::test_store::reader(&database).await?;
        let miss_two = projected_work(
            &SweepId::new("member-miss-two".to_owned())?,
            27,
            None,
            "miss-two",
        )?;
        projected_page(&reopened, miss_two, Vec::new(), 30).await?;
        assert!(
            member_identity_by_key(&resolved_pool, &retiring)
                .await?
                .is_none(),
            "retired member remains at its stored key"
        );
        let surviving_after = member_identity_by_key(&resolved_pool, &surviving)
            .await?
            .ok_or("same-child peer did not survive")?;
        assert_eq!(surviving_after.missing_complete, 1);
        assert_eq!(&surviving_after.work_scope_key, &surviving.work_scope_key);
        assert_eq!(&surviving_after.child_scope, &retiring.child_scope);
        assert_eq!(
            member_miss_and_work_scope(&resolved_pool, "member-two")
                .await?
                .0,
            1
        );
        assert_eq!(member_count(&resolved_pool).await?, 1);
        assert!(
            crate::test_store::projection_resource(&reopened, &key()?)
                .await?
                .is_none(),
            "physical owner survived its second complete miss"
        );
        assert!(
            !owner_scope_exists(&resolved_pool, &owner).await?,
            "physical owner scope survived at its stored key"
        );
        reopened.close().await;
        resolved_pool.close().await;
        database.finish().await?;
    }
    Ok(())
}

#[tokio::test]
#[ignore = "requires INVENTORY_POSTGRES_URL"]
async fn given_equal_bindings_with_different_unbound_selected_response_and_request_values_when_completed_then_they_share_one_authority_and_two_misses_retire_it()
-> TestResult {
    let bytes = compiled()?;
    let catalog = RuntimeCatalog::from_bytes(&bytes)?;
    let (database, store, pool) = store_with_reader(&catalog).await?;
    let first = projected_work(&SweepId::new("projection-one".to_owned())?, 1, None, "old")?;
    let first_scope = first.scope().clone();
    let bindings = projected_page(
        &store,
        first,
        vec![portal_observation(&catalog, "GetPortal", PORTAL, "stable")?],
        1,
    )
    .await?;
    let original_work_scope = owner_work_scopes(&pool)
        .await?
        .into_iter()
        .next()
        .ok_or("initial resource owner absent")?;
    let second = projected_work(&SweepId::new("projection-two".to_owned())?, 9, None, "new")?;
    assert_ne!(first_scope.context(), second.scope().context());
    assert_eq!(
        projected_page(
            &store,
            second,
            vec![portal_observation(&catalog, "GetPortal", PORTAL, "stable")?],
            3
        )
        .await?,
        bindings
    );
    assert_eq!(ownership(&pool).await?, (1, 0));
    let updated_work_scope = owner_work_scopes(&pool)
        .await?
        .into_iter()
        .next()
        .ok_or("updated resource owner absent")?;
    assert_ne!(original_work_scope, updated_work_scope);
    assert_eq!(owner_miss_counts(&pool).await?, vec![0]);
    let seen = first_seen(&pool).await?;
    let third = projected_work(
        &SweepId::new("projection-miss-one".to_owned())?,
        18,
        None,
        "third",
    )?;
    assert_eq!(
        projected_page(&store, third, Vec::new(), 5).await?,
        bindings
    );
    assert_eq!(ownership(&pool).await?, (1, 1));
    assert_eq!(owner_miss_counts(&pool).await?, vec![1]);
    assert_eq!(first_seen(&pool).await?, seen);
    store.close().await;
    pool.close().await;
    let reopened = crate::test_store::open(&database).await?;
    let resolved_pool = crate::test_store::reader(&database).await?;
    let fourth = projected_work(
        &SweepId::new("projection-miss-two".to_owned())?,
        27,
        None,
        "fourth",
    )?;
    assert_eq!(
        projected_page(&reopened, fourth, Vec::new(), 7).await?,
        bindings
    );
    assert_eq!(
        crate::test_store::projection_resource(&reopened, &key()?).await?,
        None
    );
    assert_eq!(
        crate::test_store::projection_resources(&reopened, None, 100).await?,
        Vec::new()
    );
    reopened.close().await;
    resolved_pool.close().await;
    database.finish().await?;
    Ok(())
}

#[tokio::test]
#[ignore = "requires INVENTORY_POSTGRES_URL"]
async fn given_one_contextual_work_key_with_mixed_writers_when_a_legacy_miss_recovers_then_retires()
-> TestResult {
    let bytes = compiled()?;
    let catalog = RuntimeCatalog::from_bytes(&bytes)?;
    let (database, mut store, mut pool) = store_with_reader(&catalog).await?;
    let initial = projected_work(&SweepId::new("key".to_owned())?, 33, None, "shared")?;
    let work_key = inventory_engine::inventory::encode_scope_key(initial.scope())?;
    let phases = [
        ("initial", false, true, 1, Some(0)),
        ("legacy-miss-one", true, false, 3, Some(1)),
        ("canonical-recovery", false, true, 5, Some(0)),
        ("legacy-miss-after-recovery", true, false, 7, Some(1)),
        ("legacy-retirement", true, false, 9, None),
    ];
    let mut retiring_owner = None;
    for (index, (sweep, legacy, positive, at, expected)) in phases.into_iter().enumerate() {
        mixed_writer_phase(
            &store, &pool, &MixedWriterPhaseFixture { catalog: &catalog, sweep, work_key: &work_key, legacy, positive, at },
        )
        .await?;
        match expected {
            Some(miss) => {
                assert!(
                    crate::test_store::projection_resource(&store, &key()?)
                        .await?
                        .is_some(),
                    "owner disappeared before retirement"
                );
                assert_eq!(owner_miss_counts(&pool).await?, vec![miss]);
            }
            None => {
                assert!(
                    crate::test_store::projection_resource(&store, &key()?)
                        .await?
                        .is_none(),
                    "legacy second miss did not retire the owner"
                );
                let owner = retiring_owner.as_ref().ok_or("retiring owner key absent")?;
                assert!(!owner_scope_exists(&pool, owner).await?);
            }
        }
        if index == 3 {
            retiring_owner = Some(load_owner_scope_identity(&pool).await?);
            store.close().await;
            pool.close().await;
            store = crate::test_store::open(&database).await?;
            pool = crate::test_store::reader(&database).await?;
        }
    }
    store.close().await;
    pool.close().await;
    database.finish().await?;
    Ok(())
}

fn branch_observation(
    catalog: &RuntimeCatalog<'_>,
    name: &str,
    metadata: Option<&str>,
) -> TestResult<Observation> {
    let plan = catalog
        .lookup("workspaces-web", "GetPortal")
        .ok_or("branch plan absent")?;
    let mut fields = BTreeMap::from([
        (Key::Field(FieldId::new(5)?), Value::Text(PORTAL.to_owned())),
        (Key::Field(FieldId::new(3)?), Value::Text(name.to_owned())),
    ]);
    if let Some(present_metadata) = metadata {
        fields.insert(
            Key::Field(FieldId::new(10)?),
            Value::Text(present_metadata.to_owned()),
        );
    }
    Ok(Observation::new(
        key()?,
        Record::encode(&Value::Map(fields))?,
        &Exclusions::none(),
        Some(name.into()),
    )?
    .with_facet_precedence(plan.facet_precedence()))
}

#[tokio::test]
#[ignore = "requires INVENTORY_POSTGRES_URL"]
async fn given_two_branches_owning_the_same_resource_when_one_retires_then_only_its_facet_disappears_in_either_completion_order()
-> TestResult {
    for reverse in [false, true] {
        let bytes = compiled_branched()?;
        let catalog = RuntimeCatalog::from_bytes(&bytes)?;
        let (database, store, pool) = store_with_reader(&catalog).await?;
        let mut owners = [
            ("alpha", "branch-A", Some("alpha-metadata")),
            ("omega", "branch-B", None),
        ];
        if reverse {
            owners.reverse();
        }
        for ((branch, name, metadata), at) in owners.into_iter().zip([1, 3]) {
            let work = projected_work(
                &SweepId::new(format!("branch-{at}"))?,
                1,
                Some(branch),
                "same",
            )?;
            projected_page(
                &store,
                work,
                vec![branch_observation(&catalog, name, metadata)?],
                at,
            )
            .await?;
        }
        assert_eq!(reopened_name(&store).await?, "branch-B");
        assert_eq!(
            field(&state(&pool, &catalog).await?.0, 10)?,
            Some(Value::Text("alpha-metadata".to_owned()))
        );
        assert_eq!(ownership(&pool).await?, (2, 0));
        assert_eq!(owner_miss_counts(&pool).await?, vec![0, 0]);
        let seen = first_seen(&pool).await?;
        projected_page(
            &store,
            projected_work(
                &SweepId::new("alpha-miss-one".to_owned())?,
                7,
                Some("alpha"),
                "changed",
            )?,
            Vec::new(),
            5,
        )
        .await?;
        assert_eq!(owner_miss_counts(&pool).await?, vec![1, 0]);
        assert_eq!(
            field(&state(&pool, &catalog).await?.0, 10)?,
            Some(Value::Text("alpha-metadata".to_owned()))
        );
        store.close().await;
        pool.close().await;
        let reopened = crate::test_store::open(&database).await?;
        let resolved_pool = crate::test_store::reader(&database).await?;
        projected_page(
            &reopened,
            projected_work(
                &SweepId::new("alpha-miss-two".to_owned())?,
                8,
                Some("alpha"),
                "again",
            )?,
            Vec::new(),
            7,
        )
        .await?;
        assert_eq!(reopened_name(&reopened).await?, "branch-B");
        assert_eq!(
            field(&state(&resolved_pool, &catalog).await?.0, 3)?,
            Some(Value::Text("branch-B".to_owned()))
        );
        assert_eq!(field(&state(&resolved_pool, &catalog).await?.0, 10)?, None);
        assert_eq!(first_seen(&resolved_pool).await?, seen);
        assert_eq!(
            sqlx::query_scalar::<_, i64>("SELECT count(*) FROM resource_facets WHERE id=$1")
                .bind(PORTAL)
                .fetch_one(&resolved_pool)
                .await?,
            1
        );
        assert_eq!(
            sqlx::query_scalar::<_, i64>(
                "SELECT count(*) FROM resource_scopes WHERE id=$1 AND missing_complete=0"
            )
            .bind(PORTAL)
            .fetch_one(&resolved_pool)
            .await?,
            1
        );
        assert_eq!(owner_miss_counts(&resolved_pool).await?, vec![2, 0]);
        reopened.close().await;
        resolved_pool.close().await;
        database.finish().await?;
    }
    Ok(())
}

async fn reopened_name(store: &PgStore) -> TestResult<String> {
    Ok(crate::test_store::projection_resource(store, &key()?)
        .await?
        .ok_or("branch resource absent")?
        .name
        .ok_or("branch name absent")?)
}
