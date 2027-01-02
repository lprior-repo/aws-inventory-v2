use super::Snapshot;
use super::scope_outcomes::SERVICE_BAD;
use crate::error::StoreError;
use crate::progress::{ScanProgress, ServiceWait};
use inventory_core::inventory::{AccountId, ServiceId};
use sqlx::Row;

const ACTIVE: &str = "SELECT s.sweep_id,s.account,s.started_at,s.ended_at,s.completed \
    FROM inventory.sweeps s \
    WHERE s.completed=0 AND s.ended_at=0 \
    ORDER BY s.started_at DESC,s.sweep_id COLLATE \"C\" DESC LIMIT 1";

const LATEST: &str = "SELECT s.sweep_id,s.account,s.started_at,s.ended_at,s.completed \
    FROM inventory.sweeps s \
    ORDER BY (s.completed=0 AND s.ended_at=0) DESC,s.started_at DESC,s.sweep_id COLLATE \"C\" DESC LIMIT 1";

const FOR_SWEEP: &str = "SELECT s.sweep_id,s.account,s.started_at,s.ended_at,s.completed \
    FROM inventory.sweeps s WHERE s.sweep_id=$1";

const FOR_ACCOUNT: &str = "SELECT s.sweep_id,s.account,s.started_at,s.ended_at,s.completed \
    FROM inventory.sweeps s WHERE s.account=$1 \
    ORDER BY (s.completed=0 AND s.ended_at=0) DESC,s.started_at DESC,s.sweep_id COLLATE \"C\" DESC LIMIT 1";

fn length_at(position: &str) -> String {
    let byte = |offset: u8| format!("get_byte(scope_key,({position})::integer-1+{offset})::bigint");
    format!(
        "({}*16777216+{}*65536+{}*256+{})",
        byte(0),
        byte(1),
        byte(2),
        byte(3)
    )
}

fn progress_query() -> String {
    format!(
        "WITH heads AS (\
             SELECT scope_key,state FROM inventory.work_queue WHERE sweep_id=$1\
         ), accounts AS (\
             SELECT h.*,octet_length(scope_key)::bigint AS n, \
                    CASE WHEN octet_length(scope_key)>=4 THEN 5 + {a} END AS p2 \
             FROM heads h\
         ), regions AS (\
             SELECT a.*,CASE WHEN a.p2+3<=a.n THEN a.p2+4+{b} END AS p3 \
             FROM accounts a\
         ), services AS (\
             SELECT r.*,CASE WHEN r.p3 IS NOT NULL AND r.p3+3<=r.n \
                    THEN r.p3+4+{c} END AS p4 \
             FROM regions r\
         ), decoded AS (\
             SELECT CASE WHEN d.p4 IS NOT NULL AND d.p4<=d.n AND NOT ({service_bad}) \
                    THEN encode(substring(d.scope_key FROM (d.p3+4)::integer \
                        FOR (d.p4-d.p3-4)::integer),'hex') \
                    END AS service,d.state \
             FROM services d\
         ), totals AS (\
             SELECT count(*) FILTER (WHERE d.state=0) AS ready, \
                    count(*) FILTER (WHERE d.state=1) AS leased, \
                    count(*) FILTER (WHERE d.state=2) AS finished, \
                    count(*) AS total, \
                    count(*) FILTER (WHERE d.service IS NULL OR d.state NOT IN (0,1,2)) AS malformed \
             FROM decoded d\
         ), pending AS (\
             SELECT d.service, \
                    count(*) FILTER (WHERE d.state=0) AS ready, \
                    count(*) FILTER (WHERE d.state=1) AS leased, \
                    count(*) FILTER (WHERE d.state=2) AS finished \
             FROM decoded d WHERE d.service IS NOT NULL \
             GROUP BY d.service \
             HAVING count(*) FILTER (WHERE d.state IN (0,1))>0\
         ), bounded AS (\
             SELECT p.*,count(*) OVER () AS waiting FROM pending p \
             ORDER BY (p.ready+p.leased) DESC,p.service COLLATE \"C\" ASC \
             LIMIT $2\
         ) \
         SELECT t.ready AS total_ready,t.leased AS total_leased,t.finished AS total_finished, \
                t.total AS total,t.malformed AS malformed, \
                b.service,b.ready,b.leased,b.finished,b.waiting AS waiting_services \
         FROM totals t LEFT JOIN bounded b ON true",
        a = length_at("1"),
        b = length_at("a.p2"),
        c = length_at("r.p3"),
        service_bad = SERVICE_BAD,
    )
}

impl Snapshot {
    pub async fn scan_progress(&mut self) -> Result<Option<ScanProgress>, StoreError> {
        let active = sqlx::query(ACTIVE).fetch_optional(&mut *self.tx).await?;
        let row = match active {
            Some(row) => Some(row),
            None => sqlx::query(LATEST).fetch_optional(&mut *self.tx).await?,
        };
        self.progress_from(row).await
    }

    pub async fn account_progress(
        &mut self,
        account: &str,
    ) -> Result<Option<ScanProgress>, StoreError> {
        AccountId::parse(account).map_err(|_| StoreError::StoredRow)?;
        let row = sqlx::query(FOR_ACCOUNT)
            .bind(account)
            .fetch_optional(&mut *self.tx)
            .await?;
        self.progress_from(row).await
    }

    pub async fn sweep_progress(&mut self, sweep_id: &str) -> Result<ScanProgress, StoreError> {
        let row = sqlx::query(FOR_SWEEP)
            .bind(sweep_id)
            .fetch_optional(&mut *self.tx)
            .await?
            .ok_or(StoreError::StoredRow)?;
        self.progress_from(Some(row))
            .await?
            .ok_or(StoreError::StoredRow)
    }

    async fn progress_from(
        &mut self,
        row: Option<sqlx::postgres::PgRow>,
    ) -> Result<Option<ScanProgress>, StoreError> {
        let Some(row) = row else {
            return Ok(None);
        };
        let sweep_id: String = row.try_get("sweep_id")?;
        let account: String = row.try_get("account")?;
        AccountId::parse(&account).map_err(|_| StoreError::StoredRow)?;
        let started_at_ms: i64 = row.try_get("started_at")?;
        let ended_raw: i64 = row.try_get("ended_at")?;
        let completed: i64 = row.try_get("completed")?;
        if started_at_ms < 0 || ended_raw < 0 || !matches!(completed, 0 | 1) {
            return Err(StoreError::StoredRow);
        }
        let rows = sqlx::query(sqlx::AssertSqlSafe(progress_query()))
            .bind(&sweep_id)
            .bind(i64::try_from(ScanProgress::MAX_SERVICES).map_err(|_| StoreError::PageLimit)?)
            .fetch_all(&mut *self.tx)
            .await?;
        let first = rows.first().ok_or(StoreError::StoredRow)?;
        let ready = unsigned(first, "total_ready")?;
        let leased = unsigned(first, "total_leased")?;
        let finished = unsigned(first, "total_finished")?;
        let total = unsigned(first, "total")?;
        if first.try_get::<i64, _>("malformed")? != 0
            || ready.saturating_add(leased).saturating_add(finished) != total
        {
            return Err(StoreError::StoredRow);
        }
        let mut waiting_services = 0_u64;
        let mut services = Vec::with_capacity(rows.len().min(ScanProgress::MAX_SERVICES));
        for row in &rows {
            let Some(hex) = row.try_get::<Option<String>, _>("service")? else {
                continue;
            };
            waiting_services = unsigned(row, "waiting_services")?;
            services.push(ServiceWait {
                service: decode_service(&hex)?,
                ready: unsigned(row, "ready")?,
                leased: unsigned(row, "leased")?,
                finished: unsigned(row, "finished")?,
            });
        }
        let wait_service = wait_service_from_services(&services);
        Ok(Some(ScanProgress {
            sweep_id,
            account,
            started_at_ms,
            ended_at_ms: (ended_raw != 0).then_some(ended_raw),
            ready,
            leased,
            finished,
            waiting_services,
            services,
            wait_service,
            wait_delay_ms: 0,
        }))
    }
}

fn wait_service_from_services(services: &[ServiceWait]) -> Option<String> {
    services.iter().find(|s| s.leased > 0).map(|s| s.service.clone())
}

fn unsigned(row: &sqlx::postgres::PgRow, column: &str) -> Result<u64, StoreError> {
    let value: i64 = row.try_get(column)?;
    u64::try_from(value).map_err(|_| StoreError::StoredRow)
}

fn decode_service(hex: &str) -> Result<String, StoreError> {
    let (pairs, rest) = hex.as_bytes().as_chunks::<2>();
    if !rest.is_empty() || hex.len() > 256 {
        return Err(StoreError::StoredRow);
    }
    let mut bytes = Vec::with_capacity(pairs.len());
    for &[first, second] in pairs {
        let high = hex_digit(first).ok_or(StoreError::StoredRow)?;
        let low = hex_digit(second).ok_or(StoreError::StoredRow)?;
        bytes.push(high.wrapping_shl(4) | low);
    }
    let text = std::str::from_utf8(&bytes).map_err(|_| StoreError::StoredRow)?;
    let service = ServiceId::parse(text).map_err(|_| StoreError::StoredRow)?;
    Ok(service.as_str().to_owned())
}

fn hex_digit(byte: u8) -> Option<u8> {
    match byte {
        b'0'..=b'9' => byte.checked_sub(b'0'),
        b'a'..=b'f' => byte.checked_sub(b'a')?.checked_add(10),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn service_hex_is_validated() {
        assert_eq!(
            decode_service("6c616d626461").ok().as_deref(),
            Some("lambda")
        );
        for invalid in ["ec2", "zz", "41", "6C616d626461", ""] {
            assert!(decode_service(invalid).is_err(), "{invalid}");
        }
    }
}
