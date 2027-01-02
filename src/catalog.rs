use anyhow::{Context, Result, ensure};
use inventory_core::catalog::{
    Catalog,
    runtime::{RuntimeCatalog, kinds_without_tag_source, stored_kinds_without_tag_source},
};
use serde_json::{Value, json};
use std::{fs::File, io::Read, path::Path};

#[cfg(feature = "sweep")]
pub mod costs;

const EMBEDDED: &[u8] = include_bytes!("../catalog/aws-api.catalog");

#[must_use]
pub fn embedded() -> &'static [u8] {
    EMBEDDED
}

pub fn read_catalog(path: &Path) -> Result<Vec<u8>> {
    read_bounded(path, inventory_core::catalog::MAX_CATALOG_BYTES)
        .with_context(|| format!("reading catalog {}", path.display()))
}

pub fn open_regular(path: &Path) -> Result<File> {
    open_input(path, true)
}

pub fn open_query_file(path: &Path) -> Result<File> {
    open_input(path, false)
}

fn open_input(path: &Path, follow_links: bool) -> Result<File> {
    let mut options = File::options();
    options.read(true);
    #[cfg(unix)]
    {
        use std::os::unix::fs::OpenOptionsExt;
        let nofollow = if follow_links { 0 } else { libc::O_NOFOLLOW };
        options.custom_flags(libc::O_NONBLOCK | libc::O_NOCTTY | nofollow);
    }
    #[cfg(not(unix))]
    if !follow_links {
        ensure!(
            !path.symlink_metadata()?.is_symlink(),
            "query file must not be a link"
        );
    }
    let file = options
        .open(path)
        .with_context(|| format!("opening {}", path.display()))?;
    ensure!(
        file.metadata()
            .with_context(|| format!("inspecting {}", path.display()))?
            .is_file(),
        "{} is not a regular file",
        path.display()
    );
    Ok(file)
}

pub fn read_bounded(path: &Path, maximum: usize) -> Result<Vec<u8>> {
    let file = open_regular(path)?;
    let mut bytes = Vec::new();
    file.take(u64::try_from(maximum)?.saturating_add(1))
        .read_to_end(&mut bytes)?;
    ensure!(
        bytes.len() <= maximum,
        "{} exceeds its {maximum}-byte bound",
        path.display()
    );
    Ok(bytes)
}

pub fn render_models() -> Result<String> {
    Ok(Catalog::open(EMBEDDED)?.counts()?.render()?)
}

pub fn tag_source_report() -> Result<Value> {
    let catalog = RuntimeCatalog::from_bytes(EMBEDDED)?;
    let missing = kinds_without_tag_source(&catalog);
    let kinds: Vec<&str> = missing.iter().map(|kind| kind.as_str()).collect();
    Ok(json!({"kinds_without_tag_source": kinds}))
}

pub fn stored_tag_source_report(
    catalog_bytes: &[u8],
    stored_kinds: &[String],
) -> Result<Value> {
    let catalog = RuntimeCatalog::from_bytes(catalog_bytes)?;
    let unsourced = stored_kinds_without_tag_source(
        &catalog,
        stored_kinds.iter().map(String::as_str),
    );
    Ok(json!({
        "stored_kinds_without_tag_source": unsourced,
        "status": if unsourced.is_empty() { "ok" } else { "partial" },
    }))
}

pub async fn stored_tag_source_check(
    database: Option<&str>,
    database_env: Option<&str>,
) -> Result<Value> {
    let url = match database {
        Some(url) => url.to_owned(),
        None => {
            let variable = database_env.unwrap_or("INVENTORY_READER_DATABASE_URL");
            std::env::var(variable)
                .with_context(|| format!("set {variable} to a PostgreSQL reader URL"))?
        }
    };
    let database = inventory_read::pg::Database::open(&url).await?;
    let mut snapshot = database.snapshot().await?;
    let result: Result<Value> = async {
        let catalog = snapshot
            .reviewed_catalog()
            .await?
            .ok_or_else(|| anyhow::anyhow!("the inventory has no reviewed catalog"))?;
        let stored_kinds = snapshot.stored_kinds().await?;
        stored_tag_source_report(&catalog, &stored_kinds)
    }
    .await;
    let finish = snapshot.finish().await.map_err(anyhow::Error::from);
    match (result, finish) {
        (Ok(value), Ok(())) => Ok(value),
        (Ok(_), Err(error)) => Err(error),
        (Err(error), Ok(())) => Err(error),
        (Err(error), Err(cleanup)) => {
            tracing::warn!(%cleanup, "cleanup also failed");
            Err(error)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn unsourced() -> Result<Vec<String>> {
        let value = tag_source_report()?;
        Ok(serde_json::from_value(
            value
                .get("kinds_without_tag_source")
                .cloned()
                .unwrap_or(serde_json::Value::Null),
        )?)
    }

    #[test]
    fn acm_certificate_is_sourced_by_its_list_tags_endpoint() -> Result<()> {
        let catalog = RuntimeCatalog::from_bytes(EMBEDDED)?;
        assert!(
            catalog
                .schemas()
                .iter()
                .any(|schema| schema.kind().as_str() == "AWS::CertificateManager::Certificate"),
            "precondition: the ACM certificate kind is in the compiled catalog"
        );
        let kinds = unsourced()?;
        assert!(
            !kinds
                .iter()
                .any(|kind| kind == "AWS::CertificateManager::Certificate"),
            "ACM certificate is sourced via ListTagsForCertificate"
        );
        Ok(())
    }

    #[test]
    fn read_bounded_refuses_a_directory() -> Result<()> {
        let dir = tempfile::tempdir()?;
        assert!(read_bounded(dir.path(), 1024).is_err());
        Ok(())
    }

    #[cfg(unix)]
    #[test]
    fn read_bounded_refuses_a_fifo_without_blocking() -> Result<()> {
        let dir = tempfile::tempdir()?;
        let fifo = dir.path().join("pipe");
        let status = std::process::Command::new("mkfifo").arg(&fifo).status()?;
        ensure!(status.success(), "mkfifo failed");
        assert!(read_bounded(&fifo, 1024).is_err());
        Ok(())
    }

    #[test]
    fn kind_without_any_tag_call_is_reported() -> Result<()> {
        let kinds = unsourced()?;
        assert!(
            kinds
                .iter()
                .any(|kind| kind == "AWS::ACMPCA::CertificateAuthority"),
            "ACM PCA ListTags has no approved binding, so no tag source reaches it"
        );
        Ok(())
    }

    fn stored(kinds: &[&str]) -> Vec<String> {
        kinds.iter().map(|kind| (*kind).to_owned()).collect()
    }

    fn stored_unsourced(kinds: &[&str]) -> Result<Value> {
        stored_tag_source_report(EMBEDDED, &stored(kinds))
    }

    #[test]
    fn a_stored_kind_without_a_tag_source_fails_the_check() -> Result<()> {
        let report = stored_unsourced(&["AWS::Lambda::Function", "AWS::EC2::Instance"])?;
        assert_eq!(report.get("status").and_then(Value::as_str), Some("partial"));
        let kinds: Vec<String> = serde_json::from_value(
            report
                .get("stored_kinds_without_tag_source")
                .cloned()
                .unwrap_or(Value::Null),
        )?;
        assert_eq!(kinds, ["AWS::Lambda::Function"]);
        Ok(())
    }

    #[test]
    fn stored_kinds_with_tag_sources_pass_the_check() -> Result<()> {
        let report = stored_unsourced(&["AWS::EC2::Instance", "AWS::IAM::Role"])?;
        assert_eq!(report.get("status").and_then(Value::as_str), Some("ok"));
        let kinds: Vec<String> = serde_json::from_value(
            report
                .get("stored_kinds_without_tag_source")
                .cloned()
                .unwrap_or(Value::Null),
        )?;
        assert!(kinds.is_empty(), "unexpected unsourced kinds: {kinds:?}");
        Ok(())
    }

    #[test]
    fn a_stored_kind_missing_from_the_catalog_fails_the_check() -> Result<()> {
        let report = stored_unsourced(&["AWS::Retired::Thing"])?;
        assert_eq!(report.get("status").and_then(Value::as_str), Some("partial"));
        let kinds: Vec<String> = serde_json::from_value(
            report
                .get("stored_kinds_without_tag_source")
                .cloned()
                .unwrap_or(Value::Null),
        )?;
        assert_eq!(kinds, ["AWS::Retired::Thing"]);
        Ok(())
    }

    #[test]
    fn an_unsourced_catalog_schema_that_is_not_stored_does_not_fail_the_check() -> Result<()> {
        let report = stored_unsourced(&["AWS::EC2::Instance"])?;
        assert_eq!(report.get("status").and_then(Value::as_str), Some("ok"));
        Ok(())
    }
}
