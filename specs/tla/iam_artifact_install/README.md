# IAM artifact installation and rollback

Source: `crates/catalog-tool/src/iam_policy.rs`, blob `9b28036dff9a936097f37e69a3e471f87e90dba8` at AWS Inventory v2 main `9510bf0874fe4be2d7c1e8935efb0324b6e0b1c1`.

| Transition | Rust correspondence |
| --- | --- |
| Init | 333–338: base policy, sensitive policy, role template and gaps report, in fixed order. Each destination may already exist or be absent. |
| StageOne / StageFailure | 339–344 and 373–405: all writes first stage fresh contents and capture an original or its absence; staging errors never rename a live output. Staging failure includes metadata, open, copy and sync errors. Staged temporary files/directories are outside this destination-content invariant. |
| PublishOne / PublicationFailure | 408–410 and 426–433: consecutive per-file renames; first failed rename transfers to rollback of the successfully installed prefix. Completion publishes all four. |
| RollbackOne | 411–424: reverse order, restoring old files by backup rename or removing previously absent outputs. Individual rollback errors are accumulated and do not stop attempting remaining files. |
| Interrupted | Environmental process termination between abstract steps, with no resumption/rollback promised by this caller. Not an explicit Rust cancellation hook. |

Assumptions: one caller, fixed destinations, no other reader/writer effects counted, each individual rename/delete either changes the path or errors without changing it, no crash durability guarantee, no pinning of external file state. The transient destination tuple does not commit atomically as a set; success and fully successful rollback are terminal claims only. Permission/metadata equality, tempfile cleanup outcomes, concurrent trees, filesystem recovery and Print/Check are out of model. Existing real Rust rollback tests are at lines 440–465 and following; this model does not prove executable refinement.

Run TLC on the module using one of the four provided configs. With official TLC 1.8.0:

- `Good.cfg`: 640 distinct states, all terminal safety checks passed including all 16 preexisting-file shapes.
- `SkipRestore.cfg`: faulty no-op rollback violates `CleanFailureRestores`, expected exit 12 (308 distinct discovered).
- `CrashWitness.cfg`: real modeled interruption between renames reaches a mixed generation, expected violation of intentionally stronger `NoInterruptedMixedGeneration`, exit 12 (259 distinct discovered).
- `RollbackFailureWitness.cfg`: real modeled restore failure reaches a nonempty reported rollback-error set, expected violation of intentionally stronger `NoRollbackFailure`, exit 12 (308 distinct discovered).
