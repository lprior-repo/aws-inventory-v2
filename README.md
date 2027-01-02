# AWS Inventory in Rust

The Rust collector builds inventory requests and decodes responses from a
catalog of pinned AWS API models. It uses AWS credential providers and SigV4
signing, batches durable PostgreSQL writes, supports multi-account fleets,
and reads or exports stored records with keyset pagination.

PostgreSQL 18 or newer is required. Collect into PostgreSQL with `sweep` or
`fleet run`.

## Engineering standard

Run `moon run :tiger` after catalog bootstrap. The [TigerStyle guide](docs/TIGERSTYLE.md)
explains hard checks, the per-crate regression limits, deterministic replay and how to
run the zero-tolerance audit separately.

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

Run smoke checks and sharded full-matrix benchmarks locally. See the guide for
isolated PostgreSQL runs, exact measurement boundaries, and the companion
full-sweep lane.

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

Install the Moon version pinned in `.prototools`. From a fresh clone, fetch
the reviewed catalog inputs, then let Moon fetch the pinned AWS models and
generate the catalog:

```bash
git lfs install --local
git fetch --no-tags origin fabcbd702dad135aace124ae477add0685afc99e
git lfs fetch origin fabcbd702dad135aace124ae477add0685afc99e
moon run aws-inventory:catalog-inputs
moon run aws-inventory:catalog-bootstrap
cargo build --locked --release --features fleet
```

`catalog-inputs` runs the standalone `scripts/catalog-inputs` tool (its own
workspace, no dependency on any crate in this repository) and restores the 24
reviewed paths listed in `crates/catalog-tool/src/catalog_inputs.txt` from the
pinned Git tree above. Without Moon, run
`cargo run --locked --manifest-path scripts/catalog-inputs/Cargo.toml` from the
repository root instead. This step is what restores
`catalog/cloudcontrol-resources.toml`, which `catalog-tool` embeds with
`include_str!` at compile time, so it must run before any `cargo` command in a
fresh checkout. The other path `catalog-tool` embeds,
`catalog/overlay/defer-inputs.txt`, is a small reviewed list and is tracked in
Git; the rest of `catalog/` stays ignored and is materialized by these two
commands.

Both `fleet` and `sweep` use the catalog client. Regenerate the catalog after
updating the models or operation inputs. No separate service-client generation
step is needed.

### Generated SDK dependency acceptance

The catalog client does not by itself imply an SDK-free release dependency
graph. The documented Linux release build uses `--features fleet`, so audit
that exact feature selection rather than a stripped-down crate configuration:

```bash
bash scripts/check-generated-sdk.sh x86_64-unknown-linux-gnu
bash scripts/check-generated-sdk-test.sh
```

At the January 1, 2027 baseline (commit `077c738e`), the pinned Cargo
1.100.0 dependency graph still lists four generated service crates:
`aws-sdk-signin`, `aws-sdk-sso`, `aws-sdk-ssooidc`, and `aws-sdk-sts`.
The opt-in gate returns 0 only for a successfully resolved graph without generated
SDK crates, 1 when such crates remain, and 2 when the graph cannot be resolved or
checked. It is expected to fail with exit 1 at the current baseline. The eight
fixture cases cover clean, generated, failed-query, empty or malformed output,
target selection, and excess arguments.
Migration acceptance also requires a successful locked release build and the
existing applicable regression tests; the gate does not replace them.

The check covers the root package's fleet normal and build dependency graph,
including build dependencies but excluding dev dependencies. It is not a
workspace-wide inventory or a list of linked binary dependencies. Repeat the
graph check for each supported shipping target and separately inspect default,
all-feature, and test dependency graphs; report any
test-only generated SDK dependencies independently. Do not remove existing
feature coverage simply to obtain an empty result. This metadata check is
not a compilation, a test result, or proof of functional equivalence.

The bootstrap command writes `catalog/aws-api.catalog`, the other ignored
catalog outputs, and `MANIFEST.sha256`. The `aws-inventory` binary embeds that
catalog, so it cannot compile before the bootstrap either. The bootstrap
requires a clean models submodule at the pinned commit. On Windows, check out
the submodule with Git line-ending conversion disabled, so model files keep
their committed LF bytes:

```powershell
git -c core.autocrlf=false submodule update --init --depth 1 -- .local/aws-models
```

If the submodule was already checked out with CRLF, disable conversion in it
and rewrite the working tree:

```powershell
git -C .local/aws-models config core.autocrlf false
git -C .local/aws-models checkout --force -- .
```

The compiler compares model bytes with `git hash-object --no-filters`; CRLF
checkouts are reported as `differs from the pinned commit bytes`.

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

Before the first workspace test run or after a lockfile change, run
`cargo fetch --locked`. The sweep dependency test reads Cargo metadata offline
for all platforms, including dependencies the host build does not download.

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

Install the Moon version in `.prototools` (or run `proto install moon`).
With rustup's Cargo on `PATH`, Moon uses the existing Rust 1.100.0
`rust-toolchain.toml` pin and does not install another Rust toolchain. Cargo remains usable without Moon.

GitHub Actions are not configured for this repository. After the catalog setup above,
run the relevant checks on your machine or an
owned build VM:

```bash
moon run aws-inventory:catalog-bootstrap  # Before the first check, or when catalog inputs change
cargo fetch --locked
moon run aws-inventory:check
moon run aws-inventory:clippy               # Source safety rules and warnings
moon run aws-inventory:test                # Workspace tests with disposable PostgreSQL
moon run aws-inventory:test-fleet-e2e      # Ignored fleet integration cases with disposable PostgreSQL
moon run aws-inventory:test-graph-artifacts # install::graph library tests; downloads the pinned redis/falkordb artifacts via graph-artifacts first
```

The `test-graph-artifacts` task is the one command for the `install::graph` library tests: `moon run aws-inventory:test-graph-artifacts`. Its `graph-artifacts` dependency downloads the pinned `redis-8.10.3.tar.gz` and `falkordb.so` into `.local/graph-artifacts` and sets `AWS_INVENTORY_GRAPH_ARTIFACTS` to that absolute path. It is not part of `moon run aws-inventory:test` because the download makes the default test path network-dependent.

Both test tasks require PostgreSQL 18+ binaries on `PATH` and a non-root
user. They use the loopback fixture rather than a live database or AWS
account. Moon result caching is disabled by default; `fmt`, `check`, and
`clippy` explicitly enable it. The catalog bootstrap and both fixture test
tasks are not cached. Cargo can still reuse its normal local artifacts.

## Run

```bash
export INVENTORY_DATABASE_URL=postgres://...
printf 'accounts = ["123456789012"]\n' > accounts.toml
aws-inventory fleet plan --accounts accounts.toml --home-region us-east-1 > plan.toml
aws-inventory fleet run --plan plan.toml > run.cbor
aws-inventory fleet e2e --plan plan.toml --output-dir NEW_DIRECTORY > receipt.cbor
```

Use TOML for account lists, plans, budgets, writer and control options, and
`read --query-file` inputs. Structured reports from `read`, fleet operations,
graph rebuilds and catalog audits are binary CBOR. Redirect stdout to a file;
diagnostics stay on stderr. `fleet plan` writes reusable TOML instead.

By default, ready inventory requests start without a separate per-service
concurrency cap. Lambda detail reads respect the shared regional control-plane
quota from the first request. AWS throttle feedback governs retries. Concurrent
pages share a memory-bounded pool across accounts. Set explicit limits with
`fleet plan --budget` when sharing an AWS quota with another workload.
`sweep` batches PostgreSQL page writes and terminal outcomes by default.
Each call waits for its durable acknowledgement. The writer drains before
graph delivery and the final report. Use `sweep --direct-page-commits` to
compare individual transactions on the same workload. This option is
incompatible with `--memory-shadow`.

`--max-in-flight-pages N` bounds outstanding pages across all workers, including
staged successors. The default is no limit. Use it to bound memory on a
standalone scan, for example when sharing a machine or a PostgreSQL instance
with another workload; a value of `1` serializes page admission.

`sweep` uses listed resource identities by default. It skips single-resource
detail reads when the listing supplies the same identity and no downstream
operation needs the detail response. This can omit detail fields, tags or
relationships. Use `--details` for full refreshes, or `--service service:Operation`
to request a specific operation and its dependencies. Use the same options
when resuming.

`aws-inventory catalog --cold-costs` estimates requests at 100, 1,000 and
10,000 items for each catalog operation. Compare `direct_requests` with
`listed_requests` for a fresh standalone sweep. The latter assumes the listing
supplies all eligible rows. Use `--trace PATH` with an `inventory_timing` text
trace to see actual attempts, throttles and committed rows alongside estimates.
The `services` array includes every catalog service, even those with zero
attempts. Times are microseconds from the trace origin. `rows_by_12s` counts
acknowledged row writes, including updates, not distinct resources. An empty
page can advance `last_page_commit_us` without changing `last_row_commit_us`.
Without a trace, `services` is null.

A fresh sweep can reuse EventBridge rule listings instead of fetching each
detail record. Event bus details are always read, because the listing leaves out
their key, dead-letter queue and log settings. It skips Step Functions alias discovery only after a
complete, empty version list is committed. Use `--details` to request the
individual reads.

For Lambda, `ListFunctions` with `FunctionVersion=ALL` supplies functions and
versions, including `$LATEST`. A service sweep still discovers aliases, URLs,
async invoke settings and provisioned concurrency per function. A fresh,
uncapped sweep uses a complete regional version list to rule out provisioned
concurrency for functions with no published version. Incomplete listings,
resumed sweeps and explicit detail requests still use the AWS API. For just
functions and versions use `sweep --service lambda:ListFunctions`. This does
not refresh or retire unselected child scopes.

`fleet run` and `fleet e2e` accept optional `--writer-options`. `fleet e2e` combines collection, writer drain,
statistics refresh, account-scoped SQL probes and checksummed record exports.
Set export budgets directly with flags such as `--export-max-rows`; use
`--skip-export` to verify SQL readiness without writing record exports.

Use `read get` to retrieve one stored record without contacting AWS:

```bash
aws-inventory read get --account 123456789012 --region us-east-1 \
  --kind AWS::EC2::Instance --id i-0123456789abcdef0 > instance.cbor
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
queries. Exports are CBOR sequences (`.cborseq`): decode the version 2 header
followed by consecutive records, without line separators. Live resume uses the
matching `.checkpoint.cbor` checkpoint. Verify SHA-256 against the exact bytes
on disk. Start a new export rather than resuming a previous-format file.

To reconstruct a FalkorDB projection from PostgreSQL without contacting AWS:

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

### Draw a stored scope as a diagram

`map` reads one account from PostgreSQL, with no AWS calls, and prints a
diagram of its resources and stored relationships on standard output:

```sh
export INVENTORY_READER_DATABASE_URL=postgres://...
aws-inventory map --account 123456789012 --region us-east-1 --format svg > estate.svg
```

Formats are `svg` (default), `mermaid`, `drawio` and `html`. Narrow the scope
with `--region` and `--kind`. The command refuses a scope with more than
`--max-resources` resources (default 500, at most 2,000) rather than drawing
part of it. Relationships that point outside the scope are left out and
counted on standard error. Stored relationships are drawn as unverified
claims, because the map renderers mark a link verified only with snapshot
evidence.

### List what an IaC file declares

`iac` reads a local file, with no AWS calls or database, and prints the
declared resources as JSON:

```sh
aws-inventory iac cloudformation --template template.json
aws-inventory iac terraform --state terraform.tfstate
aws-inventory iac pulumi --export stack.json
```

CloudFormation templates must be JSON. Files over 64 MiB are refused.

### Total a CUR 2.0 cost export

`cost` reads one billing period of an AWS Data Exports CUR 2.0 Parquet export
from local disk, with no AWS calls. Totals are sums of
`line_item_unblended_cost` per currency, split by usage account, region and
charge category. The command does not use optional standardized billed or
effective cost columns and does not verify a payable invoice:

```sh
aws s3 sync s3://billing-bucket/cur/cost-export ./cost-export
aws-inventory cost --cur-dir ./cost-export --period 2026-01 > cost.json
aws-inventory cost --cur-dir ./cost-export --period 2026-01 --format csv
```

`--cur-dir` is the export directory that holds `data/BILLING_PERIOD=...` and
`metadata/BILLING_PERIOD=...`. The command reads the one `*Manifest.json`
directly in the period's metadata directory and opens only the Parquet parts
it lists, in order. Leftover files in the partition are ignored, and the row
count must match the manifest's `rowCount`. Gzip CSV exports, parts outside
the partition, more than 4,096 parts or more than 100,000 rows are refused
rather than read in part. Currencies are never converted.

Costs and usage amounts are doubles in the export. Each one is written as its
shortest round-trip decimal and rounded half to even at the tenth fractional
digit. The report counts the rounded cost lines per currency
(`rounded_lines`). A NaN or infinite value, or a cost above 10^15, is refused.

With `--database-env NAME`, the command also reads the stored resources once,
in one read-only snapshot, from the PostgreSQL reader URL in `$NAME`. It then
reports how many bill lines have a usage account, region and resource ID that
match a stored resource (`candidate_match`). This is a candidate match, not
attested attribution, and the source export is not authenticated.

Every refusal prints `cost refused (<reason>): ...` on standard error, exits
non-zero and writes nothing to standard output. The reasons and the
behaviour are specified in `specs/tla/cost_command`.

### Keep a local history of the stored inventory

`snapshot` reads the whole stored inventory from PostgreSQL in one read-only
transaction, with no AWS calls, and adds one `.snap` file to a history
directory that `sql --local-history` can query as of a past time:

```sh
export INVENTORY_READER_DATABASE_URL=postgres://...
aws-inventory snapshot --catalog catalog/aws-api.catalog --history-dir history
aws-inventory sql --local-history --history-dir history \
  --history-catalog catalog/aws-api.catalog --as-of-local-ms 1766400000000 \
  "SELECT id, confidence FROM resources ORDER BY id"
```

It prints one line and exits 0 for `published <file>` or `unchanged` (the
newest file already holds the same inventory, so nothing is written). Any
other line exits non-zero and writes nothing: `refused <reason>` (exit 3) or
`busy` (exit 4, another writer holds the directory). An I/O error exits 1
with nothing on stdout; if it came during or after the rename, the file may
be in the directory; a later run over the same inventory reports
`unchanged` after syncing the directory. Reasons are `catalog`
(`--catalog` is not the inventory's reviewed catalog), `clock`, `bounds`
(over 16,384 resources, a 64 MiB section, 4,096 stored scopes or 100 tags on
one resource, or no observed scope), `future` (a stored time after this
run), `seal`, `invalid`, `history_invalid` (the directory holds a file the
reader rejects; after a catalog upgrade use a new directory), `stale` (a file
at or after this run's time exists: history is append-only), `count` and
`budget` (the directory would exceed 16,384 files or 64 MiB). The directory
must belong to you and not be writable by others; files are written with mode
0600, synced and renamed into place, so a crash never leaves a partial
`.snap`. Tags are kept only for account/regions whose every stored service
and operation completed. The design and its checked model are in
`specs/tla/snapshot_writer/`.

### Write a client report

`report` writes one client report of the stored inventory, with no AWS
calls: a JSON file, a CSV bundle directory or a PDF, with an optional cost
section and optional answers to inventory library questions:

```sh
export INVENTORY_READER_DATABASE_URL=postgres://...
aws-inventory report --format pdf --output client.pdf \
  --catalog catalog/aws-api.catalog --database-env INVENTORY_READER_DATABASE_URL \
  --cur-dir ./cost-export --period 2026-01 --query Q11 --query Q12
aws-inventory report --format csv --output client-bundle \
  --catalog catalog/aws-api.catalog --history-dir history --as-of-local-ms 1766400000000 \
  --account 111111111111
```

Everything comes from one source: one read-only snapshot of the PostgreSQL
inventory (`--database-env`), or the one `.snap` file that `sql
--local-history` would choose as of `--as-of-local-ms` in `--history-dir`.
Every record is classified as deployed, excluded, unknown or unreadable, and
the `inventory` section holds every resource of the selection
(`--account`, or all accounts), the estate counts, and one root scope per
account, region, service and operation the catalog plans for the kinds
there. A scope is complete only when every stored outcome of its operation
is complete; a planned operation with no stored outcome, or a kind with
stored resources but no root plan, is `unobserved`. The section is complete
only when every resource is classified and every scope is complete.

- `--format json`: the assessment JSON (`report::json`) plus one root key,
  `client_report`, with the source, estate counts, every resource's
  disposition and reason, scope explanations, waste check outcomes, cost,
  and queries. At most 16 MiB, and only if the library's decoder reads it
  back.
- `--format csv`: `--output` names a new directory holding `report.csv`,
  `inventory.csv`, `estate.csv`, `scopes.csv`, `waste.csv`, `cost.csv` (with
  `--cur-dir`) and `queries.csv` (with `--query`), published together with
  one rename. Each file and the bundle are at most 64 MiB.
- `--format pdf`: the executive PDF plus Source, Estate, Scopes, Waste,
  and any Cost and Queries pages. At most 64 pages and 2 MiB.

The Waste section checks the same inventory records. Findings name the
exact account, region, kind, and resource ID. `NotAssessed` identifies
the evidence that was missing; it does not mean no waste was found. Old
manual RDS snapshots and old unreferenced EBS snapshots can yield
unpriced findings. They require an explicit `inventory:waste-protection`
tag (`unprotected`, `legal-hold`, `vault-lock`, or `retained`); absence
does not authorize cleanup. EBS snapshot findings also require complete
snapshot, volume, AMI, and snapshot-lock inventory in the account and
region. Review any finding with the owner before acting.

With `--cur-dir` and `--period`, the cost section is exactly what `cost`
reports for the whole export (all accounts, also with `--account`), with the
candidate match against every stored resource of the source. Each `--query`
names a library question (`Q11` to `Q205`, at most 16, not the
`missing_details` questions) and is answered from the records already read,
under the query library's coverage rule; a question whose scopes are not
swept or not complete, or whose answer is over its bound, is listed as
withheld with its reason. Queries need `--database-env`.

The output is never replaced, and nothing is cut: a selection over 4,096
resources or scopes is refused (`section_too_large`; split it with
`--account`), as is a source over 16,384 records or 64 MiB, or an output
over its format's cap. Every refusal prints `aws-inventory: report refused:
<reason>: ...` on standard error, exits 3 and leaves no output; success
prints `published <path>`. The reasons and the design are in
`specs/tla/client_report/`.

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

On Windows, set `INVENTORY_POSTGRES_URL` to a read-only inventory database URL and run `.\View.cmd` from PowerShell. The launcher builds and opens the viewer from this checkout. It does not start a database, sign in to AWS, or run a scan. An AWS Console browser session is not a database connection.

Use **Back** at the upper left to retrace your steps across the workspace. Press **Command + [**, **Ctrl + [**, or **Alt + Left Arrow**. Back first steps out of an open relationship pair or returns to the preceding node in the explorer. It can then return you to the previous tab, service scope or filtered list. The viewer keeps up to 64 locations in memory and clears them when you switch data sources.

A direct desktop launch opens **Overview**. **Resources** counts everything deployed in the snapshot before filters. **Metadata** includes versions, settings and defaults that describe what’s already in your account, not separate deployed resources. Choose **Show name breakdown** to compare resource IDs with and without a part starting with `awsi-bench-`. Both groups are deployed. This is a name match, not a statement about purpose or ownership.

Set `CMDB_UI_START_VIEW=inventory` for **Inventory** or `CMDB_UI_START_VIEW=estate` for the unsampled **Resource map**. The default `CMDB_UI_RECORDS=deployed-only` keeps raw record controls hidden. Double-click a row to explore relationships. Right-click a resource on the table or a graph to open a menu, then choose **Open in Inventory** to inspect it there. In the default deployed-only Inventory, **Refresh all** clears filters and reloads the data. Other record modes and views keep their filters when they refresh. Use **Shared tags** in **Resource map** and **Resource types** to see exact key/value memberships. Click a tag hub on the map to open its members. **Dependencies** returns to resource links.

**Collection status** explains which checks succeeded, which did not apply and which need attention. Checks are not resources. **Reload** rereads saved data without contacting AWS. Use **Technical details** for individual operations, errors, sweep IDs and diagnostic counts.

For PostgreSQL snapshots, optional local evidence files use JSON arrays. `CMDB_UI_TAG_FILE` takes objects with account, region, kind, id and tags (Key and Value pairs). `CMDB_UI_EDGE_FILE` takes from and to arrays in account, region, kind, id order plus label and provenance. Confirmed IAM ListEntitiesForPolicy attachments from a customer managed policy include its Identity Center role in the deployed view. `CMDB_UI_CUSTOMER_KEYS` takes private records with account, region, kind, id and key_manager set to CUSTOMER for KMS keys verified with DescribeKey. Use trusted files from the same snapshot. Replace them when rescanning and reopen the viewer. These files are read locally and do not modify the database.

Set `CMDB_UI_RECORDS=checks` for the diagnostic workspace. It opens Inventory on **Resources** and also offers **Metadata**, **Unclassified** and **All**. Overview shows **Unclassified** only when CMDB couldn’t tell whether some inventory items are Resources or Metadata. Unreadable records are reported separately. Set `CMDB_UI_RECORDS=all` to start on **All**. Right-click a deployed row in either **Resources** or **All** to act on that row without changing the selection. From **All**, **Overview** and **Tags** open **Resources**; **Back** restores the list. **Hide awsi-bench-** filters the list and map without changing the deployment total. To count all stored records, including unreadable ones, open **Collection status → Technical details**.

The resource map draws up to 20,000 nodes. In **All**, choose **12k view** for a stable 12,000-node sample that prioritizes nodes with connections. **Show all** restores the full map up to the drawing limit. The sample only changes the map. Pair `CMDB_UI_START_VIEW=estate-12k` with `CMDB_UI_RECORDS=all` to launch directly into this view.

Open **Tags** to see exact tag names, values and resource counts. Search either column or both, choose **No value** for empty values, or select a column heading to sort. **View resources** opens the matching Inventory rows and keeps the current resource filters. Press **Enter** in either tag search field to open the first match. **Esc** clears the tag search. **Show all resources** clears the inventory filters but stays in Tags. Select a resource row before choosing **Configuration** in the inspector. Saved views are available from the Inventory filter sidebar.

Keys: Ctrl+K (or the logo key with K) opens Inventory and focuses its database-backed name or ID search. Ctrl+P (or the logo key with P) opens the command palette. Palette resource results cover loaded rows only. In Inventory, the arrow keys, PageUp, PageDown, Home and End move the selection, and Alt+Up and Alt+Down also move it. Enter opens Relationships for the selected row. Click **NAME**, **ID**, **TYPE**, **REGION** or **ACCOUNT** to cycle that column through ascending, descending and unsorted. **Export CSV** copies up to 5,000 loaded rows or 2 MiB to the clipboard. Its toolbar button is hidden in the compact layout, but the command palette offers it from any view. The **CHANGED** chips filter by last-change time: **Any**, **24h**, **7d** or **30d**. The command palette also provides **Toggle reduce motion**, **Clear filters** and **Fit map**.

### Cost

Open **Cost** to see all 160 checks for resources you may be paying for without using. The checks read the saved inventory and never contact AWS. Choose **Findings**, **Passed** or **Not checked** to switch lists. **Not checked** means the data it needs is missing, and the row says what that data is. It does not mean the resource is fine. **Possible savings** shows a dash until a priced finding exists or every check has run. Search by check, service or resource.

### Resource types

The deployed map opens around IAM roles when they have recorded links. The account card shows the scope of the central kind. Each arrow follows its recorded direction. A function assumes a role and an instance profile contains a role. A managed policy attachment and a permissions boundary have separate labels. A declared trust principal alone does not establish effective access.

Choose a connection label to see the actual pairs. Search by name, ID, account or region, then click either endpoint to explore it. Right-click a resource for **Open in Inventory**, **Show relationships** or **View configuration**. On macOS, Control-click also opens this menu. **Back** restores your previous list, search and page. Use **Resources** to browse instances of the selected kind.

Double-click a type to focus its neighborhood. **All types** opens the full schema and **IAM roles** returns to role-centered navigation. **Find a type** cycles through matches with Enter. Its counter reads **1 of N** and then the current position, or **No kind matches** when there are none. **Shared tags** shows exact tag memberships separately. Use a tag hub to inspect its members. A shared tag alone carries no evidence of direct access.

The viewer reports when the graph is incomplete. The diagnostic relationship scan has a limit of 200,000 edges. **Find path** searches at most 6 hops, 256 resources and 96 branches. **Trace incoming** searches at most 3 hops, 120 dependents and 64 edges per resource. See [domain boundaries](docs/DOMAIN_BOUNDARIES.md) for the rules behind these views.

### Relationships explorer

Relationships opens on one resource and maps its neighbours. Expand adds the selected resource's neighbours to the map in place. Collapse removes the resources that only that expansion brought in. Pin keeps a resource on the map through collapses, and Start over returns to the first resource. Double-click or Enter on a resource expands it.

Neighbours that share a kind, a relation and a direction can fold into one stack when the grouping thresholds and available capacity allow it. A stack reads `+615 · Instance`. When the loader supplies a total, 615 is that total minus the unstacked members. It can therefore include neighbours that are not loaded. Without a total, the number counts loaded stack members. A second `+` marks a partial loader total; it does not prove that this stack has more members. Double-click or Enter on a stack unfolds its next members.

Panel shows or hides the side panel. It has three parts:

- Neighbours lists each group of neighbours around the selected resource. **Add** unfolds the next members of a stacked group. **Shown** marks a group with no stack to unfold. **Limit** marks a stack that cannot unfold another page. **Add one page of each** unfolds every eligible visible group. At most 12 groups have rows; the rest collapse into **+ N more groups**.
- Legend lists the kinds and relationship types with counts that include folded and hidden items. Each row has a **Hide** or **Show** button. A hidden name appears faint. At most 16 kind rows and 16 relationship rows appear, with **+ N more** for the rest.
- Find matches loaded names and IDs, stops at 50 matches, and uses Enter to move to the next match. The count can therefore stop at 50 even when more matches exist.

Keep **Panel** open to see the edge card after selecting an edge. It shows the relationship and its two resources. The card also says where the relationship came from: "Stated by the AWS API model", "Inferred from an exact identifier match" or "From a reviewed reference rule". Any other source reads "Recorded by the collector". The panel opens by default at window widths of at least 1,280 pixels.

The explorer shows at most 600 nodes, including stacks, and holds at most 10,000 loaded records, including folded members. At the 600-node limit, an expansion can still load records, mark its root expanded, and add folded members and edges without adding more shown nodes. The status line normally gives shown resources and relationships, plus expanded resources, for example "145 resources · 341 relationships · 1 expanded". When some records are hidden or not shown, it uses forms such as "100 of 145 resources" and gives the corresponding relationship counts. If a neighbourhood load was cut short, the status line adds "some neighbours not loaded". It adds "limit of 600 reached" at the shown-node limit or "limit of 10,000 loaded reached" at the held-record limit. The 10,000-record notice takes precedence.

### Resource map services and panes

The Resource map tab shows up to 8 service chips at a time, ordered by resource count. Click a chip to show only that service, and click it again to show every service. When there are more than 8 services, page through them with ‹ and ›. The label reads, for example, "1–8 of 37".

Click the map, then use the arrow keys to move, **+** and **-** to zoom, and **0** or **Home** to fit everything. Choosing a resource in the command palette while the map is open centers it there. **Relationships** opens the Relationships explorer on the selected resource.

Outside Resource map, the facet rail on the left and the inspector on the right can be resized by dragging their splitters. The rail keeps at least 200 points and the inspector at least 220, and neither takes more than 40 per cent of the window. In a narrow window, the minimum wins. Resource map hides the left rail and its splitter; the inspector remains available.

When a label, chip or table value is cut short, hovering over it shows the full text in a small tip. The tip hides when the view scrolls, or when you click or drag. Dots on the resource map show their own tip when hovered.

Use **Toggle reduce motion** in the command palette to turn off the viewer's animations. Counts and rings then show their final values at once.

## License

MIT. See [LICENSE](LICENSE).
