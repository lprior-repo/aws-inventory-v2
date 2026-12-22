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
implementation is intended to live. The `--account`/`--region` filters are
not modelled; see *Open questions*.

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
| `sync_unchanged` | latest file has the same content: `fsync(DIR)` before reporting |
| `create`, `write1`, `write2`, `fsync`, `rename`, `fsyncdir` | atomic publish |
| terminal | `published`, `unchanged`, `refused` (with `reason`), `busy`, `io_failed`, `durability_unknown`, `crashed` |

Refusal reasons: `catalog`, `clock` (started after finished), `bounds`,
`future` (a stored time after `finished_at`), `seal`, `invalid`,
`history_invalid`, `stale`, `count`, `budget`.

Environment: committed PostgreSQL versions `db[1..ver]` (other writers commit
new versions at any time), a wall clock that may move backwards, the visible
directory `vis` (`.snap` entries only; temp files never appear there), the DIR
`flock` holder, and a crash budget. Each directory entry carries its content
(`f`), the PostgreSQL versions its two read halves came from (`src`), what a
reader sees now (`content`), what survives power loss (`dcontent`), and whether
its name is durable (`durName`). A `.snap` name is
`<finished_at_ms, zero-padded>-<sha256 hex>.snap`, so the name determines the
content. `base[w]` is a ghost: the contents of the latest visible files when
`w` ran admission.

## Transitions and source map

| Action | Planned / existing source |
|---|---|
| `Start` | *planned* `src/snapshot_command.rs::run`: `inventory_read::pg` `snapshot()` opens `BEGIN ISOLATION LEVEL REPEATABLE READ READ ONLY` (`crates/inventory-read/src/pg.rs:145`); every later query uses that `Snapshot`'s `tx`; `started_at` = clock |
| `ReadA` | `Snapshot::reviewed_catalog` (`pg/catalog.rs:9`), `visit_records_bounded` (`pg/scan.rs:474`) with `max_rows` = 16,384 (`q01::MAX_RESOURCES`; `preflight_record_scan` `scan.rs:539` already fails with `RecordVisitLimit::Rows` above it, so no `+1` probe) and byte bounds |
| `ReadB` | `page_row_slice` (`pg/snapshot.rs:85`; refuse on `truncated`, which includes `tags_truncated` `pg.rs:196`), `scope_freshness` (`pg/freshness.rs:202`; refuse when `total_scopes` > rows listed, i.e. more than 1,000 scopes, or when it is 0); `finished_at` = clock after the last query |
| `BuildStep` (`Refusal`, `Build`) | *planned* pure `src/snapshot_command/plan.rs::refusal` and `plan::build` (see *Pure obligations*) |
| `SealStep` | *planned* pure `plan::seal`: `SectionDirectory::build(0x7f, frames, len)` (`s01.rs:276`) and `encode` until the directory length is a fixed point, at most 16 iterations, else refuse |
| `Validate` | `snap::open(&SnapshotIdentity::for_catalog(Aws, catalog), &bytes)` (`snap.rs:247`) |
| `LockStep`, `SyncUnchanged` | *planned* `crates/assessment/src/snapshot/s08.rs::SnapshotIdentity::publish_new`: the existing `try_lock` (`s08.rs:90`) taken before admission; the admission callback runs pure *planned* `plan::admission` on the locked listing; `unchanged` runs `fsync(DIR)` first |
| `Create` .. `FsyncDir` | existing `publish_locked` path: private temp `.tmp0*`/`.stage1*` (`s08.rs:123-131`), write, `sync_all`, `persist` (rename, `s08.rs:140`), `fsync(DIR)` and read-back (`s08.rs:148-152`); `publish_new` refuses when the destination exists instead of replacing it |
| `IoFail`, `DirSyncFail` | `PublishError::BeforeRename` (ENOSPC, EACCES, DIR not owned or group/world-writable `s08.rs:704`) / `PublishError::DurabilityUnknown` (also a `persist` error after the rename happened) |
| `Kill`, `PowerLoss` | process death (flock released, page cache kept); power loss (only fsynced content and durable names survive, any subset of pending renames may survive) |
| `Commit`, `Tick` | concurrent inventory writers; NTP clock steps |

Reader rules modelled by `FileOpens` / `DirAccepts`: `selected_snapshot_paths`
(`src/asof_sql_command.rs:61`: every top-level entry whose extension is `snap`,
hidden or not, at most 16,384), `HistoryIndex::build` (`h05.rs:194`: regular
files only, no symlinks, total <= 64 MiB `MAX_HISTORY_INPUT_BYTES`,
`reject_duplicate_digests` `h05.rs:527`, ordering by `(finished_at, file
position)` `h05.rs:231`), `snap::open` (required bitmap, identity, sweep
`started <= finished` and Complete-means-full-product `s02.rs:230`, typed
sections, tag scopes `snap.rs:298`/`336`), and q06's requirement that
Records is present. `q01`'s 64 MiB `MAX_QUERY_BYTES` over records + sweep +
history + tags (`q01.rs:224`) and the 256 MiB per-file cap are implied by the
64 MiB directory budget.

## Admission (pure `plan::admission`, under the DIR lock)

In order, on `HistoryIndex::build` of the locked listing:

1. directory not readable by the reader under `--catalog` -> `history_invalid`
   (torn file, symlink or directory named `*.snap`, a file of another catalog:
   after a catalog upgrade, use a new DIR);
2. the latest file (greatest `finished_at`) has the same content apart from the
   sweep's `started_at`/`finished_at` -> `fsync(DIR)`, report `unchanged`,
   write nothing;
3. any file with `finished_at` >= ours -> `stale` (clock stepped back or a
   concurrent writer published a newer read). History is append-only, so no
   as-of answer already given changes, no two files tie on `finished_at`, and
   a byte-identical copy of an older file cannot be written; no separate
   whole-directory digest comparison is needed;
4. file count + 1 > 16,384 -> `count`; total bytes + ours > 64 MiB -> `budget`.

Cheapest exact test for step 2: rebuild the candidate with the latest file's
two sweep times and compare SHA-256 with that file (the build is pure and
deterministic).

## Pure obligations (`plan.rs`, Kani/proptest)

- `refusal`: catalog digest equality with `--catalog`; `started_at <= finished_at`;
  resource/section/coverage bounds; every stored time (history first_seen /
  last_changed, tag observed_at / last_complete_at) `<= finished_at`.
- `build`: global sort by `(account, region, kind, id)` (PostgreSQL scans kind by
  kind); history hashes recomputed with `Exclusions::none()`; coverage folded
  per `(account, region, service, operation)` because `scope_freshness` returns
  one row per scope key and parent-scoped keys repeat the 4-tuple
  (`freshness.rs:324`; Complete only if every key is); tag histories kept only
  for account/regions whose coverage is the full services x operations product,
  all Complete (`snap.rs:336`); `SweepCompletion::Complete` only for the full
  product all Complete; empty Edges and Authority.
- Content must not depend on the clock except the two sweep times, or
  `unchanged` never fires: `sweep_id` and `TagSource` are constants or a
  function of stored data; `scope_freshness`'s `age_ms` (`freshness.rs:354`)
  is not used.
- `seal`, `admission` as above.

## Invariants

| Invariant | What it says | Enforced by |
|---|---|---|
| `VisibleOpens` | every writer-made visible `.snap` opens under `snap::open` | `Refusal` + `Build` + `Validate` |
| `NoPartialFile` | no empty or torn `.snap` is ever visible, with or without crashes | temp + `fsync` + rename |
| `DirectoryReadable` | if `HistoryIndex::build` accepted DIR before, it still does | admission under lock |
| `DirBudget`, `FileCount` | total `.snap` bytes <= 64 MiB, files <= 16,384 | admission under lock |
| `NoDuplicateDigest` | no two visible `.snap` files have the same digest | `stale` rule |
| `AppendOnly` (action property) | a new `.snap` is strictly later than every visible one | `stale` rule |
| `UnchangedMatchesLatest` | `unchanged` only when the latest file matches apart from sweep times | admission step 2 |
| `NoRedundantPublish` | never publish a file that restates the latest one | admission step 2 |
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
(all 28 configs pass, 7 min 48 s):

| Config | Scope | Result |
|---|---|---|
| `SnapshotWriter.cfg` | 1 writer; every fault kind; sizes 1-2 with a 2-unit budget; 2 scopes; sorted and unsorted scans; empty, same-content, other-content and unreadable prior DIR; monotone and oscillating encoders; one crash | pass, 383,164 distinct states, depth 19, 8 s |
| `SnapshotWriter.concurrent.cfg` | 2 writers; PostgreSQL commits a second version; empty or same-content DIR; two crashes (kills and/or power loss) | pass, 9,291,104 distinct states, depth 37, 3 min 57 s |
| `SnapshotWriter.liveness.cfg` | `FairSpec`, 1 writer, both encoders, catalog fault, one crash | pass (`Termination`, `SealTerminates`), 202,376 distinct states, 15 s |

Each `.expect-violation.cfg` sets `Variant` to one mutation and checks the one
property it should break; `witnesses.tsv` pins the TLC exit code and first
diagnostic:

| Witness | Mutation | Breaks |
|---|---|---|
| `skip-catalog` | no catalog digest check | `CatalogMatches` |
| `direct-write` | write straight to the final name | `NoPartialFile` |
| `skip-file-sync` | rename without fsync of the file | `NoPartialFile` (after power loss) |
| `skip-time-check` | no stored-time bound | `TimesBounded` |
| `ignore-budget` | no 64 MiB directory check | `DirBudget` |
| `ignore-count` | no 16,384 file-count check (budget of 1 file) | `FileCount` |
| `byte-dedup` | the old rule: `unchanged` only for a byte-identical file | `NoRedundantPublish` |
| `unchanged-any` | `unchanged` when any older file matches, not the latest | `UnchangedMatchesLatest` |
| `skip-monotone` | no `stale` rule | `AppendOnly` (exit 13) |
| `skip-monotone-digest` | no `stale` rule, 2 writers | `NoDuplicateDigest` |
| `keep-catalog-hash` | keep stored (catalog-exclusion) hashes | `VerifiedHashes` |
| `tags-unfiltered` | keep tags of incomplete scopes | `CandidateTagsAdmitted` |
| `claim-complete` | always claim `SweepCompletion::Complete` | `CandidateTagsAdmitted` |
| `skip-sort` | keep PostgreSQL's kind-by-kind order | `CandidateSorted` |
| `unchecked-seal` | accept the first directory guess | `SealStable` |
| `unbounded-seal` | no iteration cap (oscillating encoder) | `SealTerminates` (exit 13) |
| `skip-validate` | no bounds refusal and no `snap::open` before publish | `VisibleOpens` |
| `validate-after-publish` | rename first, check the directory afterwards and unlink | `RefusalUnchanged` |
| `skip-dir-sync` | report `published` without `fsync(DIR)` | `PublishedDurable` |
| `unchanged-no-sync` | report `unchanged` on a non-durable match | `UnchangedDurable` |
| `torn-read` | each query reads the latest committed version | `ConsistentRead` |
| `check-outside-lock` | admission on an unlocked listing, two writers | `DirBudget` |
| `reach-published`, `reach-unchanged`, `reach-stale` | none (reachability probes) | `NeverPublished`, `NeverUnchanged`, `NeverStale` |

## Abstractions and limits

Bytes, CBOR and SHA-256 are abstract: a file's digest is its content record,
and content is a deterministic function of what was read plus
`(started_at, finished_at)`. Sizes are units of the 64 MiB directory budget;
per-snapshot bounds are one `fault` each and must refuse: `resources` and
`section` (16,384 resources, 64 MiB per section) in the first half, `scopes`
for every second-half refusal (more than 1,000 scope keys, no observed scope,
which `SweepIdentity::new` rejects `s02.rs:103`, `page_row_slice` truncation,
more than 100 tags on one resource, which `TagHistory` rejects; omitting them
would be silent truncation). Sort, uniqueness, coverage folding and hash
recomputation are flags; their concrete obligations go to Kani and proptest
on `plan.rs`. Coverage is per account/region (complete or not), which is what
the tag-scope rule and `Complete` depend on. Other processes that create or
delete `.snap` files in DIR are outside the model (`s08` requires DIR to be
owned by the user and not group/world-writable, `s08.rs:704`); readers are
covered because every invariant holds in every state and the writer never
deletes a visible file. Temp files left by crashes have no `.snap` extension
and are ignored by the reader and the budget, but they use disk space.

## Design decisions beyond the brief

- Admission runs while holding DIR's `flock`. `flock` belongs to an open file
  description, so the writer cannot hold its own lock and then call
  `publish` (its `try_lock` on a second descriptor would fail): `publish_new`
  takes an admission callback. Without admission under the lock two writers
  can both pass the budget (`check-outside-lock`).
- Admission reuses `selected_snapshot_paths` (move it next to `h05`) and
  `HistoryIndex::build` for rule 1, the latest file and its time, instead of a
  second directory scanner.
- `publish_new` never replaces an existing destination (`persist` would).
- A lock held by another writer is a `busy` refusal (non-blocking `try_lock`).
- `unchanged` is reported only after `fsync(DIR)`; otherwise a match against a
  killed writer's or a `durability_unknown` file could vanish on power loss.
- `PublishError::ReleaseFailed` after a successful publish (`s08.rs:100`)
  still means the file is durable; report it as published with a warning.
- Tags are filtered per account/region rather than all-or-nothing.

## Open questions for the coordinator

- `--account`/`--region`: the reader already filters at query time
  (`q01::Scope`), `visit_records_bounded` has no filter (its 16,384-row
  preflight counts the whole table), and a filtered file in a shared DIR makes
  as-of answers switch scope between files and makes rule 2 flip between
  filtered and unfiltered runs. Recommended: drop both flags. If kept, a filter
  that matches no scope must refuse (`SweepIdentity` needs non-empty axes).
- `stale` makes history strictly append-only. A host whose clock is behind the
  newest file's `finished_at` refuses until it catches up; the alternative
  (insert in the past) changes earlier as-of answers.
