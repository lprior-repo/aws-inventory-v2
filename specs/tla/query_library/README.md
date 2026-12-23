# `aws-inventory query` and MCP `named_query` over the inventory library

`QueryLibrary.tla` is the phase-1 design model for wiring the 100 named
inventory questions of `query::library` (20 subjects x 5 questions, ids
`Q11`..`Q205`, names `ailib{NN}.{slug}`) into

```sh
aws-inventory query list
aws-inventory query show QUERY
aws-inventory query execute QUERY [--database-env NAME] [--account A] [--region R]
```

and into the MCP `named_query` tool (`query_id`, plus new optional
`account_id` and `region` arguments). Today both surfaces use only
`q08::LocalQueryCatalog::bundled()` (`src/query_command.rs:46`,
`src/mcp_command.rs:29`): two sample queries over a two-row built-in table.
The bundled samples keep working exactly as before, offline and without
`--database-env`. No Rust exists yet; locations marked *planned* are where
the implementation is meant to live.

A library question is answered from stored inventory read in **one**
`REPEATABLE READ READ ONLY` snapshot (`inventory-read/src/pg.rs:142`). The
command checks the stored catalog digest, reads every page of the new
`latest_scope_outcomes` read for the subject's root enumeration plans, then
the subject's stored resources, with the account/region filter pushed into
both reads. It refuses rather than truncate at any bound, builds a
`CapturedInventory` whose scope coverage comes only from stored observations
and whose detail evidence is `Missing(NotCaptured)` (none is stored), and
runs `InventoryLibrary::run`, whose coverage gate refuses an incomplete
selection. A q03 `Truncated` outcome of a library question is a refusal and
is never printed. Output is rendered once, after every check.

## The new read: `latest_scope_outcomes` (shared with the snapshot writer)

Stored observations are keyed by the encoded `ScopeKey` (account, region,
service, operation, parent, branch, context; `core/src/inventory/keys.rs:46`,
`page_charge::encode_scope_key`), not by kind. `scope_observation` needs an
exact key; `scope_freshness_matching` (`pg/freshness.rs:225`) lists at most
1,000 keys with no cursor, matches by lower-cased substring (so
`ec2:describeinstances` also matches `ec2:describeinstancestatus`) and picks
"latest" by `greatest(observed_at, started_at), sweep_id`, not by
`latest_scope_observation`'s order (`pg/sweep_evidence.rs:65`, which also
demotes a tied `complete` without retained order to `unobserved`). The
implementation adds one bounded, cursor-paged read:

```rust
// crates/inventory-read/src/pg/scope_outcomes.rs (planned), on pg::Snapshot,
// with a clock-bounded wrapper on NativeSnapshot (native.rs)
pub struct ScopeOutcomeFilter<'a> {
    pub account: Option<&'a AccountId>,
    pub region: Option<&'a Region>,
    pub operations: &'a [(ServiceId, OperationId)], // 0..=64; empty = all
    pub roots_only: bool,                           // parent flag byte = 0
}
pub struct StoredScopeOutcome {
    pub scope_key: Box<[u8]>, // encoded ScopeKey, also the cursor
    pub account: AccountId, pub region: Region,
    pub service: ServiceId, pub operation: OperationId,
    pub has_parent: bool,
    pub outcome: ScopeOutcome,
}
pub struct ScopeOutcomePage { pub rows: Vec<StoredScopeOutcome>, pub next: Option<Box<[u8]>> }
pub async fn latest_scope_outcomes(&mut self, filter: &ScopeOutcomeFilter<'_>,
    after: Option<&[u8]>, limit: usize) -> Result<ScopeOutcomePage, _>;
```

- **SQL shape.** `WITH keys AS (SELECT DISTINCT scope_key FROM
  inventory.scope_outcomes WHERE ($after IS NULL OR scope_key > $after) AND
  <filter> ORDER BY scope_key LIMIT $limit + 1) SELECT k.scope_key,
  latest.outcome FROM keys k CROSS JOIN LATERAL (<latest>) latest ORDER BY
  k.scope_key`. `<latest>` is the body of `latest_scope_observation` with
  its `$1` replaced by `k.scope_key`: refactor it into one SQL constant used
  by both reads, so the ordering (and the tie demotion) is the same text.
- **Filter.** Exact byte equality on the length-prefixed fields: an encoded
  `account` (and `region`) prefix built by the same `put_scope_text`
  encoder, `(service, operation)` and the parent flag compared at offsets
  computed from the 4-byte big-endian lengths (`get_byte`). Never
  `strpos`, `lower` or a substring of rendered text.
- **Order and cursor.** Strictly ascending `scope_key` (`bytea` compares
  bytewise, so collation plays no part); uses the `scope_key`-leading index
  `scope_outcomes_complete`. `next` is the last returned key when
  `$limit + 1` keys matched. One row per distinct stored key.
- **Bounds.** `limit` in `1..=1000` (`validate_page_limit`); each call
  bounded by the snapshot clock. Callers bound the total: the query command
  refuses at `MAX_CAPTURED_SCOPES + 1` rows (`too_many_scopes`); the snapshot
  writer folds each page into its `(account, region, service, operation)`
  map and refuses (`bounds`) above `s02::MAX_SWEEP_COVERAGE` (4,096) folded
  entries, so its memory is one page plus the folded map.
- **Decode.** A pure `decode_scope_head(&[u8])` (factored out of
  `freshness.rs::decode`/`text`) parses account, region, service, operation
  and the parent flag; a row that does not decode or does not match the
  filter is `StoreError::StoredRow` (defence in depth). Fuzz target for the
  decoder; differential test that every row's outcome equals
  `latest_scope_observation` of its key; integration test that pages across
  a commit made between pages see the snapshot only.
- **Kind to plans.** `RuntimeCatalog::plans()` with `plan.kind()` equal to the
  subject's `catalog_kind()`, `PlanPurpose::Enumeration` and no parent
  binding give the root `(service, operation)` pairs; each plan's planned
  root keys are one per `branches()` entry (root keys may carry a branch,
  `sweep/src/probe/pair.rs:272`), or the unbranched key when it has none.

## States

`phase`: `start` -> (`done` for list, show and bundled queries) or `open` ->
`scopes` -> `page` (one keyset step per resource) -> `capture` -> `execute`
-> `done`; or `refused` (with `reason`) from any step before `done`.
`opened` records that a database snapshot exists; `snap` is that snapshot,
`db` the live store that other writers keep changing. A store version holds
resources (with a `stale` flag) and the latest outcome of each stored root
scope key.

Refusal reasons: `unknown_id`, `unknown_name`, `invalid_id`,
`database_required`, `invalid_filter`, `unsupported_schema`,
`db_unavailable`, `catalog_mismatch`, `too_many_scopes`, `not_swept`,
`coverage_incomplete`, `snapshot_expired`, `too_many_rows`, `too_large`,
`timeout`, `result_too_large`.

## Transitions and source map

| Action | Meaning | Source (existing / *planned*) |
|---|---|---|
| `Select` | `list` prints the 2 bundled + 100 library queries. Otherwise resolve the selector: on the CLI a known name (bundled or library) first, then a `Q`-prefixed selector parsed as a canonical id; on MCP only `query_id` (a name is `invalid_id`). Unknown id, unknown name and non-canonical ids refuse and never fall back. `show` prints the definition offline. A bundled `execute` runs the q08 path unchanged. A library `execute` needs a database (`database_required`), parsable filters (`invalid_filter`; `AccountId::parse`/`Region::parse`, so an explicitly empty value is invalid and an absent one is `None`) and a valid subject-field registry for the subject (`unsupported_schema`), all checked before any database access. | existing `q08::classify_selector` (`q08.rs:264`), `parse_query_id` (`q08.rs:243`); *planned* pure `src/query_command/select.rs::{resolve, check_request}` over the union of bundled and `InventoryLibrary::packs()` definitions; *planned* pure `crates/assessment/src/query/library/subject_fields.rs::subject_fields(&RuntimeCatalog)` |
| `OpenSnapshot` | `NativeReader::open` + `snapshot()`; failure is `db_unavailable`. Then `contract().catalog_digest` must equal the digest of the catalog whose schemas decode the records (the value the engine writes to `inventory.metadata`, `engine/.../schema.rs:215`), else `catalog_mismatch`: field ids from another catalog would decode as the wrong fields. | `inventory-read/src/native.rs:81`; `pg.rs:145`; *planned* pure `capture.rs::catalog_matches` |
| `ReadScopes` | Every page of `latest_scope_outcomes(roots_only, the subject's root (service, operation) pairs, account, region)`; refuse at row `MAX_CAPTURED_SCOPES + 1` (`too_many_scopes`). Fold per (account, region) into one `CapturedScope`. Early check: no matching observed scope is `not_swept`; any matching non-complete scope is `coverage_incomplete`. The early check is sound: the scopes added in `Capture` are all Unknown. | *planned* read above; *planned* pure `src/query_command/capture.rs::captured_coverage`; `coverage_complete_by_scopes` (`decision.rs:18`) |
| `ReadPage` | One keyset step of `NativeSnapshot::page` (`native.rs:182`) and `details` (`native.rs:228`, at most 1,000 keys per call) with `NativeFilter { account, region, kind }`. Refuse at row `MAX_CAPTURED_RESOURCES + 1` (`too_many_rows`) or when the bytes `validate_capture_bytes` charges per resource (key + record) pass `MAX_CAPTURED_BYTES` (`too_large`); never stop early and answer. Stale rows are read like any other. A snapshot past `max_snapshot_age` is `snapshot_expired`. | *planned* `src/query_command/capture.rs::read_capture` (shell); `projection.rs:17-19` caps |
| `Capture` | Pure: captured scopes = observed scopes plus `Unknown(MissingScope)` for every (account, region) that holds a stored resource of the subject but has no observed root scope (`CapturedInventory::new` would otherwise fail with `MissingScope`); every resource `CapturedDetail::Missing(NotCaptured)`. Schemas (`RuntimeCatalog::schemas()`) and subject fields (`subject_fields(..)`) are **both** filtered to the selected subject (`validate_subject_fields` needs a schema for every field's subject). `CapturedInventory::new`'s `Limit` (scope count, or total bytes with scopes, schemas and field paths) is `too_many_scopes` / `too_large`. | *planned* pure `capture.rs::{captured_scopes, captured_detail}`; `CapturedInventory::new` (`projection.rs:336`), `CapturedProjection::project` (`projection.rs:465`) |
| `Execute` | `InventoryLibrary::run` (`library.rs:397`): coverage gate, then q03 with `QueryBudget::default()` on the CLI (10,000 rows) or the client's `ToolBudget` on MCP. `Truncated` with `ElapsedTime` is `timeout`; any other `Truncated` is `result_too_large`. Absent filters are passed as `None`. | *planned* `src/query_command/library_run.rs::run_library` shared by both surfaces; `mcp_command.rs:70` calls it for library ids |
| `DbChanges` | Other writers commit at any time. | environment |

## Pure obligations

- `resolve(surface, selector)`: exact resolution over 102 definitions, no
  fallback. Bundled ids (`Q1`, `Q2`) and names (`sample_*`) are disjoint
  from the library's (`ASSUME Bundled \cap Library = {}`).
- `subject_fields(&RuntimeCatalog) -> Vec<SubjectFieldPath>`: one field per
  subject, taken from the paths the `tests/ailib01..20.rs` packs use, and
  validated by `CapturedInventory::new` against the catalog's schemas.
- `captured_coverage(rows, planned_keys)`: per (account, region) with any
  row: a planned root key (plan x branch) with no row is
  `Unknown(MissingScope)`; else any `partial` is `Unknown(Partial)`; else
  any other non-complete outcome (`failed`, `inaccessible`, `unsupported`,
  `unobserved`) is `Unknown(Failed)`; else `Complete`. Exactly one scope per
  (account, region, kind), so `canonical_scopes` never sees a conflict.
- `captured_scopes(observed, resources)`: add `Unknown(MissingScope)` for
  unobserved pairs that hold resources (`Orphans`). Never `Complete`.
- `captured_detail() = Missing(NotCaptured)` for every resource.
- `outcome_disposition(outcome)`: `Complete` prints; every `Truncated`,
  `Rejected`, `Unavailable` and `Cancelled` refuses with no rows.

## Invariants

| Invariant | Meaning |
|---|---|
| `TypeOK` | Variable domains. |
| `SelectionExact` | Every answer is for exactly the query the selector names; an unknown id never falls back. |
| `ListComplete` | `list` shows the bundled samples and all library questions. |
| `ListShowOffline` | `list` and `show` never open the database. |
| `BundledUnaffected` | A bundled query never opens the database, never refuses, and prints exactly the q08 outcome for its budget (MCP's existing `truncated` status included). |
| `OneSnapshot` | Every scope row and resource read comes from the one snapshot, even while the database changes. |
| `NoTruncation` | Once a read ends, every stored scope row and resource of the selection was read, within the scope, row and byte caps. |
| `CoverageHonest` | The scopes handed to the library are exactly the honest fold of stored observations plus `MissingScope` orphans (`TrueScopes`). |
| `DetailNeverInvented` | Every resource's detail is `Missing(NotCaptured)`. |
| `NeverAnswerIncomplete` | No answer unless every scope matching the filter is `Complete` and at least one matches. |
| `NoTruncatedComplete` | A library answer is the full q03 result, within the output budget, never a prefix. |
| `RowsMatchSpec` | Answer rows equal `Eval` of the question over the snapshot's rows of the selection (stale rows included), and the answer names exactly the scopes it covers. |
| `OutputOnlyWhenDone` | Output is written only on success; a refusal writes nothing. |
| `AcceptanceExact` | A refusal carries exactly the reason an ordered scan of inputs and snapshot gives (`ExpectedReason`); an answer equals `Expected`, a function of the inputs and the snapshot only, so it is deterministic and unaffected by later commits. |

### Where the Rust must check each invariant (phase 2)

| Invariant | Planned checks |
|---|---|
| `SelectionExact`, `ListComplete`, `ListShowOffline` | unit tests of `select::resolve` over all 102 names and ids plus `Q16`, `Q011`, `Q0`, names on MCP; e2e `query list` count and `show` without a database |
| `BundledUnaffected` | the existing `query_command` and MCP tests unchanged; e2e `execute Q1` with no `--database-env` |
| `OneSnapshot`, `NoTruncation` | `read_capture` takes one `NativeSnapshot` for every read; Postgres integration tests that commit between scope pages and between resource pages; tests at 16,384 and 16,385 resources and scope rows |
| `CoverageHonest`, `NeverAnswerIncomplete` | unit tests, proptest against a reference fold and Kani harnesses for `captured_coverage` (a missing planned key or any non-complete row never folds to `Complete`) and `captured_scopes` (no input yields `Complete` for an unobserved pair) |
| `DetailNeverInvented` | unit test of `captured_detail`; e2e `missing_details` lists every resource |
| `NoTruncatedComplete` | `outcome_disposition` unit tests for every `TruncationReason` |
| `RowsMatchSpec` | per-question proptest comparing the library answer with a direct evaluation of the captured rows; integration test with a stale row (`resource_scopes.missing_complete = 1`) |
| `AcceptanceExact` | one test per refusal reason; byte-for-byte deterministic output |

## Decisions on the questions the first draft left open

1. **Scope coverage** is read with `latest_scope_outcomes` (above) and folded
   per (account, region) over every planned root key of the subject. A
   planned key without a row is `MissingScope`, so a lost page or a branch
   never swept cannot pass as complete (`fold-missing-key`, `scope-cap`).
2. **Detail evidence is not stored**, and the catalog has no API that names
   a kind's detail (child) plans, so deriving it from child-scope
   observations would need a new, unreviewed rule whose mistake would claim
   `Complete` falsely. Every resource is therefore `Missing(NotCaptured)`:
   `missing_details` lists every resource of the selection with reason
   `not_captured`, and `by_state` counts only resources whose state value is
   present (an absent value is not observed, so there is never a `NULL`
   group). `show` for these two questions must say so. Deriving details
   from child scopes (`resource_scopes`/`resource_facets` link each resource
   to the scopes that wrote it) is a later, separate change.
3. **Absent filters are `None`** at the gate; `run` binds `""` for the SQL
   itself (`library.rs:361`). `Some("")` matches no scope (`decision_core`
   optional match), which the model shows as a wrong `not_swept` refusal of
   every unfiltered query (`empty-bind`). An explicitly empty or unparsable
   value is `invalid_filter` on both surfaces.
4. **Stale rows are included.** A resource a later complete sweep no longer
   listed stays in `inventory.resources` until the engine's miss rule
   deletes it at sweep completion (`engine/.../completion.rs`). Every other
   reader (`native_page`, `visit_records_bounded`, the snapshot writer)
   returns it and the answer is "stored inventory", so the query library
   does too (`stale-answer`; `drop-stale` shows that a filtering read breaks
   `RowsMatchSpec`).
5. **Never-swept accounts and regions.** A filter naming an account or
   region with no observed root scope of the subject, or an unfiltered query
   for a subject never swept, refuses `not_swept` (distinct from
   `coverage_incomplete`, which names an observed but incomplete scope). An
   unfiltered answer covers exactly the observed scopes, and its `scopes`
   field lists every (account, region) it covers, so an account that was
   never swept is visibly absent rather than silently zero.

## Configurations and TLC result

TLC 2026.12.16, 2 workers, exhaustive. `TLA2TOOLS_JAR=... TLC_WORKERS=2
scripts/verify-tla.sh specs/tla/query_library` runs all 48 configurations
in about 1 minute.

| Config | Bounds | Result |
|---|---|---|
| `QueryLibrary.cfg` | CLI and MCP, `list`/`show`/`execute`, 10 selectors (bundled by id and name, library by id and name, non-canonical, unknown id, unknown name), account filters `""`/`a1`/`a2`/`bad`, region filters `""`/`r1`/`r2`/`bad`, 6 store versions (two planned root keys per scope; complete, partial, missing-key, orphan, stale, empty), concurrent writers, caps 4 rows / 5 bytes / 4 scopes / 3 output rows, MCP budgets 1 and 3 | pass, 31,704 distinct states |
| `QueryLibrary.faults.cfg` | faults `db_unavailable`, `catalog_mismatch`, `snapshot_expired`, `unsupported_schema`, `timeout` over 2 store versions | pass, 6,396 distinct states |
| `QueryLibrary.bounds.cfg` | caps 3 rows / 4 bytes (1 byte per captured scope) / 4 scopes / 2 output rows over a store with 4 rows | pass, 6,048 distinct states |

Negative controls (each sets one regression switch):

| Config | Regression | Violated invariant |
|---|---|---|
| `live-reads` | each read uses the live database | `OneSnapshot` |
| `truncate` | stop at the row cap and answer | `NoTruncation` |
| `scope-cap` | past the scope cap keep the first page and go on | `NeverAnswerIncomplete` |
| `fold-missing-key` | a planned root key with no row folds as observed | `NeverAnswerIncomplete` |
| `invent-scope`, `invent-scope-answer` | an unobserved scope with resources is called Complete | `CoverageHonest`, `NeverAnswerIncomplete` |
| `skip-coverage` | coverage checks skipped | `NeverAnswerIncomplete` |
| `accept-truncated`, `accept-truncated-rows` | q03 `Truncated` printed as complete | `NoTruncatedComplete`, `RowsMatchSpec` |
| `empty-bind` | an absent filter passed to the gate as `Some("")` | `AcceptanceExact` |
| `assume-detail` | every detail called Complete without evidence | `RowsMatchSpec` |
| `drop-stale` | stale rows filtered out of the read | `RowsMatchSpec` |
| `resolve-fallback` | an unknown id resolves to some query | `SelectionExact` |
| `bundled-needs-db` | bundled queries require `--database-env` | `BundledUnaffected` |
| `list-bundled-only` | `list` omits the library | `ListComplete` |

Reachability witnesses show every refusal reason (`refused-*`), an answer
kept on its snapshot while the database changed (`isolated-answer`), a
complete answer with zero rows from a complete scope (`honest-zero`), a
filtered answer while another scope of the subject is incomplete
(`filtered-answer`), a late gate refusal for a resource whose scope was never
observed (`orphan-refusal`), an early refusal for a missing planned root key
(`missing-key-refusal`), `CapturedInventory::new`'s byte bound refusing after
the resource read passed (`capture-too-large`), an MCP answer
(`mcp-answer`), a `by_state` answer that leaves out an absent state
(`state-groups`), `missing_details` listing every resource
(`missing-details`), an answer that includes a stale row (`stale-answer`),
and a bundled answer without a database (`bundled-offline`).
`witnesses.tsv` lists each expected diagnostic. Not witnessed: the
capture-time `too_many_scopes` (orphans pushing the scope count past the cap
after the scope read passed), which needs more orphan pairs than observed
pairs; a Rust test at 16,385 captured scopes covers it.

## Design choices beyond the brief

- The account/region filter is pushed into both reads, so the caps apply to
  the selection, not to the whole subject. This is equivalent: the SQL and
  the coverage gate consider only matching scopes.
- An early coverage check on observed scopes refuses before reading any
  resource.
- The answer includes the scopes it covers (`scopes`), so "complete" is
  stated against an explicit coverage set.
- On MCP a library result larger than the client's `max_rows` is refused
  (`result_too_large`), as on the CLI. Bundled queries keep their existing
  `truncated` status on MCP and exit code 2 on the CLI. The MCP
  `deadline_ms` bounds the whole request: the snapshot's `max_snapshot_age`
  is at most the deadline and q03 gets the remainder; `enforce_result_bytes`
  (`mcp_command.rs:755`) still bounds the final JSON, `scopes` included.
- Every library precondition that needs no database is checked before the
  snapshot is opened.

## Open questions (phase 2 must settle)

1. Account-scoped root plans (`PlanScope::Account`, e.g. S3 `ListBuckets`)
   record their scope under `Region::Global`
   (`sweep/src/execution/routing.rs:64`). The orphan rule assumes a stored
   resource's region equals the region of the root scope that listed it. If
   buckets are stored under their own region, every unfiltered `Buckets`
   question refuses. An integration test over a real sweep of an
   account-scoped subject must confirm the assumption before release; if it
   fails, map such subjects' resources to the `Global` scope in
   `captured_scopes`.
2. The snapshot writer moves from `scope_freshness` to the paged read (see
   `specs/tla/snapshot_writer/README.md`); its "latest" choice becomes
   `latest_scope_outcomes`'s, which can only make its coverage more
   conservative.

## Not modelled

- The SQL's "latest" ordering and its paging cursor (one step here); the
  differential and between-pages integration tests above cover them.
- Argument syntax beyond one unparsable value per filter, and rendering
  (JSON shape, ORDER BY, plan hashes); determinism of rendering is a Rust
  test.
- Per-subject state extractors (`StateExtractor`); `Eval` uses the generic
  text rule, and the library's own tests cover the variants.
- Cancellation (MCP request cancel, signals): it ends a request with no
  output, like a refusal.
- Several faults in one run.
