# Snapshot export publication: dropping the caller is not aborting the publisher

This bounded model starts at EOF of a fresh Snapshot export, at source
`81e736a3376f11e06fa77967969cee9bdac4772c`. Unlike
[SnapshotTempOwner](../snapshot_temp_owner/README.md), this separates caller
receipts and publication visibility for four terminal outcomes. It does not
model a second invocation or staging creation. The staged file is
owned by the export future until that future dispatches a blocking publication task.
After dispatch, dropping that caller detaches its await; the blocking task still
owns both the staging path and output lock. A caller can therefore disappear
before output becomes visible, then see the complete output on a subsequent
filesystem inspection. This is not the Live checkpoint/resume state machine.

| Model step | Production operation |
|---|---|
| Eof, Finish, Sync | `crates/inventory-read/src/export/run.rs:216–229` and `export/writer.rs:175–179`: mark EOF, finish the native snapshot, synchronize staged bytes. |
| Abort before Dispatch | `export/run.rs:50–64,228–229`: cancellation/error before publication cannot hand off a publisher. Drop cleans the snapshot temp path; explicit discard has a separate cleanup-error result. The model assumes successful cleanup. |
| Dispatch | `export/files.rs:94–100`: `spawn_blocking` moves Paths and Lock into the task before the caller awaits its JoinHandle. |
| DropWaiter | `export/files.rs:97–99`: dropping the await does not abort the blocking task. In the model the observer disappears, not the owner. |
| Link | `export/files.rs:102–118`: non-replacing hard-link, or a failure with no name produced by this publisher. A competing file already present is not modeled as its output. The modeled link-failure row assumes staging cleanup succeeded; it omits the combined link/cleanup error and may not be used as a guarantee of absence. |
| Settle | `export/files.rs:119–136`: sync the directory, close staging, sync directory again. A post-link failure can be returned despite a visible output name. The first directory-sync error explicitly retains staging; a later cleanup error can leave or remove it, and an error in the last sync follows removal. |

With fair Link and Settle steps, a dropped waiter does not prevent a queued
publication attempt; this does not guarantee hard-link success. No filesystem
power loss/crash durability, process termination, runtime-wide shutdown races,
long-running filesystem operation, or successful cleanup after failed unlink
is asserted. There is no PostgreSQL test or whole-reader proof here.

`TLA2TOOLS_JAR=... VERUS_BIN=... moon run :formal-snapshot-publication --force` checks all 21 distinct TLC
states (select isolated Rust 1.100.1 with `VERUS_RUSTUP_HOME`), named skip-sync and cancellation mutants, and compares eight terminal
rows from the actual TLC state graph with a compiled Verus receipt function. Its
false-ack mutant fails the named Verus postcondition. Verus proves only the
separate receipt function, not the Tokio scheduler or SQL reader.

The checker rejects changes to five exact reviewed source fragments before
running the tools. This is a review freshness check, not an extraction of
Tokio/filesystem semantics. The eight rows compare the bounded TLA+ outcomes
to the independently implemented Verus receipt function. A separate reduced
native fixture on the exact Paths implementation witnessed only the successful
detached publication (staging and lock retained before release, complete bytes
and observably reacquirable lock after release); the full inventory-read
Writer regression was not run or included in this proof-only change.
