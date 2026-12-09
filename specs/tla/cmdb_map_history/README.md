# CMDB map navigation history
Source: AWS Inventory v2 main `9510bf0874fe4be2d7c1e8935efb0324b6e0b1c1`. This model covers the UI-owned undo deque and selection submit result. It does not model worker revision admission, asynchronous graph data delivery, or topology path/impact report lifetimes.

| Transition | Source mapping |
| --- | --- |
| GraphClick | `crates/cmdb-ui/src/app/actions.rs:284–292` dispatches an existing graph-node click. `app/frame_harness.rs:14–39` finds the row and records the distinct previous selection only when selection commits; removes the oldest at 32. `app/requests.rs:90–129` submits an expansion on explicit exploration; `table/state.rs:23–34` commits selection only on successful enqueue, `data/mod.rs:307–319` rejects same-key changes. |
| RestoreRow | `app/requests.rs:90–108` permits ordinary row selection while a topology graph is visible without issuing an expansion; unlike graph-click dispatch it does not push an undo entry. |
| Back | `app/actions.rs:13–29` handles Back while the Graph tab is active and there is no topology overlay. Pop newest; when it names the selected row, consume it without an expansion. Otherwise restore a failed submission to the newest position. |
| BlankClick | `app/actions.rs:293–307` clears the current ordinary graph selection and requests worker invalidation, not history eviction; `data/mod.rs:321–326` clears selection and graph. |
| Filter | `app/requests.rs:32–59` clears history only after accepted refresh; a rejection restores accepted filter controls. `table/state.rs:3–19`, `data/mod.rs:328–334` leave selection alone at this immediate boundary, not necessarily after subsequent data delivery. |
| NewDatabase | `app/actions.rs:192–211`: a database identity change clears the deque and topology reports before installing the new worker. |
| ToggleOverlay | Abstracts availability returned by `app/workspace.rs:16–23` and only changes the eligibility of Back and no-enqueue row restore. |

The model assumes one UI event step at a time in the Graph view, three available row identities and cap 2 (production cap is 32). Missing target rows or rejected/shutdown commands are represented by stutter or unsuccessful submit. Same-key comparison, current selection or its absence, history order, accepted/rejected submits, and map overlay availability are retained. Worker lifecycle, refresh results that may later change selection, real queue/DB identity, navigation out of Graph view, clipboard, and GUI interactions are intentionally omitted. Context-change paths are separate abstract actions; changing database may initiate later asynchronous refreshes not represented here. This model is not whole-source refinement and presents no additional production defect.

TLC 1.8.0 official JAR SHA-256 `28db9aefb82351b746c3d87cfab58a9c82ae704ebcc9ee7544b79e68462d6f1b`, single worker. `Normal.cfg` passed with 43,735 generated / 3,497 distinct and no remaining queue. Controls intentionally fail:

| Configuration | Invariant caught | Distinct states seen |
| --- | --- | ---: |
| PushRejected | RejectionPreservesHistory | 3 |
| LoseBack | RejectionPreservesHistory | 15 |
| ClearRejected | RejectionPreservesHistory | 16 |
| KeepOverflow | BoundedHistory | 58 |
| WrongEviction | AcceptedPushKeepsNewest | 58 |
| NeverEvicts | oldest-eviction reachable | 58 |
| NeverSelfBack | no-expansion self-Back reachable | 346 |
| NeverRestoredWithHistory | ordinary restore with history reachable | 92 |
| NeverBlankWithHistory | clearing current selection with nonempty history reachable | 21 |
