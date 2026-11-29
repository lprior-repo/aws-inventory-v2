use sqlx::{Row, postgres::PgRow};

use crate::{Error, Id, Job, JobState, Result};

// Deliberately excludes report bytea from ordinary status/page queries.
macro_rules! job_sql {
    ($before:literal, $after:literal) => {
        concat!($before, "id,sequence,idempotency_key,label,state,attempt,cancellation_requested,submitted_ms,started_ms,finished_ms,error_code,report_bytes", $after)
    };
}
pub(super) use job_sql;

pub(super) fn job(row: &PgRow) -> Result<Job> {
    Ok(Job {
        id: Id::parse(row.try_get("id")?)?,
        sequence: row.try_get("sequence")?,
        idempotency_key: Id::parse(row.try_get("idempotency_key")?)?,
        label: row.try_get("label")?,
        state: JobState::from_code(row.try_get("state")?)?,
        attempt: u8::try_from(row.try_get::<i16, _>("attempt")?)
            .map_err(|_| Error::Protocol("stored attempt"))?,
        cancellation_requested: row.try_get("cancellation_requested")?,
        submitted_ms: row.try_get("submitted_ms")?,
        started_ms: row.try_get("started_ms")?,
        finished_ms: row.try_get("finished_ms")?,
        error_code: row.try_get("error_code")?,
        report_bytes: u32::try_from(row.try_get::<i32, _>("report_bytes")?)
            .map_err(|_| Error::Protocol("stored report bytes"))?,
    })
}
