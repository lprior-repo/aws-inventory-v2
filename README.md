# AWS Inventory in Rust

Native Rust AWS inventory collector: a model-driven collector using the official
AWS Rust SDK via generated dispatch crates, driven by the pinned official AWS API
models, a bounded group-commit PostgreSQL writer, a fleet runner across many
accounts, and a PostgreSQL keyset reader/exporter.

PostgreSQL 18 or newer is required. Collect into PostgreSQL with `sweep` or
`fleet run`.

## Try a read-only scan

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

## Explore inventory in Makepad

Set `INVENTORY_DATABASE_URL` to a PostgreSQL URL for a read-only role:

```sh
cargo run --locked -p cmdb-ui -- --database-env INVENTORY_DATABASE_URL
```

Start in Inventory, open Estate for relationships, or press Ctrl+K to find a resource.

See the [fleet runbook](docs/FLEET_E2E.md#explore-the-inventory) and [renderer cache setup](docs/CMDB_UI_SOFTWARE_RENDERER_CACHE.md) for managed CPU desktops.

### Deploy the read-only role

If you administer a cross-account deployment, generate the reviewed policies
and CloudFormation role template for the destination partition and account:

```sh
cargo run --locked --release -p catalog-tool -- iam-policy --partition aws --account 123456789012 --write
```

Review `catalog/read-only-role.yaml` and the generated IAM policies before an
administrator deploys the role. A same-account smoke test can use an existing
read-only profile; deploying a role is not part of the test.

## License

MIT. See [LICENSE](LICENSE).
