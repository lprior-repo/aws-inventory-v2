#![allow(clippy::expect_used, clippy::unwrap_used, clippy::panic)]
use crate::model::{Observation, ResourceTag, SnapshotSet};
use inventory_core::inventory::{AccountId, Kind, Region, ResourceId, ResourceKey};
use inventory_core::record::ContentHash;

fn key(account: &str, region: &str, kind: &str, id: &str) -> ResourceKey {
    ResourceKey {
        account: AccountId::parse(account).expect("fixture account"),
        region: Region::parse(region).expect("fixture region"),
        kind: Kind::parse(kind).expect("fixture kind"),
        id: ResourceId::parse(id).expect("fixture id"),
    }
}

fn hash(byte: u8) -> ContentHash {
    ContentHash::from_bytes([byte; 32])
}

#[must_use]
#[allow(clippy::too_many_arguments)]
pub fn observation(
    account: &str,
    region: &str,
    kind: &str,
    id: &str,
    hash_byte: u8,
    name: Option<&str>,
    first_seen_ms: i64,
    last_changed_ms: i64,
    tags: Vec<(&str, &str)>,
) -> Observation {
    Observation {
        key: key(account, region, kind, id),
        name: name.map(|name| name.to_string()),
        content_hash: hash(hash_byte),
        first_seen_ms,
        last_changed_ms,
        tags: tags
            .into_iter()
            .map(|(key, value)| ResourceTag::new(key, value))
            .collect(),
    }
}

#[must_use]
pub fn fixture_previous() -> SnapshotSet {
    SnapshotSet::new(
        1,
        1_700_000_000_000,
        vec![
            observation(
                "123456789012",
                "us-east-1",
                "AWS::EC2::Instance",
                "i-001",
                1,
                Some("web-1"),
                1_700_000_000_000,
                1_700_000_100_000,
                vec![("env", "prod")],
            ),
            observation(
                "123456789012",
                "us-east-1",
                "AWS::S3::Bucket",
                "data-bucket",
                2,
                Some("data-bucket"),
                1_700_000_000_000,
                1_700_000_100_000,
                vec![],
            ),
            observation(
                "123456789012",
                "us-east-1",
                "AWS::Lambda::Function",
                "fn-old",
                3,
                Some("fn-old"),
                1_700_000_000_000,
                1_700_000_100_000,
                vec![],
            ),
            observation(
                "123456789012",
                "us-east-1",
                "AWS::RDS::DBInstance",
                "db-1",
                4,
                Some("db-1"),
                1_700_000_000_000,
                1_700_000_100_000,
                vec![("env", "prod")],
            ),
        ],
    )
}

#[must_use]
pub fn fixture_current() -> SnapshotSet {
    SnapshotSet::new(
        2,
        1_700_010_000_000,
        vec![
            observation(
                "123456789012",
                "us-east-1",
                "AWS::EC2::Instance",
                "i-001",
                11,
                Some("web-1"),
                1_700_000_000_000,
                1_700_010_000_000,
                vec![("env", "prod")],
            ),
            observation(
                "123456789012",
                "us-east-1",
                "AWS::S3::Bucket",
                "data-bucket",
                2,
                Some("data-bucket"),
                1_700_000_000_000,
                1_700_000_100_000,
                vec![],
            ),
            observation(
                "123456789012",
                "us-east-1",
                "AWS::EC2::Instance",
                "i-002",
                5,
                Some("web-2"),
                1_700_010_000_000,
                1_700_010_000_000,
                vec![("env", "prod")],
            ),
            observation(
                "123456789012",
                "us-east-1",
                "AWS::RDS::DBInstance",
                "db-1",
                4,
                Some("db-1-renamed"),
                1_700_000_000_000,
                1_700_010_000_000,
                vec![("env", "prod")],
            ),
        ],
    )
}

#[must_use]
pub fn fixture_history() -> crate::query::HistoryStore {
    crate::query::HistoryStore::new(vec![fixture_previous(), fixture_current()])
}
