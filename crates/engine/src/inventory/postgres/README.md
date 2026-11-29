# PostgreSQL collection and fleet coordination

The PostgreSQL inventory store admits one active sweep per AWS account. Different
accounts can keep queued or leased work in the same database concurrently. A
sweep identifier belongs permanently to its first admitted account, including
legacy queues created before a manifest was written. Manifest retries preserve
the original owner and start time; a different owner is rejected atomically.

This extends the existing facet, authority, parent-ownership, reference, and
projection model. It does not replace resources with last-writer-wins documents
or reinterpret work lease generations as scan generations.

## Account discovery and completion

Use `InventoryStore::discover_active_sweep_for(&AccountId)` when selecting work
for an account. `PgStore` implements account-specific discovery; the compatibility
default for other stores delegates to their existing global discovery. The old
global PostgreSQL discovery method remains available and reports
`MultipleActiveSweeps` when several accounts have active sweeps.

Discovery uses the canonical scope key's twelve-byte account prefix and the
partial `work_queue_active_account` index. Sweep identity validation fully
decodes the first and last scope keys and checks them against the manifest. These
two ordered primary-key seeks detect mixed account prefixes without loading all
of a sweep's work into Rust. Public work admission only accepts canonical scope
keys, one sweep, and one account per seed batch. Child work must match its
parent lease's account.

The active-sweep query seeks the first sweep and then the first strictly greater
sweep, rather than deduplicating every active work row. This keeps discovery
bounded for accounts with thousands of listings belonging to one sweep.

Completion limits resource-group locks, unobserved-scope history, orphan
selection, and source/member retirement to the sweep's account. Resource
retirement still notifies both endpoints of affected graph edges, including
surviving endpoints in another account. An inaccessible or failed scope does not
authorize absence. Existing requirements for complete authority, two completed
misses, aggregate facets, and surviving parent/source ownership remain in force.

All roots must be seeded before work starts. There is no open-root-admission
marker in this change; an empty queue remains the completion boundary.

## Fleet API

`FleetOwner` is a validated non-nil UUID. Generate a fresh owner for an independent
coordinator attempt and reuse it only when retrying that attempt. Contract hashes
are exactly 32 bytes and must represent all execution or cursor semantics that
must stay consistent while work is active. Credentials and secrets do not belong
in that contract.

| API | Result and contract |
| --- | --- |
| `claim_fleet(account, owner, contract_hash, lease_ms)` | Acquires an account or returns `None` while a different owner is live. The same live owner and exact contract recover the original fence after a lost acknowledgement. |
| `renew_fleet(lease, lease_ms)` | Renews a live matching owner, epoch, and contract; returns the updated deadline. A lease that has already expired cannot be renewed. |
| `fleet_renewal(lease)` | Returns an owned pool-and-fence handle for an independently polled heartbeat. Its `renew(lease_ms)` uses the same transaction and expiry checks as `renew_fleet`; it does not clone the catalog or registry. |
| `release_fleet(lease)` | Conditionally expires that owner and epoch, retaining the contract for pending work. Repeating release is harmless until a takeover. |
| `fleet_store(lease)` | Returns a `PgFleetStore` implementing `InventoryStore`, borrowing the existing pool and carrying the immutable account fence. |

Lease durations are bounded to 30 seconds through one hour. Deadlines come from
the database wall clock after the coordinator row lock has been acquired, so
waiting for a lock cannot validate an owner using an earlier timestamp. Epoch
increments are checked; exhaustion returns `FleetLeaseEpochExhausted` without
changing ownership.

The guarded store validates the persisted owner, epoch, contract, and live expiry
inside the same transaction as manifest creation, root seeding, resume, or work
claiming. Its copied deadline is informational: an existing wrapper remains
valid after successful renewal because each operation consults the database.
Wrong-account admission is rejected. A stale wrapper receives `FleetLeaseLost`.

An expired or released coordinator can be taken over with a new epoch. Pending
work can resume only with the same contract; a changed contract returns
`FleetContractMismatch`. Legacy pending work with no persisted contract fails
closed because the store cannot establish its cursor compatibility. With no
active work, a new acquisition may establish a new contract.

Already-issued `WorkLease` values retain their existing generation fences.
In-flight pages may finish or return their work after coordinator takeover.
Resume refuses live work leases and fences expired ones before reclaiming them.
The coordinator fences admission and claiming; it does not add a second epoch to
every page commit. A runner should stop new admission on renewal failure, drain
its outstanding operations, and conditionally release its coordinator.

## Lock order and remaining serialization

The global lifecycle advisory lock `14` is deliberately retained. Guarded
control-plane operations acquire it before locking the coordinator row and
before work-queue rows. Renewal and release only lock their coordinator row and
never subsequently acquire the lifecycle lock.

Ordinary reviewed pages take a **shared** `(14, 2)` compatibility gate, then the
lifecycle lock when admitting child work, then resource-group locks ordered by
their existing advisory-lock hash. Their lock domain includes changed groups,
incoming reference sources in any account, and all candidate targets of those
sources. A fresh dependency read after lock waits detects newly committed
references. A wider domain causes a complete transaction rollback and retry;
retained facets are checked again before content and reference writes. Page
transactions explicitly use `READ COMMITTED` for those dependency reads.

Terminal pages, repeated-token completion, and explicit scope completion first
check projected queue emptiness under lifecycle lock `14`. Only the transaction
that actually drains a sweep enumerates that account's resource groups and uses
the exclusive `(14, 2)` fence for complete authority and retirement. The queue
predicate is reread after restarting with the exclusive gate. Broad reference
domains and exhausted optimistic attempts also use the exclusive fallback.
Older reviewed writers taking the exclusive fence remain
compatible with new shared-gate writers. The new protocol requires at most 64
optimistic resource groups and three optimistic attempts before exclusive
fallback; it never upgrades a held shared gate.

Projection invalidations are accumulated in a bounded transaction-owned map.
The `(14, 1)` revision fence is acquired once, at the final outbox flush, after
resource and reference reconciliation. Outbox publication and the work cursor
still commit atomically. This remains a coalescing latest-state feed, with the
existing 100,000-key full-rebuild boundary. The projection delivery fence
`(14, 3)` and repeatable-read snapshot API are unchanged.

The complete read/write domains, lock order, compatibility conditions, and
remaining serialization are documented in [CONCURRENCY.md](CONCURRENCY.md).
The borrowed atomic page-batch API, ownership rules, shared admission accounting,
and uncertain-commit behavior are documented in [BATCHING.md](BATCHING.md).

## Existing database rollout

Resource storage and the published schema version remain at version 14. Create
and reopen install additive objects when absent:

- `inventory.work_queue_active_account`, a partial index on account prefix and
  sweep for queued or leased work.
- `inventory.fleet_accounts`, one durable coordinator row per account.
- `inventory.work_queue_pending_scope`, a partial `(sweep_id, scope_key)` index
  for work with `state<>2`, keeping near-completed queue checks bounded.

The first writer open of an older database needs DDL rights. Installation is
serialized with the schema-initialization advisory lock and is transactional.
The index uses normal `CREATE INDEX`, so first installation can block queue
writes while it is built; perform the upgrade during the collector drain.
Subsequent opens only inspect object existence. Existing resource readers remain
compatible.

Fleet enforcement requires collection through `PgFleetStore`. Direct `PgStore`
collection does not consult the coordinator. Drain older or direct collectors
before making an account fleet-managed; do not mix guarded fleet writers with
writers that bypass the wrapper. The BinaryStore backend retains its existing
single-global-active-sweep model while sharing the immutable manifest and
same-account work/child validation contracts.

## Regression coverage

The focused PostgreSQL tests are in
[`accounts`](../../../tests/inventory_store/postgres/accounts.rs) and
[`fleet`](../../../tests/inventory_store/postgres/fleet.rs), with deterministic
multi-session page schedules in
[`commit_concurrency`](../../../tests/inventory_store/postgres/commit_concurrency.rs).
They cover account
isolation, identity, completion, projection snapshots, acquisition races,
takeover, contract compatibility, expiry after lock waits, and every guarded
admission path. The shared store conformance suite also exercises both COPY
paths and existing facet, authority, parent-chain, and reference behavior.

Recorded commands, environment, results, and limitations are in the
[validation report](../../../../../docs/validation/fleet/postgres-account-coordination.md).
