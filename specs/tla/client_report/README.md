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

The report is checked against every bound before anything is written. A
bound is a refusal, never a truncation. The output is staged under a
private name, fsynced, published with one `RENAME_NOREPLACE` rename, and the
parent directory is fsynced before success is reported. A refusal leaves no
output. No Rust exists yet: locations marked *planned* are where the code
is meant to live.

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
   Unreadable to `Eligibility::Unknown`. With no unknowns, both
   denominators are `Known` and equal the counts. With any unknown, both
   are `Unknown`, as `build_section` requires (`view.rs:773`). The scope
   outcomes of the selection go in as `ScopeOutcomeEvidence`, with one
   `ScopeExplanation` per incomplete scope. Resources in an
   (account, region, subject) with no observation get an `Unobserved`
   scope. The status is `Complete` only when every resource is classified
   and every scope is complete. Otherwise it is `Partial`.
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
   - Outcomes that are a function of the source give a *withheld* entry:
     `coverage_incomplete`, and `result_too_large` above q03's 10,000 rows.
   - Outcomes that depend on the environment refuse the whole report:
     `query_timeout` (q03 elapsed-time `Truncated`, or `Cancelled`).
   - Argument errors refuse before any read: an unknown, non-canonical or
     bundled (`Q1`, `Q2`) id, more than 16 queries, or a subject without a
     field registry (`unsupported_schema`, modelled with `invalid_query`).
6. **Never overwrite.** `delivery::path::publish_report` uses plain
   `renameat` and replaces an existing file. Tests depend on that
   (`tests/air21.rs:113`, `tests/air24.rs:517`), so the report uses a new
   opt-in no-replace mode. An existing `--output` is refused early
   (`output_exists`, before any read). The rename is still authoritative if
   another process creates the name meanwhile.

## Library additions (all small, existing behaviour unchanged)

| Addition | Why | Planned location |
|---|---|---|
| `pub fn encode_with_extensions(view, &[(&str, Value)])`: the private `encode_with_extension` generalised to several root extension keys; a key equal to a known root field (`is_known_root_field`) is an error | JSON carries cost, queries, estate counts and source identity as one root extension `client_report`. `decode` already keeps unknown root keys as extensions (`json.rs:952`) and the 16 MiB cap covers them (`preflight_json_size`) | `crates/assessment/src/report/json.rs` |
| `pub struct ReportAppendix` (headed plain-text lines) and `render_pdf_with_appendix(view, presentation, actions, branding, limits, &appendix)`; `render_pdf` passes an empty appendix | PDF pages for estate counts, cost totals and query entries. The lines are appended before `paginate`, so the 64-page and byte caps cover them; `push_wrapped` sanitises them | `crates/assessment/src/report/pdf.rs` |
| `Clobber::{Replace, Never}` inside `publish_staged_file` (`renameat2(RENAME_NOREPLACE)`, `EEXIST` = refused, staged entry unlinked); new `publish_report_new` and `publish_pdf_new` | Never replace an existing file. Existing `publish_report`/`publish_pdf` keep `Replace` | `crates/assessment/src/report/delivery/path.rs`, `pdf.rs` |
| `publish_bundle_new(destination, dir_name, &[(file_name, bytes)])`: private staging directory (`mkdirat` 0700), each file `O_EXCL` + write + `fsync`, `fsync` of the staging directory, one `renameat2(RENAME_NOREPLACE)`, `fsync(parent)`; a failure before the rename removes the staging directory | One atomic publication for the CSV bundle, whose files appear all at once or not at all | `crates/assessment/src/report/delivery/path.rs` |

Two refactors outside the library:

- Cost: `cost_command::run` is split into
  `cost_report(cur_dir, period, stored: Option<&BTreeSet<CandidateKey>>) -> Result<Report, Refusal>`
  and rendering. `render_json` is split into `report_value(&Report) -> Value`
  plus serialisation. `cost` keeps its behaviour by reading the stored keys
  itself and passing them in.
- Queries: the query branch's planned `run_library` must take a
  `CapturedInventory` built by the caller.

## What each format contains, per feature

| Feature | JSON (one `.json` file) | CSV (a new directory: the bundle) | PDF (one `.pdf` file) |
|---|---|---|---|
| Source | `client_report.source`: `kind` (`database` or `snapshot`), the snapshot file's SHA-256 and `finished_at_ms`, or the database name and snapshot time; `catalog_digest` | `report.csv`: one `key,value` row each for the same fields | Appendix "Source" lines |
| Inventory and estate | `sections[inventory]` (`report::json::encode` via `encode_with_extensions`): one coverage row per resource (eligibility from the disposition), scope outcomes and explanations, denominators, status; `client_report.estate`: `deployed`, `excluded`, `unknown`, `unreadable`, `resources` | `inventory.csv`: `csv::inventory::encode_inventory_csv(share_view(view, &RedactionPolicy::new(&[], &[], &[])))`, with coverage `complete`/`unknown` per resource and a status row when not complete; `estate.csv` (new, pure): `account,region,resource_type,resource_id,disposition,reason`, one row per resource, so deployed and excluded stay distinct | `render_pdf` over `compose_report(view, Template::parse(&["inventory"]), ReportFilter::new(None, None, None, None), &[], &policy)`, `ActionPlanReport::from_view(&view, &[])`, `Branding::new(false, None, None, None)`: executive summary, coverage, resources; appendix "Estate" with the four counts |
| Cost (with `--cur-dir`) | `client_report.cost`: exactly the cost command's JSON object (`report_value`), with `candidate_match` from the source join; `null` without `--cur-dir` | `cost.csv`: exactly `cost_command::report::render_csv`; absent without `--cur-dir` | Appendix "Cost": per currency the total, rounded lines, account, region and category buckets, and the candidate counts, with the cost command's basis sentence |
| Queries (with `--query`) | `client_report.queries`: per query in argument order: `id`, `name`, `status` (`answered` or `withheld`), then `reason` or `scopes` and `rows` | `queries.csv` (new, pure): `query_id,name,status,reason,account,region,resource_id,state,count,detail`, one row per answer row, or one row per withheld query | Appendix "Queries": per query its answer rows or "withheld: reason" |
| Caps (refusal `output_too_large`) | 16 MiB (`MAX_ASSESSMENT_JSON_BYTES`) | `inventory.csv` 64 MiB (`MAX_INVENTORY_CSV_OUTPUT_BYTES`), each file and the bundle at most 64 MiB, at most 6 files | 64 pages, 2 MiB (`PdfLimits::new(MAX_PDF_BYTES, MAX_PDF_PAGES, MAX_PDF_KEY_FINDINGS)`); at 48 lines a page this is roughly 2,500 resources, so larger selections need `--account` or JSON/CSV |

Every resource needs a source link in the view (`resource_coverage_has_source_link`).
Each one is `(key, evidence_source)`, where `evidence_source` is
`snap:<sha256 hex>` or `db:<database>` (at most 128 bytes). With at most
4,096 resources, this stays within `MAX_SOURCE_LINKS`.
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

Refusal reasons: `invalid_query`, `too_many_queries`, `output_exists`,
`cost_refused` (stands for every cost command refusal, whose own reason is
passed through), `db_unavailable`, `history_invalid`, `no_snapshot`,
`catalog`, `snapshot_expired`, `source_too_large`, `too_many_scopes`,
`empty_selection`, `section_too_large`, `query_timeout`,
`output_too_large`, `io_failed`.

## Transitions and source map

| Action | Meaning | Source (existing / *planned*) |
|---|---|---|
| `Start` | Pure argument checks: query ids resolve to library questions (no fallback; bundled samples refused), at most 16; `--output` is a single new name in an existing directory, and its extension matches the format (`.json`, `.pdf`; CSV names a directory). An existing `--output` is refused here, before any read. | *planned* `src/report_command/args.rs::check_request`; the query branch's `src/query_command/select.rs::resolve`; `delivery::path::resolve_output_path` |
| `ReadCost` | With `--cur-dir`: `cost_command::read_export`, `validate_counts`, `reconcile`. Any cost refusal refuses the report with the cost command's reason. | `src/cost_command.rs:115`, `src/cost_command/report.rs:27`, `:52` |
| `OpenSource` | Database: `NativeReader::open(url)` and `.snapshot()` (`inventory-read/src/native.rs:61`, `:81`), failure `db_unavailable`. Snapshot: `selected_snapshot_paths` + `build_history` (`src/asof_sql_command.rs:61`, `:77`) under `SnapshotIdentity::for_catalog(Aws, catalog)`; an index error is `history_invalid`; `with_as_of_bytes(MS)` (`history/h05.rs:336`) reads the chosen file once and verifies its digest (`:356`); no file at or before `MS` is `no_snapshot`. The database contract's `catalog_digest` (`native/types.rs:153`) or the file identity must match `--catalog` (`catalog`). | *planned* `src/report_command/source.rs::{open_database, open_history}` |
| `ReadSource` | Every record and every scope outcome of the one source, never stopping early. Database: `NativeSnapshot::page` and `details` (`native.rs:182`, `:228`) and the root-scope read the query spec plans (its open question 1); `SnapshotExpired` is `snapshot_expired`. Snapshot: `q01::query` pages over the selected `Snapshot` (`query/q01.rs:175`) and the sweep section's coverage. More than 16,384 records (`q01::MAX_RESOURCES`) or 64 MiB of record bytes is `source_too_large`; more than 4,096 scope outcomes is `too_many_scopes`. | *planned* `src/report_command/source.rs::read_all` |
| `Select` | Pure: `classify_estate_report(all records, catalog)` (`evidence/estate.rs:566`; `EstateError::{TooManyRows, InputBytesExceeded, RecordTooLarge}` is `source_too_large`, `Catalog` is `catalog`), then the `--account` selection and its scopes (observed plus orphans). No resources and no scopes is `empty_selection`; more than 4,096 resources is `section_too_large`. | *planned* `src/report_command/estate.rs::{classify, select}`, `src/report_command/scopes.rs::section_scopes` |
| `RunQueries` | Pure capture from the records and scopes read (`CapturedInventory::new`, `CapturedProjection::project`, `projection.rs:336`, `:465`), then `InventoryLibrary::run` (`library.rs:397`) with the `--account` filter (`None` when absent) and `QueryBudget::default()`. `CoverageIncomplete` becomes a withheld entry, `coverage_incomplete`. A `Truncated` outcome by rows or bytes becomes a withheld entry, `result_too_large`. Elapsed time or cancellation refuses `query_timeout`. | *planned* `src/report_command/queries.rs::{capture, entry}`; the query branch's `captured_scopes`, `captured_coverage`, `outcome_disposition` |
| `Join` | `candidate_keys` and `verdicts` against the keys of every record read, then `build_report`. | `src/cost_command/report.rs:74`, `:102`, `:200`; *planned* `cost_command::cost_report` |
| `Render` | Pure: `ViewBuilder` with one `inventory` `SectionInput`, then the format's encoder into a buffer (table above). A cap is `output_too_large`. | *planned* `src/report_command/render.rs::{build_view, render_json, render_csv_bundle, render_pdf}`; `json::encode_with_extensions`, `pdf::render_pdf_with_appendix`, `csv::inventory::encode_inventory_csv` |
| `Stage`, `SyncFile` | Write the buffer to a private `O_EXCL` entry in the `--output` parent (a staging directory for CSV) and fsync it. An I/O error is `io_failed`, and the staging entry is unlinked. | `delivery/path.rs:414` (`create_staged_file`); *planned* `publish_bundle_new` |
| `Rename` | `renameat2(RENAME_NOREPLACE)`. `EEXIST` is `output_exists`, and the staging entry is unlinked. | *planned* `Clobber::Never` in `publish_staged_file` (`delivery/path.rs:459`) |
| `SyncDir` | `fsync(parent)` and an identity check (`delivery/path.rs:487`). Failure is `PublicationIndeterminate`: the output exists and the run exits non-zero without reporting success. | existing |
| `DbChanges`, `DirPublish`, `Squat`, `Kill`, `PowerLoss` | Concurrent inventory writers; the snapshot writer appending a newer file; another process creating `--output`; process death; power loss. | environment |

## Pure obligations (unit tests, proptest, Kani)

- `select(records, account)`: every record whose account matches, in
  `ResourceKey` order. No record is dropped or invented.
- `estate_counts`: deployed + excluded + unknown + unreadable = selected.
- `coverage_rows(records)`: the disposition-to-eligibility mapping and the
  denominators above. The library must accept the `SectionInput`
  (`ViewError` is a bug, not a refusal).
- `section_scopes(scopes, records, account)`: the observed scopes folded
  per (account, region, service, operation), reusing the snapshot writer's
  fold so that both sources give the same scopes for the same data. Add an
  `Unobserved` scope for each orphan. Never `Complete` for an unobserved
  pair.
- `section_status`: `Complete` iff no unknown resource, at least one scope,
  and every scope complete.
- `entry(outcome)`: `Complete` answers. `CoverageIncomplete` and q03
  row/byte truncation are withheld. Elapsed time and cancellation refuse.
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
| `CoverageHonest` | The section's scopes are the honest scopes of the source (orphans included), and the status is `complete` iff every resource is classified and every scope is complete. |
| `CostMatchesPipeline` | The cost section equals the pipeline's output with the candidate join against every resource of the one source. |
| `QueryHonest` | There is one entry per requested query. An answer has complete coverage, equals the full evaluation over the source and is within 10,000 rows. A withheld entry carries the deterministic reason. |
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
| `CoverageHonest` | unit tests and Kani for `section_scopes`/`section_status` (no input yields `Complete` with an orphan, partial scope or unknown resource); every `SectionInput` the report builds is accepted by `ViewBuilder` (proptest) |
| `CostMatchesPipeline` | the cost section is byte-identical to `aws-inventory cost --format json` on the same export when that command's stored keys equal the source's; an `--account` test with a line of another account matched |
| `QueryHonest` | per-outcome tests of `entry`; a withheld entry for a partial scope; an answer equal to `query execute` on the same data |
| `NoTruncatedOutput` | a refusal test per format at its cap (JSON 16 MiB, PDF `TooManyPages` and `TooManyBytes`, CSV 64 MiB); a PDF refusal where the JSON of the same input succeeds |
| `AtomicOutput`, `NoOverwrite`, `RefusalNoOutput`, `StagingCleaned`, `PublishedDurable` | `delivery/path` tests for `Clobber::Never` (existing file and a race), the bundle staging cleanup, an e2e refusal leaving no entry; the existing replace tests unchanged |
| `AcceptanceExact` | one e2e test per refusal reason (exit code, empty output path); byte-for-byte deterministic output across two runs |

## Configurations and TLC result

TLC 2026.12.16, 2 workers, exhaustive.
`TLA2TOOLS_JAR=/home/claude/tools/tla2tools.jar TLC_WORKERS=2 scripts/verify-tla.sh specs/tla/client_report`
runs all 42 configurations in about 1 minute.

| Config | Bounds | Result |
|---|---|---|
| `ClientReport.cfg` | all three formats; both sources; `--account` none/`a1`/`a2`; no queries or two; no cost, a valid export or a refused one; output absent or existing; a squatter; 8 database versions with concurrent writers; 3 history directories with an appending writer; caps: 4 source records, 3 scopes, 3 section resources, 1 query row, PDF size 4, JSON/CSV size 9 | pass, 40,898 distinct states, depth 16 |
| `ClientReport.faults.cfg` | every environment fault (`db_unavailable`, `history_invalid`, `catalog`, `snapshot_expired`, `query_timeout`, `io_failed`, `dir_sync`); invalid query and too many queries; 2 database versions; empty or one-file directory | pass, 8,112 distinct states |
| `ClientReport.crash.cfg` | one kill or power loss at any step; `io_failed` and `dir_sync`; squatter; JSON and PDF | pass, 1,564 distinct states |

Negative controls each set `Variant` to one mutation and must violate one
invariant:

| Config | Mutation | Violated invariant |
|---|---|---|
| `live-reads` | records and query capture read from the live database | `OneSource` |
| `reselect-snapshot` | each read re-selects the as-of file | `OneSource` |
| `truncate-section` | a selection over 4,096 is cut to the bound | `NoTruncation` |
| `unknown-as-excluded` | unknown counted as excluded | `EstateConservation` |
| `ignore-scopes` | status ignores scope coverage | `CoverageHonest` |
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

## Open questions for the coordinator

1. **Root-scope coverage from PostgreSQL** is the query spec's open
   question 1: no read lists the latest root-scope outcomes. Until it
   exists, the database source could use `scope_freshness` with the
   snapshot writer's limits (1,000 scopes, the case-insensitive substring
   filter and a different tie-break), or the report could require
   `--history-dir`. Recommended: share the one new snapshot query with the
   query branch.
2. **Detail evidence** (`CapturedDetail`) has no stored source (the query
   spec's open question 2) in either PostgreSQL or `.snap`. A
   `missing_details` question cannot be answered honestly until it does.
   Until then, refuse those five questions (`unsupported_schema`) in the
   report.
3. **Should the cost section follow `--account`?** The model keeps the
   whole export, labelled as all accounts, and joins against every record.
   Restricting it to the account's bucket is a pure filter of `Report`, but
   the totals would then no longer equal the cost command's.
4. **CSV shape.** The bundle directory reuses the library inventory CSV and
   the cost command's CSV verbatim. The alternative is one sectioned CSV
   file like the cost command's (`section,...`), which avoids
   `publish_bundle_new` but re-encodes the inventory rows.
5. **Default queries.** The model takes only explicit `--query` ids. An
   alternative is `by_account` and `by_region` for every subject present
   (up to 40 queries, above the 16 bound).
6. **Redaction.** The report uses an empty `RedactionPolicy` (the client's
   own estate). A `--redact` option could reuse `RedactionPolicy` and
   `share_report`'s manifest.
7. **Library cap.** Raising `MAX_RESOURCE_COVERAGE` above 4,096, or letting
   the PDF and CSV paths take several inventory sections, would remove the
   need for `--account` on larger estates.
