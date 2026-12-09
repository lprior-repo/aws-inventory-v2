# Package archive receipt and two-file publication

Source pin: `4dab443bcd953d2a62a06a56b15ee74096411831`. This model
covers one packaging call, two input files, and one previously existing
manifest/archive pair. It is separate from catalog bootstrap: the packager
captures file payloads, writes its root manifest, builds and rewinds a
temporary ZIP, prepares a receipt, then installs the ZIP.

| Model step | Rust correspondence |
| --- | --- |
| `Read(f)` | `crates/catalog-tool/src/package.rs:80–121` walks and sorts paths, reads each payload into memory, records its mode, and rejects an observed per-file metadata stamp change. The abstraction uses stable reads at each boundary; it does not model the stamp itself or assert a whole-tree snapshot. Either modeled file may be first, standing for the sort order fixed by a particular pair of names. |
| `InstallManifest` | `package.rs:63–72,143–152` derives manifest from captured payloads, then publishes it at the root before opening the archive write. A vector stands for the manifest's recorded digests. |
| `WriteTemp` | `package.rs:73–75` passes the same payload and manifest to `package/archive.rs:25–50`; entries and manifest are written and the ZIP writer is finished before verification. |
| `Verify` | `package/archive.rs:66–107` rewinds the same open temporary ZIP, checks exact entry count, checks each captured payload's mode and SHA-256, and checks exact manifest bytes. Vector equality abstracts those successful checks, not the ZIP or digest implementation. |
| `Receipt` | `package.rs:76,164–183` computes the temporary archive's digest, lengths and path. This is internal receipt preparation, not a result visible to the caller. |
| `Publish` | `package/destination.rs:5–19` flushes, persists, and only then returns the prepared value. `package.rs:51–55` prints the returned receipt afterwards; stdout errors/panics are not modeled. |
| `Fail` | The fallible steps propagate errors without rolling back the earlier root manifest. With no competing writers and persistence not having succeeded, the previous ZIP remains while the new root manifest may already be installed. |

Publication is modeled as separate successful path replacements. No cross-path
atomicity, crash durability, manifest discovery or path validation behavior,
concurrent packager, ZIP format guarantee, source-read stamp precision, or hash
security proof is claimed. `Change` models legitimate edits **between** reads,
not an in-read write or a file/directory substitution. One observed capture
can combine versions from different times while its emitted ZIP is internally
consistent. This is not a defect relative to the package receipt's current scope.

TLC 1.8.0, one worker; depth counts the initial state as 1:

| Configuration | Result | Distinct states seen |
| --- | --- | ---: |
| `Normal` | Pass | 71 |
| `SuccessReach` | `NeverSuccess` witness, depth 8 | 60 |
| `PartialPublishReach` | `NeverFailedAfterManifest` witness, depth 5 | 31 |
| `AfterHashFailureReach` | `NeverFailedAfterHash` witness, depth 8 | 61 |
| `MixedCaptureReach` | `NeverMixedCapture` witness, depth 9 | 66 |
| `RereadMutation` | `TempFromCapture` violation, depth 6 | 36 |
| `UnverifiedMutation` | `SuccessHasVerifiedPersist` violation, depth 8 | 71 |
| `PrematureReceiptMutation` | `SuccessHasVerifiedPersist` violation, depth 8 | 61 |

The reach configurations assert deliberately stronger properties to establish
nonvacuity and show the failure boundaries. The mutation configurations change
one protocol choice; they do not claim that production Rust follows the
mutated branch. No production artifact was generated or modified.

`persisted` records successful publication independently of byte equality. In the equal-bytes fixture, only the explicit publication step establishes success. The early-replace fault changes the destination on a failure to exercise archive retention; it is not a reachable source transition.
