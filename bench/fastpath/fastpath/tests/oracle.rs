//! Oracle test: every generated decoder in `fastpath::ops::ALL` must write exactly the rows
//! that `synth` says a response holds.
//!
//! The expected side is `synth::expected_rows` / `expected_token`, which read the synthesized
//! body with serde_json or roxmltree and the Smithy model. It shares no code with the decoders.
//! The actual side is the PGCOPY buffer a decoder writes, read back by [`read_tuples`].
//!
//! Comparison rules (each one is a contract, not a tolerance):
//! * text: byte-for-byte; int8: exact; bool: exact; float8: IEEE bit pattern;
//! * timestamptz: PostgreSQL microseconds since 2000-01-01 UTC;
//! * jsonb: version byte 1, then JSON text. Compared as JSON values, object keys unordered.
//!   Numbers compare exactly when both sides are integers, otherwise as f64. That is the only
//!   normalization: a JSON number written as `1` against an oracle float `1.0` is the same value.
//!
//! Failures are collected, not panicked on at first sight, and summarized per (op, column, kind).

use fastpath::copy::{CopyBuf, HEADER, row_prefix};
use fastpath::{OpEntry, Page, ops};
use serde_json::Value;
use std::collections::{BTreeMap, BTreeSet};
use std::fmt::Write as _;
use std::path::PathBuf;
use std::sync::atomic::{AtomicUsize, Ordering};
use synth::{Expected, Model, Response, SynthParams};

/// Pages per sequence; every page index is checked.
const PAGES: usize = 3;
/// Region written into every row's prefix; checked back.
const REGION: &str = "eu-west-2";
/// Summary lines printed on failure, at most.
const MAX_SUMMARY_LINES: usize = 200;
/// Microseconds between the Unix epoch and PostgreSQL's 2000-01-01 epoch.
const PG_EPOCH_UNIX_MICROS: i64 = 946_684_800_000_000;

/// Every registry operation: model directory and items-path override, as configured in
/// `fastpath/build.rs` (`OpSpec::items`). `tests` checks this table against `ops::ALL`.
const SOURCES: &[(&str, &str, Option<&str>)] = &[
    ("ec2_describe_regions", "ec2", Some("Regions")),
    ("ec2_describe_instances", "ec2", None),
    ("ec2_describe_vpcs", "ec2", None),
    ("ec2_describe_subnets", "ec2", None),
    ("ec2_describe_security_groups", "ec2", None),
    ("ec2_describe_volumes", "ec2", None),
    ("ec2_describe_network_interfaces", "ec2", None),
    ("ec2_describe_route_tables", "ec2", None),
    ("ec2_describe_internet_gateways", "ec2", None),
    ("ec2_describe_nat_gateways", "ec2", None),
    ("ec2_describe_snapshots", "ec2", None),
    ("ec2_describe_images", "ec2", None),
    ("ec2_describe_key_pairs", "ec2", Some("KeyPairs")),
    ("ec2_describe_launch_templates", "ec2", None),
    ("ec2_describe_addresses", "ec2", Some("Addresses")),
    ("iam_list_roles", "iam", None),
    ("iam_list_users", "iam", None),
    ("iam_list_policies", "iam", None),
    ("iam_list_groups", "iam", None),
    ("iam_list_instance_profiles", "iam", None),
    ("sts_get_caller_identity", "sts", Some("")),
    ("dynamodb_list_tables", "dynamodb", None),
    ("sqs_list_queues", "sqs", None),
    ("sns_list_topics", "sns", None),
    ("sns_list_subscriptions", "sns", None),
    ("kms_list_keys", "kms", None),
    ("kms_list_aliases", "kms", None),
    ("ecs_list_clusters", "ecs", None),
    (
        "cloudwatch_logs_describe_log_groups",
        "cloudwatch-logs",
        None,
    ),
    ("cloudformation_describe_stacks", "cloudformation", None),
    ("rds_describe_db_instances", "rds", None),
    ("rds_describe_db_clusters", "rds", None),
    (
        "elastic_load_balancing_v2_describe_load_balancers",
        "elastic-load-balancing-v2",
        None,
    ),
    (
        "elastic_load_balancing_v2_describe_target_groups",
        "elastic-load-balancing-v2",
        None,
    ),
    (
        "secrets_manager_list_secrets",
        "secrets-manager",
        Some("SecretList"),
    ),
    ("ssm_describe_parameters", "ssm", Some("Parameters")),
    ("ecr_describe_repositories", "ecr", None),
    ("sfn_list_state_machines", "sfn", None),
    ("kinesis_list_streams", "kinesis", Some("StreamSummaries")),
    ("elasticache_describe_cache_clusters", "elasticache", None),
    (
        "resource_explorer_2_list_views",
        "resource-explorer-2",
        None,
    ),
    (
        "resource_explorer_2_list_resources",
        "resource-explorer-2",
        None,
    ),
    ("s3_list_buckets", "s3", None),
    ("route_53_list_hosted_zones", "route-53", None),
    ("cloudfront_list_distributions", "cloudfront", None),
    ("lambda_list_functions", "lambda", None),
    ("eks_list_clusters", "eks", None),
    ("efs_describe_file_systems", "efs", None),
    ("api_gateway_get_rest_apis", "api-gateway", None),
];

/// Data cells compared so far, across all tests in this binary. A run that compares nothing
/// must not pass.
static CELLS: AtomicUsize = AtomicUsize::new(0);

/// One discrepancy between a decoder and the oracle.
#[derive(Clone, Debug)]
struct Failure {
    op: String,
    /// Decoder column name, or `-` when the discrepancy is not about one column.
    column: String,
    /// `value`, `null`, `prefix`, `count`, `token`, `decode`, `pgcopy`, `columns`, `simd`, `synth`.
    kind: &'static str,
    /// Seed, items, page, backend and row, as far as they apply.
    at: String,
    want: String,
    got: String,
}

impl Failure {
    fn new(
        op: &str,
        column: &str,
        kind: &'static str,
        at: &str,
        want: String,
        got: String,
    ) -> Self {
        Self {
            op: op.to_owned(),
            column: column.to_owned(),
            kind,
            at: at.to_owned(),
            want: short(want),
            got: short(got),
        }
    }
}

/// Keeps one summary field to a readable length.
fn short(s: String) -> String {
    if s.chars().count() <= 160 {
        return s;
    }
    let mut t: String = s.chars().take(157).collect();
    t.push_str("...");
    t
}

/// Maps a decoder column to the oracle's column name. The generator renames a row member that
/// collides with a prefix column (`region`, `sweep_id`) to `member_<name>`.
/// Top-level item members a table omits (`OpSpec::omit` in `build.rs`), by table. The
/// oracle drops them from the expected rows, so the decoder is checked without them.
const OMIT: &[(&str, &[&str])] = &[("lambda_list_functions", &["Environment"])];

/// Removes the omitted members of `table` from every expected row.
fn drop_omitted(rows: &mut [synth::Row], table: &str) {
    let omit = OMIT
        .iter()
        .find(|(t, _)| *t == table)
        .map_or(&[][..], |(_, m)| *m);
    for row in rows.iter_mut() {
        row.retain(|(n, _)| !omit.iter().any(|o| o.eq_ignore_ascii_case(n)));
    }
}

fn oracle_name(column: &str) -> &str {
    match column {
        "member_region" => "region",
        "member_sweep_id" => "sweep_id",
        other => other,
    }
}

/// Models loaded once, keyed by directory.
struct Models(BTreeMap<&'static str, Model>);

impl Models {
    fn load() -> Self {
        let dir = models_dir();
        let mut map = BTreeMap::new();
        for (_, dir_name, _) in SOURCES {
            if !map.contains_key(dir_name) {
                let model = Model::load_service(&dir, dir_name)
                    .unwrap_or_else(|e| panic!("loading {dir_name}: {e}"));
                map.insert(*dir_name, model);
            }
        }
        Self(map)
    }

    fn source(&self, table: &str) -> (&Model, Option<&'static str>) {
        let (_, dir, items) = SOURCES
            .iter()
            .find(|s| s.0 == table)
            .unwrap_or_else(|| panic!("{table} is not in SOURCES"));
        (&self.0[dir], *items)
    }
}

fn models_dir() -> PathBuf {
    match std::env::var_os("FASTPATH_MODELS") {
        Some(dir) => PathBuf::from(dir),
        None => PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../../.local/aws-models/models"),
    }
}

/// The two prefix values every row starts with, for one seed.
fn sweep_id(seed: u64) -> i64 {
    -(seed as i64) * 4_000_000_000 - 1
}

/// Splits `n` bytes off the front of `s`.
fn take(s: &[u8], n: usize) -> Result<(&[u8], &[u8]), String> {
    s.split_at_checked(n)
        .ok_or_else(|| format!("truncated: need {n} bytes, have {}", s.len()))
}

/// Reads the tuples of a PGCOPY buffer. The header is required; the trailer is optional.
/// Every length is bounds-checked, so malformed output is an error, not a panic.
fn read_tuples(buf: &[u8]) -> Result<Vec<Vec<Option<&[u8]>>>, String> {
    let mut rest = buf
        .strip_prefix(&HEADER[..])
        .ok_or("missing PGCOPY header")?;
    let mut rows = Vec::new();
    while !rest.is_empty() {
        let (count, tail) = take(rest, 2)?;
        let count = i16::from_be_bytes([count[0], count[1]]);
        rest = tail;
        if count == -1 {
            if !rest.is_empty() {
                return Err(format!("{} bytes after the trailer", rest.len()));
            }
            break;
        }
        if count < 0 {
            return Err(format!("field count {count}"));
        }
        let mut row = Vec::with_capacity(count as usize);
        for _ in 0..count {
            let (len, tail) = take(rest, 4)?;
            let len = i32::from_be_bytes([len[0], len[1], len[2], len[3]]);
            rest = tail;
            match len {
                -1 => row.push(None),
                n if n < 0 => return Err(format!("field length {n}")),
                n => {
                    let (value, tail) = take(rest, n as usize)?;
                    row.push(Some(value));
                    rest = tail;
                }
            }
        }
        rows.push(row);
    }
    Ok(rows)
}

fn show_expected(e: &Expected) -> String {
    format!("{e:?}")
}

/// A decoder field, rendered for its PostgreSQL type.
fn show_got(pg: &str, raw: Option<&[u8]>) -> String {
    let Some(v) = raw else {
        return "NULL".to_owned();
    };
    match (pg, v.len()) {
        ("bigint", 8) => i64::from_be_bytes(v.try_into().unwrap_or([0; 8])).to_string(),
        ("double precision", 8) => format!(
            "{:?}",
            f64::from_bits(u64::from_be_bytes(v.try_into().unwrap_or([0; 8])))
        ),
        ("boolean", 1) => (v[0] != 0).to_string(),
        ("timestamptz", 8) => {
            let us = i64::from_be_bytes(v.try_into().unwrap_or([0; 8]));
            format!("pg_us {us}")
        }
        ("jsonb", _) => format!("jsonb {}", String::from_utf8_lossy(v)),
        _ => format!("{:?}", String::from_utf8_lossy(v)),
    }
}

/// Compares one decoder field with the oracle value. `Err` carries what the decoder wrote.
fn compare(pg: &str, want: &Expected, got: Option<&[u8]>) -> Result<(), String> {
    let mismatch = || Err(show_got(pg, got));
    match (want, got) {
        (Expected::Null, None) => Ok(()),
        (_, None) => mismatch(),
        (Expected::Null, Some(_)) => mismatch(),
        (Expected::Text(s), Some(v)) if pg == "text" => {
            if v == s.as_bytes() {
                Ok(())
            } else {
                mismatch()
            }
        }
        (Expected::Int(i), Some(v)) if pg == "bigint" => {
            if v.len() == 8 && i64::from_be_bytes(v.try_into().unwrap_or([0; 8])) == *i {
                Ok(())
            } else {
                mismatch()
            }
        }
        (Expected::Float(f), Some(v)) if pg == "double precision" => {
            let bits = v.try_into().map(u64::from_be_bytes).ok();
            if bits == Some(f.to_bits()) {
                Ok(())
            } else {
                mismatch()
            }
        }
        (Expected::Bool(b), Some(v)) if pg == "boolean" => {
            if v == [u8::from(*b)] {
                Ok(())
            } else {
                mismatch()
            }
        }
        (Expected::TimestampMicrosUnix(unix), Some(v)) if pg == "timestamptz" => {
            let pg_us = v.try_into().map(i64::from_be_bytes).ok();
            if pg_us == Some(unix - PG_EPOCH_UNIX_MICROS) {
                Ok(())
            } else {
                mismatch()
            }
        }
        (Expected::Json(want), Some(v)) if pg == "jsonb" => {
            let Some((&1, text)) = v.split_first() else {
                return Err(format!(
                    "jsonb without version byte 1: {}",
                    show_got(pg, got)
                ));
            };
            let parsed: Value = serde_json::from_slice(text)
                .map_err(|e| format!("jsonb text is not JSON ({e}): {}", show_got(pg, got)))?;
            match json_diff("$", want, &parsed) {
                None => Ok(()),
                Some(at) => Err(format!("{at} in {}", show_got(pg, got))),
            }
        }
        _ => Err(format!("{} for a {pg} column", show_got(pg, got))),
    }
}

/// First difference between two JSON values, as a path and both sides. Numbers are equal when
/// both are integers with the same value, or else when their f64 values are equal.
fn json_diff(path: &str, want: &Value, got: &Value) -> Option<String> {
    let differs = || Some(format!("{path}: expected {want}, got {got}"));
    match (want, got) {
        (Value::Null, Value::Null) => None,
        (Value::Bool(a), Value::Bool(b)) if a == b => None,
        (Value::String(a), Value::String(b)) if a == b => None,
        (Value::Number(a), Value::Number(b)) => {
            let same = match (a.as_i64(), b.as_i64()) {
                (Some(x), Some(y)) => x == y,
                _ => match (a.as_u64(), b.as_u64()) {
                    (Some(x), Some(y)) => x == y,
                    _ => a.as_f64() == b.as_f64(),
                },
            };
            if same { None } else { differs() }
        }
        (Value::Array(a), Value::Array(b)) => {
            if a.len() != b.len() {
                return Some(format!(
                    "{path}: expected {} items, got {}",
                    a.len(),
                    b.len()
                ));
            }
            a.iter()
                .zip(b)
                .enumerate()
                .find_map(|(i, (x, y))| json_diff(&format!("{path}[{i}]"), x, y))
        }
        (Value::Object(a), Value::Object(b)) => {
            if let Some(k) = a.keys().find(|k| !b.contains_key(*k)) {
                return Some(format!("{path}: key {k:?} missing"));
            }
            if let Some(k) = b.keys().find(|k| !a.contains_key(*k)) {
                return Some(format!("{path}: unexpected key {k:?}"));
            }
            a.iter()
                .find_map(|(k, x)| json_diff(&format!("{path}.{k}"), x, &b[k]))
        }
        _ => differs(),
    }
}

/// What one decoder run produced, kept for the SIMD/portable comparison.
struct Decoded {
    page: Page,
    buf: Vec<u8>,
    token: Vec<u8>,
}

/// Runs one decoder backend on `resp` and checks it against the oracle rows and token.
fn decode_and_check(
    entry: &OpEntry,
    resp: &Response,
    want_rows: &[synth::Row],
    want_token: Option<&str>,
    (seed, simd): (u64, bool),
    at: &str,
    fails: &mut Vec<Failure>,
) -> Option<Decoded> {
    let op = entry.meta.operation;
    let prefix = row_prefix(sweep_id(seed), REGION);
    let mut out = CopyBuf::with_capacity(resp.body.len() * 2 + 64);
    let mut token = Vec::new();
    let page = match (entry.decode_page_with)(&resp.body, &mut out, &mut token, &prefix, simd) {
        Ok(page) => page,
        Err(e) => {
            fails.push(Failure::new(
                op,
                "-",
                "decode",
                at,
                "page".into(),
                format!("{e:?}"),
            ));
            return None;
        }
    };

    let want_has_token = want_token.is_some();
    if page.has_token != want_has_token || token != want_token.unwrap_or_default().as_bytes() {
        fails.push(Failure::new(
            op,
            "-",
            "token",
            at,
            format!("{want_token:?}"),
            format!(
                "has_token={} {:?}",
                page.has_token,
                String::from_utf8_lossy(&token)
            ),
        ));
    }

    let tuples = match read_tuples(&out.buf) {
        Ok(t) => t,
        Err(e) => {
            fails.push(Failure::new(
                op,
                "-",
                "pgcopy",
                at,
                "PGCOPY tuples".into(),
                e,
            ));
            return Some(Decoded {
                page,
                buf: out.buf,
                token,
            });
        }
    };
    let counts = [
        ("page.rows", page.rows as usize),
        ("CopyBuf.rows", out.rows as usize),
        ("tuples", tuples.len()),
    ];
    for (what, got) in counts {
        if got != want_rows.len() {
            fails.push(Failure::new(
                op,
                "-",
                "count",
                at,
                format!("{} rows ({what})", want_rows.len()),
                got.to_string(),
            ));
        }
    }

    for (r, (tuple, want)) in tuples.iter().zip(want_rows).enumerate() {
        let row_at = format!("{at} row={r}");
        check_row(entry, tuple, want, seed, &row_at, fails);
    }
    Some(Decoded {
        page,
        buf: out.buf,
        token,
    })
}

/// Checks one decoded row: prefix fields, then every data column by name.
fn check_row(
    entry: &OpEntry,
    tuple: &[Option<&[u8]>],
    want: &synth::Row,
    seed: u64,
    at: &str,
    fails: &mut Vec<Failure>,
) {
    let op = entry.meta.operation;
    if tuple.len() != entry.columns.len() {
        fails.push(Failure::new(
            op,
            "-",
            "count",
            at,
            format!("{} fields", entry.columns.len()),
            format!("{} fields", tuple.len()),
        ));
        return;
    }
    let want_sweep = sweep_id(seed).to_be_bytes();
    if tuple[0] != Some(&want_sweep[..]) {
        let got = show_got("bigint", tuple[0]);
        fails.push(Failure::new(
            op,
            "sweep_id",
            "prefix",
            at,
            sweep_id(seed).to_string(),
            got,
        ));
    }
    if tuple[1] != Some(REGION.as_bytes()) {
        fails.push(Failure::new(
            op,
            "region",
            "prefix",
            at,
            REGION.into(),
            show_got("text", tuple[1]),
        ));
    }

    for (idx, (name, pg)) in entry.columns.iter().enumerate().skip(2) {
        let oracle = oracle_name(name);
        let Some((_, want_value)) = want.iter().find(|(n, _)| n == oracle) else {
            // Reported once per op by `check_columns`.
            continue;
        };
        CELLS.fetch_add(1, Ordering::Relaxed);
        if let Err(got) = compare(pg, want_value, tuple[idx]) {
            fails.push(Failure::new(
                op,
                name,
                "value",
                at,
                show_expected(want_value),
                got,
            ));
        }
    }
}

/// Column set check: decoder data columns against the oracle's member names. Reads one item.
fn check_columns(entry: &OpEntry, model: &Model, items: Option<&str>, fails: &mut Vec<Failure>) {
    let op = entry.meta.operation;
    let at = "seed=1 items=1 page=0";
    let params = SynthParams {
        items: 1,
        page: 0,
        pages: PAGES,
        seed: 1,
        items_path_override: items,
    };
    let resp = match synth::respond(model, op, &params) {
        Ok(r) => r,
        Err(e) => {
            return fails.push(Failure::new(
                op,
                "-",
                "synth",
                at,
                "response".into(),
                e.to_string(),
            ));
        }
    };
    let rows = match synth::expected_rows(model, op, &resp, items) {
        Ok(mut r) => {
            drop_omitted(&mut r, entry.meta.table);
            r
        }
        Err(e) => {
            return fails.push(Failure::new(
                op,
                "-",
                "synth",
                at,
                "rows".into(),
                e.to_string(),
            ));
        }
    };
    let Some(row) = rows.first() else {
        return fails.push(Failure::new(
            op,
            "-",
            "count",
            at,
            "1 row".into(),
            "0 rows".into(),
        ));
    };
    let want: BTreeSet<&str> = row.iter().map(|(n, _)| n.as_str()).collect();
    let got: BTreeSet<&str> = entry
        .columns
        .iter()
        .skip(2)
        .map(|(n, _)| oracle_name(n))
        .collect();
    for name in got.difference(&want) {
        fails.push(Failure::new(
            op,
            name,
            "columns",
            at,
            "absent from the oracle".into(),
            "decoder column".into(),
        ));
    }
    for name in want.difference(&got) {
        fails.push(Failure::new(
            op,
            name,
            "columns",
            at,
            "oracle member".into(),
            "no decoder column".into(),
        ));
    }
}

/// Checks every page of every (seed, items) pair for one operation, both backends.
fn check_op(
    entry: &OpEntry,
    model: &Model,
    items_path: Option<&str>,
    seeds: &[u64],
    items: &[usize],
    fails: &mut Vec<Failure>,
) {
    let op = entry.meta.operation;
    check_columns(entry, model, items_path, fails);
    for &seed in seeds {
        for &n in items {
            for page in 0..PAGES {
                let base = format!("seed={seed} items={n} page={page}");
                let params = SynthParams {
                    items: n,
                    page,
                    pages: PAGES,
                    seed,
                    items_path_override: items_path,
                };
                let resp = match synth::respond(model, op, &params) {
                    Ok(r) => r,
                    Err(e) => {
                        fails.push(Failure::new(
                            op,
                            "-",
                            "synth",
                            &base,
                            "response".into(),
                            e.to_string(),
                        ));
                        continue;
                    }
                };
                let want_rows = match synth::expected_rows(model, op, &resp, items_path) {
                    Ok(mut r) => {
                        drop_omitted(&mut r, entry.meta.table);
                        r
                    }
                    Err(e) => {
                        fails.push(Failure::new(
                            op,
                            "-",
                            "synth",
                            &base,
                            "rows".into(),
                            e.to_string(),
                        ));
                        continue;
                    }
                };
                let want_token = match synth::expected_token(model, op, &resp) {
                    Ok(t) => t,
                    Err(e) => {
                        fails.push(Failure::new(
                            op,
                            "-",
                            "synth",
                            &base,
                            "token".into(),
                            e.to_string(),
                        ));
                        continue;
                    }
                };
                if want_token != resp.next_token {
                    fails.push(Failure::new(
                        op,
                        "-",
                        "synth",
                        &base,
                        format!("{want_token:?}"),
                        format!("{:?}", resp.next_token),
                    ));
                }
                let token = want_token.as_deref();
                let portable = decode_and_check(
                    entry,
                    &resp,
                    &want_rows,
                    token,
                    (seed, false),
                    &format!("{base} simd=false"),
                    fails,
                );
                let simd = decode_and_check(
                    entry,
                    &resp,
                    &want_rows,
                    token,
                    (seed, true),
                    &format!("{base} simd=true"),
                    fails,
                );
                if let (Some(a), Some(b)) = (&simd, &portable) {
                    let at = format!("{base} simd=true vs portable");
                    if a.buf != b.buf || a.page != b.page || a.token != b.token {
                        fails.push(Failure::new(
                            op,
                            "-",
                            "simd",
                            &at,
                            format!("portable {} bytes, {:?}", b.buf.len(), b.page),
                            format!("simd {} bytes, {:?}", a.buf.len(), a.page),
                        ));
                    }
                }
            }
        }
    }
}

/// Runs the oracle over the registry. Returns every discrepancy.
fn run(seeds: &[u64], items: &[usize]) -> Vec<Failure> {
    let models = Models::load();
    let mut fails = Vec::new();
    for entry in ops::ALL {
        let (model, items_path) = models.source(entry.meta.table);
        check_op(entry, model, items_path, seeds, items, &mut fails);
    }
    fails
}

/// One line per (op, column, kind) group: count and first example. Capped at
/// `MAX_SUMMARY_LINES`.
fn summarize(fails: &[Failure]) -> String {
    let mut groups: BTreeMap<(&str, &str, &str), (usize, &Failure)> = BTreeMap::new();
    for f in fails {
        groups
            .entry((f.op.as_str(), f.column.as_str(), f.kind))
            .and_modify(|g| g.0 += 1)
            .or_insert((1, f));
    }
    let mut out = format!(
        "{} discrepancies in {} groups (op.column [kind]):\n",
        fails.len(),
        groups.len()
    );
    let budget = MAX_SUMMARY_LINES - 1;
    for (shown, ((op, col, kind), (n, f))) in groups.iter().enumerate() {
        if shown == budget {
            let _ = writeln!(out, "... {} more groups not shown", groups.len() - shown);
            break;
        }
        let _ = writeln!(
            out,
            "{op}.{col} [{kind}] x{n}: first at {}: expected {}, got {}",
            f.at, f.want, f.got
        );
    }
    out
}

fn assert_clean(fails: Vec<Failure>) {
    let cells = CELLS.load(Ordering::Relaxed);
    eprintln!("oracle: {cells} data cells compared so far");
    assert!(cells > 0, "no cell was compared");
    if !fails.is_empty() {
        let summary = summarize(&fails);
        eprintln!("{summary}");
        panic!("{}", summary.lines().next().unwrap_or("oracle failures"));
    }
}

#[test]
fn sources_cover_the_registry_exactly() {
    let registry: BTreeSet<&str> = ops::ALL.iter().map(|e| e.meta.table).collect();
    let sources: BTreeSet<&str> = SOURCES.iter().map(|s| s.0).collect();
    assert_eq!(registry.len(), ops::ALL.len(), "duplicate table names");
    assert_eq!(sources.len(), SOURCES.len(), "duplicate entries in SOURCES");
    assert_eq!(
        registry, sources,
        "SOURCES must list exactly the registry operations"
    );
}

/// Quick subset: one seed, few item counts, every op, every page, both backends.
#[test]
fn every_decoder_matches_the_oracle_quick() {
    assert_clean(run(&[1], &[0, 1, 17]));
}

/// Full matrix: four seeds, item counts 0, 1, 17 and 250, every op, page and backend.
#[test]
#[ignore = "slow: full seed/item matrix, run with --ignored"]
fn every_decoder_matches_the_oracle_full() {
    assert_clean(run(&[1, 2, 3, 4], &[0, 1, 17, 250]));
}
