# Backlog #21: native export checkpoint, recovery and publication
Pinned 7294d32f4685577e08d9d2655b8878f3f43467ed. Complements export/tests.rs:9–166. One cooperative exporter and one output identity; another destination creator can win before Link.

Transition | Rust source under crates/inventory-read/src/
--- | ---
Start/lock and mode policy | export.rs:56–70; export/run.rs:27–48,98–121; export/files.rs:54–92; export/writer.rs:29–58
Resume validates checkpoint and truncates tail | export/run.rs:83–96; export/checkpoint.rs:32–72; export/writer.rs:61–109
Append, SyncData, Save | export/run.rs:146–174,178–229,242–264; export/writer.rs:116–178; export/checkpoint.rs:75–104
BeginPublish and no caller interruption | export/run.rs:49–64; export/files.rs:94–100
Link/no overwrite, then link directory durability | export/files.rs:102–125
Unstage, Clean and success after final directory sync | export/files.rs:126–136
Worker I/O failure after link vs caller drop | export/files.rs:94–136; export/run.rs:55–64
Pre-handoff abort vs hard process stop | export/run.rs:27–63,107–129; export/files.rs:94–102,143–151

Pinned TLC ee917f6, three illustrative pages. Re-run: java -jar tla2tools.jar -workers 1 -config CONFIG ExportCheckpoint.tla.

| Config | Result |
| --- | --- |
| ExportCheckpoint.cfg | 266 generated, 148 distinct, no violation |
| ExportCheckpoint_tail.cfg | expected WriterTracksCursor failure, 30 distinct before stop |
| ExportCheckpoint_overwrite.cfg | expected NoOverwrite failure, 73 distinct before stop |
| ExportCheckpoint_reach_detached.cfg | expected NoDetachedCompletion failure, 130 distinct before stop |
| ExportCheckpoint_reach_io_error.cfg | expected NoWorkerErrorAfterLink failure, 68 distinct before stop |
| ExportCheckpoint_reach_hard_stop.cfg | expected NoHardStopAfterLink failure, 69 distinct before stop |
| ExportCheckpoint_abort_on_drop.cfg | expected WaiterDropPreservesPublication failure, 59 distinct before stop |

The three reachability configurations deliberately negate witnesses, not expected safety checks. The abort-on-drop mutant checks the protection separately.
The detached witness drops the waiter in Publishing **before** Link, then
the blocking worker links the output, syncs the directory, cleans staging
and completes the final directory sync. At the end the output is durable,
the lock is released, and no successful receipt was delivered. During
the handoff a caller drop changes only waiter/ghost state; it can neither
release the lock nor retract the published output. Separate worker I/O
errors and hard process stop can independently interrupt an active
publication. Under weak fairness a detached worker eventually terminates
the publication phase; this is not a guarantee of successful completion
on those worker-error/stop traces.

A matching checkpoint abstracts size, version, output identity, query, catalog/contract, projection, prefix digest and cursor checks. Rejected validation has no accepted transition. The hash itself is not modeled. Crashes mean process stops, not power loss. Temp checkpoint creation, rename and sync are collapsed into Save; before/after process stop observes old/new record. Last-page completion can resume directly into Ready. Fresh Snapshot staging uses an independent path; multiple snapshots/parallel staging are outside the bound. No AWS, database, or OS crash test was run. A separate cloud Linux filesystem probe built the actual paths/lock/publisher code with a test barrier at the blocking closure entry and a minimal error-type adapter. Aborting the observed waiter kept the lock held until release of the barrier; the publisher then returned, produced the exact expected bytes and digest, removed both staging files, and allowed the lock to reopen. The probe isolates the handoff and was not a native end-to-end export or a permanent Rust test in this model PR.

## Source observations
1. A process stop before the first live checkpoint can leave .partial with no checkpoint. Fresh Live uses create_new and rejects it; resume requires checkpoint metadata first. Operational recovery boundary, not a no-overwrite violation.
2. A stop/error after the hard link can leave visible final output plus residual staging/checkpoint. After link, directory sync/cleanup error is Published, not rolled back; both fresh and resume require output absence. Do not promise unattended residual cleanup.
3. Snapshot rejects resume and uses per-invocation TempPath. RAII handles ordinary drop; hard process stop may leave staging. Live does not promise account-consistent data (run.rs:158–164,189–223).

## Other inventory-read machines observed: source slices only
- NativeSnapshot ownership/deadline: native.rs:80–95,139–226. The Option transaction is taken in each awaited operation and restored on ordinary completion; expiry consumes it, finish is consuming, and cancellation after take can leave it exhausted. SQL begin/finish: pg.rs:85–103 and pg/snapshot.rs:15–18. Separate open/borrowed/restored/expired/finished model suggested.
- Query/cursor compatibility: query.rs:36–89, cursor.rs:24–75,83–134, reader.rs:117–143,170–184,203–230. Query fingerprint, contract and optional snapshot nonce gate cursor advancement. Include mode/query/catalog mismatch negative controls; cursor validity alone is not cross-page consistency.
- Row/page budgets and matched detail: pg/native/scan.rs:14–69, pg/native/batch.rs:6–53, export/run.rs:266–302. Header page bounded by row/byte counts; detail rejects key/hash/cardinality/budget mismatches. Verify failure cannot advance durable cursor.
- Coverage/freshness: native.rs:97–130, pg/freshness.rs:80–117,160–200. Storage counters/outcomes project to typed reader states; keep completeness and freshness separate from absent/deleted resources. Not full read-route certification.
