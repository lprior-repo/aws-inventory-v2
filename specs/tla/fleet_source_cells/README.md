# Fleet source-configuration cells (part of backlog #27)

Source pin: `9510bf0874fe4be2d7c1e8935efb0324b6e0b1c1`. This is the fleet runner's
outer cache of source configurations, shared across targets with the same
source profile and home/STS region. The existing [credential-value cache model](../credentials_cache/README.md)
describes the inner credentials refresh and is not a substitute for this model.

| Model transition or state | Source correspondence |
| --- | --- |
| `Resident`, `Capacity` | `crates/fleet/src/runner/credentials.rs:17–29,33–46`: map from (profile, region) to a reference-counted initialization cell. `crates/fleet/src/runner.rs:115–118`: production maximum comes from the active-account setting. |
| `Borrow` existing | `credentials.rs:122–126,138–142`: key selection then mutex-protected lookup and Arc clone. Each caller with a clone pins the cell on the map. |
| `Borrow` new / `CapacityFailure` | `credentials.rs:143–156`: when full, remove the first map-only cell in sorted key order, or fail immediately. The model uses ascending numeric key order for the BTreeMap order. |
| `Begin`, `Finish` | `credentials.rs:127–134`: Tokio OnceCell has one initializer; a successful load publishes Ready, an error/drop releases the initializer and leaves the cell uninitialized. Tokio v1.54.1 `src/sync/once_cell.rs:389–436` specifies and implements the same reset behavior. Other borrowers remain pinned while waiting. |
| `Read` / successful `Finish` | `credentials.rs:127–135`: a ready hit or successful initializer returns a cloned configuration, then releases its temporary Arc to the cell. A cloned configuration does not keep the map cell pinned. |
| `Drop` | Borrower dropping its future releases the Arc; already returned clones and capacity errors do not own a cell. At most one initialized configuration is installed per resident cell; later eviction/recreation is a new cell. |

The mutex serializes map mutations. The abstraction collapses strong-count sampling
and the map transition to one step; in Rust external holders can drop during
the linear search, so a capacity error does not prove all cells are still
pinned at return. The model makes no real-time availability or fairness claim.
The source configuration load samples cancellation in the tracker before
starting work (`credentials.rs:129–132`, `admission.rs:29–42`), not
continuously. Tracker permits are metrics, not a capacity semaphore
(`admission.rs:53–61,80–100`). Both tracker rejection and initializer
cancellation fit the unsuccessful-initialization transition, but tracker
counters and races are not modeled.

Not modeled: the separate per-target ordinal retention and role-construction
protocol (`credentials.rs:49–114`), the internal credential-value cache, SDK
requests, physical Tokio scheduler, time, or allocator failures. Passing
bounded checks does not establish Rust refinement or prove customer scans
never report capacity failure.

| TLC config | Result |
| --- | --- |
| `FleetSourceCells.cfg` (2 callers/2 keys, capacity 1) | Pass, 71 distinct, deadlock checks enabled. |
| `FleetSourceCells_Wide.cfg` (3 callers/3 keys, capacity 2) | Pass, 2,383 distinct, deadlock checks enabled. |
| `FleetSourceCells_DoubleInit.cfg` | Expected `SingleInit` failure, 37 distinct when found. |
| `FleetSourceCells_EvictPinned.cfg` | Expected `PinnedResident` failure, 9 distinct when found. |
| `FleetSourceCells_Reach.cfg` | Expected `NoReachableCapacityFailure` diagnostic failure, 9 distinct when found. The branch is real under these protocol bounds, not a claim about configured fleet frequency. |

TLC v1.8.0 jar SHA-256
`28db9aefb82351b746c3d87cfab58a9c82ae704ebcc9ee7544b79e68462d6f1b`;
`java -cp "$TLC_JAR" tlc2.TLC -workers 1 -config FleetSourceCells.cfg FleetSourceCells`.
