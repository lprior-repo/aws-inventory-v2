# TigerStyle zero initiative

The goal is zero distinct rule and source-location pairs from the workspace migration
check. Passing the regression ceiling alone does not finish the migration. The initial
snapshot at `34ae46e5c` covers 2,262 files with 11,411 findings. The reviewed ceiling
remains 11,826. The snapshot is a work inventory, not a replacement lint budget.

## Local Titania enforcement

Run `moon run aws-inventory:titania-doctor` from a bootstrapped checkout, then
`moon run aws-inventory:titania-release` (or `titania --all` with the local
launcher installed). Doctor checks tool availability, not project compliance.
The release gate stops on the first failure. Strict TigerStyle runs before the
regression gate and native lanes. Use `moon run aws-inventory:titania-ast-grep`
to inspect the separate AST results even when strict TigerStyle is failing.

Use `titania-check` built with `cargo build --locked --release -p titania-check`
from a clean Titania checkout. The verified revision is `ef361c347f9b9d187fa094450e9086c42f095071`.
The nightly-2026-08-21 Dylint plugin must be installed beside that executable.
The ten standard lanes, policy audit and receipt checks use this unmodified CLI.
Only Kani and cargo-mutants use `titania-extended`, a separate build of the same
revision that writes their otherwise unscoped outcomes to `.titania/out/extended/`.
Missing, stale or skipped proof evidence is not a pass. Formal checks also need
the pinned Verus distribution and Rust 1.100.1.

The pre-push hook checks the exact outgoing commit in a clean worktree. Main and
tags require release scope; other code branches require prepush scope. Only a
successful full run publishes `.titania/out/release-verified.json`. Do not use a
native receipt alone as proof that supplemental checks passed.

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

The `#[tokio::test]` non-unit return check is separate and not a gate yet:
`python3 -B scripts/lint-max/tokio-test/check.py` scans `*.rs` files for
`#[tokio::test]` in all option forms (`plain`, `start_paused`, `multi_thread`,
`current_thread`) on `async fn` returning a non-unit type, prints
`path:line` per finding and a total, and exits non-zero when findings exist.
Its tests are `python3 -B scripts/lint-max/tokio-test/test_check.py`.
Registered as `moon run :tokio-test` / `moon run :tokio-test-tests`; it is not
a dependency of `moon run :tiger` and must not be added to a passing gate until
the existing findings are fixed.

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
