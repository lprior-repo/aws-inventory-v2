mod bind;

use std::path::Path;

use serde_json::Value;

use crate::HarnessError;

use super::Json;
use super::files::read_toml_document;
use super::rollup::{read_ordered, write_rollup};

pub async fn run_refresh(
    root: &Path,
    emulator_summary: Option<&Path>,
) -> Result<(Json, String), HarnessError> {
    let (matrix, catalog, catalog_sha) = load_inputs(root)?;
    let matrix = match emulator_summary {
        Some(requested) => {
            bind::bind_matrix(root, requested, &matrix, &catalog, &catalog_sha).await?
        }
        None => matrix,
    };
    write_rollup(&matrix, &root.join("catalog/cloudcontrol-evidence.report"))?;
    let summary = matrix
        .get("summary")
        .cloned()
        .unwrap_or(Json::Object(Vec::new()));
    Ok((matrix, super::dumps_default(&summary.to_value())))
}

fn load_inputs(root: &Path) -> Result<(Json, Value, String), HarnessError> {
    let (matrix, _) = read_ordered(&root.join("catalog/cloudcontrol-capabilities.toml"))?;
    let (catalog, catalog_sha) =
        read_toml_document(&root.join("catalog/cloudcontrol-resources.toml"))?;
    if matrix
        .get("evidence")
        .and_then(|value| value.get("catalog_sha256"))
        .and_then(Json::as_str)
        != Some(catalog_sha.as_str())
    {
        return Err(HarnessError::invalid(
            "capability matrix does not match the current executable catalog",
        ));
    }
    Ok((matrix, catalog, catalog_sha))
}
