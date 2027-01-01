use super::*;
use cmdb_view::Database;
use inventory_read::model::{PageRequest, ResourceFilter, ResourcePage};
use sqlx::{PgPool, postgres::PgPoolOptions};

pub(super) struct Summary {
    pub(super) code: i32,
    pub(super) writes: u64,
    pub(super) rows: u64,
    pub(super) complete: u64,
    pub(super) partial: u64,
    pub(super) failed: u64,
    pub(super) pending: u64,
    pub(super) requests: u64,
    pub(super) pages: u64,
    pub(super) claims: u64,
    pub(super) never_throttled: u64,
}

pub(super) fn assert_summary(output: &Output, expected: &Summary) -> Result<()> {
    check_eq!(
        output.status.code(),
        Some(expected.code),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    super::stdout::assert(std::str::from_utf8(&output.stdout)?, expected)?;
    Ok(())
}

async fn page(database: &TestDatabase) -> Result<ResourcePage> {
    let reader = Database::open(database.url()).await?;
    page_from(&reader).await
}

async fn page_from(database: &Database) -> Result<ResourcePage> {
    Ok(database
        .page(
            &ResourceFilter::default(),
            PageRequest {
                limit: 100,
                after: None,
            },
        )
        .await?)
}

pub(super) async fn wait_for_resource_total(database: &TestDatabase, expected: u64) -> Result<()> {
    tokio::time::timeout(DEADLINE, async {
        let reader = Database::open(database.url()).await?;
        for _attempt in 0..100 {
            if page_from(&reader).await?.total_matching == expected {
                return Ok(());
            }
            tokio::time::sleep(Duration::from_millis(10)).await;
        }
        anyhow::bail!("resource count did not reach {expected} before the checkpoint deadline")
    })
    .await??;
    Ok(())
}

pub(super) async fn assert_resources(
    database: &TestDatabase,
    expected: &[(&str, &str, &str)],
) -> Result<()> {
    let page = page(database).await?;
    check_eq!(page.total_matching, u64::try_from(expected.len())?);
    check_eq!(page.next, None);
    check_eq!(page.resources.len(), expected.len());
    let id_field = catalog::committed_field("Id")?;
    let name_field = catalog::committed_field("Name")?;
    let type_field = catalog::committed_field("TrafficPolicyType")?;
    let mut actual = Vec::with_capacity(page.resources.len());
    for resource in &page.resources {
        let id = text_field(
            resource.record.root(),
            id_field,
            "traffic-policy instance id",
        )?;
        let name = text_field(
            resource.record.root(),
            name_field,
            "traffic-policy instance name",
        )?;
        let kind = text_field(
            resource.record.root(),
            type_field,
            "traffic-policy instance type",
        )?;
        check_eq!(resource.key.id.as_str(), id);
        check_eq!(resource.key.account.as_str(), ACCOUNT);
        check_eq!(resource.key.region.as_str(), GLOBAL_REGION);
        check_eq!(resource.key.kind.as_str(), KIND);
        actual.push((id.to_owned(), name.to_owned(), kind.to_owned()));
    }
    let inner_expected = expected
        .iter()
        .map(|(id, name, kind)| ((*id).to_owned(), (*name).to_owned(), (*kind).to_owned()))
        .collect::<Vec<_>>();
    check_eq!(actual, inner_expected);
    Ok(())
}

fn text_field<'a>(
    root: inventory_core::record::MapRef<'a>,
    field: FieldId,
    label: &str,
) -> Result<&'a str> {
    match root.get_field(field)? {
        Some(ValueRef::Text(value)) => Ok(value),
        _ => anyhow::bail!("persisted {label} was not text"),
    }
}

pub(super) async fn assert_nested_resources(database: &TestDatabase, owner: FieldId) -> Result<()> {
    let page = page(database).await?;
    check_eq!(page.total_matching, 3);
    let actual = page
        .resources
        .iter()
        .map(|resource| {
            let resolved_owner = match resource.record.root().get_field(owner)? {
                Some(ValueRef::Text(text_owner)) => text_owner,
                _ => anyhow::bail!("nested owner was not retained on the instance"),
            };
            Ok((
                resource.key.account.as_str(),
                resource.key.region.as_str(),
                resource.key.kind.as_str(),
                resource.key.id.as_str(),
                resolved_owner,
            ))
        })
        .collect::<Result<Vec<_>>>()?;
    check_eq!(
        actual,
        vec![
            (ACCOUNT, REGION, EC2_KIND, "i-owned-one", ACCOUNT),
            (ACCOUNT, REGION, EC2_KIND, "i-owned-three", ACCOUNT),
            (ACCOUNT, REGION, EC2_KIND, "i-owned-two", ACCOUNT),
        ]
    );
    assert_owned_tags(database).await
}

async fn assert_owned_tags(database: &TestDatabase) -> Result<()> {
    let pool = readonly_pool(database.url()).await?;
    let tags = sqlx::query_as::<_, (String, String, String)>(
        "SELECT id, tag_key, tag_value FROM inventory.tags ORDER BY id, tag_key",
    )
    .fetch_all(&pool)
    .await?;
    pool.close().await;
    check_eq!(
        tags,
        vec![
            (
                "i-owned-one".to_owned(),
                "Name".to_owned(),
                "owned-one".to_owned()
            ),
            (
                "i-owned-three".to_owned(),
                "Name".to_owned(),
                "owned-three".to_owned()
            ),
            (
                "i-owned-two".to_owned(),
                "Name".to_owned(),
                "owned-two".to_owned()
            ),
        ]
    );
    Ok(())
}

pub(super) async fn expire_leases(database: &TestDatabase) -> Result<()> {
    let pool = PgPoolOptions::new()
        .max_connections(1)
        .connect(database.url())
        .await?;
    sqlx::query("UPDATE inventory.work_queue SET lease_until=0 WHERE state=1")
        .execute(&pool)
        .await?;
    pool.close().await;
    Ok(())
}

pub(super) async fn assert_queue(
    database: &TestDatabase,
    active: i64,
    outcomes: &[(&str, i64)],
    digests: i64,
) -> Result<()> {
    let pool = readonly_pool(database.url()).await?;
    let pending: i64 =
        sqlx::query_scalar("SELECT COUNT(*) FROM inventory.work_queue WHERE state IN(0,1)")
            .fetch_one(&pool)
            .await?;
    let cursor_count: i64 = sqlx::query_scalar(
        "SELECT COUNT(*) FROM inventory.work_queue WHERE state IN(0,1) AND token IS NOT NULL",
    )
    .fetch_one(&pool)
    .await?;
    let stored = sqlx::query_as::<_, (String, i64)>(
        "SELECT outcome, COUNT(*) FROM inventory.scope_outcomes GROUP BY outcome ORDER BY outcome",
    )
    .fetch_all(&pool)
    .await?;
    let token_count: i64 = sqlx::query_scalar("SELECT COUNT(*) FROM inventory.work_tokens")
        .fetch_one(&pool)
        .await?;
    pool.close().await;
    check_eq!(
        (pending, cursor_count, token_count),
        (active, active, digests)
    );
    check_eq!(
        stored,
        outcomes
            .iter()
            .map(|(outcome, count)| ((*outcome).to_owned(), *count))
            .collect::<Vec<_>>()
    );
    Ok(())
}

pub(super) async fn sweep_ids(database: &TestDatabase) -> Result<Vec<String>> {
    let pool = readonly_pool(database.url()).await?;
    let ids =
        sqlx::query_scalar::<_, String>("SELECT sweep_id FROM inventory.sweeps ORDER BY sweep_id")
            .fetch_all(&pool)
            .await?;
    pool.close().await;
    Ok(ids)
}

#[cfg(feature = "memory-shadow")]
pub(super) async fn assert_no_publication(database: &TestDatabase) -> Result<()> {
    let pool = readonly_pool(database.url()).await?;
    let counts: (i64, i64, i64, i64, i64, i64, i64, i64, i64) = sqlx::query_as(
        "SELECT (SELECT count(*) FROM inventory.sweeps),
                (SELECT count(*) FROM inventory.resources),
                (SELECT count(*) FROM inventory.resource_facets),
                (SELECT count(*) FROM inventory.resource_scopes),
                (SELECT count(*) FROM inventory.scope_members),
                (SELECT count(*) FROM inventory.scope_outcomes),
                (SELECT count(*) FROM inventory.work_queue),
                (SELECT count(*) FROM inventory.work_tokens),
                (SELECT count(*) FROM inventory.projection_outbox)",
    )
    .fetch_one(&pool)
    .await?;
    pool.close().await;
    check_eq!(counts, (0, 0, 0, 0, 0, 0, 0, 0, 0));
    Ok(())
}

pub(super) async fn assert_published_effect_counts(database: &TestDatabase) -> Result<()> {
    let pool = readonly_pool(database.url()).await?;
    let counts: (i64, i64, i64, i64, i64, i64, i64, i64) = sqlx::query_as(
        "SELECT (SELECT count(*) FROM inventory.resources),
                (SELECT count(*) FROM inventory.resource_facets),
                (SELECT count(*) FROM inventory.resource_scopes),
                (SELECT count(*) FROM inventory.scope_outcomes),
                (SELECT count(*) FROM inventory.scope_members),
                (SELECT count(*) FROM inventory.work_queue),
                (SELECT count(*) FROM inventory.work_tokens),
                (SELECT count(*) FROM inventory.projection_outbox)",
    )
    .fetch_one(&pool)
    .await?;
    pool.close().await;
    check_eq!(counts, (6, 6, 6, 1, 0, 1, 3, 6));
    Ok(())
}

#[cfg(feature = "memory-shadow")]
pub(super) async fn effect_snapshot(
    database: &TestDatabase,
    account: &str,
) -> Result<Vec<(String, String, String)>> {
    let pool = readonly_pool(database.url()).await?;
    let rows = sqlx::query_as(
        "SELECT kind, item_key, value FROM (
            SELECT 'resource' AS kind, region||chr(31)||kind||chr(31)||id AS item_key,
                   (to_jsonb(r)-'first_seen'-'last_changed')::text AS value
              FROM inventory.resources r WHERE account=$1
            UNION ALL
            SELECT 'facet', region||chr(31)||kind||chr(31)||id||chr(31)||service||chr(31)||operation||chr(31)||encode(source_key,'hex'),
                   to_jsonb(f)::text FROM inventory.resource_facets f WHERE account=$1
            UNION ALL
            SELECT 'scope', region||chr(31)||kind||chr(31)||id||chr(31)||encode(scope_key,'hex'),
                   (to_jsonb(s)-'last_seen'-'observed_sweep'-'completed_sweep')::text
              FROM inventory.resource_scopes s WHERE account=$1
            UNION ALL
            SELECT 'tag', region||chr(31)||kind||chr(31)||id||chr(31)||tag_key,
                   to_jsonb(t)::text FROM inventory.tags t WHERE account=$1
            UNION ALL
            SELECT 'tag_observation', region||chr(31)||kind||chr(31)||id,
                   (to_jsonb(t)-'observed_at'-'last_complete_at'-'dedicated_sweep')::text
              FROM inventory.tag_observations t WHERE account=$1
            UNION ALL
            SELECT 'edge', from_region||chr(31)||from_kind||chr(31)||from_id||chr(31)||to_region||chr(31)||to_kind||chr(31)||to_id||chr(31)||relation||chr(31)||source,
                   to_jsonb(e)::text FROM inventory.edges e WHERE from_account=$1
            UNION ALL
            SELECT 'unresolved_ref', from_region||chr(31)||from_kind||chr(31)||from_id||chr(31)||encode(target_scope,'hex')||chr(31)||target_kind||chr(31)||encode(target_path,'hex')||chr(31)||target_value||chr(31)||relation||chr(31)||source,
                   to_jsonb(r)::text FROM inventory.unresolved_refs r WHERE from_account=$1
            UNION ALL
            SELECT 'parent', parent_region||chr(31)||parent_kind||chr(31)||parent_id||chr(31)||child_region||chr(31)||child_kind||chr(31)||child_id||chr(31)||encode(scope_key,'hex'),
                   to_jsonb(p)::text FROM inventory.resource_parents p WHERE parent_account=$1
            UNION ALL
            SELECT 'scope_member', region||chr(31)||encode(scope_key,'hex')||chr(31)||encode(child_scope,'hex')||chr(31)||member_id,
                   (to_jsonb(m)-'observed_sweep'-'completed_sweep')::text
              FROM inventory.scope_members m WHERE account=$1
            UNION ALL
            SELECT 'sweep', account,
                   jsonb_build_object('account',account,'partition',partition,'completed',completed)::text
              FROM inventory.sweeps WHERE account=$1
            UNION ALL
            SELECT 'scope_outcome', encode(o.scope_key,'hex'),
                   jsonb_build_object('scope_key',encode(o.scope_key,'hex'),'outcome',outcome,'detail',detail)::text
              FROM inventory.scope_outcomes o JOIN inventory.sweeps s USING(sweep_id) WHERE s.account=$1
            UNION ALL
            SELECT 'work_queue', encode(q.scope_key,'hex'),
                   jsonb_build_object('scope_key',encode(q.scope_key,'hex'),'token',encode(q.token,'hex'),
                     'bindings',encode(q.bindings,'hex'),'context',encode(q.context,'hex'),'state',state,
                     'generation',generation,'authority_generation',authority_generation,
                     'authority_complete',authority_complete)::text
              FROM inventory.work_queue q JOIN inventory.sweeps s USING(sweep_id) WHERE s.account=$1
            UNION ALL
            SELECT 'work_token', encode(t.scope_key,'hex')||chr(31)||encode(t.digest,'hex'),
                   jsonb_build_object('scope_key',encode(t.scope_key,'hex'),'digest',encode(t.digest,'hex'))::text
              FROM inventory.work_tokens t JOIN inventory.sweeps s USING(sweep_id) WHERE s.account=$1
            UNION ALL
            SELECT 'outbox', encode(resource_key,'hex'), (to_jsonb(o)-'revision')::text
              FROM inventory.projection_outbox o
        ) effects ORDER BY kind,item_key,value",
    )
    .bind(account)
    .fetch_all(&pool)
    .await?;
    pool.close().await;
    Ok(rows)
}

async fn readonly_pool(url: &str) -> Result<PgPool> {
    Ok(PgPoolOptions::new()
        .max_connections(1)
        .after_connect(|connection, _| {
            Box::pin(async move {
                sqlx::query("SET default_transaction_read_only=on")
                    .execute(connection)
                    .await?;
                Ok(())
            })
        })
        .connect(url)
        .await?)
}
