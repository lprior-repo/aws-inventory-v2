use anyhow::{Context, Result, ensure};
use inventory_core::catalog::{
    Catalog,
    runtime::{RuntimeCatalog, kinds_without_tag_source},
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
}
