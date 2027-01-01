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

| Package directory | Initial sites | Most frequent rule |
| --- | ---: | --- |
| `assessment` | 5,747 | `large_types_passed_by_value` |
| `sweep` | 1,259 | `unwrap_in_result` |
| `root` | 753 | `shadow_same` |
| `harness` | 670 | `unwrap_in_result` |
| `engine` | 637 | `unwrap_in_result` |
| `catalog-tool` | 538 | `large_types_passed_by_value` |
| `cmdb-ui` | 442 | `excessive_nesting` |
| `core` | 292 | `large_types_passed_by_value` |
| `sdk-runtime` | 243 | `unwrap_in_result` |
| `inventory-read` | 156 | `unwrap_in_result` |
| `cmdb-bench` | 153 | `unwrap_in_result` |
| `inventory-writer` | 106 | `unwrap_in_result` |
| `wire` | 73 | `large_types_passed_by_value` |
| `cmdb-view` | 70 | `unwrap_in_result` |
| `control` | 62 | `unwrap_in_result` |
| `fleet` | 59 | `unwrap_in_result` |
| `graph-store` | 56 | `unwrap_in_result` |
| `deployment` | 55 | `large_types_passed_by_value` |
| `aws` | 28 | `unwrap_in_result` |
| `fleet-core` | 6 | `wildcard_enum_match_arm` |
| `relationships` | 6 | `excessive_nesting` |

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
