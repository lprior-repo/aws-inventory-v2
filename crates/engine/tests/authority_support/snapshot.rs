use super::TestResult;
use sqlx::PgPool;

#[derive(Debug, PartialEq, Eq)]
pub(super) struct DurableState {
    schema: Vec<(String, String, String)>,
    tables: Vec<(String, Vec<String>)>,
}

pub(super) async fn read_durable_state(pool: &PgPool) -> TestResult<DurableState> {
    let mut snapshot = pool.begin().await?;
    sqlx::query("SET TRANSACTION ISOLATION LEVEL REPEATABLE READ READ ONLY")
        .execute(&mut *snapshot)
        .await?;
    let schema = sqlx::query_as(
        "SELECT table_name::text, column_name::text, udt_name::text \
         FROM information_schema.columns WHERE table_schema='inventory' \
         ORDER BY table_name, ordinal_position",
    )
    .fetch_all(&mut *snapshot)
    .await?;
    let names: Vec<String> = sqlx::query_scalar(
        "SELECT table_name::text FROM information_schema.tables \
         WHERE table_schema='inventory' AND table_type='BASE TABLE' ORDER BY table_name",
    )
    .fetch_all(&mut *snapshot)
    .await?;
    let mut tables = Vec::with_capacity(names.len());
    for name in names {
        let quoted = name.replace('"', "\"\"");
        let mut query = sqlx::QueryBuilder::<sqlx::Postgres>::new(format!(
            "SELECT to_jsonb(r)::text FROM inventory.\"{quoted}\" AS r ORDER BY 1"
        ));
        let rows = query.build_query_scalar().fetch_all(&mut *snapshot).await?;
        tables.push((name, rows));
    }
    snapshot.commit().await?;
    Ok(DurableState { schema, tables })
}
