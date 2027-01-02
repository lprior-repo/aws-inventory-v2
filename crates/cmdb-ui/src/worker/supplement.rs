use crate::data::Row;
use inventory_core::inventory::{MAX_RESOURCE_TAGS, Tag};
use inventory_read::model::{ResourceTag, resource_key};
use serde::Deserialize;
use std::collections::BTreeMap;
use std::io::Read;

const MAX_BYTES: u64 = 16 * 1024 * 1024;
const INVALID: &str = "Invalid supplemental tag file";

#[derive(Clone, Copy)]
pub(super) enum TagFileError {
    Inspect,
    Read,
    Invalid,
}

impl std::fmt::Display for TagFileError {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter.write_str(match self {
            Self::Inspect => "Cannot inspect supplemental tag file",
            Self::Read => "Cannot read supplemental tag file",
            Self::Invalid => INVALID,
        })
    }
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Entry {
    account: String,
    region: String,
    kind: String,
    id: String,
    tags: Vec<Pair>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields, rename_all = "PascalCase")]
struct Pair {
    key: String,
    value: String,
}

pub(super) fn apply(rows: &mut [Row]) -> Result<(), TagFileError> {
    let Some(path) = std::env::var_os("CMDB_UI_TAG_FILE") else {
        return Ok(());
    };
    let metadata = std::fs::metadata(&path).map_err(|_| TagFileError::Inspect)?;
    if !metadata.is_file() || metadata.len() > MAX_BYTES {
        return Err(TagFileError::Invalid);
    }
    let mut bytes = Vec::new();
    std::fs::File::open(path)
        .and_then(|file| file.take(MAX_BYTES + 1).read_to_end(&mut bytes))
        .map_err(|_| TagFileError::Read)?;
    apply_bytes(rows, &bytes)
}

fn apply_bytes(rows: &mut [Row], bytes: &[u8]) -> Result<(), TagFileError> {
    if u64::try_from(bytes.len()).map_or(true, |size| size > MAX_BYTES) {
        return Err(TagFileError::Invalid);
    }
    let entries: Vec<Entry> = serde_json::from_slice(bytes).map_err(|_| TagFileError::Invalid)?;
    if entries.len() > 100_000 {
        return Err(TagFileError::Invalid);
    }
    let mut index = BTreeMap::new();
    for entry in &entries {
        let key: [&str; 4] = [
            entry.account.as_str(),
            &entry.region,
            &entry.kind,
            &entry.id,
        ];
        resource_key(key).map_err(|_| TagFileError::Invalid)?;
        if entry.tags.is_empty() || entry.tags.len() > MAX_RESOURCE_TAGS {
            return Err(TagFileError::Invalid);
        }
        let mut tags = Vec::with_capacity(entry.tags.len());
        for pair in &entry.tags {
            let tag = Tag::new(pair.key.as_str(), pair.value.as_str())
                .map_err(|_| TagFileError::Invalid)?;
            tags.push(ResourceTag {
                key: tag.key().to_owned(),
                value: tag.value().to_owned(),
            });
        }
        tags.sort_unstable_by(|a, b| a.key.cmp(&b.key));
        if tags
            .windows(2)
            .any(|pair| matches!(pair, [left, right] if left.key == right.key))
            || index.insert(key, tags).is_some()
        {
            return Err(TagFileError::Invalid);
        }
    }
    for row in rows {
        let key: [&str; 4] = [row.account.as_str(), &row.region, &row.kind, &row.id];
        if let Some(tags) = index.get(&key) {
            row.tags.clone_from(tags);
            row.tags_truncated = false;
            row.tag_observation = None;
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn supplemental_tags_require_exact_identity_and_validate_before_mutation() -> Result<(), String>
    {
        let row = Row {
            account: "111111111111".into(),
            region: "us-east-1".into(),
            kind: "AWS::Example::Thing".into(),
            id: "one".into(),
            tags: vec![ResourceTag {
                key: "old".into(),
                value: "old".into(),
            }],
            tags_truncated: true,
            ..Row::default()
        };
        let other = Row {
            region: "us-west-2".into(),
            ..row.clone()
        };
        let mut rows = [row.clone(), other.clone()];
        let item = r#"{"account":"111111111111","region":"us-east-1","kind":"AWS::Example::Thing","id":"one","tags":[{"Key":"team","Value":"blue"}]}"#;
        assert!(apply_bytes(&mut rows, format!("[{item},{item}]").as_bytes()).is_err());
        assert_eq!(rows, [row, other.clone()]);
        apply_bytes(&mut rows, format!("[{item}]").as_bytes())
            .map_err(|error| error.to_string())?;
        let [matched, untouched] = rows;
        assert_eq!(untouched, other);
        assert!(!matched.tags_truncated);
        assert_eq!(
            matched.tags,
            [ResourceTag {
                key: "team".into(),
                value: "blue".into()
            }]
        );
        Ok(())
    }
}
