# Graph tag-page budget correspondence
Pinned review: AWS Inventory v2 main `4dab443bcd953d2a62a06a56b15ee74096411831`. This check makes no production changes.

| Model transition | Production source | Executable correspondence |
| --- | --- | --- |
| Running with `done` ends, even with zero budget | `projection/runner/tag_pages.rs:13–15` | Verus `Action::End`; native final poll |
| Running with zero budget and not done emits the specific bound error without a fetch | `tag_pages.rs:16,27–32` | Verus `Action::Bound`; native error and count |
| Running with budget decrements exactly once before fetching, then yields the accepted page and follows its cursor | `tag_pages.rs:16–23` | Verus `Action::Fetch` decrement; native scripted store checks every exact cursor and vector. TLC projects successful fetch + emission as one action. |
| Terminal `UNCHANGED` | Computation complete | Model stutter only, not a second poll of a terminated Rust stream. |

TLC enumerates every pair in budgets 0–3 and synthetic page counts 1–4, yielding 16 terminal receipts. All match a stream compiled from the exact production source with small substituted fixture budgets and an executable Verus adapter. The unchanged production budget (10,000) also runs with 9,999, 10,000 and 10,001 pages. At 10,001 only 10,000 queries and yields occur; the next poll returns the bound error. At exactly 10,000 that next poll instead ends cleanly. No extra probe or loss of the last accepted page is implied.

The Rust stream exercises the real `futures-util` implementation with a scripted `ProjectionSnapshotRead`; this does not execute PostgreSQL, the graph client, or the complete engine. Verus proves the adapter's branch precedence, exact debit, and total authorized fetch count for machine-sized inputs, not the actual Rust async implementation. The native, TLC and Verus checks each have deliberate local negative controls; Verus's debit mutation concerns the arithmetic adapter, not emitted page content.

Source-reviewed, not exercised here: the caller's `project_tags(...).await?` returns before the subsequent incident-edge scan, snapshot finish and outer acknowledgment on error. Earlier node/tag writes may already have occurred; this is not rollback. SQL cursor/lookahead, store and graph failure, cancellation, restart, scheduling and durability are out of scope. Related Rust boundary: `crates/engine/src/inventory/projection/runner.rs:173–213`.

Run from a checkout matching the pinned blobs with Rust 1.100.0 and its locked crates already cached. Set `TLC_JAR` to the official 1.8.0 jar, `VERUS_BIN` to the official 0.2026.12.06.d8ac11a binary with `rust_verify` beside it, and `VERUS_RUSTUP_HOME` to an isolated rustup home with 1.100.1 installed. Then run:

```sh
moon run :formal-graph-tag-page-budget
```
