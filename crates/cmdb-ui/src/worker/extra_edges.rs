use crate::data::{Edge, Estate};
use serde::Deserialize;
use std::collections::{HashMap, HashSet};
use std::io::Read;

const MAX_BYTES: u64 = 16 * 1024 * 1024;
const MAX_EDGES: usize = 20_000;
const INVALID: &str = "Invalid supplemental edge file";

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Entry {
    from: [String; 4],
    to: [String; 4],
    label: String,
    provenance: String,
}

pub(super) fn apply(estate: &mut Estate) -> Result<(), String> {
    let Some(bytes) = read_file()? else {
        return Ok(());
    };
    apply_bytes(estate, &bytes)
}

pub(super) fn attached_sso_roles(
    policies: &HashSet<[String; 4]>,
) -> Result<HashSet<[String; 4]>, String> {
    let Some(bytes) = read_file()? else {
        return Ok(HashSet::new());
    };
    let entries = validated(&bytes)?;
    Ok(entries
        .into_iter()
        .filter(|e| {
            let [account, region, kind, id] = &e.to;
            policies.contains(&e.from)
                && e.label == "ATTACHED_TO"
                && e.provenance == "iam:ListEntitiesForPolicy"
                && e.from[0] == *account
                && e.from[1] == "global"
                && e.from[2] == "AWS::IAM::ManagedPolicy"
                && e.from[3].starts_with(&format!("arn:aws:iam::{account}:policy/"))
                && region == "global"
                && kind == "AWS::IAM::Role"
                && id.starts_with(&format!(
                    "arn:aws:iam::{account}:role/aws-reserved/sso.amazonaws.com/"
                ))
                && id
                    .rsplit('/')
                    .next()
                    .is_some_and(|name| name.starts_with("AWSReservedSSO_"))
        })
        .map(|e| e.to)
        .collect())
}

fn read_file() -> Result<Option<Vec<u8>>, String> {
    let Some(path) = std::env::var_os("CMDB_UI_EDGE_FILE") else {
        return Ok(None);
    };
    let metadata = std::fs::metadata(&path).map_err(|_| "Cannot inspect supplemental edge file")?;
    if !metadata.is_file() || metadata.len() > MAX_BYTES {
        return Err(INVALID.into());
    }
    let mut bytes = Vec::new();
    std::fs::File::open(path)
        .and_then(|file| file.take(MAX_BYTES + 1).read_to_end(&mut bytes))
        .map_err(|_| "Cannot read supplemental edge file")?;
    if u64::try_from(bytes.len()).map_or(true, |len| len > MAX_BYTES) {
        return Err(INVALID.into());
    }
    Ok(Some(bytes))
}

fn validated(bytes: &[u8]) -> Result<Vec<Entry>, String> {
    if u64::try_from(bytes.len()).map_or(true, |len| len > MAX_BYTES) {
        return Err(INVALID.into());
    }
    let entries: Vec<Entry> = serde_json::from_slice(bytes).map_err(|_| INVALID)?;
    for entry in &entries {
        if [&entry.label, &entry.provenance]
            .iter()
            .any(|s| s.trim().is_empty() || s.len() > 256 || s.chars().any(char::is_control))
        {
            return Err(INVALID.into());
        }
    }
    Ok(entries)
}
fn apply_bytes(estate: &mut Estate, bytes: &[u8]) -> Result<(), String> {
    let entries = validated(bytes)?;
    let keys: HashMap<[&str; 4], &str> = estate
        .nodes
        .iter()
        .map(|row| {
            (
                [
                    row.account.as_str(),
                    row.region.as_str(),
                    row.kind.as_str(),
                    row.id.as_str(),
                ],
                row.key.as_str(),
            )
        })
        .collect();
    let mut seen: HashSet<_> = estate
        .edges
        .iter()
        .map(|edge| (edge.from.as_str(), edge.to.as_str(), edge.label.clone()))
        .collect();
    let mut additions = Vec::new();
    for entry in entries {
        let (Some(&from), Some(&to)) = (
            keys.get(&entry.from.each_ref().map(String::as_str)),
            keys.get(&entry.to.each_ref().map(String::as_str)),
        ) else {
            continue;
        };
        let label = match (entry.from[2].as_str(), entry.label.as_str()) {
            ("AWS::Lambda::Function", "USES_ROLE") => "ASSUMES_ROLE".to_owned(),
            ("AWS::IAM::RolePolicy", "INLINE_POLICY_OF") => "POLICY_OF".to_owned(),
            ("AWS::IAM::InstanceProfile", "CONTAINS_ROLE") => "HAS_ROLE".to_owned(),
            _ => entry.label,
        };
        if from == to || !seen.insert((from, to, label.clone())) {
            continue;
        }
        if additions.len() >= MAX_EDGES.saturating_sub(estate.edges.len()) {
            estate.edges_truncated = true;
            break;
        }
        additions.push(Edge {
            from: from.to_owned(),
            to: to.to_owned(),
            label,
            provenance: entry.provenance,
        });
    }
    estate.edges.extend(additions);
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::data::Row;

    const ITEM: &str = r#"{"from":["a","r","role","1"],"to":["a","r","policy","2"],"label":"ATTACHED_TO","provenance":"iam:ListEntitiesForPolicy"}"#;

    fn fixture() -> Estate {
        let row = |kind: &str, id: &str, key: &str| Row {
            account: "a".into(),
            region: "r".into(),
            kind: kind.into(),
            id: id.into(),
            key: key.into(),
            ..Row::default()
        };
        Estate {
            nodes: vec![row("role", "1", "source"), row("policy", "2", "target")].into(),
            ..Estate::default()
        }
    }

    #[test]
    fn exact_visible_endpoints_and_unique_pairs() -> Result<(), String> {
        let mut estate = fixture();
        for field in ["a", "r", "role", "2"] {
            let other = ITEM.replacen(&format!("\"{field}\""), "\"other\"", 1);
            apply_bytes(&mut estate, format!("[{other}]").as_bytes())?;
        }
        assert!(estate.edges.is_empty());
        let bytes = format!("[{ITEM},{ITEM}]");
        apply_bytes(&mut estate, bytes.as_bytes())?;
        apply_bytes(&mut estate, bytes.as_bytes())?;
        assert_eq!(
            estate.edges,
            vec![Edge {
                from: "source".into(),
                to: "target".into(),
                label: "ATTACHED_TO".into(),
                provenance: "iam:ListEntitiesForPolicy".into(),
            }]
        );
        Ok(())
    }

    #[test]
    fn direction_and_relationship_remain_distinct() -> Result<(), String> {
        let mut estate = fixture();
        let mut reverse: serde_json::Value = serde_json::from_str(ITEM).map_err(|_| INVALID)?;
        let old = reverse["from"].clone();
        reverse["from"] = reverse["to"].clone();
        reverse["to"] = old;
        let other = ITEM.replace("ATTACHED_TO", "PERMISSIONS_BOUNDARY_FOR");
        apply_bytes(
            &mut estate,
            format!("[{ITEM},{reverse},{other},{ITEM}]").as_bytes(),
        )?;
        assert_eq!(estate.edges.len(), 3);
        Ok(())
    }

    #[test]
    fn invalid_input_is_atomic_and_full_estate_marks_truncation() -> Result<(), String> {
        let mut estate = fixture();
        let bad = ITEM.replace("ATTACHED_TO", "");
        assert!(apply_bytes(&mut estate, format!("[{ITEM},{bad}]").as_bytes()).is_err());
        assert!(estate.edges.is_empty());
        estate.edges.resize(
            MAX_EDGES,
            Edge {
                from: "other".into(),
                to: "target".into(),
                label: "IN".into(),
                provenance: "listed-within".into(),
            },
        );
        apply_bytes(&mut estate, format!("[{ITEM}]").as_bytes())?;
        assert_eq!(estate.edges.len(), MAX_EDGES);
        assert!(estate.edges_truncated);
        Ok(())
    }
}
