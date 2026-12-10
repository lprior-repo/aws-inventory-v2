# Graph rebuild resource-page terminal probe

On main `81e736a3376f11e06fa77967969cee9bdac4772c`, this bridge
checks the resource-page loop of `engine/src/inventory/projection/runner/rebuild.rs:124–150`.
It refines the terminal decision abstracted by the sibling
[rebuild page-budget model](../../tla/graph_rebuild_page_budget/README.md).
It is separate from per-resource tag delivery and from outbox delete/ACK.
The working source extraction is hash checked; the Rust fixture substitutes
ready, deterministic collaborators (projection sink, resource pager).

| Model step | Exact boundary |
|---|---|
| `Full` | Lines 138–142: full page fetch, clone cursor from last row, project entire page, continue. The fixture checks request cursor and limit. |
| `OrdinaryTail` | Lines 135–147: empty or short page goes through projection and ends without probe. Fetch error and sink error are distinct results. The modeled sink error is injected before applying any row in the failing page. |
| `Cap` | Lines 130, 145–149: when all permitted ordinary pages were full, make exactly one final fetch at limit one, starting after the cursor of the last full page. |
| `ProbeTail` | Line 149: return complete on empty, incomplete on nonempty, or propagate fetch error. Never send this probe row to the projection sink. |

Numeric receipt: budget, number of full prefix pages, fixture case,
fetches, final probes, projection attempts, applied rows, outcome.
Ordinary cases 0/1/2/3 mean empty/short/fetch-error/projection-error;
at the bound 0/1/2 mean empty/nonempty/fetch-error. Outcomes are
0 complete, 1 incomplete, 2 fetch error, 3 projection error.

Run `moon run :formal-graph-rebuild-probe-receipts --force` with pinned
Rust 1.100.0, TLC 1.8.0 (`TLA2TOOLS_JAR`) and Verus
0.2026.12.06.d8ac11a (`VERUS_BIN`, `VERUS_RUSTUP_HOME` for Rust 1.100.1).
The fixture fixes ordinary size two, enumerates 11 bounded scenarios at
budget two and tests seven boundary receipts at the actual 10,000 page
budget. TLC explores 35 distinct states and rejects the skip, project-probe,
and swallowed-read-error controls. The exact native skip-probe mutant
differs on all three bounded probe receipts, and Verus rejects swallowing
the read error. The seven actual-budget cases compare Rust and compiled Verus only. Verus verifies a
standalone receipt calculation loaded as executable, not the async code.

This is scoped to one pass and the controlled outcomes in the table. It
does not establish actual driver cursors, per-row partial sink effects,
real graph/PG behavior, async suspension, cancellation, snapshot-finish or
ACK, capacity remediation, or end-to-end equivalence of rebuild executions.
