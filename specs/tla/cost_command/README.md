# `aws-inventory cost`: CUR 2.0 export to per-currency cost report

`CostCommand.tla` models one run of

```sh
aws-inventory cost --cur-dir DIR --period YYYY-MM [--database-env NAME] [--format json|csv]
```

over one AWS Data Exports CUR 2.0 partition on local disk. The command reads
the partition's manifest, reads the Parquet parts the manifest lists in
manifest order, and projects the columns `Cur2ExportRow` needs into decimal
text. Doubles go through a stated double-to-decimal rule (shortest
decimal, rounded half to even to 10 digits, rounding disclosed). The
existing pure pipeline then runs: `BillExport::new` and `reconcile_bill_exports`, then
`allocate_accounts` and `allocate_bill_regions`. Results are grouped by
currency with no FX conversion. With `--database-env`, the command reads the
stored resource keys from PostgreSQL in one read-only snapshot. It reports a
**candidate** match of each bill line (via
`finance::resource_identity::normalize_cur_line`) against that snapshot. This
is not attested attribution. The report is rendered into a buffer and written
once. Every refusal exits non-zero and writes nothing to stdout.

The model specifies the behaviour the Rust in `src/cost_command.rs` (shell)
and `src/cost_command/` (pure modules) implements; the table below names
where each transition lives.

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
- `line_item_line_item_type` values per the table dictionary: `Usage`,
  `DiscountedUsage`, `SavingsPlanCoveredUsage`, `SavingsPlanNegation`,
  `SavingsPlanUpfrontFee`, `SavingsPlanRecurringFee`, `RIFee`, `Fee`,
  `Credit`, `Refund`, `Tax`, `Discount`, `BundledDiscount` and
  `FlateRateSubscription` (sic: the dictionary spells it with "Flate"; the
  library matches both spellings as `fee`). The dictionary says nothing
  about precision or rounding of any double column.
- Data Exports also delivers gzip CSV (`.csv.gz`). The command refuses it
  (`unsupported_format`) rather than misreading it.

Assumed, still to be confirmed against a real export:

- Parquet physical types: string is `BYTE_ARRAY` with `STRING`/UTF8. Double
  is `DOUBLE`. Timestamp is `INT64` with a `TIMESTAMP` logical type (UTC,
  millisecond or microsecond unit). `INT96` timestamps are treated as
  "unexpected type".
- Every projected column is nullable. A null maps to `None` in
  `Cur2ExportRow`, and the library decides whether that is acceptable (a
  null cost, usage amount, currency, type or date is a library rejection,
  so `invalid_line`).
- The cost column is `line_item_unblended_cost`. It is required.
- `reservation_reservation_a_r_n` and `line_item_resource_id` are optional
  columns: absent means `None` for every row (without resource IDs every
  candidate is `unnormalized`).
- `bedrock_model` is left `None`, because the `product` map is not
  projected.
- Credit, refund and tax lines carry a non-empty `product_servicecode` and
  `line_item_usage_type`. `parse_cur_line` rejects an empty service or usage
  type, so if real exports leave them empty such lines are `invalid_line`
  and the whole run refuses. Check this first on a real export.

## Conversion rule (`Conv`)

A finite double `x` is first written as its **shortest round-trip
decimal** (Ryu / Rust `{}` Display, which never uses an exponent). If that
decimal has more than `MONEY_SCALE` = 10 fractional digits, it is rounded
**half to even at the 10th fractional digit of that decimal string** (a pure
string operation; Rust `{:.10}` rounds the binary value instead and can
differ on ties, so it must not be used). Zero is written `0`, never `-0`.
Then:

1. NaN or ±infinity is refused (`nonfinite`).
2. A rounded value scaled by 10^10 with magnitude above `MAX_LINE_UNITS` is
   refused (`out_of_range`).

`MAX_LINE_UNITS` (10^15 currency units, i.e. 10^25 scaled units) keeps
`MAX_BILL_LINES * MAX_LINE_UNITS` = 10^30 inside `i128`, so neither the
library's charge/credit sums nor any bucket can overflow
(`OverflowUnreachable`). The same non-finite check (step 1) writes
`line_item_usage_amount`, but without the per-line bound (step 2): the
library refuses an oversized usage amount as `invalid_line`, so the command
does not bound it. Timestamps are written as
`YYYY-MM-DDTHH:MM:SS[.fraction]Z`, with the exact fraction for the unit and
no fraction when it is zero (`cur2_adapter/pipeline/text.rs`).

**Why rounding, not refusal.** An earlier draft refused any double with more
than 10 fractional digits. AWS documents no precision for these columns,
and usage amounts converted from bytes to GB (for example 1 KiB =
`0.00000095367431640625` GB) routinely need more than 10 digits; the
library requires a usage amount of at most 10 digits, so one such row would
have refused the whole month. Rounding is therefore the rule for both
doubles, and it is never silent: the report states, per currency, how many
cost lines were rounded (`RoundingDisclosed`), and each currency total is
within `rounded_lines * 0.5e-10` of the exact sum of the shortest decimals
(`RoundingBounded`). With `MAX_BILL_LINES` lines that is at most
`5e-6`, below any currency's minor unit.

## States

`phase`: `start` → `open` ⇄ `rows` → `validate` → (`db`) → `fold` → `emit`
→ `done`, or `refused` from any step before `emit`. `reason` names the
refusal. `out` is `[written |-> FALSE]` until `Emit`.

## Transitions and planned Rust locations

| Action | Meaning | Planned source |
|---|---|---|
| `ReadManifest` | Find exactly one `*Manifest.json` directly under `metadata/BILLING_PERIOD=P/` that is not a directory (an entry that cannot be inspected, such as a dangling link, counts; none: `no_manifest`; more than one: `ambiguous_manifest`). Parse `dataFiles` and `additionalInfo.rowCount`; malformed JSON or a missing or non-integer field is `bad_manifest`. A data file that is not `.parquet` is `unsupported_format`. Each `dataFiles` URI must contain `/data/BILLING_PERIOD=P/` and maps to the local path after it; a different period, an empty, absolute or `..` component is `bad_data_file`. A URI listed twice is `duplicate_part`. More than `MAX_BILL_FILES` parts is `too_many_parts`; `rowCount > MAX_BILL_LINES` is `too_many_rows`. | `src/cost_command.rs` (`read_manifest`, shell); `src/cost_command/manifest.rs` (`select_manifest`, `plan_manifest`, `local_part`, pure) |
| `OpenPart` | Open the next listed part in manifest order. A missing file is `part_missing`; a file that is not valid Parquet (truncated sync, bad footer, unsupported codec) is `unreadable_part`. A required projected column that is absent is `missing_column`, and one with an unexpected physical or logical type is `bad_column_type`. Unlisted files in the directory are never opened. | `src/cost_command.rs` (`read_export`, `read_part`, Parquet I/O); `src/cost_command/projection.rs` (`plan_projection`, `column_kind`, pure) |
| `ReadRow` | Project one row. In order, refuse `too_many_rows` (the bounded read stops at row `MAX_BILL_LINES + 1`), `wrong_period` (start date month is not `P`), then the `Conv` refusals on cost and the non-finite check on the usage amount. Rows are numbered 1..n across parts in manifest order (`GlobalRowNumbers`). | `src/cost_command.rs` (`read_part`: row bound and global numbering); `src/cost_command/projection.rs` (`project_row`, `check_period`); `src/cost_command/convert.rs` (`cost_to_decimal`, `double_to_decimal`, `timestamp_text`, pure) |
| `Validate` | Rows read must equal `rowCount` (`row_count_mismatch`). Zero rows is `empty_period`. Then `reconcile_bill_exports` over one `BillExport` per non-empty listed part: any `Cur2AdapterError` or `BillError` is `invalid_line` (with the library's message). | `src/cost_command/report.rs` (`validate_counts`, `reconcile`, pure); `finance::bill`, `account_allocation`, `region_allocation` |
| `ReadSnapshot` | `--database-env` only: one `READ ONLY, REPEATABLE READ` transaction. It reads the stored keys matching the bill's distinct candidate keys (at most `MAX_BILL_LINES`). Failure is `db_unavailable`. | `src/cost_command.rs` (`read_stored_keys`, shell); `inventory_read::pg::Snapshot::stored_resource_ids` |
| `Fold` | `allocate_accounts`, `allocate_bill_regions`, `classify_cur_line` and the candidate join, then a pure roll-up of account, region and category totals and the rounded-line counts. Any order gives the same totals. | `finance::account_allocation`, `region_allocation`, `charge_category`, `resource_identity`; `src/cost_command/report.rs` (`candidate_keys`, `verdicts`, `build_report`, pure); `src/cost_command/fold.rs` (`add`, `add_category`, `count_verdicts`) |
| `Emit` | Render JSON or CSV with deterministic ordering (currency, then bucket key, bytewise), into a buffer, with one write to stdout. | `src/cost_command/report.rs` (`render_json`, `render_csv`, pure); `src/cost_command.rs` (write) |
| `DbChanges` | Other writers change the inventory concurrently. | environment |

## Invariants

| Invariant | Meaning |
|---|---|
| `TypeOK` | Variable domains. |
| `OnlyTargetPeriod` | Every accepted line belongs to `--period`. |
| `ExactAmounts` | Every accepted amount equals `Conv` of its double. |
| `OnlyListedParts` | Only parts in the manifest's `dataFiles` contribute lines. |
| `GlobalRowNumbers` | Row numbers are 1..n in read order across parts. The library's fallback fingerprint (`bill/source_identity.rs`) hashes row numbers, not file IDs, so per-part numbering would make two identical parts collide (`DuplicateSourceChecksum`). |
| `CurrencyConservation`, `AccountConservation`, `RegionConservation`, `CategoryConservation` | Every bucket in every family equals the sum of the folded lines in that bucket, keyed by currency. |
| `CategoryPartition` | Every line falls in exactly one of the library's 8 categories, and the counts sum to the number of lines. |
| `RoundingDisclosed`, `RoundingBounded` | See the conversion rule. |
| `CandidatePartition` | With a database, `matched + unmatched = lines`. Without one, both are 0 and the report says the join is absent. |
| `OneSnapshot` | Every candidate verdict was decided against the single snapshot, even while the database changes. |
| `NoTruncation` | A report covers every listed row. |
| `ManifestRowCountAgrees` | A report was read with exactly the manifest's `rowCount` rows. |
| `OverflowUnreachable` | With bounded lines, no bucket overflows. |
| `OutputOnlyWhenDone` | stdout is written if and only if the run completes. A refused run writes nothing. |
| `AcceptanceExact` | A refusal carries exactly the reason that a manifest-order scan of the input gives (`ExpectedReason`). A report requires that no reason applies, and equals `Expected`, computed directly from the listed rows and the snapshot. So the output is a pure function of the input and the stored keys, independent of fold order and later database changes. |

### Where the Rust checks each invariant

Unit tests live beside each module (`src/cost_command/*/tests.rs`,
`convert.rs`, `fold.rs`), the end-to-end tests in
`tests/integration/cost_cli.rs`, the Kani harnesses in `convert.rs` and
`fold.rs` (run with `cargo kani` in `verification/cost_command`), and the
fuzz targets in `fuzz/`.

| Invariant | Rust checks |
|---|---|
| `OnlyTargetPeriod` | `projection::check_period`; `row_refusals_follow_the_spec_order`, `the_period_check_compares_the_start_month_only`; e2e `wrong_period` |
| `ExactAmounts`, `RoundingBounded` | `convert::round_shortest` and its digit core `convert::round_half_even`; Kani `rounding_{one,two,three}_dropped_digit(s)_matches_round_half_even`; proptests `every_finite_double_rounds_half_to_even_from_its_shortest_decimal`, `rounding_is_exact_on_generated_decimals`; fuzz `cost_decimal` |
| `OnlyListedParts` | `manifest::plan_manifest`, `read_export`; e2e leftover part never read; fuzz `cost_manifest` |
| `GlobalRowNumbers` | `read_part`; `rows_are_numbered_across_parts_in_manifest_order`, `identical_rows_in_two_parts_do_not_collide_with_global_row_numbers`; fuzz `cost_part` |
| `*Conservation`, `CategoryPartition` | `report::build_report`, `fold::add_category`; proptest `every_bucket_family_conserves_the_lines_and_order_does_not_matter`; Kani `categories_partition_lines` |
| `RoundingDisclosed` | `rounded_lines` per currency; same proptest; e2e `rounded_lines` |
| `CandidatePartition` | `fold::count_verdicts`; Kani `verdicts_partition_lines`; proptest above; Postgres e2e |
| `OneSnapshot` | `read_stored_keys` (one repeatable-read snapshot, distinct keys read once) |
| `NoTruncation`, `ManifestRowCountAgrees` | `read_part` row bound, `report::validate_counts`; `more_rows_than_the_bound_are_refused_not_truncated` |
| `OverflowUnreachable` | `convert::cost_to_decimal` line bound; Kani `bounded_sums_never_overflow`, `line_bound_product_fits`, `line_bound_constant_is_ten_to_the_twenty_five` |
| `OutputOnlyWhenDone` | one `String` returned, written once by `main`; e2e checks empty stdout and exit 1 on refusal |
| `AcceptanceExact` | each refusal reason in `every_export_fault_refuses_with_its_reason`; deterministic output checked byte for byte |

Region buckets follow `classify_bill_region_mapping`: `global`, empty
(`unknown`), a valid region code, or a non-empty code `RegionId` rejects
(`unallocated`). A null usage account is the `unallocated` account and
always an `unnormalized` candidate. Unlisted parts, negative credits,
negative zero, rounding ties, a reservation `Fee` (`commitment`) and an
unknown line item type (`unclassified`) are all in the conservation pool.

## Configurations and TLC result

TLC (tla2tools 2026.12.16) with 2 workers, exhaustive.
`TLA2TOOLS_JAR=... TLC_WORKERS=2 scripts/verify-tla.sh
specs/tla/cost_command` runs all 40 configurations in about 3.5 minutes.

| Config | Bounds | Result |
|---|---|---|
| `CostCommand.cfg` | Conservation pool (6 valid rows, USD/EUR), 2 parts × ≤2 rows, `MaxRows = 3`, listed `{1}`, `{2}`, `{1,2}` | pass, 295,352 distinct states |
| `CostCommand.refusals.cfg` | Row-refusal pool (valid, wrong period, NaN, +inf, out of range, library rejection), `MaxRows = 2`, faults `none`/`db_fail` | pass, 180,270 distinct states |
| `CostCommand.faults.cfg` | Small pool (valid, wrong period, library rejection), all 13 environment faults on either part, listed `{}`, `{1}`, `{2}`, `{1,2}` | pass, 254,972 distinct states |

Negative controls each set one regression switch and must violate their
invariant:

| Config | Regression | Violated invariant |
|---|---|---|
| `drop-line` | Fold discards a line | `CurrencyConservation` |
| `mix-currency` | Account buckets ignore currency | `AccountConservation` |
| `truncate` | Rows past the bound are dropped but still counted | `NoTruncation` |
| `per-line-db-read` | Each line reads the live database | `OneSnapshot` |
| `read-unlisted` | Every on-disk part is read | `OnlyListedParts` |
| `local-row-numbers` | Row numbers restart per part | `GlobalRowNumbers` |
| `wrong-period` | Period check skipped | `OnlyTargetPeriod` |
| `truncate-digits` | Excess digits truncated, not rounded half to even | `ExactAmounts` |
| `truncate-digits-bound` | Same | `RoundingBounded` |
| `hide-rounding` | Rounded lines not counted | `RoundingDisclosed` |
| `skip-count-check` | `rowCount` not compared | `ManifestRowCountAgrees` |
| `no-line-bound` | Per-line bound skipped | `OverflowUnreachable` |

Reachability witnesses show that every refusal reason is reachable
(`refused-*`, `NotReachedRefusal`; part faults hit either part, so a
refusal after lines were already accepted is covered). They also show a
two-currency report with matched and unmatched candidates, an unknown
region, an unallocated account and a rounded line (`rich-report`), a report
with commitment and unclassified lines and a rejected region code
(`category-report`), a report that kept its snapshot while the database
changed (`snapshot-isolation`), and a report without `--database-env`
(`report-without-db`). The usage amount gets its own non-finite witness:
`usage-nan` and `usage-inf` refuse a row whose cost is finite but whose
usage amount is not, proving the refusal comes from the usage conversion
and not the cost one. `witnesses.tsv` lists each expected diagnostic.

## Not modelled

- Argument parsing: `--period` must match `YYYY-MM` (`BillingPeriod::parse`),
  and `--format` must be `json` or `csv`.
- Which library rule rejected a row: all `Cur2AdapterError` / `BillError`
  rejections are one abstract `invalid_line` refusal.
- A refresh that rewrites parts while the command reads them. `rowCount`
  catches a changed row count; same-count changes are undetectable because
  the manifest carries no per-file checksums.
- Byte-level Parquet decoding and partial stdout writes after `Emit` starts
  (a write error exits non-zero). The implementation bounds a part before
  and during materialisation: a compressed row-group byte bound
  (`MAX_PART_ROW_GROUP_BYTES`, 64 MiB) checked before any row is decoded,
  and a cumulative retained-byte bound (`MAX_RETAINED_BYTES`, 32 MiB) on the
  projected rows; either pass refuses the part as `unreadable_part`, so a
  corrupt part that declares a huge page no longer exhausts memory. The
  model itself has no byte-level bounds: it starts from the row bound alone.
  Bytes below those bounds remain unbounded — one row under the retained
  bound is fully materialised, and the Parquet reader's per-column-chunk and
  dictionary limits are not modelled.
  A listed part is opened through symbolic links like any file under
  `--cur-dir`; only `..`, empty and absolute components are refused.
  Multiple environment faults in one run are not modelled; a single fault
  is explored per run.

## Library facts the implementation handles

- `allocate_accounts` refuses any line with an empty region
  (`valid_grouping_identity`, `account_allocation.rs:393` calling `:434`),
  while `parse_cur_line` explicitly accepts an empty region and
  `allocate_bill_regions` buckets it as `UnknownRegion`. Real rows for
  global services and tax often have an empty `product_region_code`. The
  minimal fix is in `allocate_accounts` only: accept
  `key.region().is_empty() || valid_grouping_identity(key.region())`, and
  leave `AccountCharge::new` and `allocate_account_charges` unchanged. No
  test, Kani harness or Verus contract depends on the current rejection
  (searched `crates/assessment/src` and `tests`), and the snapshot copies an
  empty region as-is. The account report renders the empty region as
  `unknown`, the same name the region report uses.
- `charge_category` matched only `FlatRateSubscription`, but the AWS table
  dictionary documents `FlateRateSubscription`. Phase 2 added the AWS
  spelling as an alias (`fee`), and `Classify` above models both.
- `reconcile_bill_exports` refuses an empty part
  (`UnauthenticatedEmptyFile`) and duplicate content checksums across
  parts. Phase 2 passes one `BillExport` per non-empty listed part, with
  `file_id` = the part's path relative to `--cur-dir`. Row numbers are
  global, so identical rows in two parts never collide. Empty listed parts
  contribute no export.
- `AccountTotal` is keyed by (period, payer, service, region, currency,
  account). The per-account, per-region and per-category totals in the
  report are pure roll-ups of the library buckets, and the conservation
  invariants above constrain them.
- `MAX_BILL_LINES`, `MAX_CUR2_ROWS`, `MAX_ACCOUNT_ALLOCATION_LINES` and
  `MAX_REGION_ALLOCATION_LINES` are all 100,000. A month of a busy
  organisation's CUR 2.0 has far more rows, and the command refuses it
  (`too_many_rows`) rather than truncate.
