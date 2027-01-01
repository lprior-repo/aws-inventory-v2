use super::*;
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
        let (database, store) = store(&catalog).await?;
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
            &catalog,
            "ListLinks",
            "123456789012",
            1,
            (home, &inner_link, &sink),
        )
        .await?;
        if attack.starts_with("aws-") {
            assert!(page.unresolved.is_empty(), "{attack}");
            let plan = catalog
                .lookup("oam", "ListLinks")
                .ok_or("OAM plan absent")?;
            let east = RegionId::parse("us-east-1")?;
            let account = AccountId::parse("123456789012")?;
            let request = Record::encode(&Value::Map(BTreeMap::new()))?;
            let rows = oam_fixture::invoke_rows(
                &catalog,
                plan,
                json!({}),
                json!({"Items":[{"Arn":LINK,"SinkArn":SINK}]}),
            )
            .await?;
            let observations = rows
                .iter()
                .map(|row| {
                    observation(
                        &catalog,
                        record::IdentityContext {
                            account: &account,
                            region: &east,
                        },
                        plan,
                        &Region::Regional(east.clone()),
                        row.clone(),
                        &request,
                        &DiscoveryContext::default(),
                    )
                })
                .collect::<Result<Vec<_>, _>>()?;
            let mut reviewed =
                references(&catalog, plan, &east, &rows, &observations, &request, None)?;
            let mut forged = reviewed.pop().ok_or("reviewed OAM reference absent")?;
            forged.from = page
                .observations
                .first()
                .ok_or("forged source observation absent")?
                .key()
                .clone();
            forged.target = ReferenceTarget::typed(
                forged.target.account().clone(),
                Region::Regional(RegionId::parse(home)?),
                forged.target.kind().clone(),
                forged.target.path().to_vec(),
                ResourceId::parse(&sink)?,
                forged.target.mode(),
            )?;
            page.unresolved.push(forged);
        }
        if attack.starts_with("wildcard-") {
            let suffix = if attack == "wildcard-many" {
                "*"
            } else {
                "targe?"
            };
            let forged = format!("arn:aws:oam:{home}:210987654321:sink/{suffix}");
            let plan = catalog
                .lookup("oam", "ListLinks")
                .ok_or("OAM plan absent")?;
            let rows = oam_fixture::invoke_rows(
                &catalog,
                plan,
                json!({}),
                json!({"Items":[{"Arn":inner_link,"SinkArn":forged}]}),
            )
            .await?;
            let account = AccountId::parse("123456789012")?;
            let parsed_home = RegionId::parse(home)?;
            let request = Record::encode(&Value::Map(BTreeMap::new()))?;
            page.observations = rows
                .iter()
                .map(|row| {
                    observation(
                        &catalog,
                        record::IdentityContext {
                            account: &account,
                            region: &parsed_home,
                        },
                        plan,
                        &Region::Regional(parsed_home.clone()),
                        row.clone(),
                        &request,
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
        }
        let pool = crate::test_store::reader(&database).await?;
        type LeaseState = (i64, i64, i64, Option<Vec<u8>>, Vec<u8>, Vec<u8>);
        let before: LeaseState = sqlx::query_as(
            "SELECT state,generation,lease_until,token,bindings,context FROM work_queue",
        )
        .fetch_one(&pool)
        .await?;
        assert!(
            matches!(
                store.commit_page(page).await,
                Err(inventory_engine::inventory::StoreError::Invalid(
                    "relationship evidence is not permitted by the checked catalog"
                ))
            ),
            "{attack}"
        );
        assert!(
            crate::test_store::projection_resources(&store, None, 100)
                .await?
                .is_empty(),
            "{attack}"
        );
        assert!(
            crate::test_store::projection_edges(&store, None, 100)
                .await?
                .edges
                .is_empty(),
            "{attack}"
        );
        let after: LeaseState = sqlx::query_as(
            "SELECT state,generation,lease_until,token,bindings,context FROM work_queue",
        )
        .fetch_one(&pool)
        .await?;
        assert_eq!(before, after, "{attack}");
        let persisted: (i64, i64, i64, i64, i64) = sqlx::query_as(
            "SELECT (SELECT count(*) FROM unresolved_refs),(SELECT count(*) FROM resource_facets),(SELECT count(*) FROM projection_outbox),(SELECT count(*) FROM reviewed_reference_evidence),(SELECT count(*) FROM reviewed_reference_grants)",
        )
        .fetch_one(&pool)
        .await?;
        assert_eq!(persisted, (0, 0, 0, 0, 0), "{attack}");
        pool.close().await;
        store.close().await;
        database.finish().await?;
    }
    Ok(())
}
