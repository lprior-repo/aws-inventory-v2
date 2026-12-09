# Overlay generated-set publication (backlog #39)

This models diagnostic overlay artifacts written by overlay generate, not the active scanner's catalog. The compile path generates policy in memory from source and reviewed inputs (crates/catalog-tool/src/overlay.rs:73–89, overlay/generate.rs:40–48). It does not consume the staged generated TOML files or the report. The model does not show any runtime AWS behavior.

## Source correspondence

| Model action | Current Rust |
|---|---|
| Start | Capture existing generated files and report before generating new output (overlay/generate.rs:26–38; overlay/generate/publish.rs:19–34). |
| Begin and WriteOne | Iterate selected files in deterministic BTreeMap order; construct fixed per-file temporary name, exclusively create it, compare that file to its snapshot, then either leave identical bytes or write and rename (overlay/generate/engine.rs:22–25; overlay/generate/publish.rs:66–71; smithy/fields/publish.rs:29–97). |
| RemoveStale | Iterate stale snapshot entries after generated writes, compare each original, then remove it (overlay/generate/publish.rs:72,82–95). This model compresses the compare and removal for quiet or same-recipe runs; it does not claim a stale-file lock. |
| Report publication | Last per-file publication, after selected files and stale removal; propagates failure without rolling back earlier files (overlay/generate/publish.rs:66–79). |
| Interrupted restart | Failure can return after an earlier file was changed. A fresh invocation starts with a fresh set of observed bytes. Normal helper cleanup happens after returning from the file operation; an abrupt process stop can leave its own marker, and a subsequent create_new reports WriteInProgress (smithy/fields/publish.rs:40–63,114–131). |
| Quiet checker | Check compares the snapshot's file set, each expected file, and report independently (overlay/generate/publish.rs:50–63). It is not a set-level atomic snapshot. |

Binary versions stand for complete bytes; the generated set contains two files, one stale file and one report. A read-only observer can inspect artifacts between model operations, so ArtifactAlwaysCoherent states that every visible tuple is either the entire old generation or the entire new one. ReportLast is weaker: in these fixed-target runs, **the new report** appears only when the rest of its generation is present. The old report during a write is not evidence that old artifact files remain intact.

OverlayPublication checks one publisher, interruption/restart, and a hypothetical atomic publication. OverlayCooperatingWriters fixes two normal writers to byte-identical requested output and proves at least one completes under per-writer weak fairness; the other may receive an ordinary busy or snapshot mismatch error. Concurrent differing target batches, non-atomic snapshot acquisition, directory entry enumeration races, filesystem durability, full platform rename semantics, marker ownership cleanup after crashes, and live compiler behavior are outside the model. The abstract atomic-proposal mode does not implement or recommend an unconditional pointer swap for this repository; first establish whether external artifact consumers need coherent publication.

## TLC

Run from this directory with the repository-recommended TLC JAR, e.g.:

    java -XX:+UseParallelGC -cp /path/to/tla2tools.jar tlc2.TLC -workers 1 -config OverlayPublication.cfg OverlayPublication.tla

For OverlayCooperatingWriters.cfg use OverlayCooperatingWriters.tla; the other configs use OverlayPublication.tla.

| Config suffix | Result | Distinct states (depth) |
|---|---|---|
| OverlayPublication | ReportLast and SuccessComplete pass | 9 (9), complete |
| Torn | Expected ArtifactAlwaysCoherent failure at the first individual write | 4 (4), witness |
| Retry | One interruption between operations without an abandoned marker; a fresh invocation converges | 36 (16), complete |
| AbandonedTemp | Expected NoAbandonedMarker failure after abrupt stop | 5 (4), witness |
| CrashRecovers | Expected conditional liveness failure: restarting without changing abandoned marker state need not recover | 27 (17), complete before temporal verdict |
| AtomicProposal | Hypothetical single publication point passes coherence and progress | 7 (7), complete |
| OverlayCooperatingWriters | ReportLast, SuccessComplete, marker ownership and at least one completion pass | 266 (17), complete |

No Rust or filesystem fault injection was run; these results are model-only. The findings distinguish a reproducible **model** ordering gap from an operational claim.
