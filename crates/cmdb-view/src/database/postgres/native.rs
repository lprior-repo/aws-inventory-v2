mod batch;
mod scan;

use super::*;
use crate::database::native::{
    NativeFilter, NativeReadContract, NativeReadError, NativeReadOptions,
};

impl Database {
    pub(in crate::database) async fn close(&self) {
        self.pool.close().await;
    }

    pub(in crate::database) async fn native_snapshot(
        &self,
        options: NativeReadOptions,
    ) -> Result<(Snapshot, NativeReadContract), NativeReadError> {
        let mut tx = self.pool.begin().await?;
        sqlx::query("SET TRANSACTION ISOLATION LEVEL REPEATABLE READ READ ONLY")
            .execute(&mut *tx)
            .await?;
        sqlx::query("SELECT set_config('statement_timeout',$1,true),set_config('idle_in_transaction_session_timeout',$2,true),set_config('transaction_timeout',$2,true)")
            .bind(format!("{}ms", options.statement_timeout.as_millis()))
            .bind(format!("{}ms", options.max_snapshot_age.as_millis()))
            .execute(&mut *tx).await?;
        let contract = contract(&mut tx).await?;
        Ok((
            Snapshot {
                tx,
                tables: BTreeMap::new(),
            },
            contract,
        ))
    }
}

async fn contract(
    tx: &mut Transaction<'_, Postgres>,
) -> Result<NativeReadContract, NativeReadError> {
    let row = sqlx::query("SELECT d.datname,d.oid::bigint AS database_oid,d.datcollate,d.datcollversion,d.datlocprovider::text AS collation_provider,d.datlocale,pg_database_collation_actual_version(d.oid) AS actual_collation_version,substring(m.value from 1 for 33) AS catalog_digest,current_setting('server_version_num')::integer AS server_version FROM pg_database d CROSS JOIN inventory.metadata m WHERE d.datname=current_database() AND m.key='catalog_digest'")
        .fetch_optional(&mut **tx).await?.ok_or(NativeReadError::Contract)?;
    let digest: Vec<u8> = row.try_get("catalog_digest")?;
    if row.try_get::<i32, _>("server_version")? < 180_000 {
        return Err(NativeReadError::Contract);
    }
    Ok(NativeReadContract {
        endpoint_host: String::new(),
        endpoint_port: 0,
        catalog_digest: digest.try_into().map_err(|_| NativeReadError::Contract)?,
        database_name: row.try_get("datname")?,
        database_oid: u32::try_from(row.try_get::<i64, _>("database_oid")?)
            .map_err(|_| NativeReadError::Contract)?,
        collation: row.try_get("datcollate")?,
        collation_version: row.try_get("datcollversion")?,
        collation_provider: row.try_get("collation_provider")?,
        locale: row.try_get("datlocale")?,
        actual_collation_version: row.try_get("actual_collation_version")?,
    })
}

impl Snapshot {
    pub(in crate::database) async fn native_detail(
        &mut self,
        filter: &NativeFilter,
        key: &ResourceKey,
        max_bytes: usize,
    ) -> Result<Option<StoredResource>, NativeReadError> {
        if !scan::contains(&mut self.tx, filter, key).await? {
            return Ok(None);
        }
        let table = queries::table_for(self, key.kind.as_str()).await?;
        let sql = format!(
            "SELECT CASE WHEN octet_length(k.content_hash)=32 AND octet_length(r.content_hash)=32 THEN octet_length(k.record)::bigint + coalesce(octet_length(r.name),0)::bigint + octet_length(r.account) + octet_length(r.region) + octet_length(r.kind) + octet_length(r.id) + 256 + coalesce((SELECT sum(octet_length(t.tag_key)::bigint+octet_length(t.tag_value)::bigint+64) FROM (SELECT tag_key,tag_value FROM inventory.tags WHERE (account,region,kind,id)=($1,$2,$3,$4) ORDER BY tag_key COLLATE \"C\" LIMIT 1001) t),0) ELSE -1 END AS retained_bytes FROM inventory.\"{}\" k JOIN inventory.resources r ON (r.account,r.region,r.id)=(k.account,k.region,k.id) AND r.kind=$3 WHERE k.account=$1 AND k.region=$2 AND k.id=$4",
            table.as_str()
        );
        let bytes = detail_bytes(&sql, &mut self.tx, key).await?;
        if bytes > u64::try_from(max_bytes).map_err(|_| NativeReadError::ResourceBudget)? {
            return Err(NativeReadError::ResourceBudget);
        }
        let node = GraphNode {
            account: key.account.to_string(),
            region: key.region.as_str().to_owned(),
            kind: key.kind.to_string(),
            id: key.id.to_string(),
        };
        Ok(self.detail(&node).await?)
    }
}

async fn detail_bytes(
    sql: &str,
    tx: &mut Transaction<'_, Postgres>,
    key: &ResourceKey,
) -> Result<u64, NativeReadError> {
    let bounded = format!("SELECT retained_bytes::bigint AS bytes FROM ({sql}) bounded_detail");
    let bytes: i64 = sqlx::query_scalar(sqlx::AssertSqlSafe(bounded.as_str()))
        .bind(key.account.as_str())
        .bind(key.region.as_str())
        .bind(key.kind.as_str())
        .bind(key.id.as_str())
        .fetch_optional(&mut **tx)
        .await?
        .ok_or(NativeReadError::Contract)?;
    u64::try_from(bytes).map_err(|_| NativeReadError::Contract)
}
