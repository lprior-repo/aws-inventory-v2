# Saved-filter edit and persistence feedback
Scope: AWS Inventory v2 main `83d21e3e7ab991a0cbb44912f26ee8482a15e60a` after the partial-load guard. Complements `../saved_workspace`: that model focuses on cooperative CAS/temp-file publication; this one focuses on the synchronous edit-to-feedback boundary, not the filesystem protocol.

| Model | Source anchor |
| --- | --- |
| `Init`: writable empty workspace or a blocked loaded projection with a visible error | `crates/cmdb-ui/src/workflows.rs` blob `1fb79e2d4a2fbcd11470781c727f48f197ea3b4c`, lines 94–130 (observed state), 278–285 (unread tail guard). The partial source's retained prefix is abstracted to zero tracked items. |
| Changed save updates in-memory view and generation before any I/O; the same trimmed name and equal Filter value return early | Same file lines 287–302. One item is one symbolic filter-value identity; the model assumes distinct new names and no filter overwrites. |
| Ordinary failure retains edit and error; conflict makes future saves skip writes | Same file lines 352–371 and 444–455. The model summarizes read/write failures before a successful rename and uses a generic conflict class for `AlreadyExists`; this can include a temp file already existing as well as revision mismatch. It does not derive the filesystem error class. |
| Later changed successful edit stores the *whole* local snapshot and clears the error | Same file lines 356–358, 373–415, 475–477. `stored` records modeled filters confirmed by the current process; we do not simulate another process modifying disk after receipt. |
| Save Current Filter clears input and shows success only when no storage error remains; storage error takes precedence in the UI | `crates/cmdb-ui/src/workflows/panel.rs` blob `dc9345ad8903b7c14b5e02f79e7fdf42924924cd`, lines 413–421 and 578–591. `reply` represents positive feedback for the current action, not the hidden persisted `status_text` field. |

TLC 1.8.0, one worker, official jar SHA `28db9aefb82351b746c3d87cfab58a9c82ae704ebcc9ee7544b79e68462d6f1b`. Run from this directory: `java -jar /path/tla2tools.jar -workers 1 -config Good.cfg WorkspaceEditReceipt.tla`; select individual configs for witnesses.

| Config | Expected outcome | Distinct states |
| --- | --- | ---: |
| `Good` | All four invariants pass | 48 |
| `FalseSaved` | Altered UI disposition falsely says saved after failure | 5 |
| `OrdinaryEdit` | Reach edited RAM plus ordinary failure and unchanged stored filters | 5 |
| `ConflictEdit` | Reach edited RAM and blocked retry with conflict visible | 7 |
| `IdenticalRetry` | Reach repeat of an identical, still-unpersisted value; it is an early return, not another write attempt | 20 |
| `WholeSnapshot` | Reach a different later successful edit that stores both filters after the first save hit an ordinary error | 17 |

The last four are intentional inverse reachability checks, not claims of newly discovered bugs. The identical-input retry behavior is a possible UX decision for later work, not a policy recommendation. Assumptions: one panel instance; two distinct names; valid names and content; bounded generations below saturation; synchronous handlers atomized at the receipt boundary. No restart, fault-class completeness, power-loss durability, real filesystem, GUI execution, or Rust refinement proof.
