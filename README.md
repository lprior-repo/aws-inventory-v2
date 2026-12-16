# AWS Inventory in Rust

The Rust collector builds inventory requests and decodes responses from a
catalog of pinned AWS API models. It uses AWS credential providers and SigV4
signing, batches durable PostgreSQL writes, supports multi-account fleets,
and reads or exports stored records with keyset pagination.

PostgreSQL 18 or newer is required. Collect into PostgreSQL with `sweep` or
`fleet run`.

## Performance benchmarking

The [performance suite](docs/PERFORMANCE_SUITE.md) provides thousands of
parameterized CPU, production HTTP/TLS, PostgreSQL write/read/export, lifecycle
and reader/writer scenarios. It checks actual output, records raw observations,
supports deterministic sharding, and refuses incompatible baseline comparisons.
After the catalog bootstrap below:

```sh
cargo run --locked --release -p cmdb-bench --no-default-features -- suite list --profile full --family all
cargo run --locked --release -p cmdb-bench --no-default-features -- suite run --profile smoke --out target/perf-smoke
```

The dedicated workflow runs cross-platform release smoke checks on PRs and
offers a manually dispatched, sharded full matrix. See the guide for isolated
PostgreSQL runs, exact measurement boundaries, and the companion full-sweep lane.

For the 12-second target, use the [cold command to PostgreSQL benchmark](docs/PERFORMANCE_SUITE.md#cold-command-to-durable-inventory).
It checks all enabled emulator regions, includes process startup and durable
writes, and rejects incomplete results even when the elapsed time is short.

## Test against one real AWS account

Follow the [live-account runbook](docs/FLEET_E2E.md#run-against-a-configured-aws-account).
It checks the account identity, sets up private local PostgreSQL if needed,
and runs a one-Region EC2 smoke test before expanding to reviewed operations.
Collection is read-only in AWS. Keep live reports and record exports private.

## Build

Rust 1.100 stable (`rustup toolchain install 1.100.0`), a C toolchain, and CMake.

The pinned AWS API models are the `.local/aws-models` submodule. Generate the
catalog before the first build:

```bash
git lfs install
git lfs pull
git submodule update --init --depth 1 -- .local/aws-models
cargo run --locked --release -p inventory-harness --no-default-features --bin inventory-catalog-bootstrap -- --root .
cargo build --locked --release --features fleet
```

The `fleet` and `sweep` builds use the catalog client by default. For a
comparison with the generated AWS inventory clients, build with
`--features fleet,sdk-clients`. Regenerate the catalog after updating the
model or operation inputs, even when reusing a previous checkout.

The bootstrap command writes `catalog/aws-api.catalog`, the other ignored
catalog outputs, and `MANIFEST.sha256`. It requires a clean models submodule at
the pinned commit. A clean checkout can build from the tracked SDK dispatch
sources. If you change catalog inputs, fetch the locked SDK sources before
checking or regenerating the dispatch code. This step does not compile the SDKs:

```bash
cargo tree --locked -p inventory-harness --edges normal >/dev/null
scripts/regenerate-sdk.sh --models .local/aws-models/models --release --offline --check
```

Omit `--check` to regenerate the dispatch sources before building the collector.

`catalog-tool package` builds a release archive from Git tracked files and the
fixed set of generated catalog outputs. For an exported source tree without Git
metadata, an existing `MANIFEST.sha256` supplies the package file list; without
one, the tool retains its bounded source-tree walk. The catalog bootstrap's
commented catalog-only receipt is not treated as an archive manifest.

## Check

```bash
cargo check --locked --workspace --all-targets --all-features
```

The source Clippy gate applies the workspace safety rules to libraries, binaries,
and examples with all features enabled and treats warnings as errors:

```bash
cargo clippy --locked --workspace --lib --bins --examples --all-features --no-deps -- -D warnings
```

For tests that require a disposable PostgreSQL 18+ server, put `initdb` and
`pg_ctl` on `PATH` and run the test command through the harness as a non-root
user. The harness supplies a loopback `verify-full` TLS connection and shuts down
the cluster when the command exits.

```bash
cargo run --locked -p inventory-harness --bin inventory-harness -- postgres fixture -- \
  cargo test --locked --workspace
cargo run --locked -p inventory-harness --bin inventory-harness -- postgres fixture -- \
  cargo test --locked --features fleet --test integration fleet_e2e:: -- --ignored --test-threads=1
```

### Local verification with Moon

Install [Moon 2.6.6](https://github.com/moonrepo/moon/releases/tag/v2.6.6)
(or run `proto install moon` with proto already installed). With rustup's Cargo on `PATH`, Moon uses the existing Rust 1.100.0
`rust-toolchain.toml` pin and does not install another Rust toolchain. Cargo remains usable without Moon.

GitHub Actions are not configured for this repository. After the Git LFS and
model submodule setup above, run the relevant checks on your machine or an
owned build VM:

```bash
moon run aws-inventory:catalog-bootstrap  # Before the first check, or when catalog inputs change
moon run aws-inventory:check
moon run aws-inventory:clippy               # Source safety rules and warnings
moon run aws-inventory:test                # Workspace tests with disposable PostgreSQL
moon run aws-inventory:test-fleet-e2e      # Ignored fleet integration cases with disposable PostgreSQL
```

Both test tasks require PostgreSQL 18+ binaries on `PATH` and a non-root
user. They use the loopback fixture rather than a live database or AWS
account. Moon result caching is disabled for all tasks: generated
catalogs, fixture credentials, test logs, and build artifacts aren't
published to a Moon cache. Cargo can still reuse its normal local artifacts.

## Run

```bash
export INVENTORY_DATABASE_URL=postgres://...
aws-inventory fleet plan --accounts accounts.json --home-region us-east-1 > plan.json
aws-inventory fleet run --plan plan.json
aws-inventory fleet e2e --plan plan.json --output-dir NEW_DIRECTORY
```

By default, ready inventory requests start without a client rate target or a separate
per-service concurrency cap. AWS throttle feedback governs retries. Concurrent
pages share a memory-bounded pool across accounts. Set explicit limits with
`fleet plan --budget` when sharing an AWS quota with another workload.
`sweep` batches PostgreSQL page writes and terminal outcomes by default.
Each call waits for its durable acknowledgement. The writer drains before
graph delivery and the final report. Use `sweep --direct-page-commits` to
compare individual transactions on the same workload. This option is
incompatible with `--memory-shadow`.

`fleet run` and `fleet e2e` accept optional `--writer-options`. `fleet e2e` combines collection, writer drain,
statistics refresh, account-scoped SQL probes and checksummed record exports.
Set export budgets directly with flags such as `--export-max-rows`; use
`--skip-export` to verify SQL readiness without writing record exports.

Use `read get` to retrieve one stored record without contacting AWS:

```bash
aws-inventory read get --account 123456789012 --region us-east-1 \
  --kind AWS::EC2::Instance --id i-0123456789abcdef0
```

Set `INVENTORY_READER_DATABASE_URL` to a PostgreSQL reader URL. The command prints
one record in the same format as `read export --projection records`, including
the stored CBOR (hex), tags, and tag coverage. A missing resource or a record
over `--max-record-bytes` exits nonzero rather than returning an empty record.

Run `aws-inventory read freshness --limit 10` against the same reader URL to
list the ten scopes observed least recently. Each row shows the latest outcome
and when that scope last completed (`null` if it never did). The outcome counts
cover all scopes with stored observations, not just the rows shown. Scopes
never recorded by a sweep are not counted.

Use `read page` or `read export` for multiple resources and `sql` for bounded
queries. To reconstruct a FalkorDB projection from PostgreSQL without contacting AWS:

```bash
aws-inventory rebuild-graph --database "$INVENTORY_DATABASE_URL" \
  --graph-url "$FALKORDB_URL" --graph-name aws_inventory
```

To validate index use against an actual graph server, start a **fresh, disposable**
FalkorDB listening on `127.0.0.1` with persistence disabled. Point this opt-in
test at its port. The test creates a synthetic graph and refuses a server
that already contains graphs. Stop the disposable server after the run.

```sh
INVENTORY_TEST_FALKORDB_PORT=16379 cargo test --locked -p inventory-graph \
  live_indexed_frontiers_preserve_order_and_neighbor_results -- --ignored
```

### Deploy the read-only role

If you administer a cross-account deployment, generate the reviewed policies
and CloudFormation role template for the destination partition and account:

```sh
cargo run --locked --release -p catalog-tool -- iam-policy --partition aws --account 123456789012 --write
```

Review `catalog/read-only-role.yaml` and the generated IAM policies before an
administrator deploys the role. A same-account smoke test can use an existing
read-only profile; deploying a role is not part of the test.

## Desktop viewer (cmdb-ui)

`cmdb-ui` is the desktop viewer for the inventory database. Run it against PostgreSQL with:

```sh
cargo run -p cmdb-ui -- --database-env INVENTORY_POSTGRES_URL
```

`--database URL` takes the connection string directly, and `--database-env NAME` reads it from an environment variable. `--help` lists the remaining options.

The viewer has these views: Inventory, Estate, Overview, Collection status, Relationships, Configuration and Saved views.

Keys: Ctrl+K (or the logo key with K) focuses resource search, and Ctrl+P opens the command palette. In Inventory, the arrow keys, PageUp, PageDown, Home and End move the selection, and Alt+Up and Alt+Down also move it. Enter opens Relationships for the selected row.

The "Reduce motion" switch turns off the viewer's animations. Counts and rings then show their final values at once.

## License

MIT. See [LICENSE](LICENSE).
