use sqlx::Row;

use super::{ControlStore, rows};
use sha2::Digest;

use crate::{
    ConvertedReport, Error, Event, Id, Job, Report, ReportFormat, ReportHeader, Result, Status,
    model,
};

impl ControlStore {
    pub async fn status(&self) -> Result<Status> {
        let row = sqlx::query("SELECT s.epoch,s.accepting,COALESCE((extract(epoch FROM (s.lease_until-clock_timestamp()))*1000)::bigint,0) AS remaining, (SELECT count(*) FROM inventory.fleet_control_jobs j WHERE j.service=s.name AND state=0) AS queued,(SELECT count(*) FROM inventory.fleet_control_jobs j WHERE j.service=s.name AND state=1) AS running,(SELECT count(*) FROM inventory.fleet_control_jobs j WHERE j.service=s.name) AS retained,(SELECT COALESCE(sum(report_bytes),0)::bigint FROM inventory.fleet_control_jobs j WHERE j.service=s.name) AS bytes FROM inventory.fleet_control_services s WHERE name=$1")
            .bind(self.name.as_str()).fetch_one(&self.pool).await?;
        let remaining: i64 = row.try_get("remaining")?;
        Ok(Status {
            version: crate::PROTOCOL_VERSION,
            service: self.name.clone(),
            contract: self.contract.hex(),
            owner_epoch: row.try_get("epoch")?,
            lease_remaining_ms: remaining.max(0),
            accepting: row.try_get::<bool, _>("accepting")? && remaining > 0,
            queued: count(&row, "queued")?,
            running: count(&row, "running")?,
            retained: count(&row, "retained")?,
            report_bytes: row.try_get("bytes")?,
        })
    }

    pub async fn job(&self, id: &Id) -> Result<Job> {
        let sql = rows::job_sql!(
            "SELECT ",
            " FROM inventory.fleet_control_jobs WHERE service=$1 AND id=$2"
        );
        let row = sqlx::query(sql)
            .bind(self.name.as_str())
            .bind(id.as_str())
            .fetch_optional(&self.pool)
            .await?
            .ok_or(Error::NotFound)?;
        rows::job(&row)
    }

    /// Ascending stable sequence keyset; gaps are allowed after history pruning.
    pub async fn jobs(&self, after: i64, limit: u16) -> Result<(Vec<Job>, Option<i64>)> {
        model::validate_page(after, limit)?;
        let sql = rows::job_sql!(
            "SELECT ",
            " FROM inventory.fleet_control_jobs WHERE service=$1 AND sequence>$2 ORDER BY sequence LIMIT $3"
        );
        let fetched = sqlx::query(sql)
            .bind(self.name.as_str())
            .bind(after)
            .bind(i64::from(limit).saturating_add(1))
            .fetch_all(&self.pool)
            .await?;
        let more = fetched.len() > usize::from(limit);
        let mut jobs = Vec::new();
        jobs.try_reserve_exact(fetched.len().min(usize::from(limit)))?;
        for row in fetched.iter().take(usize::from(limit)) {
            jobs.push(rows::job(row)?);
        }
        let next = more.then(|| jobs.last().map(|job| job.sequence)).flatten();
        Ok((jobs, next))
    }

    pub async fn events(&self, after: i64, limit: u16) -> Result<(Vec<Event>, Option<i64>)> {
        model::validate_page(after, limit)?;
        let fetched = sqlx::query("SELECT sequence,job,at_ms,kind,attempt FROM inventory.fleet_control_events WHERE service=$1 AND sequence>$2 ORDER BY sequence LIMIT $3")
            .bind(self.name.as_str()).bind(after).bind(i64::from(limit).saturating_add(1)).fetch_all(&self.pool).await?;
        let more = fetched.len() > usize::from(limit);
        let mut events = Vec::new();
        events.try_reserve_exact(fetched.len().min(usize::from(limit)))?;
        for row in fetched.iter().take(usize::from(limit)) {
            events.push(Event {
                sequence: row.try_get("sequence")?,
                job: Id::parse(row.try_get("job")?)?,
                at_ms: row.try_get("at_ms")?,
                kind: row.try_get("kind")?,
                attempt: u8::try_from(row.try_get::<i16, _>("attempt")?)
                    .map_err(|_| Error::Protocol("stored event attempt"))?,
            });
        }
        let next = more
            .then(|| events.last().map(|event| event.sequence))
            .flatten();
        Ok((events, next))
    }

    pub async fn report_header(&self, id: &Id) -> Result<ReportHeader> {
        let row=sqlx::query("SELECT report_bytes,report_hash,report_format FROM inventory.fleet_control_jobs WHERE service=$1 AND id=$2 AND report IS NOT NULL")
            .bind(self.name.as_str()).bind(id.as_str()).fetch_optional(&self.pool).await?.ok_or(Error::ReportUnavailable)?;
        let size = u32::try_from(row.try_get::<i32, _>("report_bytes")?)
            .map_err(|_| Error::Protocol("report length"))?;
        let hash: Vec<u8> = row.try_get("report_hash")?;
        if hash.len() != 32 {
            return Err(Error::Protocol("report hash"));
        }
        let format = ReportFormat::from_code(row.try_get::<i16, _>("report_format")?)?;
        Ok(ReportHeader {
            bytes: size,
            sha256: model::hex(&hash),
            format,
        })
    }

    /// Legacy JSON rows are converted in memory per download; the stored row is
    /// never rewritten, so concurrent readers see identical deterministic bytes
    /// and the stored digest stays authoritative.
    pub async fn convert_legacy_report(
        &self,
        id: &Id,
        header: &ReportHeader,
    ) -> Result<Option<ConvertedReport>> {
        if header.format != ReportFormat::Json {
            return Ok(None);
        }
        let bound = self.options.spec().report_bytes;
        let bound_bytes = usize::try_from(bound).map_err(|_| Error::ReportLimit)?;
        let declared: Option<i32> = sqlx::query(
            "SELECT report_bytes FROM inventory.fleet_control_jobs WHERE service=$1 AND id=$2 AND report_format=1",
        )
        .bind(self.name.as_str())
        .bind(id.as_str())
        .fetch_optional(&self.pool)
        .await
        .map_err(|_| Error::Protocol("legacy report read failed"))?
        .map(|row| row.try_get::<i32, _>("report_bytes"))
        .transpose()
        .map_err(|_| Error::Protocol("legacy report size unreadable"))?;
        let Some(declared) = declared else {
            return Ok(None);
        };
        let declared_bytes = usize::try_from(declared).map_err(|_| Error::ReportLimit)?;
        if declared_bytes > bound_bytes {
            return Err(Error::ReportLimit);
        }
        let permit = std::sync::Arc::clone(&self.conversion)
            .acquire_owned()
            .await
            .map_err(|_| Error::Task)?;
        let row = sqlx::query(
            "SELECT report, report_hash FROM inventory.fleet_control_jobs WHERE service=$1 AND id=$2 AND report_format=1",
        )
        .bind(self.name.as_str())
        .bind(id.as_str())
        .fetch_one(&self.pool)
        .await
        .map_err(|_| Error::Protocol("legacy report read failed"))?;
        let converted = tokio::task::spawn_blocking(move || {
            let _permit = permit;
            let stored: &[u8] = row
                .try_get("report")
                .map_err(|_| Error::Protocol("legacy report column unreadable"))?;
            let hash: &[u8] = row
                .try_get("report_hash")
                .map_err(|_| Error::Protocol("legacy report hash unreadable"))?;
            if declared_bytes != stored.len() {
                return Err(Error::Protocol("stored report size mismatch"));
            }
            if sha2::Sha256::digest(stored).as_slice() != hash {
                return Err(Error::Protocol("stored report digest mismatch"));
            }
            let value: serde_json::Value = serde_json::from_slice(stored)
                .map_err(|_| Error::Protocol("legacy report is not valid JSON"))?;
            Report::encode(&value, bound)
        })
        .await
        .map_err(|_| Error::Task)??;
        let header_bytes =
            u32::try_from(converted.bytes().len()).map_err(|_| Error::ReportLimit)?;
        let sha256 = model::hex(converted.sha256());
        Ok(Some(ConvertedReport {
            header: ReportHeader {
                bytes: header_bytes,
                sha256,
                format: ReportFormat::Cbor,
            },
            bytes: converted.into_bytes(),
        }))
    }

    /// PostgreSQL slices the bytea so each response buffer is at most one frame.
    /// If retention deletes the report mid-transfer, retrieval fails explicitly.
    pub async fn report_chunk(&self, id: &Id, offset: u32, length: u32) -> Result<Vec<u8>> {
        if length == 0
            || length > u32::try_from(crate::MAX_FRAME_BYTES).map_err(|_| Error::ReportLimit)?
        {
            return Err(Error::Invalid("report chunk bound"));
        }
        let start = i64::from(offset).checked_add(1).ok_or(Error::ReportLimit)?;
        let body:Option<Vec<u8>>=sqlx::query_scalar("SELECT substring(report FROM $3::integer FOR $4::integer) FROM inventory.fleet_control_jobs WHERE service=$1 AND id=$2 AND report IS NOT NULL")
            .bind(self.name.as_str()).bind(id.as_str()).bind(i32::try_from(start).map_err(|_|Error::ReportLimit)?).bind(i32::try_from(length).map_err(|_|Error::ReportLimit)?)
            .fetch_optional(&self.pool).await?;
        body.ok_or(Error::ReportUnavailable)
    }
}

fn count(row: &sqlx::postgres::PgRow, name: &str) -> Result<u32> {
    u32::try_from(row.try_get::<i64, _>(name)?).map_err(|_| Error::Protocol("stored control count"))
}
