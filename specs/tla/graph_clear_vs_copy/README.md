# Full graph rebuild: destination clear can progress when source copy cannot

Source pin: `4dab443bcd953d2a62a06a56b15ee74096411831`. This bounded companion to [projection rebuild page budget](../graph_rebuild_page_budget/README.md) exposes the distinct **destination clear** budget that the prior source-copy model abstracts. A capped clear can delete some previously present destination vertices before returning a limit error. In a later externally initiated attempt, there are fewer remaining vertices to clear. The same is not true of a capped source copy: attempts restart with destination clear and no source cursor to carry forward.

| Model action | Production boundary |
| --- | --- |
| `Start`, `DeletePage` | `crates/engine/src/inventory/projection/runner/rebuild.rs:80–89` clears before opening the projection snapshot. `crates/graph-store/src/falkor.rs:251–253` delegates to `fence.rs:94–107`: existence probe, delete, then decrement remaining budget. `cypher.rs:43–45,327–329` defines existence and `LIMIT 1000 DETACH DELETE`. Each deletion is a separate request, not part of an attempt-wide rollback; `fence.rs:55–90` fences each request. |
| `EmptyProbe`, `ClearLimit` | `fence.rs:101–112` succeeds on empty, including on the final probe after the last allowed deletion. Nonempty after the final probe returns `GraphError::Limits`. `rebuild.rs:44–48,74–86` converts that into a projection error; `runner.rs:125–134` returns the error before any receipt, and `src/graph_rebuild.rs:63` propagates it. |
| `Copy` | `rebuild.rs:87–98,124–149`: restart from no source key, bound passes, and separately probe exact exhaustion. This model folds the two passes and snapshot finish; above-budget source data stops the node pass and leaves copied nodes. `runner.rs:128–134` maps copy exhaustion to a pending/incomplete report, not the clear limit error. |
| `Ack` | `rebuild.rs:95–115` requires complete node and edge passes and snapshot finish before trying an acknowledgement. Ack stands for removing one exact current marker row, not simply an `Ok` result; a superseded marker may produce `Ok(0)` (projection/outbox.rs:109–125), and the caller stops when nothing was acknowledged. |
| external retry | `src/graph_rebuild.rs:29–40,63–70`: an individual CLI drain propagates a clear error or stops on incomplete; a new attempt is an external event, not an automatic retry by this caller. |

`vertices` and `SourcePages` are compact counts in a **scaled, tag-free stable fixture**; each modeled page is one unit, with a two-page cap for each phase. The source-copy batch and destination clear batch are separately chosen in production: the explicit CLI uses 1,000 resource rows per page (`src/graph_rebuild.rs:10`) while destination clear deletes up to 1,000 vertices per request. Graph vertices can include tags in real workloads, so counts are not interchangeable in general. The real cap is 10,000 deletes with a final probe and 10,000 resource pages **per pass** with a final probe (`fence.rs:99–112`, `runner.rs:22`, `rebuild.rs:130–149`). The source read uses a new PostgreSQL repeatable-read, read-only snapshot after each successful clear (postgres/projection_read.rs:17–25,65–67); both modeled passes share that attempt’s snapshot. Source stability across attempts is a separate fixture assumption. The nested per-resource tag and edge limits and response validation are excluded: their errors differ from resource-copy incompleteness (runner.rs:216–250; runner/tag_pages.rs:10–32). The production peer test `falkor/tests.rs:163–190` verifies the clear cap and final probe but does not prove repeated clear progress against a real backend.

Assumptions: stable source; one serial rebuild at a time; no destination writers except this rebuild; successful deletions remove exactly one modeled unit; no transport failure, ownership change, lost responses, index or tag/edge side effects, concurrent revisions, or post-copy acknowledgement errors. Fair rescheduling after a surfaced failure is a model assumption, not guaranteed in production. No cross-store atomicity or graph visibility claim. This model does not request a retry strategy or any change to a runtime bound.

TLC 1.8.0, official JAR SHA-256 `28db9aefb82351b746c3d87cfab58a9c82ae704ebcc9ee7544b79e68462d6f1b`:
```sh
java -Xmx192m -cp /path/to/tla2tools.jar tlc2.TLC -workers 1 -config SourceClearRetry.cfg GraphClearVsCopy
```

| Configuration | Distinct | Expected and observed |
| --- | ---: | --- |
| `SourceExact` | 7 | Safety and eventual ack pass at both exact bounds |
| `SourceClearRetry` | 10 | Safety and eventual ack pass with an oversized destination and bounded source |
| `ClearLimitReach` | 5 | Source intentionally falsifies `NoObservedClearLimit` with one destination unit left, without copying |
| `SourceCopyOver` | 9 | Safety holds; `EventuallyAcknowledged` intentionally fails despite fair attempts on oversized source |
| `CopyIncompleteReach` | 4 | Source intentionally falsifies `NoObservedCopyIncomplete` with partial nodes retained |
| `FalseEmptyProbe` | 5 | A false empty response allows premature copy and violates `NoCopyBeforeEmpty` |
| `DirtyCopy` | 5 | Mutant that proceeds on a failed clear violates `NoCopyBeforeEmpty` |
| `RollbackDeletes` | 8 | Artificial attempt-wide rollback on clear failure breaks eventual ack even with bounded source |
