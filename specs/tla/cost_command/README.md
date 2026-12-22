# `aws-inventory cost`: CUR 2.0 export to per-currency cost report

`CostCommand.tla` models one run of

```sh
aws-inventory cost --cur-dir DIR --period YYYY-MM [--database-env NAME] [--format json|csv]
```

over one AWS Data Exports CUR 2.0 partition on local disk. The command reads
the partition's manifest, reads the Parquet parts the manifest lists in
manifest order, and projects the columns `Cur2ExportRow` needs into decimal
text. Costs go through an exact double-to-decimal rule. The existing pure
pipeline then runs: `BillExport::new` and `reconcile_bill_exports`, then
`allocate_accounts` and `allocate_bill_regions`. Results are grouped by
currency with no FX conversion. With `--database-env`, the command reads the
stored resource keys from PostgreSQL in one read-only snapshot. It reports a
**candidate** match of each bill line (via
`finance::resource_identity::normalize_cur_line`) against that snapshot. This
is not attested attribution. The report is rendered into a buffer and written
once. Every refusal exits non-zero and writes nothing to stdout.

The model specifies behaviour for phase 2. No Rust exists yet. The source
locations below are the planned ones.

## AWS layout assumed

Confirmed from the AWS Data Exports user guide (export delivery, manifest
reference, CUR 2.0 table dictionary):

- Data: `<export>/data/BILLING_PERIOD=YYYY-MM/<export>-NNNNN.snappy.parquet`
  in overwrite mode. Create-new mode adds `<timestamp>-<execution-id>/` under
  the partition. Chunk numbers have five digits and start at `00001`.
- Manifest: under `<export>/metadata/BILLING_PERIOD=YYYY-MM/`. Overwrite mode
  names it `<export>-Manifest.json`. Create-new mode keeps the latest one as
  `Manifest.json` in that directory, plus per-execution copies in
  subdirectories.
- Manifest fields: `executionId`, `exportArn`, `columns` (`name`, `type`),
  `dataFiles` (full S3 URIs), `additionalOutputFiles`, and
  `additionalInfo.rowCount`. The manifest is delivered after all data files.
- In overwrite mode, AWS overwrites chunks left over from a larger earlier
  refresh "with empty data". So unlisted files may sit in the partition
  directory, and the manifest, not the directory listing, is authoritative.
- Column types: `bill_billing_period_start_date`,
  `line_item_usage_start_date` and `line_item_usage_end_date` are
  `timestamp`. `line_item_usage_amount`, `line_item_unblended_cost` and
  `line_item_net_unblended_cost` are `double`. `bill_payer_account_id`,
  `line_item_usage_account_id`, `line_item_line_item_type`,
  `line_item_currency_code`, `line_item_usage_type`, `product_servicecode`,
  `product_region_code` and `line_item_resource_id` are `string`. `product`
  is `map<string,string>`. **There is no `product_region` column**; the
  region is `product_region_code`.
- `line_item_resource_id` exists only when the export sets
  `INCLUDE_RESOURCES`.

Assumed, to be confirmed against a real export in phase 2:

- Parquet physical types: string is `BYTE_ARRAY` with `STRING`/UTF8. Double
  is `DOUBLE`. Timestamp is `INT64` with a `TIMESTAMP` logical type (UTC,
  millisecond or microsecond unit). `INT96` timestamps are treated as
  "unexpected type".
- Every projected column is nullable. A null maps to `None` in
  `Cur2ExportRow`, and the library decides whether that is acceptable.
- The cost column is `line_item_unblended_cost`. It is required.
- `reservation_reservation_a_r_n` exists when reservations do. It is
  optional, so absent means `None`.
- `bedrock_model` is left `None`, because the `product` map is not
  projected.
- AWS rounds published costs to at most 10 fractional digits. If it does
  not, the exact rule refuses visibly. Nothing is rounded silently.

## Conversion rule (`Conv`)

A finite double `x` maps to the **shortest decimal string that round-trips
to `x`**. These are Ryu / Rust `{}` semantics: the unique shortest digit
string, ties broken towards the exact binary value. The string is written
without an exponent. `-0.0` is written as `0`. The command accepts `x` only
if all of the following hold:

1. `x` is finite (NaN or ±infinity is refused as `nonfinite`).
2. The shortest string has at most `MONEY_SCALE` = 10 fractional digits
   (otherwise `inexact`; for example `1e-11` or `0.30000000000000004`).
3. The value scaled by 10^10 has magnitude at most `MAX_LINE_UNITS`
   (otherwise `out_of_range`).

`MAX_LINE_UNITS` is chosen so that `MAX_BILL_LINES * MAX_LINE_UNITS` fits in
`i128`. Bucket overflow is then impossible by construction, and the model
checks it with `OverflowUnreachable`. One suitable bound is 10^15 currency
units per line. The decimal is the canonical text `[-]digits[.digits]` that
`prices::p01` parses. The model writes a double as its shortest decimal
`u * 10^-f`, and `MaxFrac` stands for `MONEY_SCALE`. The same rule applies
to `line_item_usage_amount`. Timestamps are written as
`YYYY-MM-DDTHH:MM:SS[.fraction]Z`, with the exact fraction for the unit and
no fraction when it is zero. This is the grammar that
`cur2_adapter/pipeline/text.rs` accepts.

## States

`phase`: `start` → `open` ⇄ `rows` → `validate` → (`db`) → `fold` → `emit`
→ `done`, or `refused` from any step before `emit`. `reason` names the
refusal. `out` is `[written |-> FALSE]` until `Emit`.

## Transitions and planned Rust locations

| Action | Meaning | Planned source |
|---|---|---|
| `ReadManifest` | Find exactly one `*Manifest.json` directly under `metadata/BILLING_PERIOD=P/` (none: `no_manifest`; more than one: `ambiguous_manifest`). Parse `dataFiles` and `additionalInfo.rowCount`. Refuse if `rowCount > MAX_BILL_LINES` (`too_many_rows`). Each `dataFiles` URI must contain `/data/BILLING_PERIOD=P/` and maps to the local path after it. | `src/cost_command.rs` (`read_manifest`, shell); `src/cost_command/decision.rs` (`manifest_plan`, pure) |
| `OpenPart` | Open the next listed part in manifest order. A missing file is `part_missing`. A projected column that is absent is `missing_column`, and one with an unexpected physical or logical type is `bad_column_type`. Unlisted files in the directory are never opened. | `crates/assessment/src/finance/cur2_export.rs` (Parquet I/O); `cur2_export/schema.rs` (`check_schema`, pure) |
| `ReadRow` | Project one row. In order, refuse `too_many_rows` (the bounded read stops at row `MAX_BILL_LINES + 1`), `wrong_period` (start date month is not `P`), then the `Conv` refusals. Rows are numbered 1..n across parts in manifest order. | `cur2_export.rs` (`read_part`); `cur2_export/convert.rs` (`double_to_decimal`, `timestamp_text`, pure) |
| `Validate` | Rows read must equal `rowCount` (`row_count_mismatch`). Zero rows is `empty_period`. | `src/cost_command/decision.rs` (`validate_export`, pure) |
| `ReadSnapshot` | `--database-env` only: one `READ ONLY, REPEATABLE READ` transaction. It reads the stored keys matching the bill's distinct candidate keys (at most `MAX_BILL_LINES`). Failure is `db_unavailable`. | `src/cost_command.rs` (`read_stored_keys`, shell) |
| `Fold` | Library pipeline plus a pure roll-up of account, region and category totals and the candidate join. Any order gives the same totals. | `finance::bill`, `account_allocation`, `region_allocation`, `charge_category`, `resource_identity`; `src/cost_command/report.rs` (`build_report`, pure) |
| `Emit` | Render JSON or CSV with deterministic ordering (currency, then bucket key, bytewise), into a buffer, with one write to stdout. | `src/cost_command/report.rs` (`render_json`, `render_csv`, pure); `src/cost_command.rs` (write) |
| `DbChanges` | Other writers change the inventory concurrently. | environment |

## Invariants

| Invariant | Meaning |
|---|---|
| `TypeOK` | Variable domains. |
| `OnlyTargetPeriod` | Every accepted line belongs to `--period`. |
| `ExactAmounts` | Every accepted amount equals `Conv` of its double, and `Conv` accepted it. |
| `OnlyListedParts` | Only parts in the manifest's `dataFiles` contribute lines. |
| `CurrencyConservation`, `AccountConservation`, `RegionConservation`, `CategoryConservation` | Every bucket in every family equals the sum of the folded lines in that bucket, keyed by currency. This holds at every step, so it holds at the end. |
| `CategoryPartition` | Every line falls in exactly one category bucket, and the bucket counts sum to the number of lines. |
| `CandidatePartition` | With a database, `matched + unmatched = lines`. Without one, both are 0 and the report says the join is absent. |
| `OneSnapshot` | Every candidate verdict was decided against the single snapshot, even while the database changes. |
| `NoTruncation` | A report covers every listed row. |
| `ManifestRowCountAgrees` | A report was read with exactly the manifest's `rowCount` rows. |
| `OverflowUnreachable` | With bounded lines, no bucket overflows. |
| `OutputOnlyWhenDone` | stdout is written if and only if the run completes. A refused run writes nothing. |
| `AcceptanceExact` | A refusal carries exactly the reason that a manifest-order scan of the input gives (`ExpectedReason`). A report requires that no reason applies, and equals `Expected`, which is computed directly from the listed rows and the snapshot. So the output is a pure function of the input and the stored keys, independent of fold order and later database changes. |

Unlisted parts, empty region (bucket `unknown`), null usage account (bucket
`unallocated`), negative credits and negative zero are all in the
conservation pool.

## Configurations and TLC result

TLC (tla2tools 2026.12.16) with 2 workers, exhaustive. `scripts/verify-tla.sh
specs/tla/cost_command` takes about 5 minutes for all 27 configurations.

| Config | Bounds | Result |
|---|---|---|
| `CostCommand.cfg` | Conservation pool (4 valid rows, USD/EUR), 2 parts × ≤2 rows, `MaxRows = 3`, all 9 environment faults | pass, 169,872 distinct states |
| `CostCommand.refusals.cfg` | Refusal pool (valid, wrong period, NaN, +inf, inexact, out of range), 2 parts × ≤2 rows, `MaxRows = 2`, all faults | pass, 357,106 distinct states |

Negative controls each set one regression switch and must violate their
invariant:

| Config | Regression | Violated invariant |
|---|---|---|
| `drop-line` | Fold discards a line | `CurrencyConservation` |
| `mix-currency` | Account buckets ignore currency | `AccountConservation` |
| `truncate` | Rows past the bound are dropped but still counted | `NoTruncation` |
| `per-line-db-read` | Each line reads the live database | `OneSnapshot` |
| `read-unlisted` | Every on-disk part is read | `OnlyListedParts` |
| `wrong-period` | Period check skipped | `OnlyTargetPeriod` |
| `round-inexact` | Excess digits rounded | `ExactAmounts` |
| `skip-count-check` | `rowCount` not compared | `ManifestRowCountAgrees` |
| `no-line-bound` | Per-line bound skipped | `OverflowUnreachable` |

Reachability witnesses show that every refusal reason is reachable
(`refused-*`, `NotReachedRefusal`). They also show that a two-currency
report with matched and unmatched candidates, an unknown region and an
unallocated account is reachable (`rich-report`). So is a report that kept
its snapshot while the database changed (`snapshot-isolation`), and a report
without `--database-env` (`report-without-db`). `witnesses.tsv` lists each
expected diagnostic.

## Not modelled

- Argument parsing: `--period` must match `YYYY-MM` (`BillingPeriod::parse`),
  and `--format` must be `json` or `csv`.
- Library rejections of individual rows: account IDs that are not 12 digits,
  invalid identities, usage intervals, and reservation ARNs. These are
  refusals with the library's error. The model treats every
  convertible, in-period row as adaptable.
- Byte-level Parquet decoding, the bounds on file and row-group size, and
  partial stdout writes after `Emit` starts (a write error exits non-zero).
  Multiple environment faults in one run are also not modelled; a single
  fault is explored per run.

## Library facts that phase 2 must handle

- `allocate_accounts` refuses any line with an empty region
  (`valid_grouping_identity`, `account_allocation.rs:434`). But
  `parse_cur_line` explicitly accepts an empty region, and
  `allocate_bill_regions` buckets it as `UnknownRegion`. Real CUR 2.0 rows
  for global services and tax often have an empty `product_region_code`, so
  the unchanged library would refuse real exports. The model requires
  empty-region lines to be accepted (region bucket `unknown`). Phase 2 needs
  the smallest library change that accepts an empty region in account
  grouping, without inventing a region.
- `reconcile_bill_exports` refuses an empty part
  (`UnauthenticatedEmptyFile`) and duplicate content checksums across parts.
  Phase 2 passes one `BillExport` per non-empty listed part, with
  `file_id` = the part's path relative to `--cur-dir`. Row numbers are
  global, so identical rows in two parts never collide. Empty listed parts
  contribute no export.
- `AccountTotal` is keyed by (period, payer, service, region, currency,
  account). The per-account, per-region and per-category totals in the
  report are pure roll-ups of the library buckets, and the conservation
  invariants above constrain them.
