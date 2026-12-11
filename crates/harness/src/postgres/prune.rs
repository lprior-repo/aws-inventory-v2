use futures_util::{StreamExt, TryStreamExt, stream};

use super::{bounded, database, names};
use crate::HarnessError;

const PRUNE_LIMIT: usize = 256;
/// PostgreSQL SQLSTATE `object_in_use`: the database still has live backends.
const OBJECT_IN_USE: &str = "55006";

pub async fn prune(admin_url: &str, older_than_seconds: u64) -> Result<usize, HarnessError> {
    let now = u64::from(names::now()?);
    let mut connection = database::connect(admin_url).await?;
    let candidates: Vec<String> = bounded(async {
        Ok(sqlx::query_scalar(
            "SELECT datname::text FROM pg_database WHERE starts_with(datname, 'inv_t_') ORDER BY datname LIMIT 257",
        ).fetch_all(&mut connection).await?)
    }).await?;
    drop(connection);
    if candidates.len() > PRUNE_LIMIT {
        return Err(HarnessError::invalid(
            "more than 256 test databases; prune manually before retrying",
        ));
    }
    stream::iter(
        candidates
            .into_iter()
            .filter(|name| is_old(name, now, older_than_seconds)),
    )
    .map(Ok::<_, HarnessError>)
    .try_fold(0usize, |count, name| async move {
        match database::drop_database(admin_url, &name, database::DropMode::Unused).await {
            Ok(()) => Ok(count.saturating_add(1)),
            Err(error) if in_use(&error) => Ok(count),
            Err(error) => Err(error),
        }
    })
    .await
}

/// A database another process still holds open is not stale; prune leaves it.
fn in_use(error: &HarnessError) -> bool {
    let HarnessError::Sqlx(sqlx::Error::Database(error)) = error else {
        return false;
    };
    error.code().is_some_and(|code| code == OBJECT_IN_USE)
}

fn is_old(name: &str, now: u64, age: u64) -> bool {
    names::created_at(name).is_some_and(|created| {
        now.checked_sub(u64::from(created))
            .is_some_and(|elapsed| elapsed > age)
    })
}
