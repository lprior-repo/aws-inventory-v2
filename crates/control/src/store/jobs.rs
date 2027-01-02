use sqlx::{Postgres, Row, Transaction};

use super::{
    Claim, ClaimProgress, ControlStore, Lease,
    admission::{Admission, AdmissionInput, admission_decision},
    rows,
};
use crate::{Error, Id, Job, JobState, Report, Result, model};

impl ControlStore {
    pub async fn submit(&self, lease: &Lease, key: &Id, label: &str) -> Result<(Job, bool)> {
        model::validate_label(label)?;
        let mut tx = self.pool.begin().await?;
        self.fence(&mut tx, lease).await?;
        let sql = rows::job_sql!(
            "SELECT ",
            " FROM inventory.fleet_control_jobs WHERE service=$1 AND idempotency_key=$2"
        );
        if let Some(row) = sqlx::query(sql)
            .bind(self.name.as_str())
            .bind(key.as_str())
            .fetch_optional(&mut *tx)
            .await?
        {
            let job = rows::job(&row)?;
            if job.label != label {
                return Err(Error::Invalid(
                    "idempotency key reused with different input",
                ));
            }
            tx.commit().await?;
            return Ok((job, true));
        }
        self.admit(&mut tx).await?;
        let id = Id::new();
        let next_sql = rows::job_sql!(
            "INSERT INTO inventory.fleet_control_jobs(service,id,idempotency_key,label,state) VALUES($1,$2,$3,$4,0) RETURNING ",
            ""
        );
        let row = sqlx::query(next_sql)
            .bind(self.name.as_str())
            .bind(id.as_str())
            .bind(key.as_str())
            .bind(label)
            .fetch_one(&mut *tx)
            .await?;
        let job = rows::job(&row)?;
        self.event(&mut tx, id.as_str(), "submitted", 0).await?;
        tx.commit().await?;
        Ok((job, false))
    }

    async fn admit(&self, tx: &mut Transaction<'_, Postgres>) -> Result<()> {
        let row = sqlx::query(
            "SELECT s.accepting, count(j.sequence) FILTER (WHERE j.state<2) AS pending, count(j.sequence) AS retained, COALESCE(bool_or(j.state>=2),false) AS terminal_available FROM inventory.fleet_control_services s LEFT JOIN inventory.fleet_control_jobs j ON j.service=s.name WHERE s.name=$1 GROUP BY s.accepting",
        )
        .bind(self.name.as_str())
        .fetch_one(&mut **tx)
        .await?;
        let accepting: bool = row.try_get("accepting")?;
        let pending: i64 = row.try_get("pending")?;
        let retained: i64 = row.try_get("retained")?;
        let terminal_available: bool = row.try_get("terminal_available")?;
        let decision = admission_decision(&AdmissionInput {
            accepting,
            pending,
            retained,
            queue_capacity: i64::from(self.options.spec().queue_capacity),
            retained_bound: i64::from(self.options.spec().retained_jobs),
            terminal_available,
        })?;
        if decision == Admission::EvictOldestTerminal {
            let removed = sqlx::query("DELETE FROM inventory.fleet_control_jobs WHERE sequence=(SELECT sequence FROM inventory.fleet_control_jobs WHERE service=$1 AND state>=2 ORDER BY sequence LIMIT 1)")
                .bind(self.name.as_str()).execute(&mut **tx).await?.rows_affected();
            if removed != 1 {
                return Err(Error::QueueFull);
            }
        }
        Ok(())
    }

    pub async fn claim(&self, lease: &Lease) -> Result<Option<Claim>> {
        match self.claim_progress(lease).await? {
            ClaimProgress::Claimed(claim) => Ok(Some(claim)),
            ClaimProgress::Retired | ClaimProgress::Idle => Ok(None),
        }
    }

    pub async fn claim_progress(&self, lease: &Lease) -> Result<ClaimProgress> {
        let mut tx = self.pool.begin().await?;
        let (accepting, running) = self.claim_state(&mut tx, lease).await?;
        if !accepting {
            return Err(Error::Draining);
        }
        if running {
            return Err(Error::Busy);
        }
        if self.retire_exhausted(&mut tx).await? {
            tx.commit().await?;
            return Ok(ClaimProgress::Retired);
        }
        let sql = rows::job_sql!(
            "UPDATE inventory.fleet_control_jobs SET state=1,attempt=attempt+1,owner=$2,owner_epoch=$3,started_ms=(extract(epoch FROM clock_timestamp())*1000)::bigint,error_code=NULL WHERE sequence=(SELECT sequence FROM inventory.fleet_control_jobs WHERE service=$1 AND state=0 ORDER BY sequence LIMIT 1 FOR UPDATE) RETURNING ",
            ""
        );
        let row = sqlx::query(sql)
            .bind(self.name.as_str())
            .bind(lease.owner.as_str())
            .bind(lease.epoch)
            .fetch_optional(&mut *tx)
            .await?;
        let Some(present_row) = row else {
            tx.commit().await?;
            return Ok(ClaimProgress::Idle);
        };
        let job = rows::job(&present_row)?;
        self.event(&mut tx, job.id.as_str(), "started", i16::from(job.attempt))
            .await?;
        tx.commit().await?;
        Ok(ClaimProgress::Claimed(Claim {
            job,
            owner: lease.owner.clone(),
            epoch: lease.epoch,
        }))
    }

    async fn claim_state(
        &self,
        tx: &mut Transaction<'_, Postgres>,
        lease: &Lease,
    ) -> Result<(bool, bool)> {
        if lease.name != self.name {
            return Err(Error::LeaseLost);
        }
        // Lock and validate the service row first so the EXISTS subquery below runs on a fresh
        // READ COMMITTED snapshot after the row lock is held (PostgreSQL EvalPlanQual would
        // otherwise evaluate scalar subqueries against the pre-wait snapshot).
        let service = sqlx::query(
            "SELECT COALESCE(owner=$2 AND epoch=$3 AND lease_until > clock_timestamp(),false) AS live, accepting FROM inventory.fleet_control_services WHERE name=$1 FOR UPDATE",
        )
        .bind(self.name.as_str())
        .bind(lease.owner.as_str())
        .bind(lease.epoch)
        .fetch_optional(&mut **tx)
        .await?
        .ok_or(Error::LeaseLost)?;
        if !service.try_get::<bool, _>("live")? {
            return Err(Error::LeaseLost);
        }
        let accepting: bool = service.try_get("accepting")?;
        if !accepting {
            return Ok((false, false));
        }
        let running: bool = sqlx::query_scalar(
            "SELECT EXISTS(SELECT 1 FROM inventory.fleet_control_jobs WHERE service=$1 AND state=1)",
        )
        .bind(self.name.as_str())
        .fetch_one(&mut **tx)
        .await?;
        Ok((accepting, running))
    }

    async fn retire_exhausted(&self, tx: &mut Transaction<'_, Postgres>) -> Result<bool> {
        let row=sqlx::query("UPDATE inventory.fleet_control_jobs SET state=5,finished_ms=GREATEST(started_ms,(extract(epoch FROM clock_timestamp())*1000)::bigint),error_code='recovery_exhausted' WHERE sequence=(SELECT sequence FROM inventory.fleet_control_jobs WHERE service=$1 AND state=0 AND attempt>=$2 ORDER BY sequence LIMIT 1) RETURNING id,attempt")
            .bind(self.name.as_str()).bind(i16::from(self.options.spec().max_attempts)).fetch_optional(&mut **tx).await?;
        let Some(present_row) = row else {
            return Ok(false);
        };
        self.event(
            tx,
            present_row.try_get("id")?,
            "recovery_exhausted",
            present_row.try_get("attempt")?,
        )
        .await?;
        Ok(true)
    }

    pub async fn finish(
        &self,
        lease: &Lease,
        claim: &Claim,
        outcome: JobState,
        code: Option<&str>,
        report: Option<&Report>,
    ) -> Result<Job> {
        if !outcome.terminal() || !code.is_none_or(valid_error_code) {
            return Err(Error::Invalid("completion state or error code"));
        }
        let report_length = report.map_or(0, |r| r.bytes().len());
        if report_length
            > usize::try_from(self.options.spec().report_bytes).map_err(|_| Error::ReportLimit)?
        {
            return Err(Error::ReportLimit);
        }
        let mut tx = self.pool.begin().await?;
        self.fence(&mut tx, lease).await?;
        if claim.owner != lease.owner || claim.epoch != lease.epoch {
            return Err(Error::LeaseLost);
        }
        let sql = rows::job_sql!(
            "UPDATE inventory.fleet_control_jobs SET state=CASE WHEN cancellation_requested THEN 4 ELSE $6 END,owner=NULL,owner_epoch=NULL,finished_ms=GREATEST(started_ms,(extract(epoch FROM clock_timestamp())*1000)::bigint),error_code=CASE WHEN cancellation_requested THEN 'cancelled' ELSE $7 END,report=CASE WHEN cancellation_requested AND $6<>4 THEN NULL ELSE $8 END,
            report_hash=CASE WHEN cancellation_requested AND $6<>4 THEN NULL ELSE $9 END,
            report_bytes=CASE WHEN cancellation_requested AND $6<>4 THEN 0 ELSE $10 END,
            report_format=CASE WHEN cancellation_requested AND $6<>4 THEN 1 ELSE $11 END WHERE service=$1 AND id=$2 AND state=1 AND owner=$3 AND owner_epoch=$4 AND attempt=$5 RETURNING ",
            ""
        );
        let row = sqlx::query(sql)
            .bind(self.name.as_str())
            .bind(claim.job.id.as_str())
            .bind(claim.owner.as_str())
            .bind(claim.epoch)
            .bind(i16::from(claim.job.attempt))
            .bind(outcome.code())
            .bind(code)
            .bind(report.map(Report::bytes))
            .bind(report.map(|r| r.sha256().as_slice()))
            .bind(i32::try_from(report_length).map_err(|_| Error::ReportLimit)?)
            .bind(report.map_or(1, |r| r.format().code()))
            .fetch_optional(&mut *tx)
            .await?
            .ok_or(Error::LeaseLost)?;
        let job = rows::job(&row)?;
        self.event(
            &mut tx,
            job.id.as_str(),
            terminal_event(job.state),
            i16::from(job.attempt),
        )
        .await?;
        tx.commit().await?;
        Ok(job)
    }

    pub async fn cancel(&self, lease: &Lease, id: &Id) -> Result<Job> {
        let mut tx = self.pool.begin().await?;
        self.fence(&mut tx, lease).await?;
        let sql = rows::job_sql!(
            "SELECT ",
            " FROM inventory.fleet_control_jobs WHERE service=$1 AND id=$2 FOR UPDATE"
        );
        let row = sqlx::query(sql)
            .bind(self.name.as_str())
            .bind(id.as_str())
            .fetch_optional(&mut *tx)
            .await?
            .ok_or(Error::NotFound)?;
        let before = rows::job(&row)?;
        if before.state.terminal() || before.cancellation_requested {
            tx.commit().await?;
            return Ok(before);
        }
        let next_sql = rows::job_sql!(
            "UPDATE inventory.fleet_control_jobs SET cancellation_requested=true,state=CASE WHEN state=0 THEN 4 ELSE state END,finished_ms=CASE WHEN state=0 THEN GREATEST(started_ms,(extract(epoch FROM clock_timestamp())*1000)::bigint) ELSE finished_ms END,error_code=CASE WHEN state=0 THEN 'cancelled' ELSE error_code END WHERE service=$1 AND id=$2 RETURNING ",
            ""
        );
        let next_row = sqlx::query(next_sql)
            .bind(self.name.as_str())
            .bind(id.as_str())
            .fetch_one(&mut *tx)
            .await?;
        let job = rows::job(&next_row)?;
        self.event(
            &mut tx,
            id.as_str(),
            "cancel_requested",
            i16::from(job.attempt),
        )
        .await?;
        tx.commit().await?;
        Ok(job)
    }

    pub async fn cancellation_requested(&self, claim: &Claim) -> Result<bool> {
        let value: Option<bool> = sqlx::query_scalar("SELECT j.cancellation_requested FROM inventory.fleet_control_jobs j JOIN inventory.fleet_control_services s ON s.name=j.service AND s.owner=j.owner AND s.epoch=j.owner_epoch AND s.lease_until>clock_timestamp() WHERE j.service=$1 AND j.id=$2 AND j.state=1 AND j.owner=$3 AND j.owner_epoch=$4 AND j.attempt=$5")
            .bind(self.name.as_str()).bind(claim.job.id.as_str()).bind(claim.owner.as_str()).bind(claim.epoch).bind(i16::from(claim.job.attempt)).fetch_optional(&self.pool).await?;
        value.ok_or(Error::LeaseLost)
    }

    pub async fn prune(&self, lease: &Lease, through: i64, limit: u16) -> Result<u64> {
        model::validate_page(through, limit)?;
        let mut tx = self.pool.begin().await?;
        self.fence(&mut tx, lease).await?;
        let removed = sqlx::query("DELETE FROM inventory.fleet_control_jobs WHERE sequence IN (SELECT sequence FROM inventory.fleet_control_jobs WHERE service=$1 AND state>=2 AND sequence<=$2 ORDER BY sequence LIMIT $3)")
            .bind(self.name.as_str()).bind(through).bind(i64::from(limit)).execute(&mut *tx).await?.rows_affected();
        tx.commit().await?;
        Ok(removed)
    }
}

fn valid_error_code(code: &str) -> bool {
    (1..=64).contains(&code.len())
        && code
            .bytes()
            .all(|byte| byte.is_ascii_alphanumeric() || byte == b'_')
}

const fn terminal_event(state: JobState) -> &'static str {
    match state {
        JobState::Complete => "completed",
        JobState::Partial => "partial",
        JobState::Cancelled => "cancelled",
        JobState::Failed => "failed",
        JobState::Queued | JobState::Running => "invalid_completion",
    }
}

#[cfg(test)]
mod tests {
    use super::valid_error_code;

    #[test]
    fn error_codes_hold_one_to_sixty_four_identifier_bytes() {
        assert!(!valid_error_code(""));
        assert!(valid_error_code("a"));
        assert!(valid_error_code(&"x".repeat(64)));
        assert!(!valid_error_code(&"x".repeat(65)));
        assert!(!valid_error_code("sweep failed"));
    }
}
