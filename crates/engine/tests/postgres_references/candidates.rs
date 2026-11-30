use super::*;

#[tokio::test]
#[ignore = "requires INVENTORY_POSTGRES_URL"]
async fn an_alternative_candidate_kind_resolves_when_its_target_arrives() -> TestResult {
    run_with(
        postgres_support::reference_registry_for_kinds(2)?,
        alternative_kind,
    )
    .await
}

async fn alternative_kind(store: &PgStore, pool: &PgPool, _: &DatabaseUrl) -> TestResult {
    let target_arn = arn(B);
    let mut source = page(
        store,
        "alternative-source",
        A,
        vec![observation(A, "source", "source")?],
        &[&target_arn],
        false,
    )
    .await?;
    let alternate = Kind::parse("AWS::Example::Kind1")?;
    let mut unresolved = reference(A, B, "references")?;
    unresolved.target = unresolved
        .target
        .with_candidate_kinds(vec![Kind::parse("AWS::Example::Kind0")?, alternate.clone()])?;
    source.unresolved.push(unresolved);
    store.commit_page(source).await?;
    assert!(endpoints(pool).await?.is_empty());

    let target = target_page(store, alternate, &target_arn).await?;
    assert_eq!(store.commit_page(target).await?.stats.edges_changed, 1);
    let actual: Vec<(String, String, String)> = sqlx::query_as(
        "SELECT to_account,to_kind,to_id FROM inventory.edges WHERE from_account=$1 AND from_id='source'",
    )
    .bind(A)
    .fetch_all(pool)
    .await?;
    assert_eq!(
        actual,
        [(
            B.to_owned(),
            "AWS::Example::Kind1".to_owned(),
            "target".to_owned()
        )]
    );
    let status: String = sqlx::query_scalar("SELECT resolution FROM inventory.unresolved_refs")
        .fetch_one(pool)
        .await?;
    assert_eq!(status, "resolved");
    Ok(())
}

async fn target_page(store: &PgStore, kind: Kind, value: &str) -> TestResult<PageCommit> {
    let sweep = SweepId::new("alternative-target".to_owned())?;
    let scope = ScopeKey::new(
        AccountId::parse(B)?,
        Region::parse("us-east-1")?,
        ServiceId::parse("example")?,
        OperationId::parse("ListThings1")?,
        None,
    )?;
    store.create_sweep_manifest(&sweep, B).await?;
    store
        .seed_works(&[WorkSpec::new(sweep.clone(), scope, None, Vec::new())?])
        .await?;
    let lease = store
        .claim(&sweep, 100, 10_000)
        .await?
        .ok_or("missing alternative lease")?;
    let mut target = key(B, "target")?;
    target.kind = kind;
    let record = Record::encode(&Value::Map(BTreeMap::from([(
        Key::Field(FieldId::new(4)?),
        Value::Text(value.to_owned()),
    )])))?;
    Ok(PageCommit {
        lease,
        observations: vec![Observation::new(target, record, &Exclusions::none(), None)?],
        edges: Vec::new(),
        unresolved: Vec::new(),
        tags: Vec::new(),
        children: Vec::new(),
        next_token: Some(vec![1]),
        continuation_digest: Some(Sha256::digest([1]).into()),
        done: false,
        observed_at_ms: 101,
    })
}
