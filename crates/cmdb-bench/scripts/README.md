# PostgreSQL benchmark diagnostics

Use a disposable local cluster. The fixture sets an administrative URL only for
its child process. For fresh process comparisons use one sample and no warmup.
Repeat the invocation in a new directory for each independent sample.

```bash
cargo build --locked --no-default-features -p cmdb-bench
bin=target/debug/cmdb-bench
for filter in ready- grouped- scheduled; do
  out=$(mktemp -d)
  INVENTORY_TEST_PG_STAT_STATEMENTS=1 "$bin" suite postgres-fixture -- \
    "$bin" suite run --family database --profile standard --filter "$filter" \
    --catalog "$PWD/catalog/aws-api.catalog" --warmup 0 --samples 1 \
    --timeout-secs 180 --out "$out" 2>"$out/sync.log"
  cargo run --locked --no-default-features -p cmdb-bench --example check-journal -- "$out"
done
```

* `ready-` selects matching fresh and current schemas. Current opens an empty
  schema after separately timed installation and store close in the same
  worker. Server caches may be warm. Database provisioning and catalog IO and
  parsing are outside the ready stopwatch. The process wall includes worker
  startup, fixture setup, validation and cleanup.
* `grouped-` splits 255, 256 or 257 observations over three pages of 85, 85
  and the remainder. The untagged case crosses the 256-observation cap.
  Mixed tags affect only the middle page. The tag fanout case persists 32 tags per
  resource. ListTables has no reviewed dependency relationship. Content uses synthetic nested records with
  ListTables identities. Each stage compares the ordered SQL contents in
  two disposable databases after atomic batch and sequential reference
  commits. The projection outbox excludes the transaction-specific sequence
  number. Check `sql_statement_counts_checked=1` before claiming the fast
  path or fallback. Without preloaded pg_stat_statements transaction counts
  are API calls. WAL insert positions are cluster-wide, including concurrent
  activity. Stage acknowledgement times exclude setup and all probes.
* `scheduled` offers 32 requests simultaneously or every 2 ms, with 2 writer
  lanes, 8 pool connections and a 32-page batch limit. The four flush deadlines
  are 0, 500, 1000 and 5000 microseconds. Latencies start after enqueue returns
  and end when the commit ticket resolves. Compare the maximum due-to-admission
  delay and due-to-ack delay alongside the count over 50 ms. That threshold
  is a diagnostic. Worker timeout or missing acknowledgements fail the run.

## Reviewed relationship fanout

With the bootstrapped AWS catalog and the fixture above, run the supplemental
integration test on an idle host.

```bash
INVENTORY_TEST_PG_STAT_STATEMENTS=1 "$bin" suite postgres-fixture -- \
  cargo test --locked --no-default-features -p cmdb-bench \
  --test grouped_relationships -- --ignored --nocapture
```

The test seeds three VPCs per account. Two regional DescribeSubnets pages
contribute 127 and 127, 128 or 129 reviewed IN_VPC references. A third
DescribeVpcs page supplies a second facet for the remaining VPC. This brings
each batch to 255, 256 or 257 observations across two resource kinds. The test compares grouped and sequential
commits after insert, nested change, replay, first miss and deletion. It
checks the SQL state of both kind tables, resources, facets, scopes, edges,
reference resolution, candidate rows, reviewed evidence, outbox contents
excluding revision, queue and outcomes.
WAL is cluster-wide. The diagnostic uses synthetic data and fixed arm order.

## Journal recovery and output device comparison

Capture stderr separately as shown above. Each synchronized JSONL record has
a SHA-256 receipt including its newline. The verifier checks order, coverage,
ledger pairing and equality to the report. For interruption testing send
SIGTERM to the suite process after one receipt. Cancelled runs and interrupted
prefixes report their synced counts and exit unsuccessfully. Hard interruption
may lose the final receipt. Unverified lines are never accepted. Keep worker
ledgers for investigation. Ledger pairing alone cannot verify database cleanup.

Run the ignored PostgreSQL creation-gap test for cleanup semantics. The Rust
example tests include torn, missing, reordered, corrupt and pending-registration
checks. Each input file must be a regular file of at most 256 MiB.

```bash
cargo test --locked --no-default-features -p cmdb-bench --example check-journal
cargo run --locked --no-default-features -p cmdb-bench --example check-journal -- "$first" "$second"
```

For the device comparison use two fresh output directories on known durable
volumes with identical suite arguments. The checker requires matching cases
and prints sync statistics and the Unix filesystem device ID per run.
Independent hardware and power-loss durability require separate verification.
Avoid tmpfs for the output-device experiment.

## Comparing versions with different catalogue lengths

The default comparison requires matching registry counts. When only
unselected cases changed, export a full catalogue directly from the same
frozen executable that produced the baseline report.

```bash
"$baseline" suite list --profile standard --family all --out "$out/baseline-catalogue" >/dev/null
"$candidate" suite compare --baseline "$out/baseline/report.json" \
  --candidate "$out/candidate/report.json" \
  --baseline-manifest "$out/baseline-catalogue/manifest.json"
```

The explicit manifest must contain all families and a unique, correctly
hashed entry for each catalogued case. Both reports must cover exactly the
current registered selection. A changed selected scenario or measurement
contract fails comparison. This check verifies internal consistency. Retain
binary digests separately to identify which executables produced the files.
