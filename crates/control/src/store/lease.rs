use sqlx::{Postgres, Row, Transaction};

use super::{ControlStore, Lease};
use crate::{Error, Id, JobState, Result};

impl ControlStore {
    /// Acquiring an expired owner also recovers its one running job atomically.
    /// Recovery is at-least-once: the inventory work queue supplies page fences.
    pub async fn acquire(&self) -> Result<Lease> {
        let mut tx = self.pool.begin().await?;
        let row = sqlx::query("SELECT owner,epoch,lease_until > clock_timestamp() AS live FROM inventory.fleet_control_services WHERE name=$1 FOR UPDATE")
            .bind(self.name.as_str()).fetch_one(&mut *tx).await?;
        // The query can have waited on a row lock. Recheck database time after
        // acquiring it rather than trusting the query's pre-wait expression.
        let live: bool = sqlx::query_scalar("SELECT COALESCE(lease_until > clock_timestamp(),false) FROM inventory.fleet_control_services WHERE name=$1")
            .bind(self.name.as_str()).fetch_one(&mut *tx).await?;
        if live {
            return Err(Error::Busy);
        }
        let epoch = row
            .try_get::<i64, _>("epoch")?
            .checked_add(1)
            .ok_or(Error::Invalid("owner epoch exhausted"))?;
        let owner = Id::new();
        sqlx::query("UPDATE inventory.fleet_control_services SET owner=$2,epoch=$3,lease_until=clock_timestamp()+($4::bigint*interval '1 millisecond'),accepting=true WHERE name=$1")
            .bind(self.name.as_str()).bind(owner.as_str()).bind(epoch).bind(i64::from(self.options.spec().lease_ms))
            .execute(&mut *tx).await?;
        self.recover(&mut tx).await?;
        tx.commit().await?;
        Ok(Lease {
            name: self.name.clone(),
            owner,
            epoch,
        })
    }

    pub async fn renew(&self, lease: &Lease) -> Result<()> {
        let mut tx = self.pool.begin().await?;
        self.fence(&mut tx, lease).await?;
        sqlx::query("UPDATE inventory.fleet_control_services SET lease_until=clock_timestamp()+($2::bigint*interval '1 millisecond') WHERE name=$1")
            .bind(self.name.as_str()).bind(i64::from(self.options.spec().lease_ms)).execute(&mut *tx).await?;
        tx.commit().await?;
        Ok(())
    }

    /// A drained service retains queued jobs for the next same-contract owner.
    pub async fn drain(&self, lease: &Lease) -> Result<()> {
        let mut tx = self.pool.begin().await?;
        self.fence(&mut tx, lease).await?;
        sqlx::query("UPDATE inventory.fleet_control_services SET accepting=false WHERE name=$1")
            .bind(self.name.as_str())
            .execute(&mut *tx)
            .await?;
        tx.commit().await?;
        Ok(())
    }

    pub async fn release(&self, lease: &Lease) -> Result<()> {
        let changed = sqlx::query("UPDATE inventory.fleet_control_services SET owner=NULL,lease_until=NULL,accepting=false WHERE name=$1 AND owner=$2 AND epoch=$3")
            .bind(self.name.as_str()).bind(lease.owner.as_str()).bind(lease.epoch).execute(&self.pool).await?;
        if changed.rows_affected() != 1 {
            return Err(Error::LeaseLost);
        }
        Ok(())
    }

    pub(super) async fn fence(
        &self,
        tx: &mut Transaction<'_, Postgres>,
        lease: &Lease,
    ) -> Result<()> {
        if lease.name != self.name {
            return Err(Error::LeaseLost);
        }
        let exists: Option<i64> = sqlx::query_scalar(
            "SELECT epoch FROM inventory.fleet_control_services WHERE name=$1 FOR UPDATE",
        )
        .bind(self.name.as_str())
        .fetch_optional(&mut **tx)
        .await?;
        if exists != Some(lease.epoch) {
            return Err(Error::LeaseLost);
        }
        let live: bool = sqlx::query_scalar("SELECT COALESCE(owner=$2 AND epoch=$3 AND lease_until > clock_timestamp(),false) FROM inventory.fleet_control_services WHERE name=$1")
            .bind(self.name.as_str()).bind(lease.owner.as_str()).bind(lease.epoch).fetch_one(&mut **tx).await?;
        if !live {
            return Err(Error::LeaseLost);
        }
        Ok(())
    }

    async fn recover(&self, tx: &mut Transaction<'_, Postgres>) -> Result<()> {
        let row = sqlx::query("SELECT id,attempt,cancellation_requested FROM inventory.fleet_control_jobs WHERE service=$1 AND state=1 FOR UPDATE")
            .bind(self.name.as_str()).fetch_optional(&mut **tx).await?;
        let Some(row) = row else {
            return Ok(());
        };
        let id: String = row.try_get("id")?;
        let attempt: i16 = row.try_get("attempt")?;
        let cancelled: bool = row.try_get("cancellation_requested")?;
        let (state, kind, code) = if cancelled {
            (
                JobState::Cancelled,
                "recovered_cancelled",
                Some("cancelled"),
            )
        } else if attempt >= i16::from(self.options.spec().max_attempts) {
            (
                JobState::Failed,
                "recovery_exhausted",
                Some("recovery_exhausted"),
            )
        } else {
            (JobState::Queued, "recovered", Some("worker_lost"))
        };
        sqlx::query("UPDATE inventory.fleet_control_jobs SET state=$3,owner=NULL,owner_epoch=NULL,error_code=$4,finished_ms=CASE WHEN $3>=2 THEN (extract(epoch FROM clock_timestamp())*1000)::bigint ELSE NULL END WHERE service=$1 AND id=$2")
            .bind(self.name.as_str()).bind(&id).bind(state.code()).bind(code).execute(&mut **tx).await?;
        self.event(tx, &id, kind, attempt).await
    }

    pub(super) async fn event(
        &self,
        tx: &mut Transaction<'_, Postgres>,
        job: &str,
        kind: &str,
        attempt: i16,
    ) -> Result<()> {
        sqlx::query("INSERT INTO inventory.fleet_control_events(service,job,kind,attempt) VALUES($1,$2,$3,$4)")
            .bind(self.name.as_str()).bind(job).bind(kind).bind(attempt).execute(&mut **tx).await?;
        Ok(())
    }
}
