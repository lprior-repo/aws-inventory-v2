use super::*;
use fixtures::key;
use inventory_core::inventory::{Tag, TagCoverage, TagObservation};

fn observed(node: &GraphNode, key_name: &str, value: &str) -> TestResult<TagObservation> {
    Ok(TagObservation::new(
        key(node)?,
        TagCoverage::Complete,
        vec![Tag::new(key_name, value)?],
    )?)
}

#[test]
#[ignore = "requires INVENTORY_POSTGRES_URL"]
fn given_committed_scoped_tags_when_real_worker_filters_then_exact_empty_value_and_identity_are_preserved()
-> TestResult {
    supervised_async(|| async {
        let fixture = Fixture::new().await?;
        let tag_key = "owner' OR 1=1 --";
        let expected = fixture
            .commit_tagged(
                "east",
                (ACCOUNT, REGION),
                &[("shared", "east")],
                &[],
                vec![observed(&root(), tag_key, "")?],
                1,
            )
            .await?;
        let west = node(ACCOUNT, "us-west-2", KIND, "shared");
        fixture
            .commit_tagged(
                "west",
                (ACCOUNT, "us-west-2"),
                &[("shared", "west")],
                &[],
                vec![observed(&west, tag_key, "different")?],
                1,
            )
            .await?;
        let foreign = node("222222222222", REGION, KIND, "shared");
        fixture
            .commit_tagged(
                "foreign",
                ("222222222222", REGION),
                &[("shared", "foreign")],
                &[],
                vec![observed(&foreign, "other", "")?],
                1,
            )
            .await?;
        let worker = fixture.worker(None);
        let (counts, initial, total) = snapshot(&worker).await?;
        assert_eq!((counts.resources, initial.len(), total), (3, 3, 3));
        worker.refresh(Filter {
            tag: Some(inventory_read::model::TagFilter {
                key: tag_key.into(),
                value: Some(String::new()),
            }),
            ..Filter::default()
        })?;
        let (resolved_counts, rows, resolved_total) = snapshot(&worker).await?;
        assert_eq!(rows, expected);
        assert_eq!(resolved_total, 1);
        assert_eq!(resolved_counts.resources, 3);
        assert_eq!(
            rows.first().map(|row| row.tags.as_slice()),
            Some(
                [inventory_read::model::ResourceTag {
                    key: tag_key.into(),
                    value: String::new()
                }]
                .as_slice()
            )
        );
        worker.refresh(Filter {
            tag: Some(inventory_read::model::TagFilter {
                key: tag_key.into(),
                value: None,
            }),
            account: Some(ACCOUNT.into()),
            region: Some("us-west-2".into()),
            ..Filter::default()
        })?;
        let (_, resolved_rows, worker_resolved) = snapshot(&worker).await?;
        assert_eq!(worker_resolved, 1);
        assert_eq!(
            resolved_rows.first().map(|row| row.region.as_str()),
            Some("us-west-2")
        );
        assert_eq!(
            resolved_rows
                .first()
                .and_then(|row| row.tags.first())
                .map(|tag| tag.value.as_str()),
            Some("different")
        );
        drop(worker);
        fixture.finish().await
    })
}

#[test]
#[ignore = "requires INVENTORY_POSTGRES_URL and FalkorDB"]
fn given_live_native_tags_and_committed_sql_tags_when_expanding_then_affiliations_keep_root_scope_and_authority()
-> TestResult {
    supervised_async(|| async {
        if !falkor_available().await? {
            return Ok(());
        }
        let fixture = Fixture::new().await?;
        let a = root();
        let b = node(ACCOUNT, REGION, KIND, "b");
        let link = edge(&a, &b, "references", "model");
        fixture
            .commit_tagged(
                "before",
                (ACCOUNT, REGION),
                &[("shared", "root"), ("b", "neighbor")],
                &[],
                vec![observed(&a, "owner", "before")?],
                1,
            )
            .await?;
        let native = NativeGraph::new(std::slice::from_ref(&link)).await?;
        let worker = fixture.worker(Some(&native));
        let result: TestResult = async {
            snapshot(&worker).await?;
            let after = fixture
                .commit_tagged(
                    "after",
                    (ACCOUNT, REGION),
                    &[("shared", "root"), ("b", "neighbor")],
                    &[],
                    vec![observed(&a, "owner", "after")?],
                    2,
                )
                .await?;
            native
                .query(&inventory_graph::cypher::diagnostics::foreign_tag_fixture(
                    &digest(&a)?,
                    ACCOUNT,
                    REGION,
                )?)
                .await?;
            worker.expand(a.clone())?;
            let expanded = graph(&worker).await?;
            assert_edges(&expanded, std::slice::from_ref(&link))?;
            assert_eq!(expanded.tag_root, Some(digest(&a)?));
            assert_eq!(
                expanded.tag_affiliations,
                vec![cmdb_view::TagAffiliation {
                    tag: cmdb_view::ScopedTag {
                        account: ACCOUNT.into(),
                        region: REGION.into(),
                        key: "owner".into(),
                        value: "after".into()
                    },
                    provenance: "inventory.tags".into(),
                }]
            );
            assert!(!expanded.tags_truncated);
            assert_eq!(
                expanded.nodes.iter().find(|row| row.id == "shared"),
                after.iter().find(|row| row.id == "shared")
            );
            worker.expand(b)?;
            let untagged = graph(&worker).await?;
            assert!(untagged.tag_affiliations.is_empty());
            assert!(!untagged.tags_truncated);
            assert_eq!(
                untagged.tag_root,
                Some(digest(&node(ACCOUNT, REGION, KIND, "b"))?)
            );
            Ok(())
        }
        .await;
        drop(worker);
        let cleanup = native.delete().await;
        let finish = fixture.finish().await;
        result?;
        cleanup?;
        finish
    })
}

#[test]
#[ignore = "requires INVENTORY_POSTGRES_URL"]
fn given_complete_tags_when_later_observation_fails_then_real_worker_exposes_retained_values_and_coverage()
-> TestResult {
    supervised_async(|| async {
        let fixture = Fixture::new().await?;
        let expected_scope = inventory_core::inventory::page_charge::encode_scope_key(
            &inventory_core::inventory::ScopeKey::new(
                inventory_core::inventory::AccountId::parse(ACCOUNT)?,
                inventory_core::inventory::Region::parse(REGION)?,
                inventory_core::inventory::ServiceId::parse("example")?,
                inventory_core::inventory::OperationId::parse("ListThings")?,
                None,
            )?,
        )?;
        fixture
            .commit_tagged(
                "complete",
                (ACCOUNT, REGION),
                &[("shared", "root")],
                &[],
                vec![observed(&root(), "owner", "")?],
                1,
            )
            .await?;
        let worker = fixture.worker(None);
        let (_, before, _) = snapshot(&worker).await?;
        let complete = before.first().ok_or("initial resource missing")?;
        assert_eq!(complete.first_seen_ms, Some(1));
        assert_eq!(complete.last_changed_ms, Some(1));
        assert_eq!(
            complete.tag_observation,
            Some(inventory_read::model::StoredTagObservation {
                coverage: TagCoverage::Complete,
                observed_at_ms: 1,
                last_complete_at_ms: Some(1),
                sweep_id: "complete".into(),
                scope_key: Some(expected_scope.clone()),
            })
        );
        fixture
            .commit_tagged(
                "failed",
                (ACCOUNT, REGION),
                &[("shared", "root")],
                &[],
                vec![TagObservation::new(
                    key(&root())?,
                    TagCoverage::Failed,
                    vec![],
                )?],
                2,
            )
            .await?;
        worker.refresh(Filter::default())?;
        let (_, after, total) = snapshot(&worker).await?;
        let retained = after.first().ok_or("retained resource missing")?;
        assert_eq!(total, 1);
        assert_eq!(retained.tags, complete.tags);
        assert_eq!(retained.first_seen_ms, Some(1));
        assert_eq!(retained.last_changed_ms, Some(1));
        assert_eq!(
            retained.tag_observation,
            Some(inventory_read::model::StoredTagObservation {
                coverage: TagCoverage::Failed,
                observed_at_ms: 2,
                last_complete_at_ms: Some(1),
                sweep_id: "failed".into(),
                scope_key: Some(expected_scope),
            })
        );
        assert!(!retained.tags_truncated);
        drop(worker);
        fixture.finish().await
    })
}
