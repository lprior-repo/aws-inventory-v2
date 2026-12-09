# Catalog bootstrap receipt versus build admission

Source pin: `83d21e3e7ab991a0cbb44912f26ee8482a15e60a`. This is
one bootstrap invocation on one root with stable inputs, optionally beginning
with an older coherent set, plus one observing Cargo build. It separates a
successful bootstrap receipt from presence of the binary catalog on disk. It
does not change Rust behavior.

| Model action | Source correspondence |
| --- | --- |
| `Verify → Prefix` | `crates/harness/src/catalog/bootstrap.rs:14–18,55–74` checks the model Git link and that the model checkout is clean before generation. |
| `Prefix → Compile` | Bootstrap lines 23–42 run ordered generation through coverage. The model collapses those successful stages to one prefix; it does not model individual prefix writes. |
| `Compile → Relations → Iam` | `crates/catalog-tool/src/smithy/compile.rs:112–138` verifies the source pin, validates or publishes the current binary bytes, then publishes the relations report (report.rs:50–56). These are separate effects inside one bootstrap stage. The binary publisher can reuse identical cached bytes (smithy/fields/publish.rs:43–47,66–76,114–120). |
| `Iam → Lock` | Bootstrap lines 43–52 call source catalog compilation and then publish the read-only IAM policy; `Lock` is after those steps have succeeded. |
| `Lock → Hash → Manifest → Done` | `crates/catalog-tool/src/manifest.rs:48–62,87–124,133–147` publishes `models.lock` before collecting and hashing files, then publishes the manifest. Requiring the new lock in `HashCurrent` represents this order, not a claim that the lock file is hashed. Bootstrap lines 17–20 report success only after the manifest stage returns. |
| `Fail` | Bootstrap `?` propagation and stage wrapper (lines 14–52,90–98). The representative previously published slots are not rolled back by the wrapper. A failure after binary publication can leave the new binary in the root. |
| `CheckBuild → Embed` | Root `build.rs:3–13` gates on path presence; `src/catalog.rs:9` uses `include_bytes!`. Later decoding (e.g. `src/catalog.rs:33–36`) is separate and does not turn admission into a bootstrap receipt. `moon.yml:14–21` exposes bootstrap and checks independently, without a dependency ordering them. |

Generations summarize provenance, not timestamps or exact artifact bytes. A current logical slot can be retained without a physical rewrite. `HashCurrent` represents successful stage ordering and known provenance, not an independent file-hash oracle. The
success property is limited to this stable, single-writer model. It is not a
claim of cross-path atomic publication, consistency with competing bootstrap
writers, manifest hash membership for every modeled slot, byte corruption
detection, filesystem ordering or power-loss durability. Old or newly
published bytes can be embedded without establishing that the rest of the
catalog set is up to date; this does not claim that malformed bytes are
accepted by the runtime parser. Externally ordering a successful bootstrap before
the build is stronger than the build-script prerequisite alone.

TLC 1.8.0, one worker:

| Config | Expected result | Observed distinct states |
| --- | --- | ---: |
| `Clean` | Pass | 54 |
| `Cached` | Pass | 86 |
| `SuccessReach` | `NeverSucceeded` witness at depth 9 | 31 |
| `MissingManifest` | `SuccessIsCoherent` mutation fails at depth 9 | 32 |
| `CachedOldReach` | `NeverEmbedsOld` witness at depth 3 | 8 |
| `FreshBeforeManifestReach` | `NeverEmbedsIncompleteNew` witness at depth 6 | 14 |
| `FailureAfterCatalogReach` | `NeverFailedAfterCatalog` witness at depth 5 | 8 |

A successful staged bootstrap, an accepted older cached binary, and a fresh
binary accepted before later stages are three different outcomes. The
reachability configurations deliberately assert the opposite. In
`MissingManifest` the mutant retains all previous writes, including the
new lock, but skips the final manifest publication step.
