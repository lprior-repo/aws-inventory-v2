use crate::HarnessError;

mod cleanup;
#[cfg(unix)]
pub mod command;
mod creation;
mod database;
#[cfg(unix)]
mod fixture;
mod names;
mod prune;
pub mod runtime;
pub(crate) mod worker;

pub use cleanup::{CleanupFailure, CleanupFailures};
pub use creation::application_name as creation_application_name;
#[cfg(unix)]
pub use fixture::run_fixture_command;

pub use database::{TestDatabase, url_with_credentials};
pub use prune::prune;

const URL_LIMIT: usize = 8_192;
const DATABASE_TIMEOUT: std::time::Duration = std::time::Duration::from_secs(15);

pub const NATIVE_INSTRUCTIONS: &str = "No working Podman or Docker runtime. Use a native PostgreSQL 18+ server: set INVENTORY_POSTGRES_URL to its administrative URL; or run inventory-harness postgres up, then export INVENTORY_POSTGRES_URL=\"$(inventory-harness postgres url)\".";

pub const ADMIN_URL_FILE: &str = "inventory-pg-admin-url";

pub fn admin_url() -> Result<String, HarnessError> {
    let url = admin_url_from_sources(
        std::env::var("INVENTORY_POSTGRES_URL").ok(),
        admin_url_from_file().ok(),
    )
    .ok_or_else(|| {
        HarnessError::invalid("Set INVENTORY_POSTGRES_URL to an existing PostgreSQL 18+ server's administrative URL, or run inventory-harness postgres up and inventory-harness postgres url.")
    })?;
    database::options(&url)?;
    Ok(url)
}

fn admin_url_from_sources(env_url: Option<String>, file_url: Option<String>) -> Option<String> {
    env_url.or(file_url)
}

fn admin_url_from_file() -> Result<String, std::io::Error> {
    let tmpdir = std::env::var("TMPDIR").ok().ok_or(std::io::Error::from_raw_os_error(2))?;
    admin_url_from_tmpdir(&tmpdir)
}

fn admin_url_from_tmpdir(tmpdir: &str) -> Result<String, std::io::Error> {
    let path = std::path::Path::new(tmpdir).join(ADMIN_URL_FILE);
    let url = std::fs::read_to_string(path)?;
    Ok(url.trim().to_owned())
}

async fn bounded<T>(
    future: impl Future<Output = Result<T, HarnessError>>,
) -> Result<T, HarnessError> {
    tokio::time::timeout(DATABASE_TIMEOUT, future)
        .await
        .map_err(|_| HarnessError::invalid("PostgreSQL harness operation exceeded 15 seconds"))?
}

#[cfg(test)]
mod tests;
