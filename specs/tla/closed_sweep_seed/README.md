# Completed sweep seed admission

A published completed sweep must not become both last successful and active.
The model's sealed queue is a ghost snapshot captured on successful closure.
It checks one account, one manifest and two scope keys. Seeds with no new
canonical key are idempotent; a batch containing any new key rejects in full.

| Model | Production boundary |
|---|---|
| Seed transaction begins | `inventory/postgres/work.rs`: exclusive lifecycle lock, account/fleet validation, then same-account active-sweep guard. |
| Closed and no missing key | The completed manifest flag is read after locking. `work/seed.rs::require_existing` checks every bounded batch of encoded scope keys. No queue or outcome rows are written. |
| Closed and missing key | Return the typed invalid-store result. Earlier chunks in the call were checks only, so rejection preserves the entire sealed queue. |
| Open seed | The existing first-key-wins admission path may queue roots or record exclusions. Exclusion-only closure requires an unstarted terminal queue in `completion::excluded_roots`. |
| Settle | Collapses claim and successful/partial terminal processing. `completion::drain` checks outstanding work and `completion/success.rs` checks completion-authority outcomes before marking success. |

Run `TLA2TOOLS_JAR=/path/to/tla2tools.jar moon run aws-inventory:formal-closed-sweep-seed --force`.
Main explores 61 distinct states. Removing the guard or applying any new
key on rejection fails the frozen-queue invariant. Four intentionally false
invariants verify reachability of replay, mixed rejection and both closure modes.

The scoped Rust tests use real PostgreSQL; they separately cover replay,
new and mixed roots, a key in a later batch, unmanifested legacy queues,
active-conflict precedence, and a fresh partial sweep. The model abstracts
transaction serialization; it does not model other accounts, lease expiration,
child scheduling, retry of partial work, commit ambiguity, retirement, or
prove a Rust/Verus refinement. This does not alter persisted schema.

The Moon task runs the isolated, locked Rust checker under `specs/checks`.
It requires the pinned TLC JAR, Java, Git for the separate migration inventory,
and Linux coreutils for deadline and release-hash verification.
