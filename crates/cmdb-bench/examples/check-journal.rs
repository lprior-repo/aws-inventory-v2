//! Verify a suite journal against its sync receipts, manifest and report.
//! A valid interrupted prefix is diagnostic only. Database ledger pairing
//! cannot establish that PostgreSQL databases were actually removed.
use serde::Deserialize;
use serde_json::{Value, json};
use sha2::{Digest, Sha256};
use std::{
    collections::{BTreeMap, BTreeSet},
    fs,
    io::Read,
    path::{Path, PathBuf},
    process::ExitCode,
};

type Result<T> = std::result::Result<T, Box<dyn std::error::Error>>;
type Cases = BTreeMap<String, Value>;
const LIMIT: u64 = 256 << 20;
const MAX_CASES: usize = 50_000;

fn read(path: &Path, limit: u64) -> Result<Vec<u8>> {
    let metadata = fs::metadata(path)?;
    if !metadata.is_file() || metadata.len() > limit {
        return Err(format!("expected a bounded regular file at {}", path.display()).into());
    }
    let mut data = Vec::new();
    let size = fs::File::open(path)?
        .take(limit.saturating_add(1))
        .read_to_end(&mut data)?;
    if u64::try_from(size)? != metadata.len() {
        return Err(format!("file size changed while reading {}", path.display()).into());
    }
    Ok(data)
}

// A short JSON array of tiny values expands substantially when materialized.
// Limit top-level case lists before deserialization, and allow the suite's
// four million retained latencies plus room for other fields and containers.
fn decode(data: &[u8], suite_file: bool) -> Result<Value> {
    let mut depth = 0_usize;
    let mut keys = 0_usize;
    let mut remaining = 8_000_000_usize;
    let mut rows = None;
    let mut quoted = false;
    let mut bytes = data.iter();
    while let Some(&b) = bytes.next() {
        match b {
            b'\\' if quoted => {
                bytes.next();
            }
            b'"' => quoted = !quoted,
            _ if quoted => (),
            b':' => keys = keys.saturating_add(1),
            b'[' | b'{' | b',' => {
                remaining = remaining
                    .checked_sub(1)
                    .ok_or("JSON structure limit exceeded")?;
                if b == b',' {
                    if depth == 2
                        && let Some(n) = &mut rows
                    {
                        *n = usize::checked_sub(*n, 1).ok_or("too many cases")?;
                    }
                } else {
                    depth = depth.saturating_add(1);
                    if suite_file && depth == 2 && b == b'[' {
                        rows = Some(MAX_CASES.saturating_sub(1));
                    }
                }
            }
            b']' | b'}' => {
                if depth == 2 {
                    rows = None;
                }
                depth = depth.saturating_sub(1);
            }
            _ => (),
        }
    }
    let value: Value = serde_json::from_slice(data)?;
    // JSON object keys are unique in Value. Comparing with the original
    // separator count also catches equivalent escaped spellings of a key.
    if !value.is_object() || keys != key_count(&value) {
        return Err("expected a JSON object with unique keys".into());
    }
    Ok(value)
}

fn key_count(value: &Value) -> usize {
    match value {
        Value::Array(items) => items.iter().map(key_count).fold(0, usize::saturating_add),
        Value::Object(fields) => fields
            .values()
            .map(key_count)
            .fold(fields.len(), usize::saturating_add),
        _ => 0,
    }
}

#[derive(Deserialize)]
struct Manifest {
    selected: usize,
    cases: Vec<Value>,
}

fn cases(path: &Path) -> Result<Cases> {
    let manifest: Manifest = serde_json::from_value(decode(&read(path, LIMIT)?, true)?)?;
    if manifest.selected == 0 || manifest.selected != manifest.cases.len() {
        return Err("empty or incomplete manifest".into());
    }
    let mut expected = Cases::new();
    for entry in manifest.cases {
        let id = entry
            .pointer("/metadata/id")
            .and_then(Value::as_str)
            .filter(|id| !id.is_empty())
            .ok_or("missing case ID")?
            .to_owned();
        if expected.insert(id, entry).is_some() {
            return Err("duplicate manifest case".into());
        }
    }
    Ok(expected)
}

fn registrations(root: &Path) -> Result<(usize, usize)> {
    let workers = root.join("workers");
    let (mut owned, mut unconfirmed) = (0_usize, 0_usize);
    if workers.try_exists()? {
        for (index, worker) in fs::read_dir(workers)?.enumerate() {
            if index >= MAX_CASES {
                return Err("too many worker directories".into());
            }
            let path = worker?.path().join("db-names");
            if !path.try_exists()? {
                continue;
            }
            let data = read(&path, 65_536)?;
            let mut pending = BTreeSet::new();
            for (i, line) in std::str::from_utf8(&data)?
                .split_inclusive('\n')
                .enumerate()
            {
                if i >= 440 {
                    return Err("too many registrations".into());
                }
                let line = line.strip_suffix('\n').ok_or("torn registration")?;
                let (state, name) = line
                    .split_once('\t')
                    .filter(|(_, name)| !name.is_empty() && !name.contains('\t'))
                    .ok_or("invalid registration")?;
                match state {
                    "pending" if pending.insert(name) => (),
                    "owned" if pending.remove(name) => {
                        owned = owned.checked_add(1).ok_or("registration overflow")?
                    }
                    _ => {
                        return Err(
                            format!("invalid registration ledger {}", path.display()).into()
                        );
                    }
                }
            }
            unconfirmed = unconfirmed
                .checked_add(pending.len())
                .ok_or("registration overflow")?;
        }
    }
    Ok((owned, unconfirmed))
}

#[derive(Deserialize)]
struct Report {
    counts: Counts,
    results: Vec<Value>,
}

#[derive(Deserialize)]
struct Counts {
    passed: usize,
    selected: Option<usize>,
    executed: Option<usize>,
    #[serde(default)]
    failed: usize,
    #[serde(default)]
    cancelled: usize,
    #[serde(default)]
    timed_out: usize,
    #[serde(default)]
    skipped: usize,
}

fn median(sync: &[u64]) -> Result<Value> {
    let Some((left, right)) = sync.split_at_checked(sync.len() / 2) else {
        return Err("invalid median split".into());
    };
    let Some(&high) = right.first() else {
        return Ok(Value::Null);
    };
    if !sync.len().is_multiple_of(2) {
        return Ok(high.into());
    }
    let &low = left.last().ok_or("missing middle value")?;
    let midpoint = low.midpoint(high);
    if low % 2 == high % 2 {
        Ok(midpoint.into())
    } else {
        Ok(serde_json::from_str(&format!("{midpoint}.5"))?)
    }
}

fn check(root: &Path, expected: &Cases) -> Result<Value> {
    let report = root.join("report.json");
    let report = if report.try_exists()? {
        let value = decode(&read(&report, LIMIT)?, true)?;
        if !value.get("counts").is_some_and(Value::is_object) {
            return Err("expected report counts object".into());
        }
        Some(serde_json::from_value::<Report>(value)?)
    } else {
        None
    };
    let journal = read(&root.join("results.jsonl"), LIMIT)?;
    let mut lines = journal.split_inclusive(|&b| b == b'\n');
    let log = read(&root.join("sync.log"), LIMIT)?;
    let mut sync = Vec::new();
    let mut seen = BTreeSet::new();
    let mut passed = true;
    for raw in log.split_inclusive(|&b| b == b'\n') {
        // Other worker diagnostics may share stderr. A torn final receipt
        // cannot authorize another record after an abrupt interruption.
        let line = String::from_utf8_lossy(raw);
        if !line.contains("journal_sync_ns=") && !line.contains("journal_sha256=") {
            continue;
        }
        if !raw.ends_with(b"\n") {
            if report.is_some() {
                return Err("torn receipt".into());
            }
            break;
        }
        let mut fields = line.split_ascii_whitespace();
        let index = sync.len();
        let position = format!("[{}/{}]", index.saturating_add(1), expected.len());
        if fields.next() != Some(position.as_str()) {
            return Err(format!("invalid receipt sequence at {index}").into());
        }
        let status = match fields.next() {
            Some("Passed") => "passed",
            Some("Cancelled") => "cancelled",
            Some("Failed") => "failed",
            Some("TimedOut") => "timed_out",
            Some("Skipped") => "skipped",
            _ => return Err("invalid receipt status".into()),
        };
        let id = fields.next().ok_or("missing receipt case")?;
        let latency = fields
            .next()
            .and_then(|v| v.strip_prefix("journal_sync_ns="))
            .filter(|v| v.bytes().all(|b| b.is_ascii_digit()))
            .ok_or("missing sync latency")?
            .parse::<u64>()?;
        let sha = fields
            .next()
            .and_then(|v| v.strip_prefix("journal_sha256="))
            .ok_or("missing checksum")?;
        let record = lines
            .next()
            .ok_or("acknowledged record missing from journal")?;
        if fields.next().is_some()
            || !record.ends_with(b"\n")
            || base16ct::lower::encode_string(&Sha256::digest(record)) != sha
        {
            return Err(format!("journal checksum mismatch at {index}").into());
        }
        let row: Value = decode(record, false)?;
        let entry = expected.get(id).ok_or("unknown journal case")?;
        if !seen.insert(id.to_owned())
            || row.get("entry") != Some(entry)
            || row.get("status").and_then(Value::as_str) != Some(status)
            || report
                .as_ref()
                .is_some_and(|r| r.results.get(index) != Some(&row))
        {
            return Err(format!("unexpected journal entry at {index}").into());
        }
        passed &= status == "passed";
        sync.push(latency);
    }
    let unverified = lines.count();
    let (owned, unconfirmed) = registrations(root)?;
    let mut complete = false;
    if let Some(report) = report {
        if seen.len() != expected.len() || unverified != 0 || report.results.len() != sync.len() {
            return Err("journal, report and manifest disagree".into());
        }
        let counts = report.counts;
        complete = passed
            && unconfirmed == 0
            && counts.passed == expected.len()
            && counts.selected.is_none_or(|n| n == expected.len())
            && counts.executed.is_none_or(|n| n == expected.len())
            && counts.failed == 0
            && counts.cancelled == 0
            && counts.timed_out == 0
            && counts.skipped == 0;
    }
    sync.sort_unstable();
    #[cfg(unix)]
    let device = std::os::unix::fs::MetadataExt::dev(&root.metadata()?);
    #[cfg(not(unix))]
    let device = None::<u64>;
    Ok(json!({
        "output":root.to_string_lossy(), "device":device, "selected":expected.len(), "synced":sync.len(),
        "unverified_lines":unverified, "registrations":owned, "unconfirmed":unconfirmed,
        "complete":complete, "median_sync_ns":median(&sync)?, "max_sync_ns":sync.last(),
    }))
}

fn run(roots: impl Iterator<Item = PathBuf>) -> Result<bool> {
    let mut reference = None;
    let mut passed = true;
    for root in roots {
        let manifest = cases(&root.join("manifest.json"))?;
        if reference
            .as_ref()
            .is_some_and(|previous| previous != &manifest)
        {
            return Err("cannot compare different workloads".into());
        }
        let summary = check(&root, &manifest)?;
        passed &= summary.get("complete") == Some(&Value::Bool(true));
        println!("{summary}");
        reference = Some(manifest);
    }
    if reference.is_none() {
        return Err("usage: check-journal OUT [OUT ...]".into());
    }
    Ok(passed)
}

fn main() -> Result<ExitCode> {
    Ok(if run(std::env::args_os().skip(1).map(PathBuf::from))? {
        ExitCode::SUCCESS
    } else {
        ExitCode::FAILURE
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn fixture(other: &str) -> Result<tempfile::TempDir> {
        let root = tempfile::tempdir()?;
        let mut results = Vec::new();
        let mut cases = Vec::new();
        let mut receipts = String::new();
        let mut journal = String::new();
        for (n, id, latency) in [(1, "one", 13), (2, other, 12)] {
            let case = json!({"metadata":{"id":id}});
            let row = json!({"entry":case, "status":"passed"});
            let record = format!("{row}\n");
            let sha = base16ct::lower::encode_string(&Sha256::digest(&record));
            receipts.push_str(&format!(
                "[{n}/2] Passed {id} journal_sync_ns={latency} journal_sha256={sha}\n"
            ));
            journal.push_str(&record);
            cases.push(case);
            results.push(row);
        }
        for (file, text) in [
            (
                "manifest.json",
                json!({"selected":2,"cases":cases}).to_string(),
            ),
            (
                "report.json",
                json!({"counts":{"passed":2},"results":results}).to_string(),
            ),
            ("results.jsonl", journal),
            ("sync.log", receipts),
        ] {
            fs::write(root.path().join(file), text)?;
        }
        Ok(root)
    }

    fn verify(root: &Path) -> Result<Value> {
        check(root, &cases(&root.join("manifest.json"))?)
    }

    #[track_caller]
    fn require(ok: bool) -> Result<()> {
        if !ok {
            return Err(format!("check failed at {}", std::panic::Location::caller()).into());
        }
        Ok(())
    }

    #[test]
    fn complete_and_interrupted() -> Result<()> {
        let dir = fixture("two")?;
        let root = dir.path();
        let report = verify(root)?;
        require(report.get("complete") == Some(&json!(true)))?;
        require(report.get("median_sync_ns") == Some(&json!(12.5)))?;
        require(report.get("max_sync_ns") == Some(&json!(13)))?;
        let log = root.join("sync.log");
        fs::write(&log, fs::read_to_string(&log)?.trim_end())?;
        require(verify(root).is_err())?;
        fs::remove_file(root.join("report.json"))?;
        let path = root.join("results.jsonl");
        let journal = fs::read_to_string(&path)?;
        let first = journal.lines().next().ok_or("missing record")?;
        fs::write(&path, format!("{first}\n{{"))?;
        let prefix = verify(root)?;
        require(prefix.get("synced") == Some(&json!(1)))?;
        require(prefix.get("unverified_lines") == Some(&json!(1)))?;
        require(prefix.get("complete") == Some(&json!(false)))?;
        Ok(())
    }

    #[test]
    fn missing_reordered_torn_and_corrupt_records_fail() -> Result<()> {
        let dir = fixture("two")?;
        let root = dir.path();
        let path = root.join("results.jsonl");
        let records = fs::read_to_string(&path)?;
        let (first, last) = records.split_once('\n').ok_or("missing line")?;
        for text in [
            format!("{first}\n"),
            format!("{last}{first}\n"),
            records.trim_end().to_owned(),
            records.replace("passed", "failed"),
        ] {
            fs::write(&path, text)?;
            require(verify(root).is_err())?;
        }
        Ok(())
    }

    #[test]
    fn registration_requires_complete_pairs() -> Result<()> {
        let dir = fixture("two")?;
        let root = dir.path();
        fs::create_dir_all(root.join("workers/0"))?;
        let ledger = root.join("workers/0/db-names");
        fs::write(&ledger, "pending\tdb\n")?;
        require(verify(root)?.get("complete") == Some(&json!(false)))?;
        for invalid in [
            "owned\tdb\n",
            "pending\tdb\nowned\tdb",
            "pending\tdb\npending\tdb\n",
        ] {
            fs::write(&ledger, invalid)?;
            require(verify(root).is_err())?;
        }
        fs::write(&ledger, "pending\tdb\nowned\tdb\n")?;
        let paired = verify(root)?;
        require(paired.get("complete") == Some(&json!(true)))?;
        require(paired.get("registrations") == Some(&json!(1)))?;
        Ok(())
    }

    #[test]
    fn different_cases_or_duplicate_manifest_fail() -> Result<()> {
        let first = fixture("two")?;
        let second = fixture("three")?;
        let duplicate = fixture("one")?;
        require(verify(duplicate.path()).is_err())?;
        let a = first.path().to_owned();
        require(run([a.clone(), a.clone()].into_iter())?)?;
        require(run([a, second.path().to_owned()].into_iter()).is_err())?;
        Ok(())
    }

    #[test]
    fn report_and_receipts_must_agree() -> Result<()> {
        let dir = fixture("two")?;
        let root = dir.path();
        let report = root.join("report.json");
        let original = fs::read_to_string(&report)?;
        fs::write(
            &report,
            original.replace("passed\":2", "passed\":2,\"failed\":1"),
        )?;
        require(verify(root)?.get("complete") == Some(&json!(false)))?;
        fs::write(&report, original.replace("two", "changed"))?;
        require(verify(root).is_err())?;
        fs::write(&report, original)?;
        let log = root.join("sync.log");
        let original = fs::read_to_string(&log)?;
        for altered in [
            original.replace("[1/2]", "[2/2]"),
            original.replace("Passed", "Failed"),
            original.replace("journal_sync_ns=", "journal_sync_ns=+"),
        ] {
            fs::write(&log, altered)?;
            require(verify(root).is_err())?;
        }
        Ok(())
    }

    #[test]
    fn bounds_apply_before_expanding_json() -> Result<()> {
        let data = format!("{{\"cases\":[{}0]}}", "0,".repeat(MAX_CASES));
        require(decode(data.as_bytes(), true).is_err())?;
        let quoted = json!({"text":",[".repeat(MAX_CASES)});
        require(decode(&serde_json::to_vec(&quoted)?, true)? == quoted)?;
        let dir = fixture("two")?;
        let file = dir.path().join("manifest.json");
        fs::File::create(&file)?.set_len(LIMIT.saturating_add(1))?;
        require(verify(dir.path()).is_err())?;
        Ok(())
    }

    #[test]
    fn reject_positional_json_and_duplicate_keys() -> Result<()> {
        let dir = fixture("two")?;
        let root = dir.path();
        let report = root.join("report.json");
        let text = fs::read_to_string(&report)?;
        for invalid in [
            text.replace("{\"passed\":2}", "[2]"),
            text.replace("\"status\":", r#""status":"failed","statu\u0073":"#),
        ] {
            fs::write(&report, invalid)?;
            require(verify(root).is_err())?;
        }
        require(decode(br#"[1,[{"metadata":{"id":"one"}}]]"#, true).is_err())?;
        Ok(())
    }
}
