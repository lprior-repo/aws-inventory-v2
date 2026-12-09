# Sweep slice exhaustion observation

Source: `9510bf0874fe4be2d7c1e8935efb0324b6e0b1c1`. This isolates the shared
flag used by the parallel standalone sweep when a finite drain budget is set.
It does not model scheduler or lease reclamation.

| Step | Source |
| --- | --- |
| Hydrate finite drain budget after region discovery and initial seeding | `crates/sweep/src/execution/collection.rs:279–305`, blob `e47f0f01ead00233dddad4fadb96b31a2a11a68d` |
| Deadline test is inclusive | `crates/sweep/src/execution/slice.rs:11–21`, blob `63060380efcd1bbc450708f3bb7a9b1376bcea43` |
| Start call if shared flag has not stopped it; sample wall clock; publish result and return locally sampled permission | `crates/sweep/src/execution/draining.rs:163–176`, blob `79afc97e0745d9323a7b266876dd597dfd5c72db` |
| Multiple scoped OS threads call this same synchronous predicate using the shared flag | `crates/sweep/src/execution/draining/parallel.rs:28–41,134–173`, blob `9ddbdb1ccfef3bc4d30d11653ddc699fc981e117` |
| Use final flag (after worker completion, if not cancelled) to classify pending work | `crates/sweep/src/execution/draining.rs:73–78,243–277` |

Existing `specs/tla/sweep_scheduler/SweepScheduler.tla:213` assumes the slice
predicate never flips back after exhaustion. The current source does not
guarantee monotonicity of the *shared flag*: A samples before deadline and pauses,
B samples at/after deadline and publishes true, then A publishes false. This
requires neither wall-clock rollback nor a read of stale memory; the witness
exists even with a sequentially consistent ordering of the atomic operations.
Stronger atomic ordering alone would not repair the two stores.

`Sticky` is a design control, not a Rust patch: an elapsed caller stores true;
a pre-deadline caller leaves the flag alone. It eliminates the reset, but
cannot stop a previously sampled permission from returning later. Do not
interpret the model as a linearizable deadline, cancellation guard, or proof of
an actual claim/summary error. A separate implementation review must examine
the asynchronous claim, its reservations, the settlement loop, and where any
necessary recheck can be placed without leaking leases.

Two workers, one call each, monotonic two-point time, no wall-clock read errors
or cancellation (the source has both paths), no cooperative interleaving claim,
no accounting for pending scopes, and no liveness or source-refinement claim.

| TLC 1.8.0 configuration | Result |
| --- | --- |
| `Source.cfg` | Passes type safety, 54 distinct states |
| `SourceResetWitness.cfg` | Expected `NoReset` violation, 51 states seen |
| `Sticky.cfg` | Passes monotonicity and type safety, 54 distinct states |
| `StickyLatePermissionWitness.cfg` | Expected `NoLatePermission` violation, 51 states seen |
