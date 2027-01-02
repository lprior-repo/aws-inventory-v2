use super::{TestResult, pages};
use inventory_core::inventory::{ScopeOutcome, Tag, TagCoverage, TagObservation};
use inventory_core::record::Exclusions;
use inventory_engine::inventory::{PageCommit, PgStore, StoreError, SweepId, WorkLease};
use sqlx::PgPool;

#[tokio::test]
#[ignore = "requires INVENTORY_POSTGRES_URL"]
async fn given_late_queue_failure_when_page_commits_then_every_page_write_rolls_back() -> TestResult
{
    pages::run(rollback).await
}

async fn rollback(store: &PgStore, pool: &PgPool, _: &str) -> TestResult {
    let lease = pages::seed(store, "rollback").await?;
    sqlx::query(
        "ALTER TABLE inventory.work_queue ADD CONSTRAINT reject_page_token CHECK(token IS NULL)",
    )
    .execute(pool)
    .await?;
    let page = rollback_page(lease)?;
    let error = match store.commit_page(page).await {
        Err(error) => error,
        Ok(_) => return Err("constraint violation unexpectedly committed".into()),
    };
    assert!(error.to_string().contains("reject_page_token"));
    check_rollback(pool).await
}

fn rollback_page(lease: WorkLease) -> TestResult<PageCommit> {
    let observation = pages::observation("rollback", [], Exclusions::none())?;
    let mut page = pages::page(lease, vec![observation], 1, 2);
    page.tags.push(TagObservation::new(
        pages::key("rollback")?,
        TagCoverage::Complete,
        vec![Tag::new("a", "b")?],
    )?);
    page.children
        .push(pages::work("rollback", Some(pages::key("parent")?))?);
    Ok(page)
}

async fn check_rollback(pool: &PgPool) -> TestResult {
    let counts: (i64, i64, i64, i64, i64, i64, i64) = sqlx::query_as("SELECT (SELECT count(*) FROM inventory.resources),(SELECT count(*) FROM inventory.kind_0),(SELECT count(*) FROM inventory.resource_facets),(SELECT count(*) FROM inventory.tags),(SELECT count(*) FROM inventory.tag_observations),(SELECT count(*) FROM inventory.work_tokens),(SELECT count(*) FROM inventory.projection_outbox)")
        .fetch_one(pool)
        .await?;
    assert_eq!(counts, (0, 0, 0, 0, 0, 0, 0));
    let queue: Vec<(i64, i64)> =
        sqlx::query_as("SELECT state,generation FROM inventory.work_queue")
            .fetch_all(pool)
            .await?;
    assert_eq!(queue, vec![(1, 1)]);
    Ok(())
}

#[tokio::test]
#[ignore = "requires INVENTORY_POSTGRES_URL"]
async fn repeated_members_on_one_page_are_upserted_once_without_losing_distinct_members()
-> TestResult {
    pages::run(async |store, pool, _| {
        let lease = pages::seed(store, "members").await?;
        let mut page = pages::page(lease, Vec::new(), 1, 2);
        for id in ["a", "b", "a"] {
            let mut child = pages::work("members", Some(pages::key("parent")?))?;
            child.mark_scope_member(pages::key(id)?.id);
            page.children.push(child);
        }
        store.commit_page(page).await?;
        let members: Vec<(String, String, i64)> = sqlx::query_as(
            "SELECT member_id,observed_sweep,missing_complete FROM inventory.scope_members ORDER BY member_id",
        )
        .fetch_all(pool)
        .await?;
        assert_eq!(
            members,
            [("a".into(), "members".into(), 0), ("b".into(), "members".into(), 0)]
        );
        Ok(())
    })
    .await
}

#[tokio::test]
#[ignore = "requires INVENTORY_POSTGRES_URL"]
async fn retiring_members_keeps_a_child_with_a_live_member() -> TestResult {
    pages::run(async |store, pool, _| {
        list_members(
            store,
            "initial",
            10,
            &[
                ("a", "old"),
                ("a", "live"),
                ("b", "gone"),
                ("b", "also-gone"),
            ],
        )
        .await?;
        for _ in 0..2 {
            let lease = pages::claim(store, "initial", 12).await?;
            let parent = lease.scope().parent().ok_or("expected child scope")?;
            let id = format!("child-{}", parent.id);
            let row = pages::observation(&id, [], Exclusions::none())?;
            store
                .commit_page(pages::terminal_page(lease, vec![row], 13))
                .await?;
        }
        for (sweep, at, expected) in [
            ("first-miss", 20, &["child-a", "child-b"][..]),
            ("second-miss", 30, &["child-a"][..]),
        ] {
            let root = pages::work(sweep, None)?;
            let planned = [
                root.clone(),
                pages::work(sweep, Some(pages::key("a")?))?,
                pages::work(sweep, Some(pages::key("b")?))?,
            ];
            pages::create_planned_manifest(store, &planned).await?;
            store.seed_works(&planned).await?;
            let parent = pages::claim(store, sweep, at).await?;
            let parents = ["a", "b"]
                .into_iter()
                .map(|id| pages::observation(id, [], Exclusions::none()))
                .collect::<TestResult<Vec<_>>>()?;
            let mut page = pages::terminal_page(parent, parents, at + 1);
            let mut live = pages::work(sweep, Some(pages::key("a")?))?;
            live.mark_scope_member(pages::key("live")?.id);
            page.children.push(live);
            store.commit_page(page).await?;
            for (index, expected_parent) in ["a", "b"].into_iter().enumerate() {
                let converted_index = i64::try_from(index).expect("fixture index fits i64");
                let lease = pages::claim(store, sweep, at + 2 + converted_index).await?;
                assert_eq!(
                    lease.scope().parent().map(|key| key.id.as_str()),
                    Some(expected_parent)
                );
                let rows = if expected_parent == "a" {
                    vec![pages::observation("child-a", [], Exclusions::none())?]
                } else {
                    Vec::new()
                };
                store
                    .commit_page(pages::terminal_page(lease, rows, at + 3 + converted_index))
                    .await?;
            }
            let children: Vec<String> = sqlx::query_scalar(
                "SELECT id FROM inventory.resources WHERE id LIKE 'child-%' ORDER BY id",
            )
            .fetch_all(pool)
            .await?;
            assert_eq!(children, expected);
        }
        let members: Vec<String> =
            sqlx::query_scalar("SELECT member_id FROM inventory.scope_members")
                .fetch_all(pool)
                .await?;
        assert_eq!(members, ["live"]);
        Ok(())
    })
    .await
}

async fn list_members(
    store: &PgStore,
    sweep: &str,
    at: i64,
    members: &[(&str, &str)],
) -> TestResult {
    let root = pages::work(sweep, None)?;
    pages::create_planned_manifest(store, std::slice::from_ref(&root)).await?;
    store.seed_works(&[root]).await?;
    let lease = pages::claim(store, sweep, at).await?;
    let parents = ["a", "b"]
        .into_iter()
        .map(|id| pages::observation(id, [], Exclusions::none()))
        .collect::<TestResult<Vec<_>>>()?;
    let mut page = pages::terminal_page(lease, parents, at + 1);
    for &(parent, member) in members {
        let mut child = pages::work(sweep, Some(pages::key(parent)?))?;
        child.mark_scope_member(pages::key(member)?.id);
        page.children.push(child);
    }
    store.commit_page(page).await?;
    Ok(())
}

#[tokio::test]
#[ignore = "requires INVENTORY_POSTGRES_URL"]
async fn independent_partial_member_and_same_sweep_observation_protect_child() -> TestResult {
    pages::run(async |store, pool, _| {
        member_round(
            store,
            "member-initial",
            10,
            true,
            false,
            &["kept", "unseen"],
        )
        .await?;
        member_round(store, "member-first-miss", 20, false, false, &["kept"]).await?;
        let first = member_state(pool).await?;
        assert_eq!(first.len(), 4);
        assert!(
            first
                .iter()
                .all(|(_, streak, sweep)| *streak == 1 && sweep == "member-first-miss"),
            "{first:?}"
        );

        member_round(store, "member-partial", 30, false, true, &["kept"]).await?;
        assert_eq!(
            member_state(pool).await?,
            [
                ("alternate-kept".into(), 1, "member-first-miss".into()),
                ("alternate-unseen".into(), 1, "member-first-miss".into()),
                ("original-kept".into(), 1, "member-first-miss".into()),
                ("original-unseen".into(), 1, "member-first-miss".into()),
            ]
        );
        assert_eq!(
            child_state(pool).await?,
            [
                ("child-kept".into(), 0, "member-partial".into()),
                ("child-unseen".into(), 0, "member-initial".into()),
            ]
        );

        member_round(store, "member-last-miss", 40, false, false, &["kept"]).await?;
        assert!(member_state(pool).await?.is_empty());
        assert_eq!(
            child_state(pool).await?,
            [("child-kept".into(), 0, "member-last-miss".into())]
        );
        Ok(())
    })
    .await
}

async fn member_state(pool: &PgPool) -> TestResult<Vec<(String, i64, String)>> {
    Ok(sqlx::query_as(
        "SELECT member_id,missing_complete,completed_sweep FROM inventory.scope_members ORDER BY member_id",
    )
    .fetch_all(pool)
    .await?)
}

async fn child_state(pool: &PgPool) -> TestResult<Vec<(String, i64, String)>> {
    Ok(sqlx::query_as(
        "SELECT r.id,s.missing_complete,s.observed_sweep FROM inventory.resources r          JOIN inventory.resource_scopes s USING (account,region,kind,id)          WHERE r.id LIKE 'child-%' ORDER BY r.id",
    )
    .fetch_all(pool)
    .await?)
}

async fn member_round(
    store: &PgStore,
    sweep: &str,
    at: i64,
    emit_members: bool,
    alternate_partial: bool,
    children: &[&str],
) -> TestResult {
    let roots = [
        pages::work(sweep, None)?,
        pages::work(sweep, Some(pages::key("source-original")?))?,
        pages::work(sweep, Some(pages::key("source-alternate")?))?,
    ];
    let mut work = roots.into_iter().collect::<Vec<_>>();
    for &child in children {
        work.push(pages::work(
            sweep,
            Some(pages::key(&format!("owner-{child}"))?),
        )?);
    }
    pages::create_planned_manifest(store, &work).await?;
    store.seed_works(&work).await?;
    let count = u16::try_from(work.len())?;
    let mut leases = store
        .claim_batch(&SweepId::new(sweep.to_owned())?, at, 10_000, count)
        .await?;
    assert_eq!(leases.len(), work.len());
    leases.sort_by_key(|lease| lease.scope().parent().is_some());
    for lease in leases {
        let parent = lease.scope().parent().map(|key| key.id.as_str());
        match parent {
            None => {
                let rows = [
                    "source-original",
                    "source-alternate",
                    "owner-kept",
                    "owner-unseen",
                ]
                .into_iter()
                .map(|id| pages::observation(id, [], Exclusions::none()))
                .collect::<TestResult<Vec<_>>>()?;
                store
                    .commit_page(pages::terminal_page(lease, rows, at + 1))
                    .await?;
            }
            Some("source-alternate") if alternate_partial => {
                store
                    .finish_scope(lease, ScopeOutcome::Partial, at + 1, None)
                    .await?;
            }
            Some("source-original" | "source-alternate") => {
                let label = if parent == Some("source-original") {
                    "original"
                } else {
                    "alternate"
                };
                let mut page = pages::terminal_page(lease, Vec::new(), at + 1);
                if emit_members {
                    for child in ["kept", "unseen"] {
                        let owner = pages::key(&format!("owner-{child}"))?;
                        let mut next = pages::work(sweep, Some(owner))?;
                        next.mark_scope_member(pages::key(&format!("{label}-{child}"))?.id);
                        page.children.push(next);
                    }
                }
                store.commit_page(page).await?;
            }
            Some("owner-kept" | "owner-unseen") => {
                let slot = if parent == Some("owner-kept") {
                    "kept"
                } else {
                    "unseen"
                };
                let row = pages::observation(&format!("child-{slot}"), [], Exclusions::none())?;
                store
                    .commit_page(pages::terminal_page(lease, vec![row], at + 1))
                    .await?;
            }
            _ => return Err("unexpected scope in membership fixture".into()),
        }
    }
    Ok(())
}

#[tokio::test]
#[ignore = "requires INVENTORY_POSTGRES_URL"]
async fn given_repeated_digest_when_page_commits_then_scope_is_partial_and_stops() -> TestResult {
    pages::run(repeated).await
}

async fn repeated(store: &PgStore, pool: &PgPool, _: &str) -> TestResult {
    let lease = pages::seed(store, "repeated").await?;
    let observation = pages::observation("same", [], Exclusions::none())?;
    store
        .commit_page(pages::page(lease, vec![observation], 7, 2))
        .await?;
    let resolved_lease = pages::claim(store, "repeated", 3).await?;
    let resolved_observation = pages::observation("same", [], Exclusions::none())?;
    let result = store
        .commit_page(pages::page(
            resolved_lease,
            vec![resolved_observation],
            7,
            4,
        ))
        .await?;
    assert!(result.repeated_token);
    assert_eq!(result.next_generation, None);
    assert_eq!(result.stats, Default::default());
    let outcome: String = sqlx::query_scalar("SELECT outcome FROM inventory.scope_outcomes")
        .fetch_one(pool)
        .await?;
    assert_eq!(outcome, "partial");
    let queue: (i64, bool, i64) =
        sqlx::query_as("SELECT state,token IS NULL,lease_until FROM inventory.work_queue")
            .fetch_one(pool)
            .await?;
    assert_eq!(queue, (2, true, 0));
    Ok(())
}

#[tokio::test]
#[ignore = "requires INVENTORY_POSTGRES_URL"]
async fn given_expired_generation_when_page_commits_then_stale_writer_cannot_mutate_data()
-> TestResult {
    pages::run(stale).await
}

async fn stale(store: &PgStore, pool: &PgPool, _: &str) -> TestResult {
    let expired = pages::seed(store, "stale").await?;
    sqlx::query("UPDATE inventory.work_queue SET lease_until=0 WHERE sweep_id='stale'")
        .execute(pool)
        .await?;
    let current = pages::claim(store, "stale", 10_002).await?;
    let observation = pages::observation("stale", [], Exclusions::none())?;
    assert!(matches!(
        store
            .commit_page(pages::page(expired, vec![observation], 1, 10_003))
            .await,
        Err(StoreError::StaleLease)
    ));
    let count: i64 = sqlx::query_scalar("SELECT count(*) FROM inventory.resources")
        .fetch_one(pool)
        .await?;
    assert_eq!(count, 0);
    let resolved_observation = pages::observation("current", [], Exclusions::none())?;
    let result = store
        .commit_page(pages::page(current, vec![resolved_observation], 2, 10_003))
        .await?;
    assert_eq!(result.stats.resources_inserted, 1);
    Ok(())
}

#[tokio::test]
#[ignore = "requires INVENTORY_POSTGRES_URL"]
async fn mixed_copy_recovers_unique_violation_without_losing_seen_or_facet_rows() -> TestResult {
    pages::run(copy_collision).await
}

async fn copy_collision(store: &PgStore, pool: &PgPool, _: &str) -> TestResult {
    let first = pages::seed(store, "copy-conflict").await?;
    let old = || pages::observation("existing", [], Exclusions::none());
    store
        .commit_page(pages::page(first, vec![old()?], 1, 2))
        .await?;
    sqlx::raw_sql(
        "CREATE SEQUENCE inventory.attempts;
        CREATE FUNCTION inventory.reject_once() RETURNS trigger LANGUAGE plpgsql AS $$
        BEGIN
            IF nextval('inventory.attempts')=1 THEN RAISE unique_violation; END IF;
            RETURN NEW;
        END $$;
        CREATE TRIGGER retry BEFORE INSERT ON inventory.kind_0
        FOR EACH ROW EXECUTE FUNCTION inventory.reject_once();",
    )
    .execute(pool)
    .await?;
    let lease = pages::claim(store, "copy-conflict", 3).await?;
    let mut rows = (0..256)
        .map(|index| pages::observation(&format!("new-{index}"), [], Exclusions::none()))
        .collect::<TestResult<Vec<_>>>()?;
    rows.push(old()?);
    let result = store.commit_page(pages::page(lease, rows, 2, 4)).await?;
    super::verify(result.stats.resources_inserted, 256)?;
    super::verify(result.stats.resources_changed, 0)?;
    let counts:(i64,i64,i64,i64,i64)=sqlx::query_as(
        "SELECT (SELECT last_value FROM inventory.attempts),
            (SELECT count(*) FROM inventory.resources),
            (SELECT count(*) FROM inventory.kind_0 WHERE f_4=id),
            (SELECT count(*) FROM inventory.resource_facets),
            (SELECT count(*) FROM inventory.resource_scopes WHERE last_seen=4 AND observed_sweep='copy-conflict')"
    ).fetch_one(pool).await?;
    super::verify(counts, (257, 257, 257, 257, 257))
}

#[tokio::test]
#[ignore = "requires INVENTORY_POSTGRES_URL"]
async fn same_lease_page_committed_twice_is_rejected_as_stale() -> TestResult {
    pages::run(async |store, pool, _| {
        let lease = pages::seed(store, "dup-lease").await?;
        let first_page = pages::page(lease.clone(), vec![pages::observation("dup", [], Exclusions::none())?], 1, 2);
        store.commit_pages_keeping(vec![first_page], 10000).await?;
        let first = store.commit_pages_keeping(vec![pages::page(lease, vec![pages::observation("dup", [], Exclusions::none())?], 1, 2)], 10000).await;
        assert!(matches!(first, Err(StoreError::StaleLease)), "second commit should be StaleLease, got {first:?}");
        let (resources, history, state, generation) = sqlx::query_as::<_, (i64, i64, i64, i64)>("SELECT (SELECT count(*) FROM inventory.resources), (SELECT count(*) FROM inventory.resource_facets), (SELECT state FROM inventory.work_queue LIMIT 1), (SELECT generation FROM inventory.work_queue LIMIT 1)").fetch_one(pool).await?;
        assert_eq!((resources, history, state, generation), (1, 1, 1, 1), "fence rejects retry: resources=1 facets=1 state=1 generation=1");
        Ok(())
    }).await
}
