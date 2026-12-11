# Fresh Snapshot staging ownership (separate from Live checkpoints)

Source pinned at `9510bf0874fe4be2d7c1e8935efb0324b6e0b1c1`.
The existing ExportCheckpoint model covers Live's fixed partial path, cursor
checkpoints, and link/sync ordering. This model instead tracks **two fresh
Snapshot invocations, one requested destination, and two independent
temporary paths**. It covers owned staging before publication, including a
detached creator and a restarted exporter. It does not extend a resume
contract; Snapshot resume is rejected by `export.rs:64–68`.

| Model step | Source in `crates/inventory-read/src/` |
| --- | --- |
| Admit, reserve a canonical output and open its cooperative lock | `export/run.rs:27–48`, `export/files.rs:21–44,80–92,174–179` |
| Create/Receive: temporary file initially owned by blocking job; on success transfer File + TempPath to waiter | `export/files.rs:54–77`, `export/writer.rs:29–32,47–58` |
| DropCreator/JobCleanup: release output lock with dropped waiter; allow the creation task to finish and discard only its own temporary path | `export/run.rs:28–48`, `export/files.rs:66–76` |
| AbortWriting: unsuccessful ordinary Snapshot path does not publish; explicit discard or TempPath destructor | `export/run.rs:49–64,107–129`, `export/files.rs:143–151,159–166` |
| Seal: only after complete paging, snapshot finish, writer flush/sync, cancellation checks | `export/writer.rs:116–178`, `export/run.rs:187–229,49–54` |
| HandoffSealed/DropPublishWaiter: blocking publisher takes both Paths and lock; dropping waiter does not take either back | `export/run.rs:55–59`, `export/files.rs:94–102` |
| Finalize: reduce several link/distinct cleanup outcomes to an output absent/present boundary | `export/files.rs:102–136` |
| ProcessStop: a hard process stop while holding TempPath skips drop; a later **fresh** attempt still uses a new path | environmental fault boundary over `export/files.rs:68–77` and the unique path selection; not a recovery routine |

Official TLC 1.8.0, SHA-256 `28db9aefb82351b746c3d87cfab58a9c82ae704ebcc9ee7544b79e68462d6f1b`.
Run each file from this directory using `java -Xmx192m -jar /path/tla2tools.jar -workers 1 -config CONFIG SnapshotTempOwner.tla`.

| Config | Outcome / distinct states |
| --- | --- |
| `SnapshotTempOwner.cfg` | Both invariants passed, 95 |
| `_shared.cfg` | Expected LiveOwnsTemp violation, 58 |
| `_lock.cfg` | Expected ActiveOwnsLock violation, 41 |
| `_unsealed.cfg` | Expected LiveOwnsTemp violation, 17 |
| `_reach_overlap.cfg` | Reachability witness: detached creation job with a temporary file while the newer invocation writes, 43 |
| `_reach_orphan.cfg` | Reachability witness: later invocation can publish while an earlier orphan remains, 91 |

The shared-path mutant abstracts ownership aliasing by letting detached
cleanup erase temporary state belonging to the newer writer. The other
mutants simulate dropping the publisher lock before its worker finishes and
starting publication without successful sealing. Reachability configs negate
a modeled condition to check that it is possible, not that it is unsafe.
`Seal` abstracts success of the complete bounded writer and SQL finish, not
specific byte, row, hash, or SQL transactional semantics. Pre-creation
errors/cancellation while opening the SQL snapshot can exit without a
temporary file; grouped into admission/drop here. Explicit discard errors
and partial link durability outcomes are not classified here. Hard stop is
not modeled as power loss, and the positive does not guarantee later cleanup
of orphan files. Distinct paths and TempPath deletion semantics are
environment assumptions; no native filesystem/SQL proof or runtime change.

## Retry admission order

Run `moon run :formal-snapshot-retry-admission --force` with the pinned TLC
1.8.0 jar in `TLA2TOOLS_JAR`. The checker requires the normal 163-state
refinement, both intentional check-first violations, and both reachability
witnesses. These model admission and publication events, not operating-system
locks, durability or arbitrary external writers. The separate Rust export test
exercises the real lock-before-absence helper on a temporary directory.
