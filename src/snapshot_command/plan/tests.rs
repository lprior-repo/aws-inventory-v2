use super::*;
use inventory_assessment::snapshot::s08;
use proptest::prelude::*;
use std::process::ExitCode;

type TestResult = Result<(), Box<dyn std::error::Error>>;

const CATALOG: &[u8] = b"reviewed catalog bytes";
const DIGEST: [u8; 32] = [7; 32];
const RUNNING: &str = "a1655374617465a1644e616d656772756e6e696e67";
const STOPPED: &str = "a1655374617465a1644e616d656773746f70706564";
const ACCOUNT: &str = "111111111111";
const OTHER: &str = "222222222222";

fn identity() -> SnapshotIdentity<'static> {
    SnapshotIdentity {
        partition: Partition::Aws,
        catalog_digest: &DIGEST,
    }
}

fn hex(value: &str) -> Vec<u8> {
    (0..value.len())
        .step_by(2)
        .filter_map(|at| value.get(at..at.saturating_add(2)))
        .filter_map(|pair| u8::from_str_radix(pair, 16).ok())
        .collect()
}

fn key(account: &str, region: &str, kind: &str, id: &str) -> Key {
    Key {
        account: account.to_owned(),
        region: region.to_owned(),
        kind: kind.to_owned(),
        id: id.to_owned(),
    }
}

fn scope(account: &str, region: &str, operation: &str, outcome: ScopeOutcome) -> StoredScope {
    StoredScope {
        account: account.to_owned(),
        region: region.to_owned(),
        service: "ec2".to_owned(),
        operation: operation.to_owned(),
        outcome,
    }
}

fn tag(observed_at_ms: i64) -> StoredTag {
    StoredTag {
        coverage: TagCoverage::Complete,
        observed_at_ms,
        last_complete_at_ms: Some(observed_at_ms),
        producer: TagSource::Inline,
    }
}

fn read(ids: &[&str]) -> Read {
    let mut read = Read {
        catalog: Some(CATALOG.to_vec()),
        scopes: vec![scope(
            ACCOUNT,
            "us-east-1",
            "DescribeInstances",
            ScopeOutcome::Complete,
        )],
        ..Read::default()
    };
    for id in ids {
        let key = key(ACCOUNT, "us-east-1", "AWS::EC2::Instance", id);
        read.records.push(StoredRecord {
            key: key.clone(),
            record: hex(RUNNING),
        });
        read.rows.push(StoredRow {
            key,
            first_seen_ms: 10,
            last_changed_ms: 20,
            tags: vec![("Environment".to_owned(), "prod".to_owned())],
            tag: Some(tag(30)),
        });
    }
    read
}

fn built(read: &Read, started: i64, finished: i64) -> Result<Candidate, Refusal> {
    candidate(read, CATALOG, &identity(), started, finished)
}

fn base_checks() -> Checks {
    Checks {
        catalog_matches: true,
        started_ms: 1,
        finished_ms: 10,
        over_bounds: false,
        latest_stored_ms: Some(10),
    }
}

#[test]
fn refusals_come_in_model_order() {
    assert_eq!(first_refusal(base_checks()), None);
    let all_bad = Checks {
        catalog_matches: false,
        started_ms: 11,
        over_bounds: true,
        latest_stored_ms: Some(11),
        ..base_checks()
    };
    assert_eq!(first_refusal(all_bad), Some(Refusal::Catalog));
    let clock = Checks {
        catalog_matches: true,
        ..all_bad
    };
    assert_eq!(first_refusal(clock), Some(Refusal::Clock));
    assert_eq!(
        first_refusal(Checks {
            started_ms: -1,
            ..base_checks()
        }),
        Some(Refusal::Clock)
    );
    let bounds = Checks {
        started_ms: 10,
        ..clock
    };
    assert_eq!(first_refusal(bounds), Some(Refusal::Bounds));
    let future = Checks {
        over_bounds: false,
        ..bounds
    };
    assert_eq!(first_refusal(future), Some(Refusal::Future));
    assert_eq!(
        first_refusal(Checks {
            latest_stored_ms: None,
            ..future
        }),
        None
    );
    assert_eq!(
        first_refusal(Checks {
            started_ms: 10,
            ..base_checks()
        }),
        None
    );
    assert_eq!(
        first_refusal(Checks {
            started_ms: 0,
            finished_ms: 0,
            latest_stored_ms: Some(0),
            ..base_checks()
        }),
        None
    );
}

#[test]
fn checks_read_every_bound_and_stored_time() {
    let base = read(&["i-1"]);
    assert_eq!(
        checks(&base, CATALOG, 1, 40),
        Checks {
            catalog_matches: true,
            started_ms: 1,
            finished_ms: 40,
            over_bounds: false,
            latest_stored_ms: Some(30),
        }
    );
    assert!(!checks(&base, b"other", 1, 40).catalog_matches);
    assert!(
        !checks(
            &Read {
                catalog: None,
                ..base.clone()
            },
            CATALOG,
            1,
            40
        )
        .catalog_matches
    );
    let mut later = base.clone();
    if let Some(row) = later.rows.first_mut() {
        row.tag = Some(StoredTag {
            last_complete_at_ms: Some(50),
            ..tag(5)
        });
    }
    assert_eq!(checks(&later, CATALOG, 1, 40).latest_stored_ms, Some(50));
    if let Some(row) = later.rows.first_mut() {
        row.tag = None;
        row.last_changed_ms = 60;
    }
    assert_eq!(checks(&later, CATALOG, 1, 40).latest_stored_ms, Some(60));
    if let Some(row) = later.rows.first_mut() {
        row.first_seen_ms = 70;
    }
    assert_eq!(checks(&later, CATALOG, 1, 40).latest_stored_ms, Some(70));
    let over = |read: Read| checks(&read, CATALOG, 1, 40).over_bounds;
    assert!(over(Read {
        rows_truncated: true,
        ..base.clone()
    }));
    assert!(over(Read {
        scopes: Vec::new(),
        ..base.clone()
    }));
    let limit = usize::try_from(MAX_RESOURCES).unwrap_or(usize::MAX);
    let records = |count| {
        std::iter::repeat_n(base.records.first().cloned(), count)
            .flatten()
            .collect()
    };
    let rows = |count| {
        std::iter::repeat_n(base.rows.first().cloned(), count)
            .flatten()
            .collect()
    };
    assert!(over(Read {
        records: records(limit.saturating_add(1)),
        ..base.clone()
    }));
    assert!(over(Read {
        rows: rows(limit.saturating_add(1)),
        ..base.clone()
    }));
    assert!(!over(Read {
        records: records(limit),
        rows: rows(limit),
        ..base.clone()
    }));
}

#[test]
fn every_pre_build_refusal_reaches_the_candidate() {
    let base = read(&["i-1"]);
    assert_eq!(built(&base, 1, 40).err(), None);
    assert_eq!(
        built(
            &Read {
                catalog: None,
                ..base.clone()
            },
            1,
            40
        ),
        Err(Refusal::Catalog)
    );
    assert_eq!(built(&base, 41, 40), Err(Refusal::Clock));
    assert_eq!(
        built(
            &Read {
                rows_truncated: true,
                ..base.clone()
            },
            1,
            40
        ),
        Err(Refusal::Bounds)
    );
    assert_eq!(built(&base, 1, 29), Err(Refusal::Future));
    assert_eq!(built(&base, 30, 30).err(), None);
}

#[test]
fn sorting_is_byte_order_and_rejects_duplicates() {
    let items = [
        key(OTHER, "us-east-1", "B", "a"),
        key(ACCOUNT, "us-east-1", "B", "a"),
        key(ACCOUNT, "global", "Z", "a"),
        key(ACCOUNT, "us-east-1", "A", "b"),
        key(ACCOUNT, "us-east-1", "A", "B"),
    ];
    let sorted = sorted_by_key(&items, |key| key).map(|keys| {
        keys.into_iter()
            .map(|key| {
                (
                    key.account.as_str(),
                    key.region.as_str(),
                    key.kind.as_str(),
                    key.id.as_str(),
                )
            })
            .collect::<Vec<_>>()
    });
    assert_eq!(
        sorted,
        Ok(vec![
            (ACCOUNT, "global", "Z", "a"),
            (ACCOUNT, "us-east-1", "A", "B"),
            (ACCOUNT, "us-east-1", "A", "b"),
            (ACCOUNT, "us-east-1", "B", "a"),
            (OTHER, "us-east-1", "B", "a"),
        ])
    );
    let duplicate = [items[1].clone(), items[0].clone(), items[1].clone()];
    assert_eq!(
        sorted_by_key(&duplicate, |key| key).err(),
        Some(Refusal::Invalid)
    );
}

#[test]
fn history_hash_covers_the_whole_record() -> TestResult {
    let bytes = hex(RUNNING);
    let expected = Record::from_bytes(bytes.clone())?.content_hash(&Exclusions::none())?;
    assert_eq!(verified_hash(&bytes), Ok(*expected.as_bytes()));
    assert_ne!(verified_hash(&bytes), verified_hash(&hex(STOPPED)));
    assert_eq!(verified_hash(b"\xff"), Err(Refusal::Invalid));
    Ok(())
}

#[test]
fn coverage_is_complete_only_when_every_key_is() {
    use ScopeOutcome::{Complete, Failed, Partial, Unobserved};
    assert_eq!(fold_outcome(Complete, Complete), Complete);
    assert_eq!(fold_outcome(Failed, Failed), Failed);
    assert_eq!(fold_outcome(Complete, Failed), Partial);
    assert_eq!(fold_outcome(Unobserved, Complete), Partial);
    let scopes = [
        scope(ACCOUNT, "us-east-1", "DescribeInstances", Complete),
        scope(ACCOUNT, "us-east-1", "DescribeInstances", Failed),
        scope(ACCOUNT, "us-east-1", "DescribeVolumes", Complete),
        scope(ACCOUNT, "us-east-1", "DescribeVolumes", Complete),
    ];
    let folded = fold_coverage(&scopes);
    assert_eq!(folded.len(), 2);
    assert_eq!(
        folded.get(&(ACCOUNT, "us-east-1", "ec2", "DescribeInstances")),
        Some(&Partial)
    );
    assert_eq!(
        folded.get(&(ACCOUNT, "us-east-1", "ec2", "DescribeVolumes")),
        Some(&Complete)
    );
}

#[test]
fn unrelated_services_do_not_require_each_others_operations() {
    let ec2 = scope(
        ACCOUNT,
        "us-east-1",
        "DescribeInstances",
        ScopeOutcome::Complete,
    );
    let mut s3 = scope(ACCOUNT, "us-east-1", "ListBuckets", ScopeOutcome::Complete);
    s3.service = "s3".to_owned();
    let scopes = [ec2, s3];
    let (admitted, completion) = admitted_scopes(&fold_coverage(&scopes));
    assert_eq!(completion, SweepCompletion::Complete);
    assert_eq!(admitted.len(), 1);
}

#[test]
fn tags_and_completion_need_the_full_product() {
    use ScopeOutcome::{Complete, Failed};
    let full = [
        scope(ACCOUNT, "us-east-1", "A", Complete),
        scope(ACCOUNT, "us-east-1", "B", Complete),
        scope(OTHER, "us-east-1", "A", Complete),
        scope(OTHER, "us-east-1", "B", Complete),
    ];
    let folded = fold_coverage(&full);
    let (admitted, completion) = admitted_scopes(&folded);
    assert_eq!(completion, SweepCompletion::Complete);
    assert_eq!(admitted.len(), 2);
    let missing = [full[0].clone(), full[1].clone(), full[2].clone()];
    let next_folded = fold_coverage(&missing);
    let (next_admitted, next_completion) = admitted_scopes(&next_folded);
    assert_eq!(next_completion, SweepCompletion::Incomplete);
    assert_eq!(
        next_admitted.into_iter().collect::<Vec<_>>(),
        vec![(ACCOUNT, "us-east-1")]
    );
    let failed = [full[0].clone(), scope(ACCOUNT, "us-east-1", "B", Failed)];
    let folded_coverage = fold_coverage(&failed);
    let (admitted_coverage, pending_completion) = admitted_scopes(&folded_coverage);
    assert_eq!(pending_completion, SweepCompletion::Incomplete);
    assert!(admitted_coverage.is_empty());
    assert!(scope_admitted(2, true, Some(2)));
    assert!(!scope_admitted(2, false, Some(2)));
    assert!(!scope_admitted(1, true, Some(2)));
    assert!(!scope_admitted(0, true, Some(0)));
    assert!(!scope_admitted(2, true, None));
    let (admitted_scope, completion_target) = admitted_scopes(&BTreeMap::new());
    assert!(admitted_scope.is_empty());
    assert_eq!(completion_target, SweepCompletion::Incomplete);
}

fn opened<T>(
    candidate: &Candidate,
    inspect: impl FnOnce(&snap::Snapshot<'_>) -> T,
) -> Result<T, Box<dyn std::error::Error>> {
    s08::validate_snapshot(&candidate.bytes, candidate.directory_length)?;
    let snapshot = snap::open(&identity(), &candidate.bytes)?;
    Ok(inspect(&snapshot))
}

fn tag_count(snapshot: &snap::Snapshot<'_>) -> Option<u32> {
    snapshot
        .section(SectionKind::Tags)
        .map(|section| section.frame.count)
}

fn records_complete(snapshot: &snap::Snapshot<'_>) -> Option<bool> {
    let section = snapshot.section(SectionKind::Records)?;
    let mut decoder = minicbor::Decoder::new(section.bytes);
    decoder.array().ok()?;
    decoder.bool().ok()
}

#[test]
fn candidate_opens_with_admitted_tags_and_honest_completion() -> TestResult {
    let complete = built(&read(&["i-2", "i-1"]), 1, 40).map_err(Refusal::as_str)?;
    let (tags, records, finished, count) = opened(&complete, |snapshot| {
        (
            tag_count(snapshot),
            records_complete(snapshot),
            snapshot.finished_at_ms(),
            snapshot
                .section(SectionKind::Records)
                .map(|section| section.frame.count),
        )
    })?;
    assert_eq!(
        (tags, records, finished, count),
        (Some(2), Some(true), 40, Some(2))
    );
    assert_eq!(complete.finished_ms, 40);
    assert_eq!(
        complete.digest,
        <[u8; 32]>::from(Sha256::digest(&complete.bytes))
    );

    let mut partial = read(&["i-1"]);
    partial.scopes.push(scope(
        OTHER,
        "us-east-1",
        "DescribeInstances",
        ScopeOutcome::Failed,
    ));
    let resolved_partial = built(&partial, 1, 40).map_err(Refusal::as_str)?;
    let (next_tags, next_records) = opened(&resolved_partial, |snapshot| {
        (tag_count(snapshot), records_complete(snapshot))
    })?;
    assert_eq!((next_tags, next_records), (Some(1), Some(false)));

    let mut untagged = read(&["i-1"]);
    if let Some(scope) = untagged.scopes.first_mut() {
        scope.outcome = ScopeOutcome::Partial;
    }
    let resolved_untagged = built(&untagged, 1, 40).map_err(Refusal::as_str)?;
    assert_eq!(opened(&resolved_untagged, tag_count)?, Some(0));
    Ok(())
}

#[test]
fn build_refuses_what_it_cannot_write_faithfully() {
    let base = read(&["i-1", "i-2"]);
    let mut missing_row = base.clone();
    missing_row.rows.pop();
    assert_eq!(built(&missing_row, 1, 40), Err(Refusal::Invalid));
    let mut other_row = base.clone();
    if let Some(row) = other_row.rows.last_mut() {
        row.key.id = "i-3".to_owned();
    }
    assert_eq!(built(&other_row, 1, 40), Err(Refusal::Invalid));
    let mut duplicate = base.clone();
    duplicate.records.extend(base.records.first().cloned());
    duplicate.rows.extend(base.rows.first().cloned());
    assert_eq!(built(&duplicate, 1, 40), Err(Refusal::Invalid));
    let mut negative = base.clone();
    if let Some(row) = negative.rows.first_mut() {
        row.first_seen_ms = -1;
    }
    assert_eq!(built(&negative, 1, 40), Err(Refusal::Invalid));
    let mut many_tags = base.clone();
    if let Some(row) = many_tags.rows.first_mut() {
        row.tags = (0..101)
            .map(|index| (format!("k{index}"), String::new()))
            .collect();
    }
    assert_eq!(built(&many_tags, 1, 40), Err(Refusal::Bounds));
    let mut bad_tag = base.clone();
    if let Some(row) = bad_tag.rows.first_mut() {
        row.tag = Some(StoredTag {
            last_complete_at_ms: Some(31),
            ..tag(30)
        });
    }
    assert_eq!(built(&bad_tag, 1, 40), Err(Refusal::Invalid));
    let mut bad_record = base.clone();
    if let Some(record) = bad_record.records.first_mut() {
        record.record = vec![0xff];
    }
    assert_eq!(built(&bad_record, 1, 40), Err(Refusal::Invalid));
    let mut bad_region = base.clone();
    if let Some(scope) = bad_region.scopes.first_mut() {
        scope.region = "cn-north-1".to_owned();
    }
    assert_eq!(built(&bad_region, 1, 40), Err(Refusal::Invalid));
    let mut bad_key = base;
    let keys = bad_key
        .records
        .iter_mut()
        .map(|record| &mut record.key)
        .chain(bad_key.rows.iter_mut().map(|row| &mut row.key));
    for key in keys {
        key.account = "not-an-account".to_owned();
    }
    assert_eq!(built(&bad_key, 1, 40), Err(Refusal::Invalid));
}

#[test]
fn untagged_rows_are_valid() -> TestResult {
    let mut read = read(&["i-1", "i-2"]);
    if let Some(row) = read.rows.first_mut() {
        row.tag = None;
    }
    let candidate = built(&read, 1, 40).map_err(Refusal::as_str)?;
    assert_eq!(opened(&candidate, tag_count)?, Some(1));
    Ok(())
}

#[test]
fn content_depends_on_the_clock_only_through_the_sweep_times() -> TestResult {
    let data = read(&["i-1", "i-2"]);
    let first = built(&data, 1, 40).map_err(Refusal::as_str)?;
    let again = built(&data, 1, 40).map_err(Refusal::as_str)?;
    assert_eq!(first, again);
    let later = built(&data, 5, 90).map_err(Refusal::as_str)?;
    assert_ne!(first.digest, later.digest);
    let latest = |candidate: &Candidate, started_ms| LatestFile {
        started_ms,
        finished_ms: candidate.finished_ms,
        digest: candidate.digest,
    };
    let restates =
        |read: &Read, files: &[LatestFile]| restates_latest(read, CATALOG, &identity(), files);
    assert!(restates(&data, &[latest(&first, 1)]));
    assert!(restates(&data, &[latest(&first, 1), latest(&later, 5)]));
    assert!(!restates(&data, &[latest(&first, 2)]));
    assert!(!restates(&data, &[]));
    let mut changed = data.clone();
    if let Some(record) = changed.records.first_mut() {
        record.record = hex(STOPPED);
    }
    let other = built(&changed, 1, 40).map_err(Refusal::as_str)?;
    assert!(!restates(&changed, &[latest(&first, 1)]));
    assert!(!restates(&data, &[latest(&first, 1), latest(&other, 1)]));
    assert!(!restates(
        &Read {
            catalog: None,
            ..data.clone()
        },
        &[latest(&first, 1)]
    ));
    let snapshot = snap::open(&identity(), &later.bytes)?;
    assert_eq!(
        latest_file(&snapshot, &later.bytes),
        Some(latest(&later, 5))
    );
    Ok(())
}

#[test]
fn fixed_point_stops_at_a_stable_length_or_the_cap() {
    let shrink = |guess: u64| Ok::<_, ()>(guess / 2 + 50);
    assert_eq!(
        fixed_point(4096, MAX_SEAL_ITERATIONS, shrink),
        Ok(Some(100))
    );
    assert_eq!(fixed_point(100, 1, shrink), Ok(Some(100)));
    assert_eq!(fixed_point(4096, 2, shrink), Ok(None));
    let mut calls = 0_usize;
    let oscillate = |guess: u64| {
        calls = calls.saturating_add(1);
        Ok::<_, ()>(guess ^ 1)
    };
    assert_eq!(fixed_point(0, MAX_SEAL_ITERATIONS, oscillate), Ok(None));
    assert_eq!(calls, MAX_SEAL_ITERATIONS);
    assert_eq!(fixed_point(7, 3, |_| Err::<u64, _>("boom")), Err("boom"));
    assert_eq!(fixed_point(7, 0, Ok::<_, ()>), Ok(None));
}

#[test]
fn sealed_directory_encodes_to_its_own_length() -> TestResult {
    let sections = build(&read(&["i-1"]), &identity(), 1, 40).map_err(Refusal::as_str)?;
    let (bytes, length) = seal(&sections).map_err(Refusal::as_str)?;
    let directory = directory_at(&sections, u64::try_from(length)?).map_err(Refusal::as_str)?;
    assert_eq!(bytes.get(..length), Some(directory.as_slice()));
    assert_eq!(directory.len(), length);
    s08::validate_snapshot(&bytes, length)?;
    let total = sections
        .iter()
        .map(|(_, _, item_bytes)| item_bytes.len())
        .sum::<usize>();
    assert_eq!(bytes.len(), length.saturating_add(total));
    Ok(())
}

#[test]
fn admission_follows_the_model_order() {
    let empty = Listing {
        files: 0,
        bytes: 0,
        latest_finished_ms: None,
    };
    let one = Listing {
        files: 1,
        bytes: 100,
        latest_finished_ms: Some(50),
    };
    assert_eq!(
        admission(None, true, 60, 1),
        Decision::Refuse(Refusal::HistoryInvalid)
    );
    assert_eq!(admission(Some(empty), false, 60, 1), Decision::Publish);
    assert_eq!(admission(Some(empty), true, 60, 1), Decision::Publish);
    assert_eq!(admission(Some(one), true, 40, 1), Decision::Unchanged);
    assert_eq!(
        admission(Some(one), false, 50, 1),
        Decision::Refuse(Refusal::Stale)
    );
    assert_eq!(
        admission(Some(one), false, 49, 1),
        Decision::Refuse(Refusal::Stale)
    );
    assert_eq!(admission(Some(one), false, 51, 1), Decision::Publish);
    let full = Listing {
        files: MAX_HISTORY_SNAPSHOTS,
        ..one
    };
    assert_eq!(
        admission(Some(full), false, 51, 1),
        Decision::Refuse(Refusal::Count)
    );
    let almost = Listing {
        files: MAX_HISTORY_SNAPSHOTS.saturating_sub(1),
        ..one
    };
    assert_eq!(admission(Some(almost), false, 51, 1), Decision::Publish);
    let overflow = Listing {
        files: usize::MAX,
        ..one
    };
    assert_eq!(
        admission(Some(overflow), false, 51, 1),
        Decision::Refuse(Refusal::Count)
    );
    let budget = MAX_HISTORY_INPUT_BYTES.saturating_sub(100);
    assert_eq!(admission(Some(one), false, 51, budget), Decision::Publish);
    assert_eq!(
        admission(Some(one), false, 51, budget.saturating_add(1)),
        Decision::Refuse(Refusal::Budget)
    );
    assert_eq!(
        admission(Some(one), false, 51, u64::MAX),
        Decision::Refuse(Refusal::Budget)
    );
    assert_eq!(admitted(Decision::Publish), s08::Admission::Publish);
    assert_eq!(admitted(Decision::Unchanged), s08::Admission::Unchanged);
    assert_eq!(
        admitted(Decision::Refuse(Refusal::Stale)),
        s08::Admission::Refuse(Refusal::Stale)
    );
}

#[test]
fn names_and_lines_are_fixed() {
    let candidate = Candidate {
        bytes: Vec::new(),
        directory_length: 0,
        digest: [0xab; 32],
        finished_ms: 1_766_400_000_000,
    };
    assert_eq!(
        candidate.file_name(),
        format!("0000001766400000000-{}.snap", "ab".repeat(32))
    );
    let lines = [
        (
            Outcome::Published("x.snap".to_owned()),
            "published x.snap\n",
            ExitCode::SUCCESS,
        ),
        (Outcome::Unchanged, "unchanged\n", ExitCode::SUCCESS),
        (
            Outcome::Refused(Refusal::Stale),
            "refused stale\n",
            ExitCode::from(3),
        ),
        (Outcome::Busy, "busy\n", ExitCode::from(4)),
    ];
    for (outcome, line, code) in lines {
        assert_eq!(report(outcome), (line.to_owned(), code));
    }
    let names = [
        (Refusal::Catalog, "catalog"),
        (Refusal::Clock, "clock"),
        (Refusal::Bounds, "bounds"),
        (Refusal::Future, "future"),
        (Refusal::Seal, "seal"),
        (Refusal::Invalid, "invalid"),
        (Refusal::HistoryInvalid, "history_invalid"),
        (Refusal::Stale, "stale"),
        (Refusal::Count, "count"),
        (Refusal::Budget, "budget"),
    ];
    for (refusal, name) in names {
        assert_eq!(refusal.as_str(), name);
    }
}

fn arbitrary_read() -> impl Strategy<Value = Read> {
    let regions = prop::sample::select(vec!["global", "us-east-1", "eu-west-1"]);
    let accounts = prop::sample::select(vec![ACCOUNT, OTHER]);
    let outcomes = prop::sample::select(vec![
        ScopeOutcome::Complete,
        ScopeOutcome::Complete,
        ScopeOutcome::Partial,
        ScopeOutcome::Failed,
    ]);
    let resource = (
        accounts.clone(),
        regions.clone(),
        0_u8..3,
        0_u8..20,
        any::<bool>(),
        0_i64..50,
        prop::option::of((0_i64..50, any::<bool>())),
    );
    let scope_strategy = (
        accounts,
        regions,
        prop::sample::select(vec!["A", "B"]),
        outcomes,
    );
    (
        prop::collection::vec(resource, 0..12),
        prop::collection::vec(scope_strategy, 1..10),
    )
        .prop_map(|(resources, scopes)| {
            let mut read = Read {
                catalog: Some(CATALOG.to_vec()),
                ..Read::default()
            };
            let mut seen = BTreeSet::new();
            for (account, region, kind, id, stopped, first, tagged) in resources {
                let key = key(
                    account,
                    region,
                    &format!("AWS::EC2::Kind{kind}"),
                    &format!("i-{id}"),
                );
                if !seen.insert(key.clone()) {
                    continue;
                }
                read.records.push(StoredRecord {
                    key: key.clone(),
                    record: hex(if stopped { STOPPED } else { RUNNING }),
                });
                read.rows.push(StoredRow {
                    key,
                    first_seen_ms: first,
                    last_changed_ms: first.saturating_add(1),
                    tags: vec![("Owner".to_owned(), format!("team-{kind}"))],
                    tag: tagged.map(|(observed, complete)| StoredTag {
                        coverage: if complete {
                            TagCoverage::Complete
                        } else {
                            TagCoverage::Partial
                        },
                        observed_at_ms: observed,
                        producer: TagSource::Inline,
                        last_complete_at_ms: complete.then_some(observed),
                    }),
                });
            }
            for (account, region, operation, outcome) in scopes {
                read.scopes.push(scope(account, region, operation, outcome));
            }
            read
        })
}

fn reversed(read: &Read) -> Read {
    let mut other = read.clone();
    other.records.reverse();
    other.rows.reverse();
    other.scopes.reverse();
    other
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(64))]

    #[test]
    fn accepted_builds_seal_validate_and_open(read in arbitrary_read(), started in 0_i64..60, span in 0_i64..60) {
        let finished = started.saturating_add(span);
        match built(&read, started, finished) {
            Ok(candidate) => {
                prop_assert!(s08::validate_snapshot(&candidate.bytes, candidate.directory_length).is_ok());
                let snapshot = snap::open(&identity(), &candidate.bytes);
                prop_assert!(snapshot.is_ok());
                let count = snapshot.ok().and_then(|inner_snapshot| {
                    inner_snapshot.section(SectionKind::Records).map(|section| section.frame.count)
                });
                prop_assert_eq!(count, u32::try_from(read.records.len()).ok());
            }
            Err(refusal) => {
                prop_assert_eq!(Some(refusal), first_refusal(checks(&read, CATALOG, started, finished)));
            }
        }
    }

    #[test]
    fn input_order_never_changes_the_file(read in arbitrary_read()) {
        prop_assert_eq!(built(&read, 50, 60), built(&reversed(&read), 50, 60));
        let backward = reversed(&read);
        prop_assert_eq!(
            fold_coverage(&read.scopes).into_iter().collect::<Vec<_>>(),
            fold_coverage(&backward.scopes).into_iter().collect::<Vec<_>>()
        );
    }
}

#[test]
fn sweep_axis_bounds_refuse_rather_than_truncate() {
    let mut wide = read(&[]);
    wide.scopes = (0..257)
        .map(|account| {
            scope(
                &format!("{account:012}"),
                "us-east-1",
                "DescribeInstances",
                ScopeOutcome::Complete,
            )
        })
        .collect();
    assert_eq!(built(&wide, 1, 40), Err(Refusal::Bounds));
    wide.scopes.pop();
    assert_eq!(built(&wide, 1, 40).err(), None);
}

#[test]
fn directory_refuses_a_file_over_the_size_limit() -> TestResult {
    let sections = build(&read(&["i-1"]), &identity(), 1, 40).map_err(Refusal::as_str)?;
    let payload = sections
        .iter()
        .map(|(_, _, bytes)| u64::try_from(bytes.len()))
        .sum::<Result<u64, _>>()?;
    let largest = MAX_FILE_BYTES.saturating_sub(payload);
    assert!(directory_at(&sections, largest).is_ok());
    assert_eq!(
        directory_at(&sections, largest.saturating_add(1)),
        Err(Refusal::Bounds)
    );
    Ok(())
}

#[test]
fn fold_scope_keeps_one_entry_per_tuple_and_refuses_past_the_coverage_bound() {
    let mut folded = BTreeMap::new();
    let entry = |index: usize, outcome| {
        scope(
            &format!("{:012}", index / 64),
            "us-east-1",
            &format!("Describe{}", index % 64),
            outcome,
        )
    };
    for index in 0..MAX_SWEEP_COVERAGE {
        assert_eq!(
            fold_scope(&mut folded, entry(index, ScopeOutcome::Complete)),
            Ok(())
        );
    }
    assert_eq!(
        fold_scope(&mut folded, entry(0, ScopeOutcome::Failed)),
        Ok(())
    );
    assert_eq!(folded.len(), MAX_SWEEP_COVERAGE);
    assert_eq!(
        folded
            .values()
            .filter(|outcome| **outcome != ScopeOutcome::Complete)
            .count(),
        1
    );
    assert_eq!(
        fold_scope(
            &mut folded,
            entry(MAX_SWEEP_COVERAGE, ScopeOutcome::Complete)
        ),
        Err(Refusal::Bounds)
    );
    assert_eq!(folded.len(), MAX_SWEEP_COVERAGE);

    let mut read = read(&[]);
    read.scopes = folded_scopes(folded);
    assert!(!checks(&read, CATALOG, 1, 40).over_bounds);
    read.scopes
        .push(entry(MAX_SWEEP_COVERAGE, ScopeOutcome::Complete));
    assert!(checks(&read, CATALOG, 1, 40).over_bounds);
}

proptest! {
    #![proptest_config(ProptestConfig::with_cases(64))]

    #[test]
    fn folding_page_by_page_equals_folding_every_key_at_once(read in arbitrary_read(), split in 0_usize..8) {
        let mut folded = BTreeMap::new();
        let (first, second) = read.scopes.split_at(split.min(read.scopes.len()));
        for scope in second.iter().chain(first) {
            prop_assert_eq!(fold_scope(&mut folded, scope.clone()), Ok(()));
        }
        let paged = folded_scopes(folded);
        prop_assert_eq!(
            fold_coverage(&paged).into_iter().collect::<Vec<_>>(),
            fold_coverage(&read.scopes).into_iter().collect::<Vec<_>>()
        );
        let mut once = read.clone();
        once.scopes = paged;
        prop_assert_eq!(built(&once, 50, 60), built(&read, 50, 60));
    }
}

fn read_in(region: &str) -> Read {
    let mut read = read(&["i-1"]);
    for record in &mut read.records {
        record.key.region = region.to_owned();
    }
    for row in &mut read.rows {
        row.key.region = region.to_owned();
    }
    for scope in &mut read.scopes {
        scope.region = region.to_owned();
    }
    read
}

#[test]
fn each_partition_round_trips_its_own_regions_and_refuses_others() -> TestResult {
    for (partition, region) in [
        (Partition::Aws, "us-east-1"),
        (Partition::AwsCn, "cn-north-1"),
        (Partition::AwsUsGov, "us-gov-west-1"),
    ] {
        let identity = SnapshotIdentity {
            partition,
            catalog_digest: &DIGEST,
        };
        let read = read_in(region);
        let built = candidate(&read, CATALOG, &identity, 1, 40).map_err(Refusal::as_str)?;
        s08::validate_snapshot(&built.bytes, built.directory_length)?;
        snap::open(&identity, &built.bytes)?;
        if partition != Partition::Aws {
            assert!(
                candidate(&read, CATALOG, &self::identity(), 1, 40).is_err(),
                "{region} was accepted as commercial"
            );
        }
    }
    Ok(())
}

#[test]
fn the_stored_tag_producer_reaches_the_snapshot() -> TestResult {
    let inline = read(&["i-1"]);
    let mut dedicated = inline.clone();
    for row in &mut dedicated.rows {
        if let Some(tag) = &mut row.tag {
            tag.producer = TagSource::Dedicated;
        }
    }
    let resolved_inline = built(&inline, 1, 40).map_err(Refusal::as_str)?;
    let resolved_dedicated = built(&dedicated, 1, 40).map_err(Refusal::as_str)?;
    opened(&resolved_dedicated, tag_count)?;
    assert_ne!(resolved_inline.bytes, resolved_dedicated.bytes);
    Ok(())
}
