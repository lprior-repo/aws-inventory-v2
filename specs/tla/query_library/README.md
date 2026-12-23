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
command reads the subject's latest root-scope observations, then the
subject's stored resources with the account/region filter pushed into the
read. It refuses rather than truncate at the capture bounds, builds a
`CapturedInventory` whose scope coverage comes only from stored observations,
and runs `InventoryLibrary::run`, whose coverage gate refuses an incomplete
selection. A q03 `Truncated` outcome of a library question is a refusal and is
never printed. Output is rendered once, after every check.

## States

`phase`: `start` -> (`done` for list, show and bundled queries) or `open` ->
`scopes` -> `page` (one keyset step per resource) -> `capture` -> `execute`
-> `done`; or `refused` (with `reason`) from any step before `done`.
`opened` records that a database snapshot exists; `snap` is that snapshot,
`db` the live store that other writers keep changing.

Refusal reasons: `unknown_id`, `unknown_name`, `invalid_id`,
`database_required`, `invalid_filter`, `unsupported_schema`,
`db_unavailable`, `coverage_incomplete`, `snapshot_expired`,
`too_many_rows`, `too_large`, `timeout`, `result_too_large`.

## Transitions and source map

| Action | Meaning | Source (existing / *planned*) |
|---|---|---|
| `Select` | `list` prints the 2 bundled + 100 library queries. Otherwise resolve the selector: on the CLI a known name (bundled or library) first, then a canonical `Q<n>` id; on MCP only `query_id` (a name is `invalid_id`). Unknown id, unknown name and non-canonical ids refuse and never fall back. `show` prints the definition offline. A bundled `execute` runs the q08 path unchanged. A library `execute` needs a database (`database_required`), a parsable `--account` (`invalid_filter`) and a valid subject-field registry for the subject (`unsupported_schema`), all checked before any database access. | existing `q08::classify_selector` (`q08.rs:264`), `parse_query_id` (`q08.rs:243`); *planned* pure `src/query_command/select.rs::{resolve, check_request}` over the union of bundled and `InventoryLibrary::packs()` definitions; *planned* pure `crates/assessment/src/query/library/subject_fields.rs::subject_fields(&RuntimeCatalog)` |
| `OpenSnapshot` | `NativeReader::open` + `snapshot()`. Failure is `db_unavailable`. | `inventory-read/src/native.rs:81`; `pg.rs:145` (`BEGIN ISOLATION LEVEL REPEATABLE READ READ ONLY`) |
| `ReadScopes` | Read the latest outcome of every root (parent-less) scope of the subject's enumeration plans in the selection, fold them per (account, region) into a `CapturedScope`, then run the early coverage check on these observed scopes. The early check is sound: the scopes added in `Capture` are all Unknown, so they can only make coverage worse. | *planned* `inventory-read` snapshot query `latest_root_scope_outcomes` (see *Open questions*); *planned* pure `src/query_command/capture.rs::captured_coverage`; `CoverageReport::is_complete_for` (`projection.rs`), `coverage_complete_by_scopes` (`decision.rs:18`) |
| `ReadPage` | One keyset step of `NativeSnapshot::page` (`native.rs:182`) and `details` (`native.rs:228`, at most 1,000 keys per call) with `NativeFilter { account, region, kind }`. Refuse at row `MAX_CAPTURED_RESOURCES + 1` (`too_many_rows`) or when record bytes pass `MAX_CAPTURED_BYTES` (`too_large`); never stop early and answer. A snapshot past `max_snapshot_age` is `snapshot_expired`. | *planned* `src/query_command/capture.rs::read_capture` (shell); `projection.rs:17-19` caps (`q03::MAX_INPUT_ROWS` = 16,384, `q03::MAX_WORK_BYTES` = 64 MiB) |
| `Capture` | Pure: captured scopes = observed scopes plus `Unknown(MissingScope)` for every (account, region) that holds a stored resource of the subject but has no observed root scope (`CapturedInventory::new` would otherwise fail with `MissingScope`). Schemas are `RuntimeCatalog::schemas()` filtered to the subject's kind; `CapturedProjection::project`. | *planned* pure `capture.rs::captured_scopes`; `CapturedInventory::new` (`projection.rs:336`), `CapturedProjection::project` (`projection.rs:465`) |
| `Execute` | `InventoryLibrary::run` (`library.rs:397`): coverage gate, then q03 with `QueryBudget::default()` on the CLI (10,000 rows) or the client's `ToolBudget` on MCP. `Truncated` with `ElapsedTime` is `timeout`; any other `Truncated` is `result_too_large`. Absent filters are passed as `None`. | *planned* `src/query_command/library_run.rs::run_library` shared by both surfaces; `mcp_command.rs:70` calls it for library ids |
| `DbChanges` | Other writers commit at any time. | environment |

## Pure obligations

- `resolve(surface, selector)`: exact resolution over 102 definitions, no
  fallback. Bundled ids (`Q1`, `Q2`) and names (`sample_*`) are disjoint
  from the library's (`ASSUME Bundled \cap Library = {}`).
- `subject_fields(&RuntimeCatalog) -> Vec<SubjectFieldPath>`: one field per
  subject, taken from the paths the `tests/ailib01..20.rs` packs use, and
  validated by `CapturedInventory::new` against the catalog's schemas.
- `captured_coverage(outcomes)`: per (account, region), fold the latest
  outcomes of the subject's root plans: a plan with no observation is
  `Unknown(MissingScope)`; else any `partial` is `Unknown(Partial)`; else any
  other non-complete outcome (`failed`, `inaccessible`, `unsupported`,
  `unobserved`) is `Unknown(Failed)`; else `Complete`. The model folds this
  into one status per (account, region, subject) (`Obs`).
- `captured_scopes(observed, resources)`: add `Unknown(MissingScope)` for
  unobserved pairs that hold resources (`Orphans`). Never `Complete`.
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
| `OneSnapshot` | The scopes and every resource read come from the one snapshot, even while the database changes. |
| `NoTruncation` | Once reading ends, every stored row of the selection was read, within the row and byte caps. |
| `CoverageHonest` | The scopes handed to the library are exactly the honest mapping of stored observations (`TrueScopes`). |
| `NeverAnswerIncomplete` | No answer unless every scope matching the filter is observed `Complete` and at least one matches. |
| `NoTruncatedComplete` | A library answer is the full q03 result, within the output budget, never a prefix. |
| `RowsMatchSpec` | Answer rows equal `Eval` of the question over the snapshot's rows of the selection. |
| `OutputOnlyWhenDone` | Output is written only on success; a refusal writes nothing. |
| `AcceptanceExact` | A refusal carries exactly the reason an ordered scan of inputs and snapshot gives (`ExpectedReason`); an answer equals `Expected`, a function of the inputs and the snapshot only, so it is deterministic and unaffected by later commits. |

### Where the Rust must check each invariant (phase 2)

| Invariant | Planned checks |
|---|---|
| `SelectionExact`, `ListComplete`, `ListShowOffline` | unit tests of `select::resolve` over all 102 names and ids plus `Q16`, `Q011`, `Q0`, names on MCP; e2e `query list` count and `show` without a database |
| `BundledUnaffected` | the existing `query_command` and MCP tests unchanged; e2e `execute Q1` with no `--database-env` |
| `OneSnapshot`, `NoTruncation` | `read_capture` takes one `NativeSnapshot` for every read; Postgres integration test that commits between pages; tests at 16,384 and 16,385 rows |
| `CoverageHonest`, `NeverAnswerIncomplete` | unit tests and Kani harnesses for `captured_coverage` and `captured_scopes` (no input yields `Complete` for an unobserved pair); proptest against a reference fold |
| `NoTruncatedComplete` | `outcome_disposition` unit tests for every `TruncationReason` |
| `RowsMatchSpec` | per-question proptest comparing the library answer with a direct evaluation of the captured rows |
| `AcceptanceExact` | one test per refusal reason; byte-for-byte deterministic output |

## Configurations and TLC result

TLC 2026.12.16, 2 workers, exhaustive. `TLA2TOOLS_JAR=... TLC_WORKERS=2
scripts/verify-tla.sh specs/tla/query_library` runs all 34 configurations in
about 1.5 minutes.

| Config | Bounds | Result |
|---|---|---|
| `QueryLibrary.cfg` | CLI and MCP, `list`/`show`/`execute`, 10 selectors (bundled by id and name, library by id and name, non-canonical, unknown id, unknown name), account filters `""`/`a1`/`a2`/`bad`, region filters `""`/`r1`/`r2`, 5 store versions, concurrent writers, caps 4 rows / 5 bytes / 3 output rows, MCP budgets 1 and 3 | pass, 21,570 distinct states |
| `QueryLibrary.faults.cfg` | faults `db_unavailable`, `snapshot_expired`, `unsupported_schema`, `timeout` over 2 store versions | pass, 5,478 distinct states |
| `QueryLibrary.bounds.cfg` | caps 3 rows / 4 bytes / 2 output rows over a store with 4 rows | pass, 6,048 distinct states |

Negative controls (each sets one regression switch):

| Config | Regression | Violated invariant |
|---|---|---|
| `live-reads` | each read uses the live database | `OneSnapshot` |
| `truncate` | stop at the row cap and answer | `NoTruncation` |
| `invent-scope`, `invent-scope-answer` | an unobserved scope with resources is called Complete | `CoverageHonest`, `NeverAnswerIncomplete` |
| `skip-coverage` | coverage gate skipped | `NeverAnswerIncomplete` |
| `accept-truncated`, `accept-truncated-rows` | q03 `Truncated` printed as complete | `NoTruncatedComplete`, `RowsMatchSpec` |
| `empty-bind` | an absent filter passed to the gate as `Some("")` | `AcceptanceExact` |
| `resolve-fallback` | an unknown id resolves to some query | `SelectionExact` |
| `bundled-needs-db` | bundled queries require `--database-env` | `BundledUnaffected` |
| `list-bundled-only` | `list` omits the library | `ListComplete` |

Reachability witnesses show every refusal reason (`refused-*`), an answer
kept on its snapshot while the database changed (`isolated-answer`), a
complete answer with zero rows from a complete scope (`honest-zero`), a
filtered answer while another scope of the subject is incomplete
(`filtered-answer`), a late gate refusal for a resource whose scope was never
observed (`orphan-refusal`), an MCP answer (`mcp-answer`), a `by_state`
answer with a NULL group and an excluded unobserved state (`state-groups`),
and a bundled answer without a database (`bundled-offline`).
`witnesses.tsv` lists each expected diagnostic.

## Design choices beyond the brief

- The account/region filter is pushed into the read (`NativeFilter`), so the
  16,384-row cap applies to the selection, not to the whole subject. This is
  equivalent: the SQL and the coverage gate consider only matching scopes.
- An early coverage check on observed scopes refuses before reading any
  resource.
- The answer includes the scopes it covers (`scopes`), so "complete" is
  stated against an explicit coverage set.
- On MCP a library result larger than the client's `max_rows` is refused
  (`result_too_large`), as on the CLI. Bundled queries keep their existing
  `truncated` status on MCP and exit code 2 on the CLI.
- Every library precondition that needs no database is checked before the
  snapshot is opened.

## Open questions found in the code (phase 2 must settle)

1. **Scope coverage cannot be read with today's API.** Stored observations
   are keyed by `ScopeKey` = (account, region, service, operation, parent,
   branch, context) (`core/src/inventory/keys.rs:46`), not by kind.
   `NativeSnapshot::scope_observation` (`native.rs:170`) needs an exact key,
   so the caller must already know which (account, region) pairs and which
   branches exist. The only enumerating read, `scope_freshness_matching`
   (`pg/freshness.rs:225`), pages at most 1,000 scopes
   (`model.rs:5`), filters by case-insensitive substring (so
   `ec2:describeinstances` also matches `ec2:describeinstancestatus`), and
   picks "latest" with a different tie-break from `latest_scope_observation`
   (`pg/sweep_evidence.rs:65`, which demotes a tied `complete` without
   retained order to `unobserved`). Minimal fix: one new snapshot query that
   returns the latest outcome of every root scope for a list of
   (service, operation) pairs, with optional account/region, using
   `latest_scope_observation`'s ordering, bounded at `MAX_CAPTURED_SCOPES` + 1
   rows (refuse above). Map kind to root plans with `RuntimeCatalog::plans()`
   (`plan.kind()`, `PlanPurpose::Enumeration`, no parent binding).
2. **`CapturedDetail` has no stored source.** `StoredResource`
   (`model.rs:44`) carries no detail-completeness evidence. Calling every
   resource `Complete` would invent evidence (and make `missing_details`
   always empty). Proposal: `Complete` when every child (parent-bound) plan
   of the kind has a latest `complete` observation for this resource's child
   scope, otherwise `Missing(NotCaptured)`; a kind with no child plans is
   `Complete`. This needs the same batched query keyed by parent. The model
   treats detail evidence as stored per resource.
3. **Absent filters must be `None`, not `Some("")`.** The SQL binds `""` as
   "no filter" (`library.rs:491`), but the coverage gate's optional match
   (`decision_core.rs` `optional_bytes_match`) treats `Some("")` as a literal
   that matches no scope, so it would refuse every unfiltered query
   (`empty-bind`). `run` binds `account.unwrap_or("")` itself.
4. Rows of a resource that a later complete scope no longer listed but that
   is not yet deleted are still returned by `native_page` (no
   `missing_complete` filter in `inventory-read`); the answer is "stored
   inventory as of the latest observations".
5. The scope universe is the set of observed scopes. A region or account
   never swept for the subject is outside an unfiltered answer, and is
   refused (no matching scope) when named in a filter.

## Not modelled

- Argument syntax beyond one unparsable account, and rendering (JSON
  shape, ORDER BY, plan hashes); determinism of rendering is a Rust test.
- Per-subject state extractors (`StateExtractor`); `Eval` uses the generic
  text rule, and the library's own tests cover the variants.
- Cancellation (MCP request cancel, signals): it ends a request with no
  output, like a refusal.
- Several faults in one run.
