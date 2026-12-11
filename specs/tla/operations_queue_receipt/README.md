# CMDB Operations Queue view receipt (historical RFC)

Pinned production source: AWS Inventory main `4dab443bcd953d2a62a06a56b15ee74096411831`, `crates/cmdb-ui/src/operations.rs`. This is a proof-only finding with an isolated candidate. It does not modify runtime code.

This task reproduces the historical baseline and isolated proposal, not current main. It reads the Git blob from local history and does not fetch. In a shallow clone, fetch the pinned commit explicitly or use a clone that already contains it. The current runtime change in #329 leaves a mismatched cached label visible but inert; the historical proposal also hid it. Use `moon run :formal-operations-row-binding --force` for the current bounded model and the `cmdb-ui` native frame tests for the actual Makepad adapter.

| Boundary | Production mapping |
|---|---|
| Receipt | Lines 395–401, 975–994: `OperationsReport.view` carries the outcome filter and search used for the rows. |
| Request a different view | Lines 672–677 and 573–608: replace `queue_view` and start or coalesce a refresh; the old report remains cached. |
| Result | Lines 707–726: discard wrong request IDs; coalesced results trigger another refresh; success replaces the cache, error changes status only. |
| Read cache | Lines 657–669, 787–825: portal rows are rendered and actions resolve against the retained report without comparing its view. |

**Finding:** After a report for A is ready, selecting B can leave A's rows visible even while B is selected. A B failure leaves the A rows actionable indefinitely until another state change or successful refresh. This is a view-to-row mismatch, not a cross-database claim: changing databases clears the report. The isolated candidate keeps the cache but gates both queue rows and OpenScope lookup on `report.view == queue_view`, allowing matching rows to remain available on same-view refresh/failure. Counts/footprint are out of scope.

TLC bounds: two abstract views, one represented in-flight request, one coalesced latest refresh; start with one completed A report, allow successful and failed receipts. This abstracts the accepted current-ID boundary and assumes admission; it is not a replacement for the OperationsPanel worker/channel model. `current` fails after the view change (2 distinct seen), `partial` (hiding rows only while Loading) fails after the failed receipt (4 distinct seen), and `guarded` passes (18 distinct, 43 generated). `reach` intentionally fails when old cache remains after error; `retained` intentionally fails to witness a round trip preserving safe matching cache. No fairness, real DB completion, native Makepad portal behavior, or clicked widget epoch identification is proved.

Run `moon run :formal-operations-queue-receipt` with Rust 1.100.0, Java, `TLA2TOOLS_JAR`, `VERUS_BIN`, and `VERUS_RUSTUP_HOME` for Verus
Rust 1.100.1. Standard-library Rust extraction uses the SHA-256-checked source, then executes the
production `set_view`, `apply_result`, render-source lookup, and action-source
lookup with DTO stubs and abstract refresh/sync. The baseline fails the
search/pending and filter/error tests; the isolated guard passes all three.
Verus separately verifies the leaf predicate and rejects a no-search mutant;
it uses abstract byte identity, not Rust String refinement. Native Makepad
and real-reader regression remain necessary before shipping a runtime fix.
