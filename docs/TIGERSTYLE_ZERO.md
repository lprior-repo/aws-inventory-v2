# TigerStyle zero initiative

The goal is zero distinct rule and source-location pairs from the workspace migration
check. Passing the regression ceiling alone does not finish the migration. The initial
snapshot at `34ae46e5c` covers 2,262 files with 11,411 findings. The reviewed ceiling
remains 11,826. The snapshot is a work inventory, not a replacement lint budget.

## Work queue

Use `python3 -B scripts/lint-max/tiger/check.py --strict` to locate open work by
path and `python3 -B scripts/lint-max/tiger/check.py --report` to measure each group.
Run from a bootstrapped checkout. Both commands include all targets and features.
A failed build is not a measurement. Recompute locations after each integrated batch.

At `fe0bbc6ad` the strict scan found 9,039 sites in 1,980 files,
down 2,372 from the initial snapshot. The counts below include tests and
macro expansions. They are not lint allowances.

Of those sites, 5,889 occur in test-named paths. Another 563 occur in items
marked with test attributes outside those paths. Treat this as a triage estimate,
not a reason to exclude files. The remaining 2,587 sites include 401 shadowing
reports under `src/cli`. Inspect the generated code before changing CLI fields.

| Package directory | Initial sites | Remaining sites | Most frequent remaining rule |
| --- | ---: | ---: | --- |
| `assessment` | 5,747 | 4,588 | `large_types_passed_by_value` |
| `sweep` | 1,259 | 1,116 | `unwrap_in_result` |
| `root` | 753 | 708 | `shadow_same` |
| `engine` | 637 | 588 | `unwrap_in_result` |
| `harness` | 670 | 547 | `unwrap_in_result` |
| `cmdb-ui` | 442 | 290 | `excessive_nesting` |
| `catalog-tool` | 538 | 225 | `large_types_passed_by_value` |
| `sdk-runtime` | 243 | 187 | `unwrap_in_result` |
| `inventory-read` | 156 | 144 | `unwrap_in_result` |
| `cmdb-bench` | 153 | 128 | `unwrap_in_result` |
| `inventory-writer` | 106 | 106 | `unwrap_in_result` |
| `core` | 292 | 98 | `large_types_passed_by_value` |
| `cmdb-view` | 70 | 69 | `unwrap_in_result` |
| `control` | 62 | 59 | `unwrap_in_result` |
| `fleet` | 59 | 50 | `unwrap_in_result` |
| `wire` | 73 | 50 | `unwrap_in_result` |
| `graph-store` | 56 | 45 | `unwrap_in_result` |
| `aws` | 28 | 26 | `unwrap_in_result` |
| `deployment` | 55 | 8 | `too_many_lines` |
| `fleet-core` | 6 | 6 | `wildcard_enum_match_arm` |
| `relationships` | 6 | 1 | `shadow_unrelated` |

## Implementation order

1. Fix repeated causes before individual call sites. Check expansion diagnostics
   against the actual generated code. In particular, fallible Tokio test entry points
   must report runtime construction failures without panicking. Preserve paused time,
   thread counts, test discovery, ignored markers and every assertion.
2. Borrow large inputs or narrow the data each function needs. Keep public APIs,
   lifetimes, serialization and resource ownership stable. Split oversized futures at
   natural ownership boundaries before considering allocation on a hot path.
3. Extract operations with meaningful names and explicit error paths. Group related
   inputs by domain, use exhaustive enum matches and keep traversal bounds visible.
4. Remove redundant lint exemptions. Review remaining exceptions individually.
   Do not change thresholds, hide macro spans, exclude files or suppress diagnostics.

## Completion evidence

- `python3 -B scripts/lint-max/tiger/check.py --strict` exits zero after a complete build.
- `moon run :tiger` and `moon run :test` pass on the same source tree. Run any affected
  feature-specific and ignored scenarios separately as described in [TigerStyle](TIGERSTYLE.md).
- Review the exact staged changes, including protected tests, before publishing. Record
  the verified Git revision and compare it with remote `main`.
