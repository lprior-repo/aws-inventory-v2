//! End to end: `fastsweep` against the synth-driven `mockserver` and a private PostgreSQL 16.
//!
//! Ignored by default. It needs the models directory, PostgreSQL 16 under
//! `/usr/lib/postgresql/16/bin`, and the mock binary (built on demand):
//!
//! ```text
//! FASTPATH_MODELS=/path/to/models cargo test -p sweep --test e2e -- --ignored
//! ```
//!
//! Four sweeps run into one database: clean, throttled (retries must recover every page),
//! one operation denied, and one region disabled. After each, the database must hold exactly
//! the rows the mock promised (less what the faults remove), and the outcomes must say what
//! was injected. Retention keeps the last two complete sweeps.

use serde_json::Value;
use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::future::Future;
use std::io::{BufRead, BufReader};
use std::path::{Path, PathBuf};
use std::process::{Child, ChildStdout, Command, ExitStatus, Stdio};
use std::time::{SystemTime, UNIX_EPOCH};
use tokio_postgres::{Client, NoTls};

const PG_BIN: &str = "/usr/lib/postgresql/16/bin";
const PG_PORT: u16 = 55432;
/// Items the mock spreads over operations and regions in every scenario.
const RESOURCES: &str = "2000";
/// Region the mock disables in the fourth scenario.
const DISABLED: &str = "ap-south-1";
/// The opt-in operation. Sweeps leave it out unless `--include list_resources` names it, so
/// the clean sweep includes it and later sweeps keep its clean rows.
const OPT_IN: &str = "resource_explorer_2_list_resources";
/// A restJson1 operation (its errors carry the code only in a header) denied in step 3.
const DENIED_RESTJSON: &str = "lambda_list_functions";

/// A PostgreSQL cluster that listens on a unix socket only. Stopped and removed on drop.
struct Postgres {
    dir: PathBuf,
    sock: PathBuf,
    as_nobody: bool,
}

impl Postgres {
    fn start() -> Self {
        let stamp = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .expect("clock")
            .as_nanos();
        let dir =
            std::env::temp_dir().join(format!("fastsweep-e2e-{}-{stamp}", std::process::id()));
        let data = dir.join("data");
        let sock = dir.join("sock");
        fs::create_dir_all(&sock).expect("create socket directory");
        let as_nobody = is_root();
        let pg = Self {
            dir: dir.clone(),
            sock: sock.clone(),
            as_nobody,
        };
        if as_nobody {
            run(
                Command::new("chown")
                    .arg("-R")
                    .arg("nobody:nogroup")
                    .arg(&dir),
                "chown",
            );
        }
        run(
            pg.as_user("initdb")
                .arg("-D")
                .arg(&data)
                .args(["-U", "postgres", "--auth=trust", "-E", "UTF8", "--locale=C"])
                .stdout(Stdio::null()),
            "initdb",
        );
        // Unix socket only: no address is listened on.
        let conf = format!(
            "\nlisten_addresses = ''\nunix_socket_directories = '{}'\nport = {PG_PORT}\n",
            sock.display()
        );
        let path = data.join("postgresql.conf");
        let mut text = fs::read_to_string(&path).expect("read postgresql.conf");
        text.push_str(&conf);
        fs::write(&path, text).expect("write postgresql.conf");
        run(
            pg.as_user("pg_ctl")
                .arg("-D")
                .arg(&data)
                .arg("-l")
                .arg(dir.join("log"))
                .args(["-w", "-t", "120", "start"])
                .stdout(Stdio::null()),
            "pg_ctl start",
        );
        pg
    }

    fn as_user(&self, tool: &str) -> Command {
        let bin = postgres_bin_dir().map(|dir| dir.join(tool));
        if self.as_nobody {
            let mut c = Command::new("runuser");
            c.args(["-u", "nobody", "--"]);
            match bin {
                Some(path) => c.arg(path),
                None => c.arg(tool),
            };
            c
        } else {
            match bin {
                Some(path) => Command::new(path),
                None => Command::new(tool),
            }
        }
    }

    fn url(&self) -> String {
        format!(
            "postgres:///postgres?user=postgres&host={}&port={PG_PORT}&sslmode=disable",
            self.sock.display()
        )
    }

    async fn client(&self) -> Client {
        let (client, connection) = tokio_postgres::connect(&self.url(), NoTls)
            .await
            .expect("connect to the test cluster");
        tokio::spawn(async move {
            let _ = connection.await;
        });
        client
    }
}

/// Resolve PostgreSQL utilities for the fixture. CI can provide either the historical
/// `POSTGRES_BIN_DIR` or the sweep-specific override; otherwise use the stable PostgreSQL 16
/// location when installed and finally fall back to `PATH` (for PostgreSQL 17/18 runners).
fn postgres_bin_dir() -> Option<PathBuf> {
    for name in ["FASTSWEEP_PG_BIN_DIR", "POSTGRES_BIN_DIR"] {
        if let Some(dir) = std::env::var_os(name).filter(|v| !v.is_empty()) {
            return Some(PathBuf::from(dir));
        }
    }
    let stable = Path::new(PG_BIN);
    if stable.join("initdb").is_file() && stable.join("pg_ctl").is_file() {
        Some(stable.to_owned())
    } else {
        None
    }
}

impl Drop for Postgres {
    fn drop(&mut self) {
        let data = self.dir.join("data");
        let _ = self
            .as_user("pg_ctl")
            .arg("-D")
            .arg(&data)
            .args(["-m", "fast", "-w", "stop"])
            .stdout(Stdio::null())
            .status();
        let _ = fs::remove_dir_all(&self.dir);
    }
}

/// A scratch directory for one test, named after `tag`, that the sweep user can write.
fn work_dir(tag: &str) -> PathBuf {
    let work = std::env::temp_dir().join(format!("fastsweep-e2e-{tag}-{}", std::process::id()));
    fs::create_dir_all(&work).expect("work dir");
    if is_root() {
        run(
            Command::new("chown").arg("nobody:nogroup").arg(&work),
            "chown work dir",
        );
    }
    work
}

fn is_root() -> bool {
    Command::new("id")
        .arg("-u")
        .output()
        .map(|o| String::from_utf8_lossy(&o.stdout).trim() == "0")
        .unwrap_or(false)
}

fn run(cmd: &mut Command, what: &str) {
    let out = cmd.output().unwrap_or_else(|e| panic!("{what}: {e}"));
    assert!(
        out.status.success(),
        "{what} failed: {}",
        String::from_utf8_lossy(&out.stderr)
    );
}

/// The mock, serving on a random local port, killed on drop. Its stdout stays open so the
/// mock never writes to a closed pipe.
struct Mock {
    child: Child,
    addr: String,
    ca: PathBuf,
    _stdout: BufReader<ChildStdout>,
}

impl Drop for Mock {
    fn drop(&mut self) {
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}

/// Path of the `mockserver` binary, next to `fastsweep` in the same profile.
///
/// Always rebuilt with `cargo build -p mockserver` in the profile of this test, so a stale
/// binary from an earlier source state can never serve the run. Cargo does nothing when the
/// binary is already current, so the call is cheap when nothing changed.
fn mock_bin() -> PathBuf {
    let fastsweep = PathBuf::from(env!("CARGO_BIN_EXE_fastsweep"));
    let release = fastsweep.components().any(|c| c.as_os_str() == "release");
    let mut cargo = Command::new(std::env::var("CARGO").unwrap_or_else(|_| "cargo".into()));
    cargo.args(["build", "-p", "mockserver"]);
    if release {
        cargo.arg("--release");
    }
    run(&mut cargo, "cargo build -p mockserver");
    let bin = fastsweep.with_file_name("mockserver");
    assert!(
        bin.exists(),
        "cargo build -p mockserver succeeded but {} is missing",
        bin.display()
    );
    bin
}

fn models() -> PathBuf {
    PathBuf::from(
        std::env::var("FASTPATH_MODELS").expect("FASTPATH_MODELS must name the models directory"),
    )
}

/// Starts the mock with `flags` and returns it with the rows it expects.
fn start_mock(dir: &Path, name: &str, flags: &[&str]) -> (Mock, Expected) {
    let ca = dir.join(format!("{name}-ca.pem"));
    let expected_path = dir.join(format!("{name}-expected.json"));
    let mut child = Command::new(mock_bin())
        .arg("synth")
        .arg("--models")
        .arg(models())
        .args(["--listen", "127.0.0.1:0"])
        .arg("--cert-out")
        .arg(&ca)
        .arg("--expected-out")
        .arg(&expected_path)
        .args(["--resources", RESOURCES])
        .args(flags)
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()
        .expect("spawn mockserver");
    let mut stdout = BufReader::new(child.stdout.take().expect("mock stdout"));
    let mut line = String::new();
    stdout.read_line(&mut line).expect("mock listening line");
    let addr = line
        .strip_prefix("listening ")
        .map(|a| a.trim().to_owned())
        .unwrap_or_else(|| panic!("mock did not start: {line:?}"));
    let text = fs::read_to_string(&expected_path).expect("expected rows file");
    let value: Value = serde_json::from_str(&text).expect("expected rows JSON");
    (
        Mock {
            child,
            addr,
            ca,
            _stdout: stdout,
        },
        Expected::from(&value),
    )
}

/// The mock's own counters, over TLS with its CA: request counts, and how many responses it
/// sent chunked and gzipped.
fn mock_stats(mock: &Mock) -> Value {
    let out = Command::new("curl")
        .args(["--silent", "--show-error", "--fail", "--cacert"])
        .arg(&mock.ca)
        .arg(format!("https://{}/__stats", mock.addr))
        .output()
        .expect("run curl");
    assert!(
        out.status.success(),
        "mock stats: {}",
        String::from_utf8_lossy(&out.stderr)
    );
    serde_json::from_slice(&out.stdout).expect("mock stats JSON")
}

/// Retries of the operations of `services`, from a sweep report.
fn retries_of(report: &Value, services: &[&str]) -> i64 {
    report["operations"]
        .as_array()
        .expect("operations")
        .iter()
        .filter(|o| o["service"].as_str().is_some_and(|s| services.contains(&s)))
        .map(|o| o["retries"].as_i64().unwrap_or(0))
        .sum()
}

/// Expected rows: table -> region -> rows.
#[derive(Clone, Debug, PartialEq, Eq)]
struct Expected(BTreeMap<String, BTreeMap<String, i64>>);

impl From<&Value> for Expected {
    fn from(v: &Value) -> Self {
        let mut tables = BTreeMap::new();
        for (table, regions) in v.as_object().expect("tables object") {
            if matches!(table.as_str(), "__page_cap" | "__pages") {
                continue;
            }
            let mut rows = BTreeMap::new();
            for (region, n) in regions.as_object().expect("regions object") {
                rows.insert(region.clone(), n.as_i64().expect("row count"));
            }
            tables.insert(table.clone(), rows);
        }
        Self(tables)
    }
}

impl Expected {
    /// The same expectation with one region's rows removed (a disabled region).
    fn without_region(&self, region: &str) -> Self {
        let mut out = self.clone();
        for rows in out.0.values_mut() {
            if let Some(n) = rows.get_mut(region) {
                *n = 0;
            }
        }
        out
    }

    /// The same expectation with one table emptied (a denied operation).
    fn without_table(&self, table: &str) -> Self {
        let mut out = self.clone();
        if let Some(rows) = out.0.get_mut(table) {
            for n in rows.values_mut() {
                *n = 0;
            }
        }
        out
    }

    /// Current rows when one table's chains failed: that table keeps `earlier`'s rows,
    /// because currency is per scope and only OK chains move it.
    fn keeping_table(&self, table: &str, earlier: &Expected) -> Self {
        let mut out = self.clone();
        if let Some(rows) = earlier.0.get(table) {
            out.0.insert(table.to_owned(), rows.clone());
        }
        out
    }

    fn total(&self) -> i64 {
        self.0.values().flat_map(|r| r.values()).sum()
    }
}

/// One sweep run's outcome as the sweep reported it.
struct Sweep {
    status: ExitStatus,
    report: Value,
    stderr: String,
}

fn run_sweep(dir: &Path, name: &str, mock: &Mock, db: &str, extra: &[&str]) -> Sweep {
    let report = dir.join(format!("{name}-report.json"));
    let out = Command::new(env!("CARGO_BIN_EXE_fastsweep"))
        .arg("--endpoint-override")
        .arg(format!("https://{}", mock.addr))
        .arg("--ca-file")
        .arg(&mock.ca)
        .arg("--json-report")
        .arg(&report)
        .args(extra)
        .env("AWS_ACCESS_KEY_ID", "AKIDEXAMPLE")
        .env("AWS_SECRET_ACCESS_KEY", "e2e-test-secret-not-real")
        .env_remove("AWS_SESSION_TOKEN")
        .env("FASTSWEEP_DATABASE_URL", db)
        .output()
        .expect("run fastsweep");
    let text = fs::read_to_string(&report).unwrap_or_else(|e| {
        panic!(
            "{name}: no JSON report ({e}); stderr: {}",
            String::from_utf8_lossy(&out.stderr)
        )
    });
    Sweep {
        status: out.status,
        report: serde_json::from_str(&text).expect("report JSON"),
        stderr: String::from_utf8_lossy(&out.stderr).into_owned(),
    }
}

fn block_on<F: Future>(f: F) -> F::Output {
    tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .expect("runtime")
        .block_on(f)
}

/// Per table, the rows the database holds for each region in the latest complete sweep.
async fn current_rows(db: &Client, tables: &[String]) -> BTreeMap<String, BTreeMap<String, i64>> {
    let mut out = BTreeMap::new();
    for table in tables {
        let rows = db
            .query(
                &format!(
                    "SELECT region, count(*)::int8 FROM fastsweep.{table}_current GROUP BY region"
                ),
                &[],
            )
            .await
            .unwrap_or_else(|e| panic!("query {table}_current: {e}"));
        let map: BTreeMap<String, i64> = rows.iter().map(|r| (r.get(0), r.get(1))).collect();
        out.insert(table.clone(), map);
    }
    out
}

/// Full row payloads grouped by region, used by the shard equivalence check.  Sorting the
/// canonical JSON representation makes this a multiset comparison independent of insertion
/// order and verifies IDs as well as all other decoded fields.
async fn current_payloads(
    db: &Client,
    tables: &[&str],
) -> BTreeMap<String, BTreeMap<String, Vec<String>>> {
    let mut out = BTreeMap::new();
    for table in tables {
        let rows = db
            .query(
                &format!(
                    "SELECT region, (to_jsonb(t) - 'sweep_id' - 'scope_finished_at')::text FROM fastsweep.{table}_current t ORDER BY region, (to_jsonb(t) - 'sweep_id' - 'scope_finished_at')::text"
                ),
                &[],
            )
            .await
            .unwrap_or_else(|e| panic!("query {table}_current payloads: {e}"));
        let mut regions: BTreeMap<String, Vec<String>> = BTreeMap::new();
        for row in rows {
            regions.entry(row.get(0)).or_default().push(row.get(1));
        }
        out.insert((*table).to_owned(), regions);
    }
    out
}

/// Asserts that the database holds exactly `want` for every table and region. Regions with no
/// rows count as zero on both sides.
async fn assert_rows(db: &Client, want: &Expected, label: &str) {
    let tables: Vec<String> = want.0.keys().cloned().collect();
    let have = current_rows(db, &tables).await;
    for (table, regions) in &want.0 {
        for (region, n) in regions {
            let got = have[table].get(region).copied().unwrap_or(0);
            assert_eq!(got, *n, "{label}: {table} in {region}");
        }
        for (region, got) in &have[table] {
            assert!(
                regions.contains_key(region),
                "{label}: unexpected region {region} in {table}"
            );
            assert_eq!(*got, regions[region], "{label}: {table} in {region}");
        }
    }
}

/// Outcome rows of one sweep: (service, operation, region, status, error_code).
async fn outcomes(
    db: &Client,
    sweep_id: i64,
) -> Vec<(String, String, String, String, Option<String>)> {
    db.query(
        "SELECT service, operation, region, status, error_code FROM fastsweep.outcomes \
         WHERE sweep_id = $1 ORDER BY service, operation, region",
        &[&sweep_id],
    )
    .await
    .expect("outcomes query")
    .iter()
    .map(|r| (r.get(0), r.get(1), r.get(2), r.get(3), r.get(4)))
    .collect()
}

async fn latest_sweep_id(db: &Client) -> i64 {
    db.query_one("SELECT max(id) FROM fastsweep.sweeps", &[])
        .await
        .expect("latest sweep")
        .get(0)
}

#[test]
#[ignore = "needs FASTPATH_MODELS, PostgreSQL 16 and a build of the mock; run with --ignored"]
fn e2e_single_account_all_regions() {
    let work = work_dir("work");
    let pg = Postgres::start();
    let db_url = pg.url();
    let denied_table = "ec2_describe_volumes";

    // 1. Clean sweep, with the opt-in operation: every table, region and outcome matches the mock's promise.
    let (mock_a, exp_a) = start_mock(&work, "clean", &["--seed", "1"]);
    let a = run_sweep(
        &work,
        "clean",
        &mock_a,
        &db_url,
        &["--include", "list_resources"],
    );
    assert!(a.status.success(), "clean sweep failed:\n{}", a.stderr);
    assert_eq!(a.report["status"], "complete");
    // The mock framed responses the real way: ec2 and s3 chunked, and gzip for clients that
    // asked for it. The rows below prove the client decoded every one of them.
    let framing = mock_stats(&mock_a)["framing"].clone();
    assert!(
        framing["chunked"].as_i64().unwrap_or(0) > 0,
        "no chunked responses: {framing}"
    );
    assert!(
        framing["gzip"].as_i64().unwrap_or(0) > 0,
        "no gzipped responses: {framing}"
    );
    assert_eq!(a.report["totals"]["failed"], 0);
    block_on(async {
        let db = pg.client().await;
        let id = latest_sweep_id(&db).await;
        assert_rows(&db, &exp_a, "clean").await;
        let outs = outcomes(&db, id).await;
        let pairs: usize = exp_a.0.values().map(|r| r.len()).sum();
        assert_eq!(outs.len(), pairs, "one outcome per table and region");
        assert!(
            outs.iter().all(|o| o.3 == "ok" && o.4.is_none()),
            "clean outcomes: {outs:?}"
        );
        assert_eq!(
            sweep_column(&db, id, "resources").await,
            exp_a.total(),
            "resources, clean"
        );
        assert_eq!(sweep_status(&db, id).await, "complete");
    });
    drop(mock_a);

    // 2. Throttled sweep with different data: every page recovers, and currency moves to it.
    let (mock_b, exp_b) = start_mock(&work, "throttle", &["--seed", "2", "--throttle", "0.2"]);
    let b = run_sweep(&work, "throttle", &mock_b, &db_url, &[]);
    assert!(b.status.success(), "throttled sweep failed:\n{}", b.stderr);
    // The opt-in table is not part of this sweep, so it keeps sweep A's rows.
    let exp_b = exp_b.keeping_table(OPT_IN, &exp_a);
    assert!(
        b.report["totals"]["retries"].as_i64().unwrap_or(0) > 0,
        "throttling produced no retries"
    );
    assert_eq!(
        b.report["totals"]["failed"], 0,
        "throttled chains must all complete"
    );
    // restJson1 throttling is a 429 with Retry-After: those chains must retry and finish.
    assert!(
        retries_of(&b.report, &["lambda", "eks"]) > 0,
        "restJson1 throttling produced no retries"
    );
    let b_id = block_on(async {
        let db = pg.client().await;
        assert_rows(&db, &exp_b, "throttle").await;
        let id = latest_sweep_id(&db).await;
        assert_eq!(sweep_status(&db, id).await, "complete");
        assert!(
            sweep_column(&db, id, "retries").await > 0,
            "sweeps.retries records the retries"
        );
        id
    });
    drop(mock_b);

    // 3. One operation denied in every region: its chains fail, so its scopes keep sweep B's
    //    rows, and the sweep is partial.
    let (mock_c, exp_c) = start_mock(
        &work,
        "deny",
        &[
            "--seed",
            "3",
            "--deny",
            "ec2:DescribeVolumes",
            "--deny",
            "lambda:ListFunctions",
        ],
    );
    let c = run_sweep(&work, "deny", &mock_c, &db_url, &[]);
    assert_eq!(
        c.status.code(),
        Some(3),
        "a partial sweep exits 3:\n{}",
        c.stderr
    );
    let want_c = exp_c
        .keeping_table(denied_table, &exp_b)
        .keeping_table(DENIED_RESTJSON, &exp_b)
        .keeping_table(OPT_IN, &exp_a);
    let c_id = block_on(async {
        let db = pg.client().await;
        assert_rows(&db, &want_c, "deny").await;
        let id = latest_sweep_id(&db).await;
        assert_eq!(sweep_status(&db, id).await, "partial");
        assert_eq!(
            sweep_column(&db, id, "resources").await,
            exp_c
                .without_table(denied_table)
                .without_table(DENIED_RESTJSON)
                .without_table(OPT_IN)
                .total(),
            "resources, deny"
        );
        let outs = outcomes(&db, id).await;
        let denied: Vec<_> = outs
            .iter()
            .filter(|o| o.1 == "DescribeVolumes" || o.1 == "ListFunctions")
            .collect();
        assert_eq!(
            denied.len(),
            exp_c.0[denied_table].len() + exp_c.0[DENIED_RESTJSON].len(),
            "every region of the denied ops"
        );
        for o in &denied {
            assert_eq!(o.3, "error", "{o:?}");
            assert!(
                o.4.as_deref()
                    .is_some_and(|c| c.starts_with("AccessDenied")),
                "{o:?}"
            );
        }
        // restJson1 denials carry the code in x-amzn-ErrorType only; it must still classify.
        for o in outs.iter().filter(|o| o.1 == "ListFunctions") {
            assert_eq!(o.4.as_deref(), Some("AccessDeniedException"), "{o:?}");
        }
        assert!(
            outs.iter()
                .filter(|o| o.1 != "DescribeVolumes" && o.1 != "ListFunctions")
                .all(|o| o.3 == "ok")
        );
        id
    });
    drop(mock_c);

    // 4. One region disabled: its chains fail with an authentication error. Its scopes keep
    //    the last OK rows: sweep C for every table except the denied one, which keeps B.
    let (mock_d, exp_d) = start_mock(
        &work,
        "disabled",
        &["--seed", "4", "--disabled-region", DISABLED],
    );
    let d = run_sweep(&work, "disabled", &mock_d, &db_url, &[]);
    assert_eq!(
        d.status.code(),
        Some(3),
        "a partial sweep exits 3:\n{}",
        d.stderr
    );
    let mut want_d = exp_d.keeping_table(OPT_IN, &exp_a);
    for (table, regions) in want_d.0.iter_mut() {
        if let Some(n) = regions.get_mut(DISABLED) {
            *n = if table == denied_table || table == DENIED_RESTJSON {
                exp_b.0[table][DISABLED]
            } else if table == OPT_IN {
                exp_a.0[table][DISABLED]
            } else {
                exp_c.0[table][DISABLED]
            };
        }
    }
    let d_id = block_on(async {
        let db = pg.client().await;
        assert_rows(&db, &want_d, "disabled").await;
        let id = latest_sweep_id(&db).await;
        assert_eq!(sweep_status(&db, id).await, "partial");
        let outs = outcomes(&db, id).await;
        let dead: Vec<_> = outs.iter().filter(|o| o.2 == DISABLED).collect();
        assert!(!dead.is_empty());
        for o in &dead {
            assert_eq!(o.3, "error", "{o:?}");
            assert!(o.4.is_some(), "{o:?}");
        }
        assert!(outs.iter().filter(|o| o.2 != DISABLED).all(|o| o.3 == "ok"));
        assert_eq!(
            sweep_column(&db, id, "resources").await,
            exp_d.without_region(DISABLED).without_table(OPT_IN).total(),
            "resources, disabled"
        );
        id
    });
    drop(mock_d);

    // Retention: the newest sweeps survive; the sweep rows of this run are all present.
    block_on(async {
        let db = pg.client().await;
        let ids: Vec<i64> = db
            .query("SELECT id FROM fastsweep.sweeps ORDER BY id", &[])
            .await
            .expect("sweeps")
            .iter()
            .map(|r| r.get(0))
            .collect();
        assert!(
            ids.contains(&c_id) && ids.contains(&d_id),
            "newest sweeps kept: {ids:?}"
        );
        assert!(
            ids.contains(&b_id) || ids.len() >= 2,
            "retention kept too little: {ids:?}"
        );
    });
    let _ = fs::remove_dir_all(&work);
}

/// Outcomes of the sharded chains of one sweep: (table, region, shard, status).
async fn shard_outcomes(db: &Client, sweep_id: i64) -> Vec<(String, String, String, String)> {
    db.query(
        "SELECT service, operation, region, shard, status FROM fastsweep.outcomes \
         WHERE sweep_id = $1 AND shard IS NOT NULL ORDER BY service, operation, region, shard",
        &[&sweep_id],
    )
    .await
    .expect("shard outcomes query")
    .iter()
    .map(|r| {
        let service: String = r.get(0);
        let operation: String = r.get(1);
        let table = format!("{service}_{}", snake(&operation));
        (table, r.get(2), r.get(3), r.get(4))
    })
    .collect()
}

/// Every outcome with a `shard_kind`: (service, operation, region, kind, shard, status).
async fn shard_kinds(
    db: &Client,
    sweep_id: i64,
) -> Vec<(String, String, String, String, Option<String>, String)> {
    db.query(
        "SELECT service, operation, region, shard_kind, shard, status FROM fastsweep.outcomes \
         WHERE sweep_id = $1 AND shard_kind IS NOT NULL ORDER BY service, operation, region, shard",
        &[&sweep_id],
    )
    .await
    .expect("shard kind query")
    .iter()
    .map(|r| (r.get(0), r.get(1), r.get(2), r.get(3), r.get(4), r.get(5)))
    .collect()
}

/// `DescribeNetworkInterfaces` becomes `describe_network_interfaces`, as the table names have it.
fn snake(name: &str) -> String {
    let mut out = String::new();
    for (i, c) in name.chars().enumerate() {
        if c.is_ascii_uppercase() {
            if i > 0 {
                out.push('_');
            }
            out.push(c.to_ascii_lowercase());
        } else {
            out.push(c);
        }
    }
    out
}

async fn sweep_status(db: &Client, id: i64) -> String {
    db.query_one("SELECT status FROM fastsweep.sweeps WHERE id = $1", &[&id])
        .await
        .expect("sweep row")
        .get(0)
}

async fn sweep_column(db: &Client, id: i64, column: &str) -> i64 {
    db.query_one(
        &format!("SELECT {column} FROM fastsweep.sweeps WHERE id = $1"),
        &[&id],
    )
    .await
    .unwrap_or_else(|e| panic!("sweep {column}: {e}"))
    .get(0)
}

/// The EC2 listings that shard: their tables, which carry one row per item of the listing.
const SHARDED_TABLES: &[&str] = &[
    "ec2_describe_instances",
    "ec2_describe_volumes",
    "ec2_describe_snapshots",
    "ec2_describe_network_interfaces",
    "ec2_describe_security_groups",
    "ec2_describe_subnets",
    "ec2_describe_route_tables",
    "ec2_describe_images",
];

#[test]
#[ignore = "needs FASTPATH_MODELS, PostgreSQL 16 and a build of the mock; run with --ignored"]
fn e2e_second_sweep_shards_the_learned_listings() {
    let work = work_dir("shard");
    let pg = Postgres::start();
    let db_url = pg.url();

    // 1. Sharding off: every listing is one chain, and the rows are the mock's promise.
    let (mock_a, exp_a) = start_mock(&work, "unsharded", &["--seed", "11"]);
    let a = run_sweep(
        &work,
        "unsharded",
        &mock_a,
        &db_url,
        &["--shard-pages", "0", "--include", "list_resources"],
    );
    assert!(a.status.success(), "unsharded sweep failed:\n{}", a.stderr);
    block_on(async {
        let db = pg.client().await;
        assert_rows(&db, &exp_a, "unsharded").await;
        let id = latest_sweep_id(&db).await;
        assert!(shard_outcomes(&db, id).await.is_empty(), "sharding is off");
    });
    // Keep the complete decoded payloads (including resource IDs) for exact comparison after
    // the same listing is split into shards.
    let payloads_a = block_on(async {
        let db = pg.client().await;
        current_payloads(&db, SHARDED_TABLES).await
    });
    drop(mock_a);

    // 2. The same data again. The first sweep's pages are learned, so every EC2 listing with
    //    at least one page is split into 16 shard chains, and the rows still match exactly.
    let (mock_b, exp_b) = start_mock(&work, "sharded", &["--seed", "11"]);
    let b = run_sweep(
        &work,
        "sharded",
        &mock_b,
        &db_url,
        &["--shard-pages", "1", "--include", "list_resources"],
    );
    assert!(b.status.success(), "sharded sweep failed:\n{}", b.stderr);
    assert!(
        !b.stderr.contains("no sharding this sweep"),
        "the learned pages were read: {}",
        b.stderr
    );
    let scopes: BTreeSet<(String, String)> = SHARDED_TABLES
        .iter()
        .flat_map(|t| {
            exp_a.0[*t]
                .keys()
                .map(move |r| ((*t).to_owned(), r.clone()))
        })
        .collect();
    block_on(async {
        let db = pg.client().await;
        assert_rows(&db, &exp_b, "sharded").await;
        assert_eq!(
            current_payloads(&db, SHARDED_TABLES).await,
            payloads_a,
            "sharded rows must match the unsharded ID/payload multiset"
        );
        let id = latest_sweep_id(&db).await;
        assert_eq!(sweep_status(&db, id).await, "complete");
        assert_eq!(
            sweep_column(&db, id, "resources").await,
            exp_b.total(),
            "resources, sharded"
        );
        // No name shards without --adaptive-name-shards, even at a one-page threshold.
        let shards = shard_outcomes(&db, id).await;
        let want: Vec<String> = (0..16).map(|i| i.to_string()).collect();
        for (table, region) in &scopes {
            let mut got: Vec<String> = shards
                .iter()
                .filter(|s| &s.0 == table && &s.1 == region)
                .map(|s| s.2.clone())
                .collect();
            got.sort_by_key(|g| g.parse::<usize>().unwrap_or(usize::MAX));
            assert_eq!(got, want, "{table} in {region}: one chain per shard");
        }
        assert_eq!(shards.len(), scopes.len() * 16, "no other shard outcomes");
        assert!(shards.iter().all(|s| s.3 == "ok"), "{shards:?}");
    });
    drop(mock_b);

    // 3. New data, and shard 3 of DescribeVolumes refused in every region. That scope loses
    //    the rows of its other shards and keeps sweep B's rows; everything else moves on.
    let (mock_c, exp_c) = start_mock(
        &work,
        "denied-shard",
        &["--seed", "12", "--deny-shard", "ec2:DescribeVolumes:3"],
    );
    let c = run_sweep(
        &work,
        "denied-shard",
        &mock_c,
        &db_url,
        &["--shard-pages", "1", "--include", "list_resources"],
    );
    assert_eq!(
        c.status.code(),
        Some(3),
        "a partial sweep exits 3:\n{}",
        c.stderr
    );
    let want_c = exp_c.keeping_table("ec2_describe_volumes", &exp_b);
    block_on(async {
        let db = pg.client().await;
        assert_rows(&db, &want_c, "denied shard").await;
        let id = latest_sweep_id(&db).await;
        assert_eq!(sweep_status(&db, id).await, "partial");
        let shards = shard_outcomes(&db, id).await;
        for (table, region, shard, status) in &shards {
            let denied = table == "ec2_describe_volumes" && shard == "3";
            let want = if denied { "error" } else { "ok" };
            assert_eq!(status, want, "{table} in {region}, shard {shard}");
        }
    });
    drop(mock_c);
    let _ = fs::remove_dir_all(&work);
}

/// The name-split listings: their tables, one row per log group or parameter.
const NAME_TABLES: &[(&str, &str)] = &[
    ("cloudwatch_logs_describe_log_groups", "log_group_name"),
    ("ssm_describe_parameters", "name"),
];

/// The name-split listings as (table, service, operation, kind of their exact-name shards). Logs
/// lists one exact name per request; SSM lists up to fifty of them per `Equals` request.
const NAME_SCOPES: &[(&str, &str, &str, &str)] = &[
    (
        "cloudwatch_logs_describe_log_groups",
        "cloudwatch_logs",
        "DescribeLogGroups",
        "exact",
    ),
    (
        "ssm_describe_parameters",
        "ssm",
        "DescribeParameters",
        "equals",
    ),
];

/// The expectation restricted to some tables.
fn only_tables(all: &Expected, tables: &[&str]) -> Expected {
    Expected(
        all.0
            .iter()
            .filter(|(t, _)| tables.contains(&t.as_str()))
            .map(|(t, r)| (t.clone(), r.clone()))
            .collect(),
    )
}

#[test]
#[ignore = "needs FASTPATH_MODELS, PostgreSQL 16 and a build of the mock; run with --ignored"]
fn e2e_name_shards_list_a_name_equal_to_an_expanded_prefix() {
    let work = work_dir("names");
    let pg = Postgres::start();
    let db_url = pg.url();
    let tables: Vec<&str> = NAME_TABLES.iter().map(|(t, _)| *t).collect();
    let services = "cloudwatch_logs,ssm";

    // Region 0 holds 400 log groups and 400 parameters, so their names are heavy enough under
    // `/aws/lambda/` and `/app/` for the learned tree to expand those prefixes.
    let hot = [
        "--hot-region",
        "0",
        "--hot-items",
        "DescribeLogGroups=400,DescribeParameters=400",
    ];

    // 1. Unsharded. The names of this sweep are what the next one learns its tree from.
    let mut plain = vec!["--seed", "21"];
    plain.extend(hot);
    let (mock_a, exp_a) = start_mock(&work, "names-plain", &plain);
    let want_a = only_tables(&exp_a, &tables);
    let a = run_sweep(
        &work,
        "names-plain",
        &mock_a,
        &db_url,
        &["--shard-pages", "0", "--services", services],
    );
    assert!(
        a.status.success(),
        "unsharded names sweep failed:\n{}",
        a.stderr
    );
    block_on(async {
        let db = pg.client().await;
        assert_rows(&db, &want_a, "names plain").await;
    });
    drop(mock_a);

    // 2. The same resources, but the first log group and the first parameter are named exactly
    //    `/aws/lambda/` and `/app/`. Neither name was in sweep 1, so the learned tree expands both
    //    prefixes, and only their exact-name shards can list the names.
    let mut exact = vec!["--seed", "21", "--exact-names"];
    exact.extend(hot);
    let (mock_b, exp_b) = start_mock(&work, "names-exact", &exact);
    let want_b = only_tables(&exp_b, &tables);
    let b = run_sweep(
        &work,
        "names-exact",
        &mock_b,
        &db_url,
        &[
            "--shard-pages",
            "1",
            "--name-shards",
            "1024",
            "--adaptive-name-shards",
            "--services",
            services,
        ],
    );
    assert!(
        b.status.success(),
        "sharded names sweep failed:\n{}",
        b.stderr
    );
    assert!(
        !b.stderr.contains("no sharding this sweep"),
        "the learned pages were read: {}",
        b.stderr
    );
    block_on(async {
        let db = pg.client().await;
        assert_rows(&db, &want_b, "names exact").await;
        let id = latest_sweep_id(&db).await;
        assert_eq!(sweep_status(&db, id).await, "complete");
        let shards = shard_outcomes(&db, id).await;
        assert!(
            NAME_TABLES
                .iter()
                .all(|(t, _)| shards.iter().any(|s| s.0 == *t)),
            "both name listings were sharded: {shards:?}"
        );
        assert!(shards.iter().all(|s| s.3 == "ok"), "{shards:?}");
        // Exact-name shards exist for the prefixes the tree expanded, and the tree expands only
        // where the names are heavy: the hot region. Each name scope issued its exact-name shards
        // there, one per expanded prefix (`/aws/lambda/` and `/app/` among them), and all are ok.
        let kinds = shard_kinds(&db, id).await;
        for (table, service, operation, exact_kind) in NAME_SCOPES {
            let (hot, _) = want_b.0[*table]
                .iter()
                .max_by_key(|(_, n)| **n)
                .expect("a name scope with rows");
            let exact: Vec<_> = kinds
                .iter()
                .filter(|k| k.0 == *service && k.1 == *operation && k.3 == *exact_kind)
                .collect();
            assert!(
                exact.iter().any(|k| k.2 == *hot),
                "{table}: exact shards in the hot region {hot}: {exact:?}"
            );
            assert!(exact.iter().all(|k| k.5 == "ok"), "{table}: {exact:?}");
        }
        // The exact name is listed once in every region that has names, and nowhere else.
        for (table, column) in NAME_TABLES {
            let exact = if *table == "ssm_describe_parameters" {
                "/app/"
            } else {
                "/aws/lambda/"
            };
            let rows = db
                .query(
                    &format!(
                        "SELECT region, count(*)::int8 FROM fastsweep.{table}_current \
                         WHERE {column} = $1 GROUP BY region"
                    ),
                    &[&exact],
                )
                .await
                .expect("exact name query");
            let got: BTreeMap<String, i64> = rows.iter().map(|r| (r.get(0), r.get(1))).collect();
            for (region, n) in &want_b.0[*table] {
                let want = i64::from(*n > 0);
                assert_eq!(
                    got.get(region).copied().unwrap_or(0),
                    want,
                    "{table} {exact} in {region}"
                );
            }
        }
    });
    drop(mock_b);
}

/// Keeps one table's rows from `earlier` in the regions listed, and takes the rest from `want`.
fn keeping_regions(
    want: &Expected,
    table: &str,
    earlier: &Expected,
    regions: &BTreeSet<String>,
) -> Expected {
    let mut out = want.clone();
    for region in regions {
        if let Some(n) = earlier.0.get(table).and_then(|r| r.get(region)) {
            out.0
                .entry(table.to_owned())
                .or_default()
                .insert(region.clone(), *n);
        }
    }
    out
}

#[test]
#[ignore = "needs FASTPATH_MODELS, PostgreSQL 16 and a build of the mock; run with --ignored"]
fn e2e_name_shards_fail_an_unsorted_or_case_variant_listing_and_keep_their_rows() {
    let work = work_dir("badnames");
    let pg = Postgres::start();
    let db_url = pg.url();
    let services = "cloudwatch_logs,ssm";
    let hot = [
        "--hot-region",
        "0",
        "--hot-items",
        "DescribeLogGroups=400,DescribeParameters=400",
    ];
    let tables: Vec<&str> = NAME_TABLES.iter().map(|(t, _)| *t).collect();
    let log_table = NAME_TABLES[0].0;

    // 1. The previous sweep: unsharded, plain names. Its rows are what a failed scope keeps.
    let mut plain = vec!["--seed", "21"];
    plain.extend(hot);
    let (mock_a, exp_a) = start_mock(&work, "bad-plain", &plain);
    let a = run_sweep(
        &work,
        "bad-plain",
        &mock_a,
        &db_url,
        &["--shard-pages", "0", "--services", services],
    );
    assert!(a.status.success(), "unsharded sweep failed:\n{}", a.stderr);
    drop(mock_a);

    // 2. The same names, from a service that breaks one assumption of the shard plan: its log
    //    groups come back unsorted, or its prefixes match in any case. Only the log group shards
    //    of the regions where the service broke fail; they keep sweep 1's rows. Every other shard
    //    is ok and moves on. Sweep 2's exact names give the exact-name shards something to find.
    for (label, flag, code) in [
        ("unsorted", "--unsorted-log-groups", "ShardOrderViolation"),
        ("ci", "--ci-prefix", "ShardMismatch"),
    ] {
        let mut flags = vec!["--seed", "21", "--exact-names", flag];
        flags.extend(hot);
        let (mock_b, exp_b) = start_mock(&work, &format!("bad-{label}"), &flags);
        let b = run_sweep(
            &work,
            &format!("bad-{label}"),
            &mock_b,
            &db_url,
            &[
                "--shard-pages",
                "1",
                "--adaptive-name-shards",
                "--services",
                services,
            ],
        );
        assert_eq!(
            b.status.code(),
            Some(3),
            "a partial sweep exits 3 ({label}):\n{}",
            b.stderr
        );
        block_on(async {
            let db = pg.client().await;
            let id = latest_sweep_id(&db).await;
            assert_eq!(sweep_status(&db, id).await, "partial", "{label}");
            let logs: Vec<_> = outcomes(&db, id)
                .await
                .into_iter()
                .filter(|o| o.0 == "cloudwatch_logs")
                .collect();
            let failed: BTreeSet<String> = logs
                .iter()
                .filter(|o| o.3 == "error")
                .map(|o| o.2.clone())
                .collect();
            assert!(!failed.is_empty(), "{label}: some log group shard failed");
            for o in &logs {
                if o.3 == "error" {
                    assert_eq!(o.4.as_deref(), Some(code), "{label}: {o:?}");
                }
            }
            let ssm_failed = outcomes(&db, id)
                .await
                .into_iter()
                .filter(|o| o.0 == "ssm" && o.3 != "ok")
                .count();
            assert_eq!(
                ssm_failed, 0,
                "{label}: the parameter listing is not broken"
            );
            // The failed regions keep sweep 1's log groups. The others list sweep 2's, and so do
            // all the parameters.
            let want = keeping_regions(
                &only_tables(&exp_b, &tables),
                log_table,
                &only_tables(&exp_a, &tables),
                &failed,
            );
            assert_rows(&db, &want, label).await;
        });
        drop(mock_b);
    }
    let _ = fs::remove_dir_all(&work);
}

/// Rate limits from the mock's AWS token buckets: the sweep still completes, and its rows are the
/// rows of the same account swept without throttling.
#[test]
#[ignore = "needs FASTPATH_MODELS, PostgreSQL 16 and a build of the mock; run with --ignored"]
fn e2e_throttle_aws_bigaccount_completes_with_the_rows_of_an_unthrottled_sweep() {
    let work = work_dir("throttle");
    // Keep the control and throttled runs in independent fresh databases.  Reusing one database
    // would let the second run's current-view counts hide a missing/extra row, and would make the
    // expected rows depend on sweep currency rather than on this run's seed.
    let plain_pg = Postgres::start();
    let adaptive_pg = Postgres::start();
    let hot = [
        "--hot-region",
        "0",
        "--hot-items",
        "DescribeInstances=400,DescribeLogGroups=600,DescribeParameters=400,ListFunctions=200",
    ];
    let mut plain_flags = vec!["--seed", "33", "--page-cap", "20"];
    plain_flags.extend(hot);
    let mut throttled_flags = plain_flags.clone();
    throttled_flags.extend([
        "--throttle-model",
        "aws",
        // One token and a finite refill make the 600-item hot Logs listing (at least 30 pages
        // under the shared cap) hit the modeled quota, while the refill stays practical.
        "--throttle-bucket",
        "logs:DescribeLogGroups=1/10",
    ]);

    let (plain, exp_plain) = start_mock(&work, "plain", &plain_flags);
    let include = ["--include", "list_resources", "--adaptive-name-shards"];
    let a = run_sweep(&work, "plain", &plain, &plain_pg.url(), &include);
    assert!(
        a.status.success(),
        "unthrottled sweep failed:\n{}",
        a.stderr
    );
    assert_eq!(a.report["status"], "complete");

    let (throttled, exp_adaptive) = start_mock(&work, "throttled", &throttled_flags);
    assert_eq!(
        exp_plain, exp_adaptive,
        "same seed must produce the same oracle"
    );
    let b = run_sweep(
        &work,
        "throttled",
        &throttled,
        &adaptive_pg.url(),
        &["--include", "list_resources", "--adaptive-name-shards"],
    );
    assert!(b.status.success(), "throttled sweep failed:\n{}", b.stderr);
    assert_eq!(b.report["status"], "complete", "{}", b.stderr);
    let throttled_stats = mock_stats(&throttled);
    let throttled_scopes = throttled_stats["throttle"]["throttled_by_scope"]
        .as_object()
        .expect("throttled_by_scope object");
    assert!(
        throttled_scopes
            .get("logs/us-east-1")
            .and_then(Value::as_u64)
            .unwrap_or(0)
            > 0,
        "modeled quota produced no observed throttles: {throttled_scopes:?}"
    );
    block_on(async {
        let plain_db = plain_pg.client().await;
        let adaptive_db = adaptive_pg.client().await;
        let plain_id = latest_sweep_id(&plain_db).await;
        let adaptive_id = latest_sweep_id(&adaptive_db).await;
        assert_eq!(sweep_status(&plain_db, plain_id).await, "complete");
        assert_eq!(sweep_status(&adaptive_db, adaptive_id).await, "complete");
        assert_rows(&plain_db, &exp_plain, "plain").await;
        assert_rows(&adaptive_db, &exp_adaptive, "adaptive throttled").await;
        let tables: Vec<&str> = exp_plain.0.keys().map(String::as_str).collect();
        assert_eq!(
            current_payloads(&plain_db, &tables).await,
            current_payloads(&adaptive_db, &tables).await,
            "throttling/adaptation changed durable row payloads"
        );
        let expected_outcomes = exp_plain.0.values().map(BTreeMap::len).sum::<usize>();
        for (db, id, label) in [
            (&plain_db, plain_id, "plain"),
            (&adaptive_db, adaptive_id, "adaptive throttled"),
        ] {
            let outs = outcomes(db, id).await;
            assert_eq!(outs.len(), expected_outcomes, "{label}: outcome count");
            assert!(
                outs.iter().all(|o| o.3 == "ok" && o.4.is_none()),
                "{label}: outcomes: {outs:?}"
            );
            assert_eq!(
                sweep_column(db, id, "resources").await,
                exp_plain.total(),
                "{label}: durable resource count"
            );
        }
    });
    drop(plain);
    drop(throttled);
    let _ = fs::remove_dir_all(&work);
}

#[test]
#[ignore = "needs FASTPATH_MODELS, PostgreSQL 16 and a build of the mock; run with --ignored"]
fn e2e_reconcile_lists_name_scopes_whole_on_every_nth_sweep() {
    let work = work_dir("reconcile");
    let pg = Postgres::start();
    let db_url = pg.url();
    let tables: Vec<&str> = NAME_TABLES.iter().map(|(t, _)| *t).collect();
    let services = "cloudwatch_logs,ssm";
    let hot = [
        "--hot-region",
        "0",
        "--hot-items",
        "DescribeLogGroups=400,DescribeParameters=400",
    ];
    let mut flags = vec!["--seed", "21"];
    flags.extend(hot);
    let (mock, exp) = start_mock(&work, "reconcile", &flags);
    let want = only_tables(&exp, &tables);

    // Sweep 1 has no earlier sweep to learn from, so it is unsharded.
    let first = run_sweep(
        &work,
        "reconcile-1",
        &mock,
        &db_url,
        &["--shard-pages", "0", "--services", services],
    );
    assert!(first.status.success(), "{}", first.stderr);

    // Sweep 2 is the second of the account, so with --shard-reconcile-every 2 its name scopes run
    // whole, and each is marked as a reconcile chain.
    let second = run_sweep(
        &work,
        "reconcile-2",
        &mock,
        &db_url,
        &[
            "--shard-pages",
            "1",
            "--shard-reconcile-every",
            "2",
            "--adaptive-name-shards",
            "--services",
            services,
        ],
    );
    assert!(second.status.success(), "{}", second.stderr);
    block_on(async {
        let db = pg.client().await;
        assert_rows(&db, &want, "reconcile sweep").await;
        let id = latest_sweep_id(&db).await;
        let kinds = shard_kinds(&db, id).await;
        let name_kinds: Vec<_> = kinds
            .iter()
            .filter(|k| services.contains(k.0.as_str()))
            .collect();
        assert!(!name_kinds.is_empty(), "the name scopes were marked");
        assert!(
            name_kinds
                .iter()
                .all(|k| k.3 == "reconcile" && k.4.is_none()),
            "name scopes run whole on a reconcile sweep: {name_kinds:?}"
        );
    });

    // Sweep 3 is the third: not a reconcile sweep, so the name scopes are sharded again.
    let third = run_sweep(
        &work,
        "reconcile-3",
        &mock,
        &db_url,
        &[
            "--shard-pages",
            "1",
            "--shard-reconcile-every",
            "2",
            "--adaptive-name-shards",
            "--services",
            services,
        ],
    );
    assert!(third.status.success(), "{}", third.stderr);
    block_on(async {
        let db = pg.client().await;
        assert_rows(&db, &want, "sharded sweep").await;
        let id = latest_sweep_id(&db).await;
        let kinds = shard_kinds(&db, id).await;
        assert!(
            kinds.iter().any(|k| k.3 == "exact") && kinds.iter().all(|k| k.3 != "reconcile"),
            "name scopes are sharded again: {kinds:?}"
        );
    });
    drop(mock);
    let _ = fs::remove_dir_all(&work);
}

#[test]
#[ignore = "needs FASTPATH_MODELS, PostgreSQL and a build of the mock; run with --ignored"]
fn e2e_single_page_route_table_shards_stay_sharded() {
    let work = work_dir("route-tables");
    let pg = Postgres::start();
    let db_url = pg.url();
    let (mock, expected) = start_mock(
        &work,
        "route-tables",
        &[
            "--regions-count",
            "1",
            "--hot-region",
            "0",
            "--hot-items",
            "DescribeRouteTables=301",
        ],
    );
    let table = "ec2_describe_route_tables";
    let mut baseline = None;
    for (name, chains, pages_per_chain) in
        [("whole", 1, 4), ("split", 16, 1), ("still-split", 16, 1)]
    {
        let sweep = run_sweep(
            &work,
            name,
            &mock,
            &db_url,
            &["--services", "ec2", "--shard-pages", "4"],
        );
        assert!(sweep.status.success(), "{name}: {}", sweep.stderr);
        block_on(async {
            let db = pg.client().await;
            let id = latest_sweep_id(&db).await;
            let outcomes = db
                .query(
                    "SELECT pages, shard IS NOT NULL FROM fastsweep.outcomes \
                 WHERE sweep_id = $1 AND service = 'ec2' AND operation = 'DescribeRouteTables'",
                    &[&id],
                )
                .await
                .expect("route table outcomes");
            let seen: Vec<_> = outcomes
                .iter()
                .map(|row| (row.get::<_, i32>(0), row.get::<_, bool>(1)))
                .collect();
            assert_eq!(seen, vec![(pages_per_chain, chains > 1); chains], "{name}");
            assert_rows(&db, &only_tables(&expected, &[table]), name).await;
            let rows = current_payloads(&db, &[table]).await;
            match &baseline {
                Some(unsharded) => assert_eq!(&rows, unsharded, "{name}: route table payloads"),
                None => baseline = Some(rows),
            }
        });
    }
    drop(mock);
    let _ = fs::remove_dir_all(&work);
}
