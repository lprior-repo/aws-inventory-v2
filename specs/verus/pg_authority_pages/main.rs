mod inventory;
use inventory::{SweepId, owner_bytes, postgres::completion::exercise, scope_bytes};
use inventory_core::inventory::{
    AccountId, Kind, OperationId, Region, ResourceId, ResourceKey, ScopeKey, ServiceId,
};
use inventory_core::record::ContentHash;
use sqlx::{Connection, PgConnection, Postgres, Row, Transaction};
use std::io::Write as _;
type Fallible<T = ()> = Result<T, Box<dyn std::error::Error>>;
const ACCOUNT: &str = "123456789012";
const KIND: &str = "AWS::Example::Thing";
const REGION: &str = "us-east-1";
include!("roots.rs");

fn candidate(region: &str, id: u16, target: bool) -> Fallible<ScopeKey> {
    let account = AccountId::parse(ACCOUNT)?;
    let region = Region::parse(region)?;
    let parent = target
        .then(|| -> Fallible<ResourceKey> {
            Ok(ResourceKey {
                account: account.clone(),
                region: region.clone(),
                kind: Kind::parse(KIND)?,
                id: ResourceId::parse("parent")?,
            })
        })
        .transpose()?;
    let mut k = ScopeKey::new(
        account,
        region,
        ServiceId::parse("example")?,
        OperationId::parse(&if target {
            "ListTarget".to_owned()
        } else {
            format!("List{id:04}")
        })?,
        parent,
    )?;
    if target {
        let [hi, lo] = id.to_be_bytes();
        let mut bytes = [0u8; 32];
        if let Some(prefix) = bytes.get_mut(..2) {
            prefix.copy_from_slice(&[hi, lo]);
        }
        k = k
            .with_branch("child".to_owned())?
            .with_context(ContentHash::from_bytes(bytes));
    }
    Ok(k)
}
async fn target_sweep(
    conn: &mut PgConnection,
    label: &str,
    flags: [i64; 2],
    results: [Option<&str>; 2],
    unrelated: bool,
) -> Fallible {
    let bindings = vec![0xa0_u8];
    let a = scope_bytes(&candidate(REGION, 1, true)?)?;
    let b = scope_bytes(&candidate(REGION, 2, true)?)?;
    let ownership = owner_bytes(&a, &bindings)?;
    assert!(a < b);
    assert_eq!(ownership, owner_bytes(&b, &bindings)?);
    assert_ne!(ownership, owner_bytes(&a, &[0xa1, 0x01, 0x00])?);
    let mut tx = conn.begin().await?;
    sqlx::query("SET LOCAL search_path=inventory,public")
        .execute(&mut *tx)
        .await?;
    sqlx::query("INSERT INTO sweeps(sweep_id,account,started_at) VALUES($1,$2,0)")
        .bind(label)
        .bind(ACCOUNT)
        .execute(&mut *tx)
        .await?;
    let mut scopes = Vec::with_capacity(1001);
    for id in 0..999 {
        scopes.push(scope_bytes(&candidate("eu-west-1", id, false)?)?);
    }
    assert!(scopes.iter().all(|x| x < &a));
    scopes.extend([a.clone(), b.clone()]);
    let mut prefix = vec![1_i64; 999];
    prefix.extend(flags);
    let mut outcomes = vec![Some("complete"); 999];
    if unrelated {
        if let Some(first) = outcomes.first_mut() {
            *first = Some("partial");
        }
    }
    outcomes.extend(results);
    sqlx::query("INSERT INTO work_queue(sweep_id,scope_key,bindings,state,generation,authority_generation,authority_complete,lease_until) SELECT $1,k,$2,2,1,1,p,0 FROM UNNEST($3::bytea[],$4::bigint[]) AS t(k,p)")
        .bind(label).bind(&bindings).bind(&scopes).bind(&prefix).execute(&mut *tx).await?;
    sqlx::query("INSERT INTO scope_outcomes(sweep_id,scope_key,outcome,observed_at) SELECT $1,k,o,99 FROM UNNEST($2::bytea[],$3::text[]) AS t(k,o) WHERE o IS NOT NULL")
        .bind(label).bind(&scopes).bind(&outcomes).execute(&mut *tx).await?;
    sqlx::query("INSERT INTO resources(account,region,kind,id,content_hash,first_seen,last_changed) VALUES($1,$2,$3,'receipt',''::bytea,1,1)").bind(ACCOUNT).bind(REGION).bind(KIND).execute(&mut *tx).await?;
    sqlx::query("INSERT INTO resource_scopes(account,region,kind,id,scope_key,last_seen,missing_complete,observed_sweep) VALUES($1,$2,$3,'receipt',$4,1,1,'seed')").bind(ACCOUNT).bind(REGION).bind(KIND).bind(&ownership).execute(&mut *tx).await?;
    sqlx::query("INSERT INTO scope_members(account,region,scope_key,child_scope,member_id,missing_complete,observed_sweep) VALUES($1,$2,$3,$4,'member',1,'seed')").bind(ACCOUNT).bind(REGION).bind(&ownership).bind(&a).execute(&mut *tx).await?;
    let ranked=sqlx::query("SELECT rank FROM (SELECT scope_key,row_number() OVER(ORDER BY scope_key) rank FROM work_queue WHERE sweep_id=$1) t WHERE scope_key IN($2,$3) ORDER BY rank")
        .bind(label).bind(&a).bind(&b).fetch_all(&mut *tx).await?;
    let ranks = ranked
        .iter()
        .map(|x| x.get::<i64, _>("rank"))
        .collect::<Vec<_>>();
    assert_eq!(ranks, [1000, 1001]);
    exercise(&mut tx, &SweepId::new(label.to_owned())?).await?;
    let got = pg_receipt(&mut tx, label, &ownership).await?;
    let complete = results.into_iter().all(|o| o == Some("complete"));
    let allprefix = flags == [1, 1];
    let applied = complete && allprefix;
    assert_eq!(
        got,
        (
            i64::from(complete && !unrelated),
            i64::from(applied) + 1,
            i64::from(applied) + 1,
            applied,
            applied,
            complete,
            allprefix
        ),
        "{label}"
    );
    if let Err(error) = writeln!(
        std::io::stdout().lock(),
        "{label}|rank={ranks:?}|marker={},resource_misses={},member_misses={},roots={},roots_small={},complete={},prefix={}",
        got.0,
        got.1,
        got.2,
        got.3,
        got.4,
        got.5,
        got.6
    ) {
        panic!("failed printing to stdout: {error}");
    }
    tx.rollback().await?;
    Ok(())
}
async fn pg_receipt(
    tx: &mut Transaction<'_, Postgres>,
    label: &str,
    key: &[u8],
) -> Fallible<(i64, i64, i64, bool, bool, bool, bool)> {
    let marker = sqlx::query_scalar::<_, i64>("SELECT completed FROM sweeps WHERE sweep_id=$1")
        .bind(label)
        .fetch_one(&mut **tx)
        .await?;
    let resource = sqlx::query_scalar::<_, i64>(
        "SELECT missing_complete FROM resource_scopes WHERE id='receipt'",
    )
    .fetch_one(&mut **tx)
    .await?;
    let member = sqlx::query_scalar::<_, i64>(
        "SELECT missing_complete FROM scope_members WHERE member_id='member'",
    )
    .fetch_one(&mut **tx)
    .await?;
    let big = sqlx::query(ROOTS)
        .bind(ACCOUNT)
        .fetch_optional(&mut **tx)
        .await?
        .is_some();
    let small = sqlx::query(ROOTS_SMALL)
        .bind(ACCOUNT)
        .fetch_optional(&mut **tx)
        .await?
        .is_some();
    let flags = sqlx::query_as::<_, (bool, bool)>(
        "SELECT complete,prefix FROM inventory_complete_authorities WHERE source=$1",
    )
    .bind(key)
    .fetch_one(&mut **tx)
    .await?;
    Ok((marker, resource, member, big, small, flags.0, flags.1))
}
#[tokio::main]
async fn main() -> Fallible {
    let url = std::env::var("FORMAL_PG_URL")?;
    assert!(url.contains("127.0.0.1:") && url.contains("sslmode=verify-full"));
    let mut conn = PgConnection::connect(&url).await?;
    let pg=sqlx::query_as::<_,(String,String,String,bool)>("SELECT current_setting('server_version_num'),current_setting('fsync'),current_setting('synchronous_commit'),ssl FROM pg_stat_ssl WHERE pid=pg_backend_pid()").fetch_one(&mut conn).await?;
    assert_eq!((&*pg.0, &*pg.1, &*pg.2, pg.3), ("180007", "on", "on", true));
    if let Err(error) = writeln!(
        std::io::stdout().lock(),
        "postgres|{}|{}|{}|{}",
        pg.0,
        pg.1,
        pg.2,
        pg.3
    ) {
        panic!("failed printing to stdout: {error}");
    }
    sqlx::raw_sql(include_str!("ddl.sql"))
        .execute(&mut conn)
        .await?;
    for mask in std::iter::once(14_u8).chain((0_u8..32).filter(|&x| x != 14)) {
        let a_complete = (mask & 1) != 0;
        let b_complete = (mask & 2) != 0;
        let flags = [i64::from((mask & 4) != 0), i64::from((mask & 8) != 0)];
        let label = format!("matrix-{mask:02}");
        target_sweep(
            &mut conn,
            &label,
            flags,
            [
                a_complete.then_some("complete"),
                b_complete.then_some("complete"),
            ],
            (mask & 16) != 0,
        )
        .await?;
    }
    for (id, flags, outcomes, unrelated) in [
        (
            "both-complete",
            [1, 1],
            [Some("complete"), Some("complete")],
            false,
        ),
        ("first-missing", [1, 1], [None, Some("complete")], false),
        ("second-missing", [1, 1], [Some("complete"), None], false),
        (
            "first-no-prefix",
            [0, 1],
            [Some("complete"), Some("complete")],
            false,
        ),
        (
            "second-no-prefix",
            [1, 0],
            [Some("complete"), Some("complete")],
            false,
        ),
        (
            "unrelated-partial",
            [1, 1],
            [Some("complete"), Some("complete")],
            true,
        ),
    ] {
        target_sweep(&mut conn, id, flags, outcomes, unrelated).await?;
    }
    Ok(())
}
