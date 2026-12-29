use crate::data::Row;
use inventory_core::inventory::{MAX_RESOURCE_TAGS, Tag};
use inventory_read::model::{ResourceTag, resource_key};
use serde::Deserialize;
use std::collections::BTreeMap;
use std::io::Read;

const MAX_BYTES: u64 = 16 * 1024 * 1024;
const INVALID: &str = "Invalid supplemental tag file";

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

pub(super) fn apply(rows: &mut [Row]) -> Result<(), String> {
    let Some(path) = std::env::var_os("CMDB_UI_TAG_FILE") else {
        return Ok(());
    };
    let metadata = std::fs::metadata(&path).map_err(|_| "Cannot inspect supplemental tag file")?;
    if !metadata.is_file() || metadata.len() > MAX_BYTES {
        return Err(INVALID.into());
    }
    let mut bytes = Vec::new();
    std::fs::File::open(path)
        .and_then(|file| file.take(MAX_BYTES + 1).read_to_end(&mut bytes))
        .map_err(|_| "Cannot read supplemental tag file")?;
    apply_bytes(rows, &bytes)
}

fn apply_bytes(rows: &mut [Row], bytes: &[u8]) -> Result<(), String> {
    if u64::try_from(bytes.len()).map_or(true, |len| len > MAX_BYTES) {
        return Err(INVALID.into());
    }
    let entries: Vec<Entry> = serde_json::from_slice(bytes).map_err(|_| INVALID)?;
    if entries.len() > 100_000 {
        return Err(INVALID.into());
    }
    let mut index = BTreeMap::new();
    for entry in &entries {
        let key: [&str; 4] = [
            entry.account.as_str(),
            &entry.region,
            &entry.kind,
            &entry.id,
        ];
        resource_key(key).map_err(|_| INVALID)?;
        if entry.tags.is_empty() || entry.tags.len() > MAX_RESOURCE_TAGS {
            return Err(INVALID.into());
        }
        let mut tags = Vec::with_capacity(entry.tags.len());
        for pair in &entry.tags {
            let tag = Tag::new(pair.key.as_str(), pair.value.as_str()).map_err(|_| INVALID)?;
            tags.push(ResourceTag {
                key: tag.key().to_owned(),
                value: tag.value().to_owned(),
            });
        }
        tags.sort_unstable_by(|a, b| a.key.cmp(&b.key));
        if tags
            .windows(2)
            .any(|pair| pair.first().map(|tag| tag.key.as_str()) == pair.get(1).map(|tag| tag.key.as_str()))
            || index.insert(key, tags).is_some()
        {
            return Err(INVALID.into());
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
        apply_bytes(&mut rows, format!("[{item}]").as_bytes())?;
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
