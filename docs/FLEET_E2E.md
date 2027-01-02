# Fleet end-to-end runbook

For a release gate with a disposable account, use the
[configured-account runbook](#run-against-a-configured-aws-account).
For a load test that needs thousands of real resources, use the separate
disposable benchmark fixture in `../bench/aws-benchmark-fixture`.
It uses its own provisioning identity; the collector stays read-only.

## Run against a configured AWS account

Build from the repository root using the [catalog bootstrap and build instructions](../README.md#build). Use an existing **read-only** AWS CLI profile for the intended AWS account and an enabled Region with a known EC2 instance, if available. The smoke test uses `DescribeInstances`, `DescribeRegions` and `GetCallerIdentity`. It does not provision AWS resources or change IAM.

Set `AWS_INVENTORY_PROFILE`, `TARGET_ACCOUNT_ID` and `AWS_INVENTORY_HOME_REGION` to your test values. The collector reads an `aws login` profile directly: use `aws login --profile "$AWS_INVENTORY_PROFILE" --region "$AWS_INVENTORY_HOME_REGION"` to start or renew the session. For an IAM Identity Center profile use `aws sso login --profile "$AWS_INVENTORY_PROFILE"`. There is no need to export access keys. Run the following blocks in the same shell and stop if any command fails. In particular, do not collect if the account check fails:

For an existing cross-account setup, check the identity below with a profile
that assumes the target's read-only role. For `fleet plan`, set
`--source-profile` to the profile that can assume that role and add
`--role-name ROLE_NAME_OR_PATH`. Checking the source profile alone does not
verify the target. See [read-only role guidance](../README.md#deploy-the-read-only-role).

```sh
actual_account="$(aws sts get-caller-identity --profile "$AWS_INVENTORY_PROFILE" \
  --region "$AWS_INVENTORY_HOME_REGION" --query Account --output text)" &&
  test "$actual_account" = "$TARGET_ACCOUNT_ID"
```

Create a private workspace for plans, reports and exports:

```sh
umask 077
mkdir -p .local/runs
work="$(mktemp -d "$PWD/.local/runs/live.XXXXXXXX")"
bin=./target/release/aws-inventory
printf 'accounts = ["%s"]\n' "$TARGET_ACCOUNT_ID" > "$work/accounts.toml"
: > "$work/budget.toml"
```

### PostgreSQL on this machine

Use a dedicated PostgreSQL 18 or newer database. For a remote server, set `INVENTORY_DATABASE_URL` through your usual secret mechanism to a dedicated database owner's URL with `sslmode=verify-full` and the correct CA. Keep credentials out of command arguments, shell history and reports. Skip the local setup if using that server.

When upgrading collectors that share a database, finish or stop the old writers before starting a new sweep. Use one collector version throughout a sweep: older writers do not honor the precedence of a dedicated tag read over inline tags.

For a private local PostgreSQL instance on Linux, run as a non-root user with `initdb`, `pg_ctl` and `createdb` on `PATH`. Trust authentication is confined to the owner-only Unix socket directory; there is no TCP listener. The database and its log stay under `$work` for inspection.

```sh
socket_dir="$(mktemp -d /tmp/awsinv.XXXXXXXX)"
initdb -D "$work/pgdata" -U inventory \
  --auth-local=trust --auth-host=reject --encoding=UTF8 --locale=C
pg_ctl -D "$work/pgdata" -l "$work/postgres.log" \
  -o "-c listen_addresses='' -c unix_socket_directories=$socket_dir" -w start
createdb -h "$socket_dir" -U inventory inventory_smoke
export INVENTORY_DATABASE_URL="postgresql://inventory@localhost/inventory_smoke?host=$socket_dir&sslmode=disable"
```

### One-Region smoke test

```sh
"$bin" fleet plan --accounts "$work/accounts.toml" \
  --home-region "$AWS_INVENTORY_HOME_REGION" --region "$AWS_INVENTORY_HOME_REGION" \
  --source-profile "$AWS_INVENTORY_PROFILE" --service ec2:DescribeInstances \
  --budget "$work/budget.toml" > "$work/smoke-plan.toml"
"$bin" fleet validate --plan "$work/smoke-plan.toml" > "$work/smoke-validation.cbor"
"$bin" fleet e2e --plan "$work/smoke-plan.toml" --output-dir "$work/smoke-001" \
  > "$work/smoke-receipt.cbor"
```

The output directory must not already exist. If collection is partial (exit 2), SQL and exports can still be usable; inspect the account outcome in `fleet.cbor` and do not expand the run. SQL readiness alone does not prove that a known instance was collected. Verify the checksums and look for the expected instance in the inventory:

```sh
(cd "$work/smoke-001" && sha256sum --check checksums.sha256)
"$bin" read page --database-env INVENTORY_DATABASE_URL \
  --account "$TARGET_ACCOUNT_ID" --region "$AWS_INVENTORY_HOME_REGION" --page-rows 10 \
  > "$work/page.cbor"
```

Open `page.cbor` and `smoke-001/e2e.cbor` with a CBOR decoder. The latter
separates collection (`phases.collect_ms`) from export (`phases.export_ms`).
Verify checksums on the original bytes, not on a decoded representation.

### Find stored resources with SQL

Set `INVENTORY_READER_DATABASE_URL` to a PostgreSQL 18+ login with `USAGE` on
schema `inventory` and `SELECT` on the tables you want to query. The SQL
command rejects database owners and roles with write or administrative
privileges. If you use a differently named variable, pass `--database-env NAME`.

```sh
# Browse stored resource identities; no SQL required.
aws-inventory sql

# Find resources by part of their name or ID.
aws-inventory sql 'SELECT name, kind, account, region, id
 FROM inventory.resources
 WHERE name ILIKE $$%checkout%$$ OR id ILIKE $$%checkout%$$
 ORDER BY account, region, kind, id LIMIT 25'
```

This queries saved PostgreSQL records, not live AWS. The desktop’s
deployed-only classification is separate; SQL reads the stored inventory
directly. Add `kind`, `region`, or `account` predicates to narrow a search.

### Broad single-account test

Expand only after the smoke test succeeds and the expected records are present. Point `INVENTORY_DATABASE_URL` at a **different empty database** so smoke data and resume state stay out of the broad run. If using the local server:

```sh
createdb -h "$socket_dir" -U inventory inventory_full
export INVENTORY_DATABASE_URL="postgresql://inventory@localhost/inventory_full?host=$socket_dir&sslmode=disable"
```

```sh
"$bin" fleet plan --accounts "$work/accounts.toml" \
  --home-region "$AWS_INVENTORY_HOME_REGION" --source-profile "$AWS_INVENTORY_PROFILE" \
  > "$work/full-plan.toml"
"$bin" fleet validate --plan "$work/full-plan.toml" > "$work/full-validation.cbor"
"$bin" fleet e2e --plan "$work/full-plan.toml" --output-dir "$work/full-001" \
  > "$work/full-receipt.cbor"
```

Omitting `--service` selects all reviewed callable operations, not every AWS API or resource type. Omitting `--region` selects all enabled Regions for regional work. The profile or target role must cover the selected operations; see the [read-only role guidance](../README.md#deploy-the-read-only-role) before interpreting permission failures.

Fleet admission has no configured requests-per-second target, page-concurrency cap, or separate per-bucket concurrency cap. Page reservations use probed host memory by default; set `page_memory_bytes` explicitly when the host-derived budget does not leave enough headroom for the collector, PostgreSQL, and the OS. AWS throttling and `Retry-After` are observed and delay the affected quota bucket without imposing artificial request ceilings. Remove legacy `calls_per_account`, `global_calls`, `max_rps_milli`, `initial_rps`, `per_bucket_concurrency`, `credential_resolutions`, and `sts_milli_requests_per_second` fields from saved plans before reusing them.

`fleet validate` reports `effective_page_slots`, the reservation budget, and its source. These are memory-based ceilings, not requests per second. Pagination tokens, endpoint latency, and retries still constrain throughput. Fleet reports include AWS SDK request counts, bytes, errors, successful API latency percentiles, connection opens and reuse, TLS handshake time, HTTP/2 request counts, and unique endpoint hosts.

Verify `full-001/checksums.sha256` and inspect `full-001/e2e.cbor` as in the smoke test. Retries use the same plan, database and catalog with a new output directory. The default `--resume if-present` resumes eligible work or starts the next sweep; `--resume fresh` requests a new sweep under the store's active-work rules.

For each account with known counts, `fleet.cbor` breaks down incomplete scopes into partial, inaccessible, unsupported, failed, and unobserved. The sum is `scopes_incomplete`; a reason breakdown does not turn a failed scope into an empty one.

An inaccessible scope can mean AWS rejected the caller's permissions or that the account does not meet a service prerequisite. A `setup:` detail identifies a known prerequisite such as a missing service role, a subscription, or eligibility for a feature open only to existing customers. Granting administrator permissions to the scanner does not satisfy these prerequisites, and the collector does not enable services. A `throttled:` or `transport:` detail on a failed scope retains the cause even after retries are exhausted.

Unsupported scopes include operations AWS does not offer in a selected Region. A retirement response for a legacy API also leaves that scope incomplete; it does not establish that its replacement API returned the same records.

To get deployed resources from a full-record export, use the same catalog that collected it:

```sh
umask 077
aws-inventory deployed --input "$records_file" --catalog catalog/aws-api.catalog \
  > deployed-resources.cborseq
```

The command preserves matching records and reports counts for deployed, excluded, unclassified, and unreadable rows on stderr. It omits account observations, AWS-created defaults, and log streams; their log group counts as the resource. Confirmed user-created VPCs, network resources, and security group rules count. Rules whose group or ownership cannot be confirmed stay unclassified.

The command stages selected rows in a temporary file and writes nothing to stdout if export parsing fails. Allow temporary storage for the selected output. A source cut off exactly between records can still look valid; verify the original export receipt or checksum and sweep coverage separately. Output I/O failures can still leave a partial destination.

When AWS documents that a service or an individual API feature is unavailable in a Region, the collector does not call it and records that scope as unobserved, not empty. These exclusions do not make an otherwise complete run partial. Network errors and authorization failures are not evidence of Regional unavailability.

To browse the collected data, set `INVENTORY_DATABASE_URL` to the URL for a read-only role and run `cargo run --locked -p cmdb-ui -- --database-env INVENTORY_DATABASE_URL`. The viewer opens in **Overview**. **Resources** counts deployments before filters. **Show name breakdown** groups them by ID prefix without assigning a purpose. Use **Inventory** for the list, **Tags** to filter by tag name or value, or **Resource map** for the whole map. Press **Ctrl+K** to open Inventory and search the database by name or ID. The command palette on **Ctrl+P** searches loaded rows only. Inventory loads all matching pages automatically. Filters search the database, including rows beyond the first page. In the default deployed-only Inventory, use **Refresh all** to clear filters and retry the load. Other record modes and views keep their filters when they refresh.

- **Collection status** summarizes the latest saved checks. It separates successful checks, planned skips and incomplete checks, with suggested next steps. **Reload results** rereads the database; it does not start an AWS scan. **Technical details** opens the individual results on **Failed or partial**. Select a coverage card to inspect inaccessible, unsupported, or unobserved checks separately; unobserved includes known regional skips. Combine **Older than 7 days** with search and an outcome card to find checks whose latest saved observation is more than seven days old. Filters apply before the 250-row limit. Coverage cards still count all checks. A recent failure can leave old inventory behind. Use **Failed or partial** with the age filter off and inspect **Last completed** or **Never completed** to find these cases. **Open region** applies the selected check’s account and Region to Inventory.
- Select a resource row, then choose **Configuration** in the resource inspector to see its typed configuration. Search nested paths and copy values. When a record value exceeds the 256 KiB detail limit, the screen shows its identity, lifecycle and size, but not the value detail. The Configuration screen does not show a hash.
- **Pin current** keeps one loaded configuration observation while you locate another resource. A record over the 256 KiB detail limit is too large to pin. The configuration screen shows the field differences and both observed values. **Find path A → B** opens the relationship view with the pinned and current resources as its endpoints. In portable mode without PostgreSQL, it opens the endpoints but cannot run the path search or show a result.
- Select **Relationships** in the resource inspector to see the selected resource's neighborhood. Set one selected resource as the start and another as the target, then choose **Find path**. The search follows stored edge direction in PostgreSQL and reports when its bounds prevent a definitive no-path result. It stops at 6 hops, 256 resources or 96 branches. **Copy path** includes stable resource identities and relationship provenance.
- **Map focus** expands the canvas. In a neighborhood, select incoming or outgoing edges relative to the selected resource, or type part of a relationship name. The count shows how many loaded edges match. Select a neighbor to explore its connections and use **Back** to return.
- **Resource map** shows the deployed resources across the saved inventory and the recorded connections between them. Pan and zoom to explore, choose **Fit** to see the whole map, or select a resource and choose **Relationships**.
- **Trace incoming** in the relationship view counts distinct resources that can reach the selected resource through up to three stored relationships. It stops at 120 dependents or 64 edges per resource. The graph shows one evidence route for each resource, and **Copy evidence** includes relationship provenance. If the scan hits its limits, the count is a lower bound and the hop groups describe the distances observed.
- **Saved views**, in the Inventory filter sidebar, preserves named filters and bookmarks on the local machine. Search either list by its contents and select an entry. Choose **Apply filter** to reopen a saved filter or **Investigate bookmark** to open a bookmark. Saved filters do not store or restore the **CHANGED** time window. **Investigate bookmark** compares the current record's stored configuration hash and lifecycle evidence with the bookmark. The TSV action copies loaded inventory rows and reports the copied count.

Run the native operations smoke test from the repository root with PostgreSQL
18+ tools on `PATH`. It starts a disposable database with 1,201 resources,
drives the collection, inventory, relationship, configuration, and saved-view
screens through Makepad's test interface, and restarts the
desktop to verify its saved filters and bookmarks. The script prints the
artifact directory for the event logs and screenshots. A second disposable
database adds a connected EC2, RDS, and VPC fixture for the map checks.

```bash
cargo build --locked -p cmdb-ui -p inventory-harness --bins
bash crates/cmdb-ui/tests/operations/run.sh
```

On macOS, use the PostgreSQL-only harness. It avoids the Linux graph installer.
The runner uses Command for desktop shortcuts on macOS and Control on Linux.

```bash
cargo build --locked -p cmdb-ui
cargo build --locked -p inventory-harness --no-default-features --features postgres --bin inventory-postgres-harness
INVENTORY_HARNESS_BIN="${CARGO_TARGET_DIR:-target}/debug/inventory-postgres-harness" \
  bash crates/cmdb-ui/tests/operations/run.sh
```

The Estate failure and recovery scenarios run as Rust integration tests
against a disposable database and the offscreen desktop:

```bash
cargo run --locked -p inventory-harness --bin inventory-harness -- postgres fixture -- \
  cargo test --locked -p cmdb-ui --test estate_availability -- --ignored
```

The dense frame test drives the optimized desktop through a 500-resource,
502-edge graph. Each run checks the scene counts and selections on three
scripted hits. Run these commands from the repository root.

```bash
cargo build --locked --profile fast -p cmdb-ui
cargo build --locked -p inventory-harness --bin inventory-harness
bash crates/cmdb-ui/tests/operations/frame-scale.sh
```

The script prints the renderer, startup trace, draw cadence and GPU-busy
percentiles. The first run starts with an empty cache by default. The second
reuses it. Set `CMDB_FRAME_CACHE` to compare against an existing cache,
`CMDB_FRAME_SECONDS` to change the capture duration, or `CMDB_FRAME_ARTIFACTS`
to keep reports in a chosen directory. `CMDB_UI_BIN` and `INVENTORY_HARNESS_BIN`
override the binary paths. To enforce a warm draw-cadence budget on a reference
machine, set `CMDB_FRAME_WARM_P95_MS` to the limit in milliseconds. The test
exits unsuccessfully if the measured p95 exceeds that limit or is unavailable.
Use the same build profile, display size, device,
and cache state when comparing changes. The offscreen backend measures
completed draws. A physical display is required to measure presentation cadence.
Managed Linux desktops using Mesa can set `CMDB_FRAME_CACHE` to reuse the
shader cache created by `../crates/cmdb-ui/tests/operations/frame-scale.sh`.
This reduces compilation on later frame-test runs.

**Inventory** starts with **Resources**. In the diagnostic workspace, **Metadata** shows versions, settings and defaults. They describe what’s already in the account and aren’t separate deployed resources. Choose **Unclassified** for items that need more evidence, or **Collection status → Technical details** for the total number of stored records. Check collection status before treating the inventory as complete.

Select a resource to inspect its identity, lifecycle timestamps, and tag observation coverage. The account, Region, and kind in the inspector apply exact filters. **Copy ID** copies the complete resource ID. **Show all tags** expands the fetched tags and preserves any database truncation notice. Use **Alt+↑** and **Alt+↓** to move between loaded resources.

New inventory databases include an index for paging resources in key order. For an existing database, reopen it once with the current inventory writer to build the cursor index concurrently. The read-only desktop can open an older database while that index is absent.

Open **Relationships** in the inspector to see the selected resource's recorded neighborhood. By default, the viewer reads direct relationships from PostgreSQL. Select a neighbor to explore its relationships. Supply both `--graph-url` and `--graph-name` to use an existing FalkorDB projection, which can also provide tag affiliations and deeper neighborhoods. **Trace** centers the selected lineage and **Fit** restores the neighborhood view. The **Reduce motion** switch in the left rail turns off graph camera tweening, inertia, and animated keyboard scrolling for the session. The separate Resource map hides that rail; use **Toggle reduce motion** in the command palette there.

From a Linux desktop with PostgreSQL 18+ tools on `PATH`, run the native graph smoke test against a disposable fixture. It starts the desktop executable, checks that Makepad draws four PostgreSQL resources and two relationships, and reports sample counts and timing percentiles.

```bash
cargo run --locked -p inventory-harness --bin inventory-harness -- postgres fixture -- \
  cargo test --locked -p cmdb-ui --test no_socket -- --ignored --nocapture
```

For a hardware presentation trace, set `MAKEPAD_TRACE=frames` when running the frame harness on a desktop that provides presentation timestamps. The harness reports application dispatch and draw cadence separately.

EC2 AMI collection covers images owned by the scanned account, including deprecated and disabled images. An empty AMI result does not imply that public, shared or Marketplace images are unavailable to that account.

When finished inspecting the private local database, run `pg_ctl -D "$work/pgdata" -m fast -w stop`, then `rmdir "$socket_dir"`. Keep reports and full-record exports private.

### Writer tuning

Use the default writer settings for the smoke test. For a controlled comparison
on the same workload, `fleet e2e --writer-options` can change the batch ceiling
from the default of 32 items to, for example, 200. Despite their names,
`max_batch_pages` and `queue_pages_per_lane` count both pages and scope
completions. Byte and row limits can force smaller batches.

### Local scan-to-SQL benchmark

The ignored `fleet_throughput_probe` test uses synthetic accounts, a loopback
TLS peer and a fresh database per invocation on dedicated PostgreSQL 18+.
Use a local test administrator URL in `INVENTORY_POSTGRES_URL`; never use a
production database. The fixture runs an initial scan and an unchanged rescan
in separate CLI processes. Neither run issues live AWS requests.

```sh
INVENTORY_FLEET_PROBE_ACCOUNTS=1 INVENTORY_FLEET_PROBE_ROOTS=8 \
INVENTORY_FLEET_PROBE_PAGES=4 INVENTORY_FLEET_PROBE_ROWS=64 \
cargo test --locked --features fleet --test integration \
  fleet_e2e::fleet_throughput_probe -- --exact --ignored --nocapture --test-threads=1
```

Retain the final `fleet_cli_local_tls_pg` JSON line. The four wall stages split
start-to-SQL-cardinality-verification without double-counting overlapping
work:

1. Start to the first request parsed by the fixture.
2. First request parsed to last fixture reply ready to write. This is the
   active scan window, not pure AWS/SDK time: collection and writes overlap.
3. Last reply ready to CLI completion and report read. This includes the final
   response transfer and decode, remaining commits and report finalization.
4. CLI completion through durable cardinality and exact heterogeneous resource-ID verification. This checks account/kind counts and every expected ID, not production read-page latency or export time.

The early commit observation is a separate lower bound for initial visibility,
not a complete or correct scan. Do not add aggregate writer or transport
durations to these wall stages. Request identities and pagination are checked
separately for each run; verify exact record and deletion semantics with
`fleet_e2e::lifecycle::warm_lifecycle_retries_changes_and_deletes_only_after_two_complete_scans`.
The throughput probe's cardinality and independently generated exact-ID checks do not replace that lifecycle oracle.

For a candidate comparison, prebuild both binaries with the same release
profile/toolchain and pass each path through
`INVENTORY_FLEET_PROBE_BINARY` to the same test harness. Alternate baseline and
candidate order on the same host with identical fixture, writer and budget
settings and database durability enabled. Vary one dimension at a time (root
fan-out, response delay, rows per page, or account count), with the default
zero artificial delay as a control. Record both revisions, PostgreSQL version,
host configuration, raw observations and paired distributions rather than
only the fastest run. This fixture is not a live AWS coverage or latency claim.
