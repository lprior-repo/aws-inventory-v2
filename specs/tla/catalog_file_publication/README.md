# Single-file catalog compare-and-rename

Backlog #19. Source pin: `4dab443bcd953d2a62a06a56b15ee74096411831`. This bounded model checks one destination and two cooperating calls to the shared helper. It does not replace [#39](../overlay_publication/README.md), which models the order and consistency of a set of files.

| Model step | Rust correspondence and boundary |
| --- | --- |
| `Sample` | The caller prepares the original snapshot before publishing. For field IDs, `crates/catalog-tool/src/smithy/fields.rs:100–117` reads and extends the registry while retaining the original bytes. The kind/overlay/binary writers also pass their own snapshots into the shared helper. |
| `Acquire` / `Busy` | `crates/catalog-tool/src/smithy/fields/publish.rs:35–64` checks candidate size, finds/creates the parent, and uses exclusive `create_new` on the sibling temporary file. Existing temporary state means `WriteInProgress`: the nonowner does not reach cleanup. |
| `Compare` | Lines 43–47, 73–85 and 100–111: while owning the temporary file, reread bounded destination bytes. Differences return `RegistryChanged` even if the candidate equals the stale snapshot. An unchanged result is possible only after the fresh snapshot comparison passes and the candidate equals the original. The changed-success branch combines successful comparison with a successful `write_all` from lines 88–95 before entering `Written`. |
| `Rename` | Lines 94–97 and 114–117: after a complete buffered write, successful rename installs the candidate and consumes the sibling name. Publication is not refused just because a later cooperative caller sampled before this rename; that caller must compare again under its own lock. |
| `Finish` | Lines 44–47, 114–131: compare or write/rename failure and unchanged success clean up only the caller's owned temporary file; cleanup failure can keep that marker. The combined publication/cleanup error applies only when an original error exists; unchanged cleanup failure returns its own I/O error, both represented by `CleanupFailed`. |
| `Crash` then `Busy` | An abrupt stop before successful rename can skip the ordinary cleanup in lines 46–47, 114–131. A subsequent in-scope writer sees the surviving marker and cannot acquire it through this helper. There is no modeled automatic orphan recovery. |

`ExclusiveTempOwnership` checks that exactly the active lock-owning phase holds its marker. `NoStaleRename` checks on each modeled successful rename that the writer's original bytes still match the immediately previous destination. `UnchangedOnlyAfterMatchingSnapshot` is asserted only in the lock-owned `Unchanged` phase, not after cleanup when another writer may publish. Snapshot equality is byte equality, not a change counter; no claim that equal bytes prove no intervening rename. The normal model assumes cooperative writers and replacement semantics for successful same-directory rename. No bypassing writers, filesystem durability/power-loss, detailed error values, concurrent directory substitution, multi-file transactions, or full unbounded refinement is checked. Pre-lock validation/open failures terminate without ownership and are abstracted away; post-lock I/O errors are overapproximated by `Finish`. Process termination is modeled before rename only. Each writer makes one attempt, with an orphan observed by the other call.

Run TLC with the official v1.8.0 JAR (SHA256 `28db9aefb82351b746c3d87cfab58a9c82ae704ebcc9ee7544b79e68462d6f1b`) and one worker:

| Config | Observed |
| --- | --- |
| `CatalogFilePublication.cfg` | Completed: 492 generated, 280 distinct, no errors. |
| `CatalogFilePublicationStaleNegative.cfg` | Expected `NoStaleRename` failure at 278 distinct when snapshot mismatch rejection is removed. |
| `CatalogFilePublicationOrphanReach.cfg` | Expected reachability witness at 117 distinct: pre-rename crash retains the marker, a later writer is busy. It is not an invariant the implementation claims. |
| `CatalogFilePublicationNoOpReach.cfg` | Expected `MatchingNoOpUnreachable` failure at depth 4, proving the unchanged branch is reachable. |
| Temporary equality-first mutation | Move the candidate-equality branch in `Compare` ahead of the stale check (keep `AllowStaleRename = FALSE`). The normal config now fails `UnchangedOnlyAfterMatchingSnapshot` at depth 8 (222 distinct states examined); `NoStaleRename` does not detect this wrong no-op result. |

Existing Rust tests in `smithy/fields/publish/tests.rs` cover stale snapshot, failed rename cleanup, combined error, oversized current bytes, unchanged and successful publication. The added `stale_snapshot_equality_does_not_report_success` test reads real files and requires the exact `RegistryChanged` path, the winning bytes and removal of its own marker. Run it locally with `cargo test --locked -p catalog-tool stale_snapshot_equality_does_not_report_success`. A scoped Rust harness ran the exact shared implementation and new test body against a real temporary directory; moving equality ahead of comparison in the helper made the test report `Ok(())` instead of `RegistryChanged`. No full crate, Verus, filesystem crash or Rust/TLA+ trace refinement proof is claimed.
