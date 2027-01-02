use crate::data::{Edge, Estate};
use serde::Deserialize;
use std::collections::{HashMap, HashSet};
use std::io::Read;

const MAX_BYTES: u64 = 16 * 1024 * 1024;
const MAX_EDGES: usize = 20_000;
const INVALID: &str = "Invalid supplemental edge file";

#[derive(Clone, Copy)]
enum SnapshotError {
    Inspect,
    Read,
    Invalid,
}

impl std::fmt::Display for SnapshotError {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter.write_str(match self {
            Self::Inspect => "Cannot inspect supplemental edge file",
            Self::Read => "Cannot read supplemental edge file",
            Self::Invalid => INVALID,
        })
    }
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Entry {
    from: [String; 4],
    to: [String; 4],
    label: String,
    provenance: String,
}

#[derive(Default)]
pub(super) struct Snapshot(Vec<Entry>);

impl Snapshot {
    pub(super) fn load() -> Result<Self, String> {
        match read_file().map_err(|error| error.to_string())? {
            Some(bytes) => Self::parse(&bytes).map_err(|error| error.to_string()),
            None => Ok(Self::default()),
        }
    }

    pub(super) fn attached_sso_roles(
        &self,
        policies: &HashSet<[String; 4]>,
    ) -> HashSet<[String; 4]> {
        self.0
            .iter()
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
            .map(|e| e.to.clone())
            .collect()
    }

    fn parse(bytes: &[u8]) -> Result<Self, SnapshotError> {
        if u64::try_from(bytes.len()).map_or(true, |size| size > MAX_BYTES) {
            return Err(SnapshotError::Invalid);
        }
        let entries: Vec<Entry> =
            serde_json::from_slice(bytes).map_err(|_| SnapshotError::Invalid)?;
        for entry in &entries {
            if [&entry.label, &entry.provenance]
                .iter()
                .any(|s| s.trim().is_empty() || s.len() > 256 || s.chars().any(char::is_control))
            {
                return Err(SnapshotError::Invalid);
            }
        }
        Ok(Self(entries))
    }

    pub(super) fn apply(self, estate: &mut Estate) {
        if self.0.is_empty() {
            return;
        }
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
        for entry in self.0 {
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
    }
}

fn read_file() -> Result<Option<Vec<u8>>, SnapshotError> {
    let Some(path) = std::env::var_os("CMDB_UI_EDGE_FILE") else {
        return Ok(None);
    };
    let metadata = std::fs::metadata(&path).map_err(|_| SnapshotError::Inspect)?;
    if !metadata.is_file() || metadata.len() > MAX_BYTES {
        return Err(SnapshotError::Invalid);
    }
    let mut bytes = Vec::new();
    std::fs::File::open(path)
        .and_then(|file| file.take(MAX_BYTES + 1).read_to_end(&mut bytes))
        .map_err(|_| SnapshotError::Read)?;
    if u64::try_from(bytes.len()).map_or(true, |size| size > MAX_BYTES) {
        return Err(SnapshotError::Invalid);
    }
    Ok(Some(bytes))
}

#[cfg(test)]
#[expect(
    clippy::panic_in_result_fn,
    reason = "tests compare graph evidence after fallible input decoding"
)]
mod tests {
    use super::*;
    use crate::data::Row;

    fn apply_bytes(estate: &mut Estate, bytes: &[u8]) -> Result<(), String> {
        Snapshot::parse(bytes)
            .map_err(|error| error.to_string())?
            .apply(estate);
        Ok(())
    }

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
        let fields = reverse.as_object_mut().ok_or(INVALID)?;
        let from = fields.remove("from").ok_or(INVALID)?;
        let to = fields.remove("to").ok_or(INVALID)?;
        fields.insert("from".into(), to);
        fields.insert("to".into(), from);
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

    #[test]
    fn sso_membership_and_visible_link_use_one_validated_snapshot() -> Result<(), String> {
        let policy = [
            "111111111111",
            "global",
            "AWS::IAM::ManagedPolicy",
            "arn:aws:iam::111111111111:policy/team",
        ]
        .map(String::from);
        let role = [
            "111111111111",
            "global",
            "AWS::IAM::Role",
            "arn:aws:iam::111111111111:role/aws-reserved/sso.amazonaws.com/AWSReservedSSO_Team_123",
        ]
        .map(String::from);
        let item = serde_json::json!([{
            "from": policy, "to": role, "label": "ATTACHED_TO", "provenance": "iam:ListEntitiesForPolicy"
        }]);
        let mut input = item.to_string();
        let snapshot = Snapshot::parse(input.as_bytes()).map_err(|error| error.to_string())?;
        let policies = HashSet::from([policy.clone()]);
        assert!(snapshot.attached_sso_roles(&HashSet::new()).is_empty());
        assert_eq!(
            snapshot.attached_sso_roles(&policies),
            HashSet::from([role.clone()])
        );
        input.replace_range(.., "[]");
        let new_snapshot = Snapshot::parse(input.as_bytes()).map_err(|error| error.to_string())?;
        assert!(new_snapshot.attached_sso_roles(&policies).is_empty());
        let row = |[account, region, kind, id]: [String; 4], key: &str| Row {
            account,
            region,
            kind,
            id,
            key: key.into(),
            ..Row::default()
        };
        let mut estate = Estate {
            nodes: vec![row(policy, "policy"), row(role, "role")].into(),
            ..Estate::default()
        };
        new_snapshot.apply(&mut estate);
        assert!(estate.edges.is_empty());
        snapshot.apply(&mut estate);
        assert!(
            matches!(estate.edges.as_slice(), [e] if e.from == "policy" && e.to == "role" && e.label == "ATTACHED_TO")
        );
        Ok(())
    }
}
