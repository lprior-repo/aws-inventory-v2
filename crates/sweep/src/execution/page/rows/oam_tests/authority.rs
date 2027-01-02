use super::*;
use inventory_core::inventory::ReferenceTargetInput;
use inventory_engine::inventory::PageAdmissionError;
use inventory_engine::inventory::PermissionError;
use inventory_engine::inventory::PgStore;
use inventory_harness::postgres::TestDatabase;

struct OamAttack<'a, 'catalog> {
    name: &'a str,
    catalog: &'a RuntimeCatalog<'catalog>,
    home: &'a str,
    inner_link: &'a str,
    sink: &'a str,
}

async fn forge_partition_target(attack: &OamAttack<'_, '_>, page: &mut PageCommit) -> TestResult {
    assert!(page.unresolved.is_empty(), "{}", attack.name);
    let plan = attack
        .catalog
        .lookup("oam", "ListLinks")
        .ok_or("OAM plan absent")?;
    let east = RegionId::parse("us-east-1")?;
    let account = AccountId::parse("123456789012")?;
    let request = Record::encode(&Value::Map(BTreeMap::new()))?;
    let rows = oam_fixture::invoke_rows(
        attack.catalog,
        plan,
        json!({}),
        json!({"Items":[{"Arn":LINK,"SinkArn":SINK}]}),
    )
    .await?;
    let observations = rows
        .iter()
        .map(|row| {
            observation(
                IdentityScope {
                    catalog: attack.catalog,
                    identity_context: record::IdentityContext {
                        account: &account,
                        region: &east,
                    },
                    plan,
                    region: &Region::Regional(east.clone()),
                    request: &request,
                },
                row.clone(),
                &DiscoveryContext::default(),
            )
        })
        .collect::<Result<Vec<_>, _>>()?;
    let mut reviewed = references(
        &ReferenceScope {
            catalog: attack.catalog,
            plan,
            home: &east,
            request: &request,
            parent: None,
        },
        &rows,
        &observations,
    )?;
    let mut forged = reviewed.pop().ok_or("reviewed OAM reference absent")?;
    forged.from = page
        .observations
        .first()
        .ok_or("forged source observation absent")?
        .key()
        .clone();
    forged.target = ReferenceTarget::typed(ReferenceTargetInput {
        account: forged.target.account().clone(),
        region: Region::Regional(RegionId::parse(attack.home)?),
        kind: forged.target.kind().clone(),
        path: forged.target.path().to_vec(),
        value: ResourceId::parse(attack.sink)?,
        mode: forged.target.mode(),
    })?;
    page.unresolved.push(forged);
    Ok(())
}

async fn forge_wildcard_target(attack: &OamAttack<'_, '_>, page: &mut PageCommit) -> TestResult {
    let suffix = if attack.name == "wildcard-many" {
        "*"
    } else {
        "targe?"
    };
    let forged = format!("arn:aws:oam:{}:210987654321:sink/{suffix}", attack.home);
    let plan = attack
        .catalog
        .lookup("oam", "ListLinks")
        .ok_or("OAM plan absent")?;
    let rows = oam_fixture::invoke_rows(
        attack.catalog,
        plan,
        json!({}),
        json!({"Items":[{"Arn":attack.inner_link,"SinkArn":forged}]}),
    )
    .await?;
    let account = AccountId::parse("123456789012")?;
    let parsed_home = RegionId::parse(attack.home)?;
    let request = Record::encode(&Value::Map(BTreeMap::new()))?;
    page.observations = rows
        .iter()
        .map(|row| {
            observation(
                IdentityScope {
                    catalog: attack.catalog,
                    identity_context: record::IdentityContext {
                        account: &account,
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
    let reference = page.unresolved.first_mut().ok_or("OAM reference absent")?;
    reference.target = ReferenceTarget::new(
        reference.target.account().clone(),
        reference.target.region().clone(),
        reference.target.kind().clone(),
        reference.target.path().to_vec(),
        ResourceId::parse(&forged)?,
    )?;
    Ok(())
}

type OamLeaseState = (i64, i64, i64, Option<Vec<u8>>, Vec<u8>, Vec<u8>);

async fn oam_lease_state(pool: &sqlx::PgPool) -> TestResult<OamLeaseState> {
    Ok(
        sqlx::query_as(
            "SELECT state,generation,lease_until,token,bindings,context FROM work_queue",
        )
        .fetch_one(pool)
        .await?,
    )
}

async fn assert_forged_oam_rejected(
    database: &TestDatabase,
    store: &PgStore,
    page: PageCommit,
    attack: &str,
) -> TestResult {
    let pool = crate::test_store::reader(database).await?;
    let before = oam_lease_state(&pool).await?;
    assert!(
        matches!(
            store.commit_page(page).await,
            Err(inventory_engine::inventory::StoreError::PageAdmission(
                PageAdmissionError::Permissions(PermissionError::Invalid(
                    "relationship evidence is not permitted by the checked catalog"
                ))
            ))
        ),
        "{attack}"
    );
    assert!(
        crate::test_store::projection_resources(store, None, 100)
            .await?
            .is_empty(),
        "{attack}"
    );
    assert!(
        crate::test_store::projection_edges(store, None, 100)
            .await?
            .edges
            .is_empty(),
        "{attack}"
    );
    let after = oam_lease_state(&pool).await?;
    assert_eq!(before, after, "{attack}");
    let persisted: (i64, i64, i64, i64, i64) = sqlx::query_as(
        "SELECT (SELECT count(*) FROM unresolved_refs),(SELECT count(*) FROM resource_facets),(SELECT count(*) FROM projection_outbox),(SELECT count(*) FROM reviewed_reference_evidence),(SELECT count(*) FROM reviewed_reference_grants)",
    )
    .fetch_one(&pool)
    .await?;
    assert_eq!(persisted, (0, 0, 0, 0, 0), "{attack}");
    pool.close().await;
    Ok(())
}

async fn reject_forged_oam(catalog: &RuntimeCatalog<'_>, attack: &str) -> TestResult {
    let (database, store) = store(catalog).await?;
    let home = match attack {
        "aws-us-gov" => "us-gov-west-1",
        "aws-cn" => "cn-north-1",
        _ => "us-east-1",
    };
    let link = LINK.replace("us-east-1", home);
    let inner_link = if attack.starts_with("aws-") {
        link.replacen("arn:aws:", &format!("arn:{attack}:"), 1)
    } else {
        link
    };
    let sink = SINK.replace("us-east-1", home);
    let mut page = oam_page_in_scope(
        &store,
        &OamPageFixture {
            catalog,
            operation: "ListLinks",
            account: "123456789012",
            at: 1,
            home,
            link: &inner_link,
            sink: &sink,
        },
    )
    .await?;
    let forged_attack = OamAttack {
        name: attack,
        catalog,
        home,
        inner_link: &inner_link,
        sink: &sink,
    };
    if attack.starts_with("aws-") {
        forge_partition_target(&forged_attack, &mut page).await?;
    }
    if attack.starts_with("wildcard-") {
        forge_wildcard_target(&forged_attack, &mut page).await?;
    }
    assert_forged_oam_rejected(&database, &store, page, attack).await?;
    store.close().await;
    database.finish().await?;
    Ok(())
}

#[tokio::test]
#[ignore = "requires INVENTORY_POSTGRES_URL"]
async fn given_reviewed_oam_owner_when_source_partition_or_concrete_target_grammar_is_forged_then_public_store_rejects_atomically()
-> TestResult {
    let bytes = oam_fixture::compiled(
        "oam",
        "2022-06-10",
        &["ListLinks", "ListSinks"],
        "AWS::Oam::Link",
    )?;
    let catalog = RuntimeCatalog::from_bytes(&bytes)?;
    for attack in ["aws-us-gov", "aws-cn", "wildcard-many", "wildcard-one"] {
        reject_forged_oam(&catalog, attack).await?;
    }
    Ok(())
}
