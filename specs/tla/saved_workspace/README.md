# Saved-workspace persistence (BACKLOG 16)

Source pinned to fetched AWS Inventory v2 main `7294d32f4685577e08d9d2655b8878f3f43467ed`, `crates/cmdb-ui/src/workflows.rs` (W) and `crates/cmdb-ui/src/workflows/panel.rs` (P).

## Coverage
| Model transition/effect | Rust behavior and bounds |
|---|---|
| Load missing / valid / blocked | P:272–280 initializes once; W:94–130 checks metadata, read, header, records revision; W:131–277 validates decoded input. No cooperative write lock for reads. |
| Edit and blocked guard | W:281–341 updates in-memory workspace before save; W:346–358 suppresses writes when blocked, but does not undo edit; P:413–421 displays persistence failure. |
| Acquire | W:405–423 mkdir/output bounds, separate cooperative lockfile then try_lock. Busy does not bypass; the model omits that stuttering error report. |
| CheckMatch / RejectCAS | W:424–443 rereads under lock, compares full-file 64-bit fingerprint against local snapshot revision (or both absent). CAS mismatch returns AlreadyExists → blocked (W:353–355). |
| WriteTemp / SyncTemp | W:444–461 unique-looking sibling temp with create_new, RAII cleanup and sync_all. |
| Publish | W:462–465 rename then record new revision, lock released when method returns. Model combines these, as concurrent readers seeing new bytes cannot write before lock release. |
| FailBeforeRename | W:424–463 uses fallible I/O; old file unchanged for cooperating writers with replace semantics. W:546–551 cleanup is best effort on normal unwind; process kill can leave temp debris. Generic AlreadyExists, including a temp create collision, can block in production; narrow model represents cleared lock and retriable failure, not the error taxonomy. |

The protocol model abstracts valid complete revisions as fresh bounded integers, two writers, at most two edits each, at most three publications per path. Thus excludes true hash collision/content ABA, non-cooperating writers, path aliasing/filesystem implementation details, concurrency outside the workspace panel, and OS/power-loss durability. Linux local atomic rename is assumed (not shown by TLC); file sync alone does not establish durable directory rename after power loss. No UI build or AWS.

## Source defect: physical-line limit can silently lose valid records
W:131 examines only the first 5,001 physical lines, while W:132–136 only blocks if 5,000 decoded records had already been collected and another iteration runs. W:259 accepts comments and blanks without incrementing decoded count. One header + one valid view A + 4,999 comment lines + one valid view B makes exactly 5,002 physical lines, with two items and well under 2 MiB. Only A is loaded and writes remain enabled. Because W:127–129 fingerprints the full file, the next unrelated save passes CAS; serializer W:361–404 rewrites A and the new state while omitting B. No race, attacker, or corrupt record is required. `WorkspaceLoadLimit` maps the same failure into a header/record/comment prefix plus valid unread record. The scoped Rust regression runs the complete workspace file implementation with only unrelated UI/data and test-tempdir boundaries stubbed; it does not exercise the native UI.

The paired Rust change keeps the 5,001-line cap but checks whether the iterator has an unread tail. If it does, the loaded workspace is marked read-only, and both the panel and direct persistence path refuse rewrites. A permanent regression accepts exactly 5,001 lines, rejects 5,002, and verifies that an unrelated attempted save leaves the original bytes unchanged. The current policy intentionally refuses even extra ignored lines rather than certifying an unread suffix. Secondary source observation: metadata is checked before a separate read (W:95–105, 424–436); a size check on a bounded read of the actual opened file would handle changing-file cases, without representing the current metadata precheck as a hard read bound.

## Run
```sh
java -cp /path/to/tla2tools.jar tlc2.TLC -workers 1 -config good.cfg SavedWorkspace
java -cp /path/to/tla2tools.jar tlc2.TLC -workers 1 -config nocas.cfg SavedWorkspace
java -cp /path/to/tla2tools.jar tlc2.TLC -workers 1 -config torn.cfg SavedWorkspace
java -cp /path/to/tla2tools.jar tlc2.TLC -workers 1 -config limit_known_bad.cfg WorkspaceLoadLimit
java -cp /path/to/tla2tools.jar tlc2.TLC -workers 1 -config limit_reject.cfg WorkspaceLoadLimit
```

## Local candidate
`workspace-tail.patch` preserves the existing byte, record, and 5,001 physical-line limits. After processing at most 5,001 physical lines, it peeks once; if unread content remains and no earlier error has blocked the load, it records the read-only error. The common persistence entry refuses all blocked snapshots before serialization/lock acquisition. The exact-source Rust 1.100 scoped harness uses stubs for unrelated Makepad/data/tempfile boundaries but actual load and filesystem I/O. Baseline reproduced on-disk overwrite and loss of view B; permanent candidate regression fails on baseline and passes on candidate, with existing round-trip also passing. No native UI build.
