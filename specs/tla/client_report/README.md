# `aws-inventory report`: one client report from one inventory source

`ClientReport.tla` is the phase-1 design model for

```sh
aws-inventory report --format json|csv|pdf --output PATH --catalog PATH \
    (--database-env NAME | --history-dir DIR --as-of-local-ms MS) \
    [--account ID] [--cur-dir DIR --period YYYY-MM] [--query ID]...
```

It wires the three features on this branch into one deliverable:

- **Inventory** from one source: one `REPEATABLE READ READ ONLY` PostgreSQL
  snapshot (`--database-env`), or the one `.snap` file that
  `HistoryIndex::with_as_of_bytes` selects as of `MS` from the snapshot
  writer's directory (`--history-dir`). The estate is classified with
  `evidence::estate::classify_estate_report` (deployed, excluded,
  unknown, unreadable).
- **Cost** (optional): the cost command's pure pipeline output
  (`cost_command::report::Report`) for `--cur-dir`/`--period`. Its
  candidate join runs against every resource of the same source, not
  against a second database read.
- **Queries** (optional): answers of named library questions
  (`query::library`, ids `Q11`..`Q205`) under the query library's coverage
  rule (`specs/tla/query_library`). An answer needs complete coverage. If
  coverage is incomplete, the entry is listed as withheld with its reason.
  Queries are taken only from explicit `--query` ids and need
  `--database-env`: with `--history-dir` any `--query` is refused
  `query_needs_database` (decision 7).

The report is checked against every bound before anything is written. A
bound is a refusal, never a truncation. The output is staged under a
private name, fsynced, published with one `RENAME_NOREPLACE` rename, and the
parent directory is fsynced before success is reported. A refusal leaves no
output. The Rust is in `src/report_command.rs` and `src/report_command/`;
the phase-2 section at the end maps every invariant to its code and tests,
and lists where the code differs from this design.

## Design decisions

1. **One section, explicit per-account split.** The library's PDF and CSV
   paths read exactly one view section named `inventory`
   (`redaction.rs:501`, `csv/inventory.rs:41`, `template.rs:64`), limited to
   `MAX_RESOURCE_COVERAGE` = 4,096 resources (`view.rs:28`). The report
   therefore builds one `inventory` section. A selection above 4,096
   resources is refused `section_too_large`, and the message names
   `--account`. `--account ID` is the explicit per-account split: the
   section, the estate counts, the scopes and the query filter cover that
   account. The source is still read whole, because the estate evidence
   pass and the cost join need every record. Automatic splitting into
   several sections would not reach PDF or CSV without library changes. So
   the operator splits, and nothing is cut silently.
2. **Estate maps onto existing view structures.** This keeps the meaning of
   the library types. Deployed maps to `Eligibility::Eligible` (observed),
   Excluded to `Eligibility::DefaultResource` (observed), and Unknown and
   Unreadable to `Eligibility::Unknown`. With no unknowns, both resource
   denominators are `Known` and equal the counts, even for a `Partial`
   section (`build_section` refuses anything else, `view.rs:759`). With any
   unknown, both are `Unknown`. `expected_scopes` is always
   `ScopeDenominator::Known { expected }` with `expected` = the number of
   section scopes (`view.rs:788`). Section scopes are root scopes only
   (`ScopeKey` with no parent, so they need no source link,
   `scope_has_source_link`), one per (account, region, service,
   operation):
   - every root enumeration operation of the catalog (`RuntimeCatalog::plans()`,
     `PlanPurpose::Enumeration`, no parent binding) of every kind that has a
     stored resource or a stored root outcome in that (account, region) of
     the selection;
   - its outcome is the fold of the stored root keys of that operation
     (`latest_scope_outcomes`, `roots_only`): `Complete` only if every
     stored key is complete; else the outcome as stored (`Partial`,
     `Inaccessible`, `Unsupported`, `Failed`, `Unobserved`);
   - a planned root operation with no stored key (a *gap*) and an
     (account, region, kind) holding a resource with no stored root outcome
     at all (an *orphan*) are `Unobserved`, never `Complete`.
   Each non-complete scope gets exactly one `ScopeExplanation` with the
   same outcome and evidence source (`view.rs:831`), from a fixed text per
   outcome (1 to 1,024 bytes). The status is `Complete` only when every
   resource is classified and every scope is complete (at least one).
   Otherwise it is `Partial`; `Complete` with no scope, resource or finding
   would be refused by the library (`view.rs:825`), and the report's own
   rule (at least one scope) is stricter.
3. **Cost and queries do not map onto view structures.** Findings are
   per-resource rule outcomes with stable ids, so bill totals are not
   findings. `publish_finance_attribution` needs an `AttributionReport`
   from `cur_attribution::attribute_reconciliation*`, which needs a
   `CanonicalGraph` and a `NeighborhoodAssessmentIndex`. That is attested
   attribution. The cost command reports only *candidate* matches, so
   using that path would claim more than the pipeline establishes. PDF and
   CSV do not render finance attribution at all. Cost and query results
   are therefore carried by small additions (next section).
4. **Candidate join against the report's source.** The keys are
   `(account, region, id)` (`cost_command/report.rs:23`). They are taken
   from every record read, not only the `--account` selection, and not from
   the database again. A naive reuse of `cost_command::run` with
   `--database-env` would open a second snapshot
   (`separate-cost-snapshot`).
5. **Queries are answered from the records already read.** The library
   capture (`CapturedInventory`) is built in memory from the source's
   records and scopes. There is no second query, so the queries cannot see
   another version. Determinism splits the outcomes into two groups:
   - Outcomes that are a function of the source give a *withheld* entry,
     with the reason `query execute` would refuse with on the same
     snapshot, checked in its order: `not_swept` (no stored root outcome of
     the subject in the selection), `coverage_incomplete` (the query
     library's fold: per (account, region), a planned root key without a
     row, a partial or another non-complete outcome, or an orphan),
     `too_large` (`CapturedInventory::new` `Limit`), and `result_too_large`
     above q03's 10,000 rows. The query fold is per root *key* (plan x
     branch); the section fold above is per operation, so a missing branch
     key withholds a query while the section may still be complete (open
     question 1).
   - Outcomes that depend on the environment refuse the whole report:
     `query_timeout` (q03 elapsed-time `Truncated`, or `Cancelled`).
   - Argument errors refuse before any read: an unknown, non-canonical or
     bundled (`Q1`, `Q2`) id, a `missing_details` question (ordinal 5 of
     every pack: details are not stored, so the answer would list every
     resource as missing; the message says so), more than 16 queries, or a
     subject without a field registry (`unsupported_schema`). All are
     modelled with `invalid_query`.
6. **Never overwrite.** `delivery::path::publish_report` uses plain
   `renameat` and replaces an existing file. Tests depend on that
   (`tests/air21.rs:113`, `tests/air24.rs:517`), so the report uses a new
   opt-in no-replace mode. An existing `--output` is refused early
   (`output_exists`, before any read). The rename is still authoritative if
   another process creates the name meanwhile.
7. **A `.snap` source answers no queries.** `CapturedInventory::new` needs
   a `NativeReadContract` (endpoint, database name and OID, collation;
   `projection.rs:337`, validated at `:725`), and the query provenance
   hashes the database OID (`:1230`). A `.snap` file has none of these, and
   inventing them would publish false provenance. So `--query` with
   `--history-dir` is refused `query_needs_database` before any read.
8. **Catalog check per source.** Database: `contract().catalog_digest` must
   equal the digest of `--catalog` (`catalog`). Snapshot: the history index
   is built under `SnapshotIdentity::for_catalog(Aws, --catalog)`, so a file
   of another catalog makes the index fail (`history_invalid`, as in the
   snapshot writer's rule 1); `catalog` does not arise there.
9. **Cost covers the whole export.** The cost section is the whole export,
   labelled "all accounts", with the candidate join against every record,
   also with `--account`. Its totals then equal `aws-inventory cost`'s.
10. **No redaction.** The report is the client's own estate: the CSV path
    uses an empty `RedactionPolicy`, and there is no `--redact`.

## Library additions (all small, existing behaviour unchanged)

| Addition | Why | Planned location |
|---|---|---|
| Make the existing private `encode_with_extension(view, Option<(&str, Value)>)` (`json.rs:313`) `pub`, and make it refuse a key for which `is_known_root_field` (`json.rs:1361`) holds | JSON carries estate counts, cost, queries and source identity as one root extension `client_report`, the same way `encode_with_rds_support` carries `rds_extended_support`. One key is enough, so no multi-key variant. The check is needed: `into_json_string` inserts the known root fields *after* the extensions (`json.rs:264`), so a colliding key would be overwritten silently. `decode` keeps unknown root keys as extensions (`json.rs:952`), and `preflight_json_size` charges the extension against the 16 MiB cap | `crates/assessment/src/report/json.rs:313` |
| `pub struct ReportAppendix` (headed plain-text lines) and `render_pdf_with_appendix(view, presentation, actions, branding, limits, &appendix)`; `render_pdf` passes an empty appendix | PDF lines for source, estate counts, cost totals and query entries; nothing in the presentation, branding or action plan can carry them. Appendix lines go through `push_wrapped` (`pdf/content.rs:75`: 12 KiB per input line, sanitised) before `paginate`, and `push_line`'s 3,072-line guard and the byte cap cover them | `crates/assessment/src/report/pdf.rs:202` (`ReportAppendix`), `:216` (`render_pdf_with_appendix`), `:252` (`append_appendix`) |
| `Clobber::{Replace, Never}` inside `publish_staged_file` (`renameat2(RENAME_NOREPLACE)`; with `Never`, an existing target of any type and `EEXIST` are `output_exists`, and `publish_handle_relative` already unlinks the staged entry, `path.rs:397`); new `publish_report_new` and `publish_pdf_new` | Never replace an existing file. Existing `publish_report`/`publish_pdf` keep `Replace`, so `air21` and `air24` are unchanged | `crates/assessment/src/report/delivery/path.rs:69` (`Clobber`), `:365` (`publish_report_new`), `:571` (`rename_entry`), `:536` (`finish_publication`); `pdf.rs:137` (`publish_pdf_new`) |
| `publish_bundle_new(destination, dir_name, &PreparedReport, OutputLimits, &[&str])`: the files of one multi-file `PreparedReport` (`delivery/bounds.rs:430`, file count and bytes already bounded) under fixed names; private staging directory (`mkdirat` 0700), each file `O_EXCL` + write + `fsync`, `fsync` of the staging directory, one `renameat2(RENAME_NOREPLACE)`, `fsync(parent)` and the identity check; a failure before the rename removes the staging directory. `dir_name` passes `classify_path`'s component rules except the extension rule (a directory has none) | One atomic publication for the CSV bundle (coordinator decision), whose files appear all at once or not at all. A single-file publisher cannot do this | `crates/assessment/src/report/delivery/path.rs:696` (`publish_bundle_new`), `stage_and_rename_bundle`, `remove_staged_bundle` |

Two refactors outside the library:

- Cost: `cost_command::run` is split into
  `cost_report(cur_dir, period, stored: Option<&BTreeSet<CandidateKey>>) -> Result<Report, Refusal>`
  and rendering. `render_json` is split into `report_value(&Report) -> Value`
  plus serialisation. `cost` keeps its behaviour by reading the stored keys
  itself and passing them in.
- Queries: the query branch's `run_library` takes a
  `CapturedInventory` built by the caller, and the report reuses its pure
  `captured_coverage`, `captured_scopes` and `captured_detail` unchanged.
- Scopes: the report shares the query branch's
  `latest_scope_outcomes` read on `pg::Snapshot` (with its `NativeSnapshot`
  wrapper), called with `roots_only`, the `--account` filter and no
  operation filter. It does not use `scope_freshness` (1,000 keys, no
  cursor, substring match, another tie-break).

## What each format contains, per feature

| Feature | JSON (one `.json` file) | CSV (a new directory: the bundle) | PDF (one `.pdf` file) |
|---|---|---|---|
| Source | `client_report.source`: `kind` (`database` or `snapshot`), the snapshot file's SHA-256 and `finished_at_ms`, or the database name and snapshot time; `catalog_digest` | `report.csv`: one `key,value` row each for the same fields | Appendix "Source" lines |
| Inventory and estate | `sections[inventory]` (`report::json::encode_with_extension`): one coverage row per resource (eligibility from the disposition), scope outcomes and explanations, denominators, status; `client_report.estate`: `deployed`, `excluded`, `unknown`, `unreadable`, `resources` | `inventory.csv`: `csv::inventory::encode_inventory_csv(share_view(view, &RedactionPolicy::new(&[], &[], &[])))`, with coverage `complete`/`unknown` per resource and a status row when not complete; `estate.csv` (new, pure): `account,region,resource_type,resource_id,disposition,reason`, one row per resource, so deployed and excluded stay distinct; `scopes.csv` (new, pure): `account,region,service,operation,outcome,explanation`, one row per section scope, because `inventory.csv` carries only a status row and no scope |  `render_pdf` over `compose_report(view, Template::parse(&["inventory"]), ReportFilter::new(None, None, None, None), &[], &policy)`, `ActionPlanReport::from_view(&view, &[])`, `Branding::new(false, None, None, None)`: executive summary, coverage, resources (the body names a resource by id and a scope by operation only); appendix "Estate" with the four counts and, per resource, account, region, type, id, disposition and reason; appendix "Scopes" with the counts and, per incomplete scope, account, region, service, operation and outcome |
| Cost (with `--cur-dir`) | `client_report.cost`: exactly the cost command's JSON object (`report_value`), with `candidate_match` from the source join; `null` without `--cur-dir` | `cost.csv`: exactly `cost_command::report::render_csv`; absent without `--cur-dir` | Appendix "Cost": per currency the total, rounded lines, account, region and category buckets, and the candidate counts, with the cost command's basis sentence |
| Queries (with `--query`) | `client_report.queries`: per query in argument order: `id`, `name`, `status` (`answered` or `withheld`), then `reason` or `scopes` and `rows` | `queries.csv` (new, pure): `query_id,name,status,reason,account,region,resource_id,state,count,detail`, one row per answer row, one row with `detail` `no_rows` for a query answered with no rows, or one row per withheld query | Appendix "Queries": per query its answer rows or "withheld: reason" |
| Caps (refusal `output_too_large`) | 16 MiB (`MAX_ASSESSMENT_JSON_BYTES`); `JsonError::InvalidField("json_bytes")` is `output_too_large`, any other `JsonError` is a bug | `inventory.csv` 64 MiB (`MAX_INVENTORY_CSV_OUTPUT_BYTES`), but `share_view` first encodes the view as JSON (`redaction.rs:641`, `:656`), so the view's JSON is also held to 16 MiB; each file and the bundle at most 64 MiB, at most 7 files (`report`, `inventory`, `estate`, `scopes`, `cost`, `queries`) | 64 pages of 48 lines, 2 MiB (`PdfLimits::new(MAX_PDF_BYTES, MAX_PDF_PAGES, MAX_PDF_KEY_FINDINGS)`); `TooManyPages`, `TooManyBytes` and `FieldTooLong` are `output_too_large`, other `PdfError`s are bugs. How many resources fit depends on wrapping and on the per-resource and per-scope rows; the Rust tests find the boundary, and larger selections need `--account` or JSON/CSV |

Every resource needs a source link in the view (`resource_coverage_has_source_link`).
Each one is `(key, evidence_source)`, where `evidence_source` is
`snap:<sha256 hex>` (69 bytes) or `db:<database_oid>` (at most 13 bytes).
`db:<database name>` would not fit: a name may have 128 bytes
(`projection.rs:728`) and the link limit is 128 (`MAX_EVIDENCE_SOURCE_BYTES`),
so the name goes only into `client_report.source`. With at most 4,096
resources, the links stay within `MAX_SOURCE_LINKS`. Root scopes need no
link. Every bundle file except `cost.csv` uses `csv::field::append_field`, so a
stored value a spreadsheet would run as a formula (`=`, `+`, `-`, `@`) gets a
leading `'`; `cost.csv` keeps the cost command's exact bytes. The PDF writes a
space its line wrapping would drop as `\u{0020}` in the appendix. `estate.csv`, `scopes.csv` and the JSON extension carry the
classifier's reason and the explanations in full.
`observed_at_ms` is the `.snap` `finished_at_ms` or the database snapshot
time.

## States

`phase`: `start` → `cost` → `open` → `read` → `select` → `query` → `join`
→ `render` → `stage` → `sync` → `rename` → `syncdir` → `done`.
`refused` (with `reason`) can follow any step before `syncdir`.
`indeterminate` means the parent fsync failed after the rename, so the
output exists but success is not reported. `crashed` means a kill or a
power loss.

The environment has the live database version `db`, the history directory
`dir` (the snapshot writer appends strictly newer files), and another
process that may create `--output`. The output entry `target` is `absent`,
`other` (not ours), `torn` or a complete `report`. `dtarget` is what
survives power loss, and `pending` is what a rename that is not yet
durable would leave.

Refusal reasons: `invalid_query`, `too_many_queries`,
`query_needs_database`, `output_exists`,
`cost_refused` (stands for every cost command refusal, whose own reason is
passed through), `db_unavailable`, `history_invalid`, `no_snapshot`,
`catalog`, `snapshot_expired`, `source_too_large`, `too_many_scopes`,
`empty_selection`, `section_too_large`, `query_timeout`,
`output_too_large`, `io_failed`.

## Transitions and source map

| Action | Meaning | Source |
|---|---|---|
| `Start` | Pure argument checks: query ids resolve to library questions (no fallback; bundled samples and `missing_details` refused), at most 16; `--query` with `--history-dir` is `query_needs_database`; `--output` is a single new name in an existing directory, and its extension matches the format (`.json`, `.pdf`; CSV names a new directory, no extension). An existing `--output` is refused here, before any read. | `src/report_command/args.rs:129` (`check_request`), `:102` (`query_target`, via `query_command::select::library_target`); `src/report_command.rs:64` (`report`: the existing-output check, then `queries::check_subjects`) |
| `ReadCost` | With `--cur-dir`: `cost_command::read_export`, `validate_counts`, `reconcile`. Any cost refusal refuses the report with the cost command's reason. | `src/cost_command.rs:115`, `src/cost_command/report.rs:27`, `:52` |
| `OpenSource` | Database: `NativeReader::open(url)` and `.snapshot()` (`inventory-read/src/native.rs:61`, `:81`), failure `db_unavailable`. Snapshot: `selected_snapshot_paths` + `build_history` (`src/asof_sql_command.rs:61`, `:77`) under `SnapshotIdentity::for_catalog(Aws, catalog)`; an index error is `history_invalid`; `with_as_of_bytes(MS)` (`history/h05.rs:336`) reads the chosen file once and verifies its digest (`:356`); no file at or before `MS` is `no_snapshot`; a file of another catalog is `history_invalid`. The database contract's `catalog_digest` (`native/types.rs:153`) must match `--catalog` (`catalog`). | `src/report_command/source.rs:72` (`read_database`), `:235` (`read_history`) |
| `ReadSource` | Every record of the one source and every root-scope outcome of the `--account` selection, never stopping early. Database, all through the one `NativeSnapshot`: `page` and `details` (`native.rs:182`, `:228`; the record bytes are `StoredResource::record`, tags are not read and not needed) and every page of `latest_scope_outcomes(roots_only, account)`; `SnapshotExpired` is `snapshot_expired`. Snapshot: `q01::query` pages over the selected `Snapshot` (`query/q01.rs:175`) and the sweep section's coverage entries whose (service, operation) is a root enumeration operation. More than 16,384 records (`q01::MAX_RESOURCES`) or 64 MiB of record bytes is `source_too_large`; more than 4,096 root-scope rows in the selection is `too_many_scopes`. | `src/report_command/source.rs:159` (`read_records`), `:202` (`read_rows`), `read_snap`; bounds `decision.rs:94` (`read_step`) |
| `Select` | Pure: `classify_estate_report(all records, catalog)` (`evidence/estate.rs:566`; `EstateError::{TooManyRows, InputBytesExceeded, RecordTooLarge}` is `source_too_large`, `Catalog` is `catalog`), then the `--account` selection and its section scopes (decision 2: observed, gaps, orphans). No resources and no scopes is `empty_selection`; more than 4,096 resources or more than 4,096 section scopes (`MAX_SCOPE_OUTCOMES`; gaps and orphans can push the section over although the read was within bound) is `section_too_large`, and the message names `--account`. | `src/report_command/estate.rs:66` (`classify`, which also selects), `:106` (`counts`); `src/report_command/scopes.rs:59` (`plans`), `:123` (`section_scopes`); `decision.rs:112` (`selection_refusal`) |
| `RunQueries` | Pure capture from the records and scopes read (`CapturedInventory::new`, `CapturedProjection::project`, `projection.rs:336`, `:465`), then `InventoryLibrary::run` (`library.rs:397`) with the `--account` filter (`None` when absent) and `QueryBudget::default()`. Database source only. Withheld entries, in order: `not_swept`, `coverage_incomplete`, `too_large`, `result_too_large` (decision 5). Elapsed time or cancellation refuses `query_timeout`. | `src/report_command/queries.rs:81` (`entry`), `:155` (`answer_all`), reusing `query_command::capture::{planned_roots, root_operations, captured_coverage, early_gate, build_capture}` and `library_run::run_library`; `decision.rs:265` (`query_entry`) |
| `Join` | `candidate_keys` and `verdicts` against the keys of every record read, then `build_report`. | `src/cost_command.rs:124` (`cost_report`), `:111` (`lookup_keys`); `src/report_command/estate.rs:113` (`stored_keys`) |
| `Render` | Pure: `ViewBuilder` with one `inventory` `SectionInput`, then the format's encoder into a buffer (table above). A cap is `output_too_large`. | `src/report_command/render.rs:165` (`build_view`), `:322` (`render_json`), `:520` (`render_csv`), `:745` (`render_pdf`), `:714` (`appendix`), `:587` (`prepare`); `json::encode_with_extension`, `pdf::render_pdf_with_appendix`, `csv::inventory::encode_inventory_csv`; the PDF's presentation and action plan must come from the same `AssessmentView` value (`ViewPresentationMismatch`, `ActionPlanViewMismatch`, `pdf.rs:167`) |
| `Stage`, `SyncFile` | Write the buffer to a private `O_EXCL` entry in the `--output` parent (a staging directory for CSV) and fsync it. An I/O error is `io_failed`, and the staging entry is unlinked. | `delivery/path.rs` (`create_staged_file`, `stage_and_rename_bundle`); `src/report_command.rs:240` (`publication_refusal`) |
| `Rename` | `renameat2(RENAME_NOREPLACE)`. `EEXIST` is `output_exists`, and the staging entry is unlinked. | `Clobber::Never` in `publish_staged_file`, `rename_entry` (`delivery/path.rs:571`) |
| `SyncDir` | `fsync(parent)` and an identity check. Failure is `PublicationIndeterminate`: the output exists and the run exits non-zero without reporting success. | `delivery/path.rs:536` (`finish_publication`, shared by files and bundles) |
| `DbChanges`, `DirPublish`, `Squat`, `Kill`, `PowerLoss` | Concurrent inventory writers; the snapshot writer appending a newer file; another process creating `--output`; process death; power loss. | environment |

## Pure obligations (unit tests, proptest, Kani)

- `select(records, account)`: every record whose account matches, in
  `ResourceKey` order. No record is dropped or invented.
- `estate_counts`: deployed + excluded + unknown + unreadable = selected.
- `coverage_rows(records)`: the disposition-to-eligibility mapping and the
  denominators above. The library must accept the `SectionInput`
  (`ViewError` is a bug, not a refusal).
- `section_scopes(rows, records, root_operations, account)`: decision 2.
  Both sources feed it the same rows, so the same data gives the same
  scopes. Never `Complete` for a gap or an orphan, never `Complete` when a
  stored key of the operation is not complete.
- `section_status`: `Complete` iff no unknown resource, at least one scope,
  and every scope complete.
- `entry(outcome)`: `Complete` answers. `not_swept`,
  `coverage_incomplete`, the capture `Limit` and q03 row/byte truncation
  are withheld. Elapsed time and cancellation refuse.
- `stored_keys(records)`: the keys of all records, before the selection.
- Rendering is deterministic: the same inputs and source give the same
  bytes (sorted keys, ordered rows, no clock).

## Invariants

| Invariant | Meaning |
|---|---|
| `TypeOK` | Variable domains. |
| `OneSource` | The records, the scopes and the query capture all come from the one store opened, while the database changes and newer `.snap` files appear. |
| `NoTruncation` | The section holds exactly the `--account` selection of the source, within 4,096 resources. |
| `EstateConservation` | deployed + excluded + unclassified = resources in the report, and each count equals its disposition's resources. |
| `CoverageHonest` | The section's scopes are the honest scopes of the source (gaps and orphans included, `SpecSecScopes`), and the status is `complete` iff every resource is classified and every scope is complete. The run computes its scopes with `SecScopes`, which differs only under the `observed_only` mutation, so the invariant is not checked against the run's own fold. |
| `CostMatchesPipeline` | The cost section equals the pipeline's output with the candidate join against every resource of the one source. |
| `QueryHonest` | There is one entry per requested query. An answer has complete coverage, equals the full evaluation over the source and is within 10,000 rows. A withheld entry carries the deterministic reason (`not_swept`, `coverage_incomplete`, `result_too_large`). |
| `NoTruncatedOutput` | A report we wrote holds the whole selection and is within the format's cap. |
| `AtomicOutput` | `--output` is never torn: it is absent, not ours, or a complete report, including after a kill or power loss. |
| `NoOverwrite` | An entry we did not create is never replaced. |
| `RefusalNoOutput`, `StagingCleaned` | A refusal leaves no output and no staging entry. |
| `PublishedDurable` | `done` only for a complete output whose name and bytes are durable. |
| `AcceptanceExact` | A refusal carries exactly the reason an ordered scan of the inputs and the source gives (`ExpectedReason`). A report equals `ExpectedContent`, a function of the inputs and the one source only. |

### Where the Rust must check each invariant (phase 2)

| Invariant | Planned checks |
|---|---|
| `OneSource` | one `NativeSnapshot` for every database read; one `with_as_of_bytes` buffer for every `.snap` read; a Postgres integration test that commits between pages and between the read and the queries; a history test that publishes a newer file during the run |
| `NoTruncation`, `EstateConservation` | proptest of `select`/`estate_counts` against a reference filter; Kani harness for the count partition; tests at 4,096 and 4,097 selected resources |
| `CoverageHonest` | unit tests and Kani for `section_scopes`/`section_status` (no input yields `Complete` with a gap, an orphan, a non-complete stored key or an unknown resource); every `SectionInput` the report builds is accepted by `ViewBuilder` (proptest); the same data through PostgreSQL and through a `.snap` gives the same section scopes and estate counts (integration) |
| `CostMatchesPipeline` | the cost section is byte-identical to `aws-inventory cost --format json` on the same export when that command's stored keys equal the source's; an `--account` test with a line of another account matched |
| `QueryHonest` | per-outcome tests of `entry`; a withheld entry for a partial scope; an answer equal to `query execute` on the same data |
| `NoTruncatedOutput` | a refusal test per format at its cap (JSON 16 MiB, PDF `TooManyPages` and `TooManyBytes`, CSV 64 MiB); a PDF refusal where the JSON of the same input succeeds |
| `AtomicOutput`, `NoOverwrite`, `RefusalNoOutput`, `StagingCleaned`, `PublishedDurable` | `delivery/path` tests for `Clobber::Never` (existing file and a race), the bundle staging cleanup, an e2e refusal leaving no entry; the existing replace tests unchanged |
| `AcceptanceExact` | one e2e test per refusal reason (exit code, empty output path); byte-for-byte deterministic output across two runs |

## Configurations and TLC result

TLC 2026.12.16, 2 workers, exhaustive.
`TLA2TOOLS_JAR=/home/claude/tools/tla2tools.jar TLC_WORKERS=2 scripts/verify-tla.sh specs/tla/client_report`
runs all 47 configurations in about 75 seconds.

| Config | Bounds | Result |
|---|---|---|
| `ClientReport.cfg` | all three formats; both sources; `--account` none/`a1`/`a2`; no queries or two; no cost, a valid export or a refused one; output absent or existing; a squatter; 10 database versions (including a gap and an orphan that push the section over its scope bound) with concurrent writers; 3 history directories with an appending writer; caps: 4 source records, 3 scopes (read and section), 3 section resources, 1 query row, PDF size 4, JSON/CSV size 9 | pass, 59,855 distinct states, depth 16 |
| `ClientReport.faults.cfg` | every environment fault (`db_unavailable`, `history_invalid`, `catalog`, `snapshot_expired`, `query_timeout`, `io_failed`, `dir_sync`); invalid query, too many queries, and queries with a `.snap` source; 2 database versions; empty or one-file directory | pass, 6,476 distinct states, depth 15 |
| `ClientReport.crash.cfg` | one kill or power loss at any step; `io_failed` and `dir_sync`; squatter; JSON and PDF | pass, 1,564 distinct states, depth 15 |

Negative controls each set `Variant` to one mutation and must violate one
invariant:

| Config | Mutation | Violated invariant |
|---|---|---|
| `live-reads` | records and query capture read from the live database | `OneSource` |
| `reselect-snapshot` | the `live_reads` mutation with a `.snap` source: each read re-selects the as-of file | `OneSource` |
| `truncate-section` | a selection over 4,096 is cut to the bound | `NoTruncation` |
| `unknown-as-excluded` | unknown counted as excluded | `EstateConservation` |
| `ignore-scopes` | status ignores scope coverage | `CoverageHonest` |
| `observed-only` | the section fold reads only stored outcomes, so a planned root operation with none counts as complete | `CoverageHonest` |
| `filtered-join` | candidate join sees only the `--account` selection | `CostMatchesPipeline` |
| `separate-cost-snapshot` | candidate join reads the live database | `CostMatchesPipeline` |
| `answer-incomplete` | query coverage gate skipped | `QueryHonest` |
| `truncate-query` | a query result over its bound answered with a prefix | `QueryHonest` |
| `truncate-output` | content over the cap written without its resources | `NoTruncatedOutput` |
| `direct-write` | write into `--output` itself | `AtomicOutput` |
| `skip-file-sync` | rename before fsync of the bytes (power loss) | `AtomicOutput` |
| `early-create` | create `--output` at start to reserve the name | `RefusalNoOutput` |
| `replace` | rename without `RENAME_NOREPLACE` | `NoOverwrite` |
| `skip-dir-sync` | report success before `fsync(parent)` | `PublishedDurable` |
| `no-cleanup` | staging entry left after a refusal | `StagingCleaned` |

Each mutating configuration was also run with `Variant = "spec"` and the
same constants: none of its target invariants is violated, so every
negative control fails because of its mutation alone.

The reachability witnesses show the following:

- Every refusal reason is reachable (`refused-*`).
- `rich-db`: a partial database report kept on its snapshot while the
  database changed, with matched and unmatched candidates and an answered
  and a withheld query.
- `snap-isolated`: a `.snap` report kept on its file after a newer file
  became the as-of choice.
- `filtered-match`: an `--account` report whose cost join matched another
  account's resource.
- `pdf-too-large`: a PDF refused where the JSON fits.
- `honest-zero`: a complete report with zero resources.
- `gap-partial`: a partial report whose only incomplete scope is a planned
  root operation with no stored outcome.
- `scope-section`: `section_too_large` from the section's scopes alone
  (an orphan), with the resources within bound.
- `not-swept`: a query withheld as `not_swept`.
- `squat-refusal`: `--output` created by another process during the run.
- `crash-survives`: a complete report that survived power loss after the
  rename.

`witnesses.tsv` lists each expected diagnostic.

## Not modelled

- Byte encodings, ordering and the library's own encoder checks. The three
  formats share one abstract content and differ only in their caps.
  Deterministic rendering is a Rust test.
- Estate classification rules. A resource's disposition is a store
  attribute, so the model cannot tell classifying the selection from
  classifying everything. The Rust must classify every record read, because
  default VPC, security group, role and alias evidence is gathered across
  records, and then select.
- The cost pipeline internals, which are covered by
  `specs/tla/cost_command`. The model has one abstract `cost_refused`.
- Query questions other than `by_account` and `by_region`, and per-subject
  state extractors (covered by `specs/tla/query_library`).
- Argument syntax (format and extension mismatch, `--period` format), and
  more than one environment fault per run.
- Other processes deleting or renaming the parent directory. The delivery
  path's parent identity checks cover this (`delivery/path.rs:567`).
- The query capture `Limit` (`too_large`): a size measure of the capture,
  withheld like `result_too_large`. Branch keys: the model's subject has one
  planned root operation, so a gap stands for both a missing operation and,
  for queries, a missing branch key.
- Leftovers of a killed run. A kill or power loss before the rename leaves
  the private staging file or directory (`.inventory-report-*`) in the
  `--output` parent. It is never visible as `--output`, and nothing removes
  it later, as with the existing `publish_report`.

## Decisions applied after review (Dec 22)

- Scopes come from the shared `latest_scope_outcomes` read (decision 2),
  never `scope_freshness`.
- `missing_details` questions are refused (decision 5), `--query` needs
  `--database-env` (decision 7), and queries come only from explicit
  `--query` ids.
- The cost section is the whole export, labelled "all accounts"
  (decision 9).
- CSV is the atomically published bundle directory (`publish_bundle_new`).
- No `--redact` (decision 10).
- The library's 4,096-resource section cap stays; above it, and above 4,096
  section scopes, the report refuses `section_too_large` and names
  `--account`.

## Open questions for the coordinator

1. **Branch-level section coverage.** The section folds per (account,
   region, service, operation), because the `.snap` sweep section keeps only
   that fold (`freshness.rs:324`), so a planned branch key with no row
   cannot be seen there. The database source could detect it, but then the
   two sources would disagree on the same data. Queries (database only) do
   detect it, so a query can be withheld while the section is complete.
   Either accept this, or add branch keys to the `.snap` coverage.
2. **Same scopes from both sources** holds only once the snapshot writer
   folds `latest_scope_outcomes` too (the query spec says it will); on this
   branch it still folds `scope_freshness`. The `.snap` coverage also keeps
   no parent flag, so a (service, operation) used both by a root plan and
   by a parent-bound plan would mix root and child keys there. A pure
   catalog check (root and child operations disjoint, else `catalog` for a
   `.snap` source) would close this.
3. **Library cap.** Raising `MAX_RESOURCE_COVERAGE` above 4,096, or letting
   the PDF and CSV paths take several inventory sections, would remove the
   need for `--account` on larger estates.

## Phase 2: the Rust (Dec 22)

### Invariant, code, tests

| Invariant | Code | Tests |
|---|---|---|
| `OneSource` | `source.rs`: one `NativeSnapshot` for records, scope rows and the contract; one `with_as_of_bytes` buffer for a `.snap` | `tests/integration/report_cli.rs`: a `.snap` report equals the database report on the same data (estate, resources, scopes, cost). `a_commit_during_the_read_is_not_seen_and_an_honest_zero_is_reported`: a resource and a partial scope committed while the report waits between its key page and its record page are absent from it, and in the next one |
| `NoTruncation` | `decision::read_step`, `selection_refusal`; `source::read_rows` (`too_many_scopes`) | `decision/tests.rs` (bounds at 16,384/16,385 records, 64 MiB, 4,096/4,097); Kani `caps_refuse_never_truncate`; integration `bounds_refuse_whole_and_account_splits_the_section` (4,097 refused naming `--account`, 4,096 written, `source_too_large` at 16,385) and `the_byte_bound_counts_record_bytes_only_and_refuses_by_name` (60 MiB of records with 6 MiB of tags written, 72 MiB refused) |
| `EstateConservation` | `decision::{Counts, count, coverage}`, `estate::{classify, counts}` | proptest `estate_counts_conserve_every_resource`; Kani `estate_counts_conserve_the_selection`; proptest `every_built_section_is_admitted_and_honest`; fuzz `report_assembly`; integration (sum = resources) |
| `CoverageHonest` | `scopes::section_scopes`, `decision::{scope_state, section_complete}`, `render::status` | `scopes/tests.rs` (gap, fold, orphan, ignored operations, proptest `section_scopes_are_honest_and_order_free`); Kani `section_status_follows_the_rule`; every built `SectionInput` admitted (proptest, fuzz); integration (partial scope: not green, query withheld) |
| `CostMatchesPipeline` | `cost_command::cost_report` with `estate::stored_keys` of every record | integration: `client_report.cost` equals `aws-inventory cost --format json`, `cost.csv` equals `--format csv`, also with `--account` |
| `QueryHonest` | `queries::entry`, `decision::query_entry` | `decision/tests.rs`; Kani `query_withholding_follows_the_commands_order`; integration (answers equal `query execute`, `not_swept`, `coverage_incomplete`) |
| `NoTruncatedOutput` | `render::{render_json, render_csv, render_pdf, prepare}` | `render/tests.rs` (JSON over 16 MiB, decoder budget, PDF refused where JSON and CSV fit, bundle caps); integration (PDF of 4,096 resources refused) |
| `AtomicOutput`, `NoOverwrite`, `RefusalNoOutput`, `StagingCleaned`, `PublishedDurable` | `delivery::path::{publish_report_new, publish_bundle_new, rename_entry, finish_publication}`, `pdf::publish_pdf_new` | `delivery/path/tests.rs` (existing file and directory kept, `EEXIST` after the check, bundle whole, bad names, staging removed); `air21`, `air24` unchanged; integration (no overwrite for file and bundle; every refusal leaves the output directory unchanged) |
| `AcceptanceExact` | `report_command.rs::report` (checks in `ExpectedReason` order) | `args/tests.rs` (order of the argument refusals); integration (each reachable reason by exit code 3 and stderr); deterministic bytes in `render/tests.rs` |

### Where the code differs from this design

1. **Source link and view explanations.** The library encodes a link's and an
   explanation's bytes as JSON numbers, and `json::decode` admits 262,144
   number-path segments. A 69-byte `snap:<sha256>` link made a section of
   more than about 300 resources undecodable. View links are therefore one
   byte (`d` or `s`); `client_report.source` names the source. A view
   explanation is the outcome name; the sentence is in `client_report.scopes`,
   `scopes.csv` and the PDF's Scopes page. The JSON is written only if
   `json::decode` reads it back: a section of 4,096 resources and more than
   about 2,500 incomplete scopes is `output_too_large` as JSON (CSV fits).
2. **Child-only kinds.** A stored kind with no root enumeration plan is an
   orphan scope under its smallest enumeration operation, always
   `unobserved`; a stored kind with no enumeration plan at all is `catalog`.
3. **Repeated `--query` ids count once**, in first position (the model's
   query set).
4. **Argument syntax** (output extension, an output name that cannot be
   published, `--account`, a missing source) is a usage error (exit 1), not a
   modelled refusal, and comes first.
5. **Query failures** other than the modelled outcomes (undecodable stored
   data, a library bug) exit 1 with the query's reason, never a report.
6. `queries.csv` and `cost.csv` are absent without `--query` and
   `--cur-dir`; JSON `queries` and `cost` are `null`.
7. The database snapshot time is the clock when the snapshot opened.
