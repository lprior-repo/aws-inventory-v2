# Portable handoff — AWS Inventory in Rust 0.6.0

> For a real AWS account, use the
> [native fleet runbook](docs/FLEET_E2E.md#run-against-a-configured-aws-account).
> The rest of this file describes the historical 0.6.0 baseline (typed SDK
> adapters and Cloud Control). The original replacement plan is in
> [docs/e2e/](docs/e2e/README.md).

The product is becoming a CMDB of every AWS resource, read through the
services' own endpoint APIs by our own wire engine driven by the pinned AWS API
models, stored as binary records in SQLite, projected into FalkorDB and shown
as a DAG in a native Makepad application, on one laptop with about 10
profiles. The plan is in [docs/e2e/](docs/e2e/README.md).

What works today is the baseline: the built binary's `catalog` and `coverage`
commands report 39 native resource kinds from typed SDK adapters, 421 reviewed
Cloud Control types, 968 property relationship rules and SQLite schema 13.
Everything below describes that baseline.

This bundle contains the Rust application, design documents, pinned dependency
manifests, synthetic fixtures and verification receipts. The current development
tree adds universal listable collection, opt-in runtime reference edges, a Rust
evidence harness, native SQS/SNS adapters, and the first continuous-CMDB slice:
freshness/coverage state, a deterministic workload oracle, a bounded JSON-export
read model, and a Makepad table/DAG viewer over a synthetic fixture. **Full universal AWS
coverage (parent workflows and native breadth) and the whole-project 95% mutation
target remain open.**

The 2026-11-13 figures below are historical baselines, not verification of this
post-M1.7 tree: the prior development tree passed 781 Rust tests, the native
emulator phase recorded 263 attempts, 168 resources and 344 edges, and its
prepared baseline recorded 2,664 checks. These figures predate removal of the
typed-SDK inventories and their harness audit. They do not imply fresh checks
after this change.

The universal partition was pinned against the emulator at 1,881 schema types,
1,291 list-capable, 410 parent-required, 180 without list handlers, and
999 listed / 292 provider-unsupported / 0 failed. Current verification is owned
by the parent change and recorded results remain in the historical verification
documents.

The completed v0.6 local run remains recorded for release context: it passed
**530 Rust tests with zero failures and zero
ignored tests**, **2,522 emulator assertions**, and exact SQLite/JSONL/FalkorDB
verification for all five snapshots. Every graph replay made zero attempts and
cleanup succeeded. The four Python helper suites passed 308 tests. Fresh mutation
enumeration found 2,959 candidates; that enumeration did
not execute mutations or establish a score.

## What is implemented

| Area | Current behavior |
| --- | --- |
| Cloud Control | 421 reviewed regional resource types across 76 families: the frozen 397 root descriptors plus 24 parent-scoped descriptors. `--resource-type all` additionally attempts all 1,291 list-capable schema types through one bounded adapter: 999 listed, 292 provider-unsupported and 0 failed against the pinned emulator, with 410 parent-required and 180 handler-less types reported as explicit skips |
| Universal references | Opt-in `--universal-references` resolves runtime list data into idempotent `REFERENCES` edges using a bounded, account/region-scoped identity index (exact ARN, unique primary identifier, ARN trailing component); universal scans emit no static relationship edges |
| Parent workflows | API Gateway REST/V2, AppConfig, EKS, ELBv2 Listener and CloudWatch Logs children; required roots added automatically; exact models and ownership checked before `CHILD_OF` edges |
| Native collection | 39 resource/component kinds, including native SQS queues, SNS topics/subscriptions, KMS keys/aliases and Step Functions state machines/activities; existing Config aggregators, Resource Explorer views, Organizations discovery and role assumption |
| SQL | SQLx with SQLite schema 13; freshness views, account/coverage registry, 421 Cloud Control provider views exposing 4,309 provider columns plus native SQS/SNS/KMS/Step Functions views; transactional upgrades preserve existing observations and user objects |
| Architecture | 968 property relationship rules across 255 types plus 24 parent workflows; 268 types have at least one rule; a configured rule is distinct from an observed edge |
| Delivery | Streaming JSON/JSONL; bounded, replayable FalkorDB projection with transactional local acknowledgements and separate delivery retry |
| Execution | Shared request admission, configured/adaptive quota buckets, bounded retry/backoff/deadlines, cancellation and a fenced SQLx job queue |
| CMDB | Freshness/source-priority views, account/region/collector coverage registry, deterministic `cmdb-bench` generator+oracle, bounded JSON-export `cmdb-view` read model, and Makepad `cmdb-ui` table + DAG over a synthetic fixture |
| SDK availability | 437 official service SDK crates pinned to the November 12, 2026 release; archives verified; only implemented clients compiled by normal application builds |
| Verification | Five local snapshot scenarios; exact property checks in SQLite, JSONL and real FalkorDB; 781 Rust tests; ignored live emulator gates (native, reviewed gaps, universal partition, combined, multi-page Cloud Control, exported bucket); Rust `inventory-harness` for snapshots/seeding/assertions; strict mutation acceptance accounting |

Native and Cloud Control kinds overlap. Adding their counts would overstate
unique coverage. The new parent workflows reuse the existing Cloud Control
`ListResources` and `GetResource` operation identities.

## Build and try it

Run from this directory with Rustup and a C toolchain installed. Keep
`.cargo/config.toml`: it carries the pinned selective SDK code-generation
setting and SQLite allocation limits. The toolchain and dependencies are locked.
Use disk-backed storage for the Rust installation and Cargo target: SDK builds
can exceed a small memory-backed `/tmp` filesystem.

```sh
cargo fetch --locked
cargo build --locked --features aws -j1
cargo test --workspace --all-features --locked -j1

# Synthetic local demo; no AWS calls.
cargo run --locked -- demo --db demo.sqlite
cargo run --locked -- export --db demo.sqlite --scan-id synthetic-demo-001 \
  --output inventory.json --format json --provenance all-observations

# Offline planning automatically includes AWS::EKS::Cluster as a prerequisite.
cargo run --locked -- plan --service cloud-control --cloud-control \
  --resource-type AWS::EKS::Addon --region us-east-1
cargo run --locked -- coverage --service EKS --limit 100

# CMDB slice: synthetic DAG viewer and deterministic workload oracle.
cargo run -p cmdb-ui
cargo run -p cmdb-bench -- workload --accounts 1000 --assets-total 1000000 \
  --output target/cmdb-smoke
cargo run -p cmdb-bench -- verify --input target/cmdb-smoke
```

The obsolete `cmdb-api` HTTP server has been removed (V32, ROADMAP M6.5).
`cmdb-view` still reads one JSON export; the UI still uses a synthetic fixture.
In-process SQLite/FalkorDB reads and UI integration are planned in M6.2/M6.3.

The SDK-derived source inventory and its executable audit were removed in M1.7.
Historical SDK retry evidence and emulator results remain historical; the
embedded Cloud Control coverage evidence remains bound to its prior source and
catalog digests. New service and operation metadata comes from the pinned AWS
API model catalog, while typed service adapters remain for the differential
proof.

The canonical maintainer gate is `moon ci`. It needs no Python; the Python
scripts are gone. Live component tests remain opt-in until their documented
fixtures are prepared.

## Collect, export and project

Use an existing AWS credential profile. Set `FALKORDB_URL` in the execution
environment when graph delivery is requested:

```sh
target/debug/aws-inventory scan --profile audit --region us-east-1,us-west-2 \
  --service all --cloud-control --discover-sources --db inventory.sqlite \
  --output-dir outputs --falkor --provenance all-observations --allow-partial

# A specific parent-scoped family, with prerequisites added automatically.
target/debug/aws-inventory scan --profile audit --region us-east-1 \
  --service cloud-control --cloud-control --resource-type AWS::EKS::Addon \
  --db addons.sqlite

# Reissue delivery from persisted observations without repeating AWS reads.
target/debug/aws-inventory deliver --db inventory.sqlite --scan-id SCAN_ID \
  --output-dir outputs --falkor --allow-partial
```

`--allow-partial` includes finalized partial/cancelled scans with their actual
status and failures. Running scans are never exported. Every delivery uses a
new immutable attempt directory; completed artifacts remain if a later graph
step fails. The shared `outputs/projection.sqlite` tracks acknowledged batches.
After resetting a remote graph, use a fresh checkpoint database.

JSON/JSONL inventory export, ingest's `CollectionEvent` stream and
graph-export's Cypher plan are separate formats. Artifact re-import is not
implemented.

## Reproduce local integration

The complete official AWS Emulator source checkout is pinned to commit
`7461ab1bbe540afe8063ce03ee5477ebb649df48` (release 1.0.348). Its package hash
and AWS signature are verified; all six authenticated standalone live scenarios
and both authenticated embedded scenarios pass on this pin. Existing 1.0.336
receipts and fixtures remain historical.
The native graph installer pins Redis 8.10.3 and FalkorDB 6.0.4 with SHA-256
checksums. Both are local synthetic fixtures.

The emulator package can be installed without Python:
`cargo run -p inventory-harness -- install /DISK/aws-inventory-emulator`; the graph runtime installs the same way with
`install-graph /DISK/aws-inventory-graph`.

```sh
cargo run -p inventory-harness -- install /DISK/aws-inventory-emulator
cargo run -p inventory-harness -- install-graph /DISK/aws-inventory-graph
```

The owned-lifetime emulator run starts the
servers, seeds the fixtures, runs collector baselines twice, executes all ten
live Rust cases and checks every exported graph property. The parent fixture
contains 12 roots and 161 children across all 21 new types; 101 EKS add-ons force
pagination, including an empty filtered page with a continuation token.

Local assertions exercise request serialization,
SDK decoding, mapping, storage and delivery. The emulator's generic Cloud
Control property store does not certify real provider deployment behavior,
regional support, IAM permission combinations, quotas or eventual consistency.
Known emulator endpoint/decoding failures remain explicit partial outcomes.

## Mutation gate and remaining work

The required whole-project score is at least 95% of viable mutations caught.
The final aggregate requires complete source-bound candidate coverage, two
clean baselines, ten named live tests, consistent frozen fixture identities and
no unresolved failures. Unit-only partitions cannot establish a complete pass;
toolchain failures and test timeouts cannot shrink the denominator or count as
caught mutations.

The complete current mutation campaign has not passed. Historical core results
and interrupted other-package campaigns are retained as evidence of their own
scope, not reused as a current full-project score.

The 1,881-schema universe still excludes 1,460 types from reviewed, detailed
collection: 180 without both read/list handlers, 386 needing additional parent
workflows and 894 with unreviewed collection scope (those 894 are already listed,
identity only, by `--resource-type all`). The roadmap does not close these by
extending Cloud Control: every CloudFormation type is mapped to an
endpoint-collected kind or recorded with a reason (ROADMAP M1.5, M9.4), and
Cloud Control is deleted in M9.5. Live AWS
validation and quota calibration require an authorized AWS environment. The
scheduler uses configured/adaptive limits and does not claim automatic discovery
of every service quota or hundreds of thousands of simultaneous requests.

The ZIP excludes Cargo targets/caches, server binaries, the large upstream
checkout and generated credentials. It retains pins, installers and synthetic
verification databases. `MANIFEST.sha256` covers every packaged payload file;
the packaging tool verifies ZIP CRCs and payload hashes before publication.

Run `cargo run -p catalog-tool -- manifest --write` to regenerate `MANIFEST.sha256`
and `models.lock` from tracked files. Verify with `catalog-tool manifest --check`.
