//! Pure reading of an AWS Data Exports CUR 2.0 manifest (`ReadManifest`).

use super::refusal::{Reason, Refusal, refuse};
use inventory_assessment::finance::bill::{MAX_BILL_FILES, MAX_BILL_LINES};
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
#[must_use]
pub fn metadata_dir(period: &str) -> String {
    format!("metadata/BILLING_PERIOD={period}")
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DirectoryEntry {
    pub name: Option<String>,
    pub is_file: Option<bool>,
}

#[must_use]
pub fn filter_manifest_candidates(entries: &[DirectoryEntry]) -> Vec<String> {
    let mut names: Vec<String> = entries
        .iter()
        .filter(|entry| entry.is_file.is_none_or(|is_file| is_file))
        .filter_map(|entry| entry.name.clone())
        .collect();
    names.sort();
    names
}

#[must_use]
pub const fn manifest_read_limit() -> u64 {
    MAX_MANIFEST_BYTES.saturating_add(1)
}

pub fn validate_manifest_size(byte_len: usize, path_label: &str) -> Result<(), Refusal> {
    if u64::try_from(byte_len)
        .ok()
        .is_none_or(|len| len > MAX_MANIFEST_BYTES)
    {
        return Err(refuse(
            Reason::BadManifest,
            format!("{path_label}: larger than {MAX_MANIFEST_BYTES} bytes"),
        ));
    }
    Ok(())
}

#[must_use]
pub fn is_manifest_name(name: &std::ffi::OsStr) -> bool {
    name.as_encoded_bytes()
        .ends_with(MANIFEST_SUFFIX.as_bytes())
}

pub fn select_candidates<T: AsRef<std::ffi::OsStr>>(
    mut manifests: impl Iterator<Item = T>,
    period: &str,
) -> Result<T, Refusal> {
    match (manifests.next(), manifests.next()) {
        (Some(name), None) => Ok(name),
        (None, _) => Err(refuse(
            Reason::NoManifest,
            format!(
                "no *{MANIFEST_SUFFIX} directly under {}",
                metadata_dir(period)
            ),
        )),
        (Some(first), Some(second)) => Err(refuse(
            Reason::AmbiguousManifest,
            format!(
                "{} holds more than one manifest ({}, {}, ...)",
                metadata_dir(period),
                first.as_ref().to_string_lossy(),
                second.as_ref().to_string_lossy()
            ),
        )),
    }
}

/// Picks the one manifest among the regular files directly in the metadata
/// directory.
pub fn select_manifest<'a>(names: &'a [String], period: &str) -> Result<&'a str, Refusal> {
    let mut manifests = names.iter().filter(|name| name.ends_with(MANIFEST_SUFFIX));
    match (manifests.next(), manifests.next()) {
        (Some(name), None) => Ok(name),
        (None, _) => Err(refuse(
            Reason::NoManifest,
            format!(
                "no *{MANIFEST_SUFFIX} directly under {}",
                metadata_dir(period)
            ),
        )),
        (Some(first), Some(second)) => Err(refuse(
            Reason::AmbiguousManifest,
            format!(
                "{} holds more than one manifest ({first}, {second}, ...)",
                metadata_dir(period)
            ),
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
        let part = part_path(uri, period)?;
        if !seen.insert(part) {
            return Err(refuse(
                Reason::DuplicatePart,
                format!("the manifest lists {part} more than once"),
            ));
        }
        if files.len() <= MAX_BILL_FILES {
            parts.push(part.to_owned());
        }
    }
    if files.len() > MAX_BILL_FILES {
        return Err(refuse(
            Reason::TooManyParts,
            format!(
                "the manifest lists {} parts; at most {MAX_BILL_FILES} are read",
                files.len()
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
    part_path(uri, period).map(str::to_owned)
}

fn part_path<'a>(uri: &'a str, period: &str) -> Result<&'a str, Refusal> {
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
    uri.get(start.saturating_add(1)..)
        .ok_or_else(|| bad("is not a data file URI"))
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
