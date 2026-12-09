# Generated overlay set publication

Source pin: main `9510bf0874fe4be2d7c1e8935efb0324b6e0b1c1`. `crates/catalog-tool/src/overlay/generate/publish.rs` blob `e4a475ff78001047d613d89474d30e4b94ed22a1`; caller `crates/catalog-tool/src/overlay/generate.rs` blob `1152cd9a32a665ec1ff8dbad658acfccd7f7ae3c`. Queued backlog #39. Unlike single-path compare-and-rename, the set has multiple publication points; unlike IAM artifact installation, this path has no rollback loop.

| Transition | Source and boundary |
|---|---|
| Initial state and mode dispatch | Caller lines 26–37 takes a snapshot before generation; publisher lines 18–47 performs no output-file write in Print or Check. Print output and error are not modeled. On this deliberately stale fixture Check fails (lines 50–63). |
| File1 and File2 | Lines 66–71 publish in generated-file iteration order, one successful per-file operation at a time; `?` returns on the first error. Distinct files with changed bytes represent a two-entry subset. |
| Remove | Lines 72 and 82–96 inspect captured stale names, preserve desired files, and compare current then remove the stale file. Collapsed to one successful stale-file removal or one failure, with no concurrent writer. |
| Report and completion | Lines 73–79 publish the report only after file writes and stale removals report success. Failure from any stage leaves earlier changes applied. |

TLC 1.8.0: `Good.cfg` passes 14 distinct states. The deliberate premature report mutation (`Early.cfg`, exit 12, 5 distinct) breaks ordering. Unchanged-source reachability checks deliberately violate their diagnostic invariants: `Partial.cfg` (10 distinct) reaches a prefix written before a later file fails, `Stale.cfg` (12) reaches both files written with the stale file not removed, and `Report.cfg` (14) reaches a complete file set with the old report left after report publication fails. These results do not make the report a reader-enforced generation marker.

Scope: one writer, two changed desired files, one stale file, and one changed report. Nonwrite Check success is not reachable in this fixed stale fixture. No external file changes, per-file lock interleavings, unlink/check atomicity, filesystem crash durability, untouched files, successful no-op publication, post-publication read, or runtime refinement modeled. The reachability checks are model-only; no operational race or production incident is asserted.
