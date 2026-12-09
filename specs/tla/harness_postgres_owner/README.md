# Harness PostgreSQL database owner

Backlog #35. Source baseline: `7294d32f4685577e08d9d2655b8878f3f43467ed`. One generated test database and its one worker. This is the helper owning a disposable database, not the inventory storage schema installer, cmdb-bench subprocess supervisor, writer-owner lane, or external prune protocol.

## Source mapping

| Model | Rust source |
|---|---|
| Preparing, failure before CREATE, and send | `crates/harness/src/postgres/worker.rs:31–56,116–130`; `postgres/creation.rs:22–34` |
| Definitive CREATE rejection versus ambiguous client/server outcome | `creation.rs:35–47,56–68`; `worker.rs:142–162` |
| Observe creator exit; deliberately do not infer existence or absence | `creation.rs:13–14,41–46,99–125`; `worker.rs:149–162` |
| Acknowledged CREATE, even if connection close fails | `creation.rs:36–38`; `worker.rs:165–166`; `database.rs:91–100` |
| Owner timeout/cancellation, dropped readiness reply | `database.rs:92–100`; `worker.rs:103–113,181–185` |
| Retain versus release/close | `worker.rs:69–90,165–171`; `database.rs:130–137` |
| One removal, individual completion and cleanup record | `creation.rs:51–53`; `worker.rs:165–178` |

The outcome machine deliberately separates CREATE reply, the caller's usable handle, backend-exit observation, and worker completion. `ready` records the worker's response, not proof that the caller received it. A reported close error after acknowledged CREATE still owns the database and enters cleanup through caller disconnection. A settled ambiguous CREATE still does **not** authorize this worker to remove it. `RemoveFailed` does not assert the database exists or is absent. `Untracked` means a normal branch does not expose the backend status; it is not evidence that the creator has exited.

The fair configuration models termination conditional on caller release and execution of the finite enabled actions. There is no claim that a caller must release its handle, about a real-time timeout, or that a failed cleanup removes a database. Unmodeled: actual SQL transactions and ownership proof, external registration/confirmation/prune, thread panic and process death, privilege/identity filters, production timing and scheduling, and retry policy. Our worker's cleanup diagnostic record abstracts the supplied failure tracker, not the external registration ledger. A DB runtime was not invoked by this model check.

## TLC receipt

TLC 2026.12.06.053005, Java 21, one worker. Run from this directory with the pinned TLC Jar:

```sh
java -Xmx512m -XX:+UseParallelGC -cp "$TLA2TOOLS_JAR" tlc2.TLC -workers 1 -config HarnessPostgresOwner.cfg HarnessPostgresOwner.tla
```

| Config | Result |
|---|---|
| `HarnessPostgresOwner.cfg` | PASS, 37 generated / 20 distinct, depth 6, queue empty, deadlock check enabled; all safety invariants and bounded fairness liveness passed. |
| `HarnessPostgresOwner_cleanup_negative.cfg` | Expected exit 12: intentional omission of the failure-record transition violates `CleanupFailureRecorded`. This is a model mutation, not a defect claim. |
| `HarnessPostgresOwner_removal_reachable.cfg` | Expected exit 12: deliberately false "successful removal is unreachable" invariant is rejected. |

Additional scratch reachability probes (not checked in) reached explicit keep, ambiguous CREATE with creator exit, ambiguous CREATE with unconfirmed exit, and successful removal after a failed connection close following acknowledged CREATE. Existing Rust tests for delayed CREATE after cancellation/timeout, finish/keep, acknowledged CREATE followed by connection close error, and failed removal at most once live in `worker/tests.rs`; not rerun in this TLA+ lane.
