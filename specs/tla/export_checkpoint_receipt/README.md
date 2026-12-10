# Live export: the named checkpoint can advance before persistence returns success

The existing ExportCheckpoint model collapses checkpoint temp writes, rename and directory synchronization into Save. This refinement starts at one already-admitted Live export, after a later page was written and its native read transaction finished, with one earlier published checkpoint still available. It distinguishes whether a process can find the new checkpoint by name from whether the call to persist it returns success. The phase numbers 1 and 2 stand for exact old and new cursor/byte/hash/row tuples, not byte lengths. Scope is a single writer, one checkpoint advance, sequential stop/error and restart on a running OS.

| Model transition | Production boundary |
|---|---|
| Init | `crates/inventory-read/src/export/run.rs:207–220`: append rows, set next/completion in memory, finish the page's database transaction before attempting a live checkpoint. |
| SyncData | `export/run.rs:242–262`: synchronize staged data before publishing a cursor/length/hash. Temp creation follows `export/checkpoint.rs:80–85`; serialization, size validation and open are abstracted in this transition. |
| Flush, SyncTemp | `export/checkpoint.rs:86–87,100–104`: write, explicitly flush deferred file errors, then sync the temp file. |
| Rename, SyncDir, Success | `export/checkpoint.rs:88–96`: rename onto the named checkpoint, sync the directory, then return success. |
| Fail | `export/checkpoint.rs:89–96`: a directory sync failure after rename reports error and cleans the *temporary* pathname, not the renamed checkpoint. Earlier modeled ordinary failures leave the previous named checkpoint. Temp cleanup is represented only by its success path. |
| Restart | `export/run.rs:83–96`, `export/checkpoint.rs:32–72`, `export/writer.rs:67–109`: on a successful matching Live resume, read the named checkpoint, validate/rehash its prefix, truncate bytes beyond it, and restore the cursor. The model assumes contract/query/catalog match, no final output yet, and successful, uncancelled I/O. |

A restart on the running OS may recover the new valid cursor after the previous attempt reported an error: rename already changed the name, despite the missing directory sync acknowledgement. Conversely, after a modeled failure before rename, a successful matching resume can restore the prior cursor and truncate the staged tail. The two witnesses establish reachability, not guaranteed recovery. The later Live failure path leaves the partial file and checkpoint (run.rs:55–64); initial-header failure cleanup (run.rs:107–118) is a different path outside this model. This says nothing about what survives machine power loss, directory crash persistence, concurrent or hostile writers, checkpointer corruption, failed temp cleanup, or final artifact publication. It does not duplicate snapshot temp ownership or final publication receipt models, and makes no behavioral change.

## TLC 1.8.0 evidence

Run any row with `java -jar tla2tools.jar -workers 1 -config <config> ExportCheckpointReceipt`. Finite terminal states are intended; deadlock reporting is disabled. The failure cases below intentionally falsify their listed invariant.

| Configuration | Expected and observed result | Distinct states |
|---|---|---:|
| Source | All invariants pass | 15 |
| SkipData | AdvertisedDataSynced violation | 16 |
| SkipFlush | AdvertisedTempFlushed violation | 10 |
| EarlySuccess | SuccessRequiresDirSync violation | 13 |
| ReachOld | NoFailedOldResume violation | 6 |
| ReachNew | NoFailedNewResume violation | 15 |
| ReachSuccess | NoSuccess violation | 14 |
