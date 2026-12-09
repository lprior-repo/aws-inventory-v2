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
Failed/aborted boundary | export/run.rs:55–64,107–129; export/files.rs:120–151

Pinned TLC ee917f6, three illustrative pages: baseline 185 generated/65 distinct, no violation; tail mutation WriterTracksCursor fails at 24 distinct (retaining untrusted tail); overwrite mutation NoOverwrite fails at 50 distinct. Re-run: java -jar tla2tools.jar -workers 1 -config CONFIG ExportCheckpoint.tla, choosing the named cfg.

A matching checkpoint abstracts size, version, output identity, query, catalog/contract, projection, prefix digest and cursor checks. Rejected validation has no accepted transition. The hash itself is not modeled. Crashes mean process stops, not power loss. Temp checkpoint creation, rename and sync are collapsed into Save; before/after process stop observes old/new record. Last-page completion can resume directly into Ready. Fresh Snapshot staging uses an independent path; multiple snapshots/parallel staging are outside the bound. No AWS, database, Rust build, or OS crash test was run.

## Source observations
1. A process stop before the first live checkpoint can leave .partial with no checkpoint. Fresh Live uses create_new and rejects it; resume requires checkpoint metadata first. Operational recovery boundary, not a no-overwrite violation.
2. A stop/error after the hard link can leave visible final output plus residual staging/checkpoint. After link, directory sync/cleanup error is Published, not rolled back; both fresh and resume require output absence. Do not promise unattended residual cleanup.
3. Snapshot rejects resume and uses per-invocation TempPath. RAII handles ordinary drop; hard process stop may leave staging. Live does not promise account-consistent data (run.rs:158–164,189–223).

## Other inventory-read machines observed: source slices only
- NativeSnapshot ownership/deadline: native.rs:80–95,139–226. The Option transaction is taken in each awaited operation and restored on ordinary completion; expiry consumes it, finish is consuming, and cancellation after take can leave it exhausted. SQL begin/finish: pg.rs:85–103 and pg/snapshot.rs:15–18. Separate open/borrowed/restored/expired/finished model suggested.
- Query/cursor compatibility: query.rs:36–89, cursor.rs:24–75,83–134, reader.rs:117–143,170–184,203–230. Query fingerprint, contract and optional snapshot nonce gate cursor advancement. Include mode/query/catalog mismatch negative controls; cursor validity alone is not cross-page consistency.
- Row/page budgets and matched detail: pg/native/scan.rs:14–69, pg/native/batch.rs:6–53, export/run.rs:266–302. Header page bounded by row/byte counts; detail rejects key/hash/cardinality/budget mismatches. Verify failure cannot advance durable cursor.
- Coverage/freshness: native.rs:97–130, pg/freshness.rs:80–117,160–200. Storage counters/outcomes project to typed reader states; keep completeness and freshness separate from absent/deleted resources. Not full read-route certification.
