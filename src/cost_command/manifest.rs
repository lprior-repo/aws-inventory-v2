//! Pure reading of an AWS Data Exports CUR 2.0 manifest (`ReadManifest`).

use super::refusal::{Reason, Refusal, refuse};
use inventory_assessment::finance::{
    bill::{MAX_BILL_FILES, MAX_BILL_LINES},
    cur_line::BillingPeriod,
};
use serde_json::Value;
use std::collections::BTreeSet;

/// Largest manifest read: room for `MAX_BILL_FILES` long S3 URIs.
pub const MAX_MANIFEST_BYTES: u64 = 16 * 1024 * 1024;
/// Suffix of every manifest name AWS writes (`<export>-Manifest.json` or
/// `Manifest.json`).
pub const MANIFEST_SUFFIX: &str = "Manifest.json";

/// The parts to read, in manifest order, and the row count AWS claims.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ManifestPlan {
    /// Paths relative to `--cur-dir`, each `data/BILLING_PERIOD=P/...`.
    pub parts: Vec<String>,
    pub row_count: usize,
}

/// `metadata/BILLING_PERIOD=P`: where the manifest of period `period` lives.
pub fn metadata_dir(period: &str) -> Result<String, Refusal> {
    if BillingPeriod::parse(period).is_err() {
        return Err(refuse(
            Reason::InvalidLine,
            format!("{period} is not a YYYY-MM billing period"),
        ));
    }
    Ok(format!("metadata/BILLING_PERIOD={period}"))
}

/// Picks the one manifest among the regular files directly in the metadata
/// directory.
pub fn select_manifest<'a>(names: &'a [String], period: &str) -> Result<&'a str, Refusal> {
    let directory = metadata_dir(period)?;
    let mut manifests = names.iter().filter(|name| name.ends_with(MANIFEST_SUFFIX));
    match (manifests.next(), manifests.next()) {
        (Some(name), None) => Ok(name),
        (None, _) => Err(refuse(
            Reason::NoManifest,
            format!("no *{MANIFEST_SUFFIX} directly under {directory}"),
        )),
        (Some(first), Some(second)) => Err(refuse(
            Reason::AmbiguousManifest,
            format!("{directory} holds more than one manifest ({first}, {second}, ...)"),
        )),
    }
}

/// Parses the manifest and checks its data-file list and row count.
pub fn plan_manifest(bytes: &[u8], period: &str) -> Result<ManifestPlan, Refusal> {
    let manifest: Value = serde_json::from_slice(bytes).map_err(|error| {
        refuse(
            Reason::BadManifest,
            format!("manifest is not JSON: {error}"),
        )
    })?;
    let files = manifest
        .get("dataFiles")
        .and_then(Value::as_array)
        .ok_or_else(|| refuse(Reason::BadManifest, "manifest has no dataFiles array"))?;
    let claimed = manifest
        .get("additionalInfo")
        .and_then(|info| info.get("rowCount"))
        .and_then(Value::as_u64)
        .ok_or_else(|| {
            refuse(
                Reason::BadManifest,
                "manifest has no non-negative integer additionalInfo.rowCount",
            )
        })?;
    let mut parts = Vec::new();
    let mut seen = BTreeSet::new();
    for file in files {
        let uri = file
            .as_str()
            .ok_or_else(|| refuse(Reason::BadManifest, "a dataFiles entry is not a string"))?;
        let part = local_part(uri, period)?;
        if !seen.insert(part.clone()) {
            return Err(refuse(
                Reason::DuplicatePart,
                format!("the manifest lists {part} more than once"),
            ));
        }
        parts.push(part);
    }
    if parts.len() > MAX_BILL_FILES {
        return Err(refuse(
            Reason::TooManyParts,
            format!(
                "the manifest lists {} parts; at most {MAX_BILL_FILES} are read",
                parts.len()
            ),
        ));
    }
    let row_count = usize::try_from(claimed)
        .ok()
        .filter(|count| *count <= MAX_BILL_LINES)
        .ok_or_else(|| {
            refuse(
                Reason::TooManyRows,
                format!(
                    "the manifest claims {claimed} rows; at most {MAX_BILL_LINES} are read, and the command refuses rather than truncate"
                ),
            )
        })?;
    Ok(ManifestPlan { parts, row_count })
}

/// Maps a `dataFiles` URI to its path under `--cur-dir`.
///
/// The URI must be a `.parquet` file and contain `/data/BILLING_PERIOD=P/`
/// exactly once; every path component after it must be a plain name.
pub fn local_part(uri: &str, period: &str) -> Result<String, Refusal> {
    const MARKER: &str = "/data/BILLING_PERIOD=";
    if !uri.ends_with(".parquet") {
        return Err(refuse(
            Reason::UnsupportedFormat,
            format!(
                "{uri} is not a Parquet part; only Parquet CUR 2.0 exports are read (a gzip CSV export is refused)"
            ),
        ));
    }
    let bad = |why: &str| refuse(Reason::BadDataFile, format!("{uri}: {why}"));
    let mut found = uri.match_indices(MARKER);
    let (start, _) = found
        .next()
        .ok_or_else(|| bad("does not contain /data/BILLING_PERIOD="))?;
    if found.next().is_some() {
        return Err(bad("contains /data/BILLING_PERIOD= more than once"));
    }
    let after = uri
        .get(start.saturating_add(MARKER.len())..)
        .ok_or_else(|| bad("is not a data file URI"))?;
    let (partition, rest) = after
        .split_once('/')
        .ok_or_else(|| bad("has no file under its partition"))?;
    if partition != period {
        return Err(bad(&format!(
            "belongs to billing period {partition}, not {period}"
        )));
    }
    if !rest.split('/').all(plain_component) {
        return Err(bad(
            "has an empty, '.', '..' or control-character path component",
        ));
    }
    Ok(format!("data/BILLING_PERIOD={period}/{rest}"))
}

fn plain_component(component: &str) -> bool {
    !component.is_empty()
        && component != "."
        && component != ".."
        && !component.contains('\\')
        && !component.chars().any(char::is_control)
}

#[cfg(test)]
mod tests;
