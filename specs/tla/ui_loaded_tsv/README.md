# Saved panel: loaded-row TSV submission and receipt
Pinned source: AWS Inventory v2 `4dab443bcd953d2a62a06a56b15ee74096411831`. This covers the local UI clipboard command, not the database export checkpoint/publication protocol.

| Model | Source mapping |
| --- | --- |
| Copy trigger | `crates/cmdb-ui/src/workflows/panel.rs:526–539` (`dc9345ad8903b7c14b5e02f79e7fdf42924924cd`), `app/workspace.rs:265–275,546–560` (`904ec3254f4c5ae36a111e395b95d665ab95f8ac`): Saved panel emits ExportLoadedRows; dispatches synchronously. |
| Request retains existing rows | `app/requests.rs:32–59` (`a5cb0fa19e5a51ab12ca57c95f8502a29004d100`), `table.rs:118–125` (`4370a3852ba56defafa3210b90d7b2a9edb277d2`), `table/state.rs:3–17` (`607ea8964fbc17123f527f9113b9f6d112339259`), `data/mod.rs:223–225,332–334` (`155a6e1490f2afecd5ea095c7031445eeb079c4d`): a successful enqueue updates filter/loading without clearing the previous loaded rows. Model provenance is ghost state, not a new runtime field. |
| Delivered snapshot replaces; accepted next page appends | `table/state.rs:32–50`, `data/mod.rs:126–148,180–205`. Model permits only accepted latest full deliveries; empty represents empty success or failure. One representative same-filter append from one to three rows; stale replies and paging-error mechanics are outside scope. |
| Snapshot sample and row count gate | `app/workspace.rs:563–574`, `table.rs:113–116`, `data/mod.rs:103–105`: reads the existing loaded slice and takes at most 5,000 rows, no refresh flag or total-match check. Missing widget borrow is a no-op and not explicitly modeled. |
| Whole ordered prefix / bytes | `workflows.rs:604–645` (`1fb79e2d4a2fbcd11470781c727f48f197ea3b4c`): header then serialized lines, break at first row exceeding the 2,097,152-byte cap; no skipping or partial write. Symbolic record sizes represent final serialized UTF-8 byte lengths; no serializer correctness proof. |
| Clipboard submission and loaded-only message | `app/workspace.rs:575–594`, `workflows/panel.rs:664–666`: no write call for zero exported rows; positive count calls clipboard and reports all or first N of all **loaded** rows. Status is the computed classification: setting the text in the panel additionally requires a successful widget borrow. It is not confirmation of visible feedback or OS clipboard delivery. |

Two ordinary source behaviors are worth distinguishing. While a different filter is refreshing, Copy Loaded uses the prior loaded page if it still exists. That is consistent with the literal loaded-rows operation, not proof of a bug or of an account/database transition. If the first loaded row by itself exceeds the byte budget, the same zero-count message is shown as for an empty page. The model checks neither current-filter-only export nor differently worded feedback as requirements; whether to change those is a product decision.

Official pinned TLC 1.8.0, one worker, SHA-256 `28db9aefb82351b746c3d87cfab58a9c82ae704ebcc9ee7544b79e68462d6f1b`. Run `java -jar /path/tla2tools.jar -workers 1 -config Good.cfg LoadedClipboard.tla`, and similarly for each control.

| Config | Expected result | Distinct |
| --- | --- | ---: |
| Good | Type, longest complete prefix, bytes, and exact computed receipt pass | 864 |
| SkipOversize | Deliberately skips an oversized middle/leading row; prefix invariant rejects | 27 |
| CopyEmpty | Deliberately calls clipboard for no rows; receipt invariant rejects | 12 |
| CountBeforeBytes | Deliberately uses pre-byte-limit row count; receipt invariant rejects | 18 |
| StopEarly | Rejects an unnecessarily empty/short prefix despite respecting both caps | 15 |
| ByteLimited | Reachability of byte-limited short prefix | 21 |
| RowLimited | Reachability of row-limited full modeled row count | 36 |
| NoRoom | Reachability of a nonempty page with zero copied rows | 18 |
| RefreshPending | Reachability of copying a still-loaded prior filter's rows | 49 |

The last four controls negate reachability and are expected failures, not safety regressions. Bounded single UI action lane, two filters in one database, up to three representative rows, scaled row/byte caps with a caller cap larger than the header; no Makepad/clipboard execution, source refinement, real database export, or file durability.
