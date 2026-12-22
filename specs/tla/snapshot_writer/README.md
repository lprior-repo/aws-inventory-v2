# Snapshot writer (`aws-inventory snapshot`)

`SnapshotWriter.tla` is the design model for a new command:

```sh
aws-inventory snapshot --database-env NAME --catalog PATH --history-dir DIR [--account A] [--region R]
```

It reads the stored inventory from PostgreSQL in one `REPEATABLE READ READ ONLY`
transaction, builds and seals one `.snap` file, and publishes it atomically
into DIR so that `aws-inventory sql --local-history --history-dir DIR
--history-catalog PATH --as-of-local-ms ...` (`src/asof_sql_command.rs`,
`history::h05`, `query::q06`/`q01`) can query it. No Rust exists yet; this is
phase-1 design evidence. Source locations below marked *planned* are where the
implementation is intended to live.

## States

Per writer process (`pc`):

| State | Meaning |
|---|---|
| `idle` | not started |
| `readA`, `readB` | inside the read transaction: catalog + records, then history + tags + scope coverage |
| `build` | pure refusal checks and content build |
| `seal` | directory/offset fixed-point loop (`seal[w].iter` iterations so far) |
| `validate` | `snap::open` on the sealed bytes, before any file exists |
| `lock` | non-blocking `flock` on DIR, then admission on the locked listing |
| `sync_unchanged` | identical file already present: `fsync(DIR)` before reporting |
| `create`, `write1`, `write2`, `fsync`, `rename`, `fsyncdir` | atomic publish |
| terminal | `published`, `unchanged`, `refused` (with `reason`), `busy`, `io_failed`, `durability_unknown`, `crashed` |

Environment: committed PostgreSQL versions `db[1..ver]` (other writers commit
new versions at any time), a wall clock that may move backwards, the visible
directory `vis` (`.snap` entries only; temp files never appear there), the DIR
`flock` holder, and a crash budget. Each directory entry carries its content
(`f`), the PostgreSQL versions its two read halves came from (`src`), what a
reader sees now (`content`), what survives power loss (`dcontent`), and whether
its name is durable (`durName`). A `.snap` name is
`<finished_at_ms, zero-padded>-<sha256 hex>.snap`, so the name determines the
content.

## Transitions and source map

| Action | Planned / existing source |
|---|---|
| `Start` | *planned* `src/snapshot_command.rs::run`: `inventory_read::pg` `snapshot()` (`pg.rs:118`) opens `BEGIN ISOLATION LEVEL REPEATABLE READ READ ONLY` (`crates/inventory-read/src/pg.rs:145`); `started_at` = clock |
| `ReadA` | `Snapshot::reviewed_catalog` (`pg/catalog.rs:9`), `visit_records_bounded` (`pg/scan.rs:474`) with `max_rows` 16,384 + 1 and section byte bounds so overflow is detected, never truncated |
| `ReadB` | `page_row_slice` (history, tags), `scope_freshness` (`pg/freshness.rs:202`; refuse when its outcome counts exceed the returned rows); `finished_at` = clock after the last query |
| `BuildStep` (`Refusal`, `Build`) | *planned* pure `src/snapshot_command/plan.rs::refusal` and `plan::build`: catalog digest equality with `--catalog`, `started_at <= finished_at`, resource/section/scope bounds, every stored time `<= finished_at`; global sort by `(account, region, kind, id)`; history hashes recomputed with `Exclusions::none()`; tag histories kept only for account/regions whose coverage is the full services x operations product and all Complete (`snap.rs:336`); `SweepCompletion::Complete` only for the full product all Complete |
| `SealStep` | *planned* pure `plan::seal`: `SectionDirectory::build(0x7f, frames, len)` (`s01.rs:276`) and `encode` until the directory length is a fixed point, at most 16 iterations, else refuse |
| `Validate` | `snap::open(&SnapshotIdentity::for_catalog(Aws, catalog), &bytes)` (`snap.rs:247`) |
| `LockStep`, `SyncUnchanged` | *planned* `crates/assessment/src/snapshot/s08.rs::SnapshotIdentity::publish_new`: the existing `try_lock` (`s08.rs:90`) taken before admission; the admission callback lists top-level `*.snap` regular files (sizes, SHA-256) and calls pure *planned* `plan::admission`; `unchanged` runs `fsync(DIR)` first |
| `Create` .. `FsyncDir` | existing `publish_locked` path: private temp `.stage1*` (`s08.rs:123-131`), write, `sync_all`, `persist` (rename, `s08.rs:140`), `fsync(DIR)` and read-back (`s08.rs:148-152`); `publish_new` refuses when the destination exists instead of replacing it |
| `IoFail`, `DirSyncFail` | `PublishError::BeforeRename` / `PublishError::DurabilityUnknown` |
| `Kill`, `PowerLoss` | process death (flock released, page cache kept); power loss (only fsynced content and durable names survive, any subset of pending renames may survive) |
| `Commit`, `Tick` | concurrent inventory writers; NTP clock steps |

Reader rules modelled by `FileOpens` / `DirAccepts`: `selected_snapshot_paths`
(`src/asof_sql_command.rs:61`, top-level `*.snap` only, at most 16,384),
`HistoryIndex::build` (`h05.rs:194`: regular files, total <= 64 MiB
`MAX_HISTORY_INPUT_BYTES`, `reject_duplicate_digests` `h05.rs:527`),
`snap::open` (required bitmap, identity, sweep `started <= finished` and
Complete-means-full-product `s02.rs:230`, typed sections, tag scopes
`snap.rs:55`), and q06's requirement that Records is present.

## Invariants

| Invariant | What it says | Enforced by |
|---|---|---|
| `VisibleOpens` | every writer-made visible `.snap` opens under `snap::open` | `Refusal` + `Build` + `Validate` |
| `NoPartialFile` | no empty or torn `.snap` is ever visible, with or without crashes | temp + `fsync` + rename |
| `DirectoryReadable` | if `HistoryIndex::build` accepted DIR before, it still does | admission under lock |
| `DirBudget`, `FileCount` | total `.snap` bytes <= 64 MiB, files <= 16,384 | admission under lock |
| `NoDuplicateDigest` | no two visible `.snap` files have the same digest | admission `unchanged` rule (any existing file, not only the newest) |
| `CatalogMatches` | PostgreSQL's reviewed catalog equals `--catalog` | `Refusal` |
| `TimesBounded` | stored times and `started_at` are <= `finished_at` | `Refusal` |
| `VerifiedHashes` | history hashes use `Exclusions::none()` | `Build` |
| `ConsistentRead` | every section comes from one PostgreSQL version | one read transaction |
| `CandidateSorted`, `CandidateTagsAdmitted` | pure build output is sorted; tags only in admitted scopes; completion honest | `Build` |
| `SealStable` | after sealing, the directory encodes to its own length | `SealStep` |
| `RefusalUnchanged` | `refused`, `busy`, `unchanged`, `io_failed` never changed DIR | admit before create; rename last |
| `PublishedDurable`, `UnchangedDurable` | a success report names a complete, durable file | `fsync(DIR)` before both reports |
| `Termination`, `SealTerminates` (liveness, `FairSpec`) | every writer ends; the seal loop ends even with an adversarial encoder | iteration cap |

## Configurations and TLC result

TLC (tla2tools build 2026.12.16), 2 workers, this machine (4 cores), via
`TLA2TOOLS_JAR=/home/claude/tools/tla2tools.jar TLC_WORKERS=2 scripts/verify-tla.sh specs/tla/snapshot_writer`
(all 24 configs, 5 min 36 s):

| Config | Scope | Result |
|---|---|---|
| `SnapshotWriter.cfg` | 1 writer; every fault kind; sizes 1-2; 2 scopes; sorted and unsorted scans; empty, valid-copy and torn prior DIR; monotone and oscillating encoders; one crash | pass, 290,560 distinct states, depth 19, 9 s |
| `SnapshotWriter.concurrent.cfg` | 2 writers; PostgreSQL commits a second version; empty or valid-copy DIR; two crashes (kills and/or power loss) | pass, 10,235,476 distinct states, depth 38, 4 min 28 s |
| `SnapshotWriter.liveness.cfg` | `FairSpec`, 1 writer, both encoders, catalog fault, one crash | pass (`Termination`, `SealTerminates`), 208,872 distinct states, 16 s |

Each `.expect-violation.cfg` sets `Variant` to one mutation and checks the one
invariant it should break; `witnesses.tsv` pins the TLC exit code and first
diagnostic:

| Witness | Mutation | Breaks |
|---|---|---|
| `skip-catalog` | no catalog digest check | `CatalogMatches` |
| `direct-write` | write straight to the final name | `NoPartialFile` |
| `skip-file-sync` | rename without fsync of the file | `NoPartialFile` (after power loss) |
| `skip-time-check` | no stored-time bound | `TimesBounded` |
| `ignore-budget` | no 64 MiB directory check | `DirBudget` |
| `ignore-count` | no 16,384 file-count check | `FileCount` |
| `no-dedup`, `no-dedup-readable` | no identical-content check | `NoDuplicateDigest`, `DirectoryReadable` |
| `keep-catalog-hash` | keep stored (catalog-exclusion) hashes | `VerifiedHashes` |
| `tags-unfiltered` | keep tags of incomplete scopes | `CandidateTagsAdmitted` |
| `skip-sort` | keep PostgreSQL's kind-by-kind order | `CandidateSorted` |
| `unchecked-seal` | accept the first directory guess | `SealStable` |
| `unbounded-seal` | no iteration cap (oscillating encoder) | `SealTerminates` (exit 13) |
| `skip-validate` | no bounds refusal and no `snap::open` before publish | `VisibleOpens` |
| `validate-after-publish` | rename first, check the directory afterwards and unlink | `RefusalUnchanged` |
| `skip-dir-sync` | report `published` without `fsync(DIR)` | `PublishedDurable` |
| `unchanged-no-sync` | report `unchanged` on a non-durable match | `UnchangedDurable` |
| `torn-read` | each query reads the latest committed version | `ConsistentRead` |
| `check-outside-lock` | admission on an unlocked listing, two writers | `DirBudget` |
| `reach-published`, `reach-unchanged` | none (reachability probes) | `NeverPublished`, `NeverUnchanged` |

## Abstractions and limits

Bytes, CBOR and SHA-256 are abstract: a file's digest is its content record,
and content is a deterministic function of what was read plus
`(started_at, finished_at)`. Sizes are units of a 3-unit (64 MiB) directory
budget; per-snapshot bounds (16,384 resources, 64 MiB per section, 4,096
coverage entries or an incomplete `scope_freshness` page) are one `fault` each
and must refuse. The 256 MiB per-file reader cap is implied by the 64 MiB
directory budget. Sort, uniqueness and hash recomputation are modelled as
flags; their concrete obligations go to Kani and proptest on `plan.rs`. Other
processes that create or delete `.snap` files in DIR are outside the model
(`s08` requires DIR to be owned by the user and not group/world-writable,
`s08.rs:704`); readers are covered because every invariant holds in every
state and the writer never deletes a visible file. Temp files left by crashes
have no `.snap` extension and are ignored by the reader and by the budget.

## Design decisions beyond the brief

- Admission (existing directory readable, duplicate digest, count, budget)
  runs while holding DIR's `flock`; `s08` today takes that lock internally, so
  `publish_new` needs an admission callback. Without it two writers can both
  pass the budget (`check-outside-lock`).
- Duplicates are checked against every visible `.snap`, not only the newest,
  because `h05` rejects any duplicate digest.
- `publish_new` never replaces an existing destination (`persist` would).
- A lock held by another writer is a `busy` refusal (non-blocking `try_lock`).
- `unchanged` is reported only after `fsync(DIR)`; otherwise a match against a
  killed writer's or a `durability_unknown` file could vanish on power loss.
- If the existing directory is not readable by `HistoryIndex::build` under the
  same catalog, the writer refuses rather than adding to it.
- Tags are filtered per account/region rather than all-or-nothing.
