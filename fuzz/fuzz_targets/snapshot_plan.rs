#![no_main]
#![forbid(unsafe_code)]

//! Fuzzes the pure planner of `aws-inventory snapshot` with arbitrary stored
//! data (record bodies are raw fuzz bytes, as untrusted as PostgreSQL rows),
//! and the decode path it runs on `.snap` files already in the history
//! directory (sealed candidates with one byte changed).

#[allow(dead_code, reason = "the shell uses parts this target does not")]
#[path = "../../src/snapshot_command"]
mod snapshot_command {
    pub mod plan;
}

use inventory_assessment::snapshot::{SnapshotIdentity, s08, snap};
use inventory_core::inventory::{ScopeOutcome, TagCoverage};
use inventory_fleet_core::Partition;
use libfuzzer_sys::fuzz_target;
use sha2::{Digest, Sha256};
use snapshot_command::plan::{
    self, Decision, Key, LatestFile, Listing, Read, StoredRecord, StoredRow, StoredScope, StoredTag,
};

const CATALOG: &[u8] = b"catalog";
const DIGEST: [u8; 32] = [7; 32];
/// `{"State": {"Name": "running"}}`.
const RUNNING: &[u8] = b"\xa1\x65State\xa1\x64Name\x67running";

struct Input<'a>(&'a [u8]);

impl<'a> Input<'a> {
    fn byte(&mut self) -> u8 {
        let Some((first, rest)) = self.0.split_first() else {
            return 0;
        };
        self.0 = rest;
        *first
    }

    fn pick<T: Copy>(&mut self, values: &[T]) -> Option<T> {
        let index = usize::from(self.byte()) % values.len().max(1);
        values.get(index).copied()
    }

    fn bytes(&mut self, length: usize) -> &'a [u8] {
        let (taken, rest) = self.0.split_at(length.min(self.0.len()));
        self.0 = rest;
        taken
    }

    fn time(&mut self) -> i64 {
        i64::from(self.byte()) - 8
    }
}

fn key(input: &mut Input<'_>) -> Key {
    Key {
        account: input
            .pick(&["111111111111", "222222222222", "bad"])
            .unwrap_or_default()
            .to_owned(),
        region: input
            .pick(&["global", "us-east-1", "eu-west-1", "cn-north-1"])
            .unwrap_or_default()
            .to_owned(),
        kind: input
            .pick(&["AWS::EC2::Instance", "AWS::S3::Bucket", ""])
            .unwrap_or_default()
            .to_owned(),
        id: format!("i-{}", input.byte() % 16),
    }
}

fn read(input: &mut Input<'_>) -> Read {
    let mut read = Read {
        catalog: input
            .pick(&[Some(CATALOG), Some(CATALOG), None, Some(b"other")])
            .flatten()
            .map(<[u8]>::to_vec),
        ..Read::default()
    };
    for _ in 0..input.byte() % 6 {
        let key = key(input);
        let record = if input.byte() % 4 == 0 {
            let length = usize::from(input.byte() % 48);
            input.bytes(length).to_vec()
        } else {
            RUNNING.to_vec()
        };
        let tags = match input.byte() % 8 {
            0 => (0..101)
                .map(|tag| (format!("k{tag}"), String::new()))
                .collect(),
            1 => vec![(String::new(), String::new())],
            count => (0..count % 3)
                .map(|tag| (format!("k{tag}"), "v".to_owned()))
                .collect(),
        };
        let tag = (input.byte() % 3 != 0).then(|| {
            let observed_at_ms = input.time();
            let other = input.time();
            StoredTag {
                coverage: input
                    .pick(&[
                        TagCoverage::Complete,
                        TagCoverage::Partial,
                        TagCoverage::Failed,
                        TagCoverage::Unobserved,
                    ])
                    .unwrap_or(TagCoverage::Complete),
                observed_at_ms,
                last_complete_at_ms: input
                    .pick(&[None, Some(observed_at_ms), Some(other)])
                    .flatten(),
            }
        });
        let first_seen_ms = input.time();
        let row_key = if input.byte() % 16 == 0 {
            self::key(input)
        } else {
            key.clone()
        };
        read.records.push(StoredRecord { key, record });
        if input.byte() % 16 != 0 {
            read.rows.push(StoredRow {
                key: row_key,
                first_seen_ms,
                last_changed_ms: first_seen_ms.saturating_add(i64::from(input.byte() % 4)),
                tags,
                tag,
            });
        }
    }
    for _ in 0..input.byte() % 6 {
        read.scopes.push(StoredScope {
            account: input
                .pick(&["111111111111", "222222222222"])
                .unwrap_or_default()
                .to_owned(),
            region: input
                .pick(&["global", "us-east-1"])
                .unwrap_or_default()
                .to_owned(),
            service: input.pick(&["ec2", "s3"]).unwrap_or_default().to_owned(),
            operation: input
                .pick(&["DescribeInstances", "ListBuckets"])
                .unwrap_or_default()
                .to_owned(),
            outcome: input
                .pick(&[
                    ScopeOutcome::Complete,
                    ScopeOutcome::Complete,
                    ScopeOutcome::Partial,
                    ScopeOutcome::Inaccessible,
                    ScopeOutcome::Unsupported,
                    ScopeOutcome::Failed,
                    ScopeOutcome::Unobserved,
                ])
                .unwrap_or(ScopeOutcome::Complete),
        });
    }
    read.rows_truncated = input.byte() % 32 == 0;
    let listed = u64::try_from(read.scopes.len()).unwrap_or(u64::MAX);
    read.scopes_total = listed.saturating_add(u64::from(input.byte() % 32 == 0));
    read
}

fn reversed(read: &Read) -> Read {
    let mut other = read.clone();
    other.records.reverse();
    other.rows.reverse();
    other.scopes.reverse();
    other
}

fuzz_target!(|data: &[u8]| {
    let identity = SnapshotIdentity {
        partition: Partition::Aws,
        catalog_digest: &DIGEST,
    };
    let mut input = Input(data);
    let read = read(&mut input);
    let started = input.time();
    let finished = input.time().saturating_add(64);
    let expected = plan::first_refusal(plan::checks(&read, CATALOG, started, finished));
    let result = plan::candidate(&read, CATALOG, &identity, started, finished);
    assert_eq!(
        result,
        plan::candidate(&reversed(&read), CATALOG, &identity, started, finished)
    );
    let candidate = match result {
        Ok(candidate) => candidate,
        Err(refusal) => {
            assert!(expected.is_none() || expected == Some(refusal));
            return;
        }
    };
    assert_eq!(expected, None);
    assert_eq!(
        s08::validate_snapshot(&candidate.bytes, candidate.directory_length),
        Ok(())
    );
    let opened = snap::open(&identity, &candidate.bytes);
    let Ok(snapshot) = opened else {
        panic!("sealed candidate does not open: {opened:?}");
    };
    let own = LatestFile {
        started_ms: started,
        finished_ms: finished,
        digest: Sha256::digest(&candidate.bytes).into(),
    };
    assert_eq!(plan::latest_file(&snapshot, &candidate.bytes), Some(own));
    assert_eq!(own.digest, candidate.digest);
    assert!(plan::restates_latest(&read, CATALOG, &identity, &[own]));

    let mut damaged = candidate.bytes.clone();
    if !damaged.is_empty() {
        let at = usize::from(input.byte()).wrapping_mul(usize::from(input.byte()).wrapping_add(1))
            % damaged.len();
        if let Some(byte) = damaged.get_mut(at) {
            *byte ^= input.byte() | 1;
        }
        if let Ok(snapshot) = snap::open(&identity, &damaged) {
            let file = plan::latest_file(&snapshot, &damaged);
            assert!(
                file.is_some_and(|file| file.digest == <[u8; 32]>::from(Sha256::digest(&damaged)))
            );
            assert!(
                !plan::restates_latest(&read, CATALOG, &identity, &[file.unwrap_or(own)])
                    || damaged == candidate.bytes
            );
        }
    }

    let other = input.time();
    let listing = Listing {
        files: usize::from(input.byte()),
        bytes: u64::from(input.byte()) << 20,
        latest_finished_ms: input
            .pick(&[None, Some(finished), Some(finished - 1), Some(other)])
            .flatten(),
    };
    let restates = input.byte() % 2 == 0;
    let length = u64::try_from(candidate.bytes.len()).unwrap_or(u64::MAX);
    match plan::admission(Some(listing), restates, finished, length) {
        Decision::Unchanged => assert!(restates && listing.latest_finished_ms.is_some()),
        Decision::Publish => assert!(
            listing
                .latest_finished_ms
                .is_none_or(|latest| latest < finished)
        ),
        Decision::Refuse(_) => {}
    }
});
