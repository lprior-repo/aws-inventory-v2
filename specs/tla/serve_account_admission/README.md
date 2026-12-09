# Scheduled serve handoff across daemons (#24)
Source pin: AWS Inventory v2 main `9510bf0874fe4be2d7c1e8935efb0324b6e0b1c1`.

This is the cadence-facing complement to `../sweep_session/`, not a replacement
for lease/session coverage. It adds a distinct pre-bootstrap plan and a second
account case. It distinguishes the logged resume ID from the actual later ID:
the former is a hint, not an ownership token. The durable nonempty seed checks
the current expected sweep under the lease lock. That check, not the original
planning lookup or the immutable manifest, serializes runnable sweep identity
within an account.

| Model step | Pinned Rust mapping |
|---|---|
| Plan / initial mode | `src/serve_command/enabled.rs:271–318` resolves the profile, chooses resume from `RunStart`, and passes only a Boolean. `crates/engine/src/inventory/sweep_history.rs:16–31` first discovers an account's pending rows, then separately resolves the manifest owner. `postgres/accounts.rs:11–48` scopes the discovery to the account and refuses conflicting active IDs. |
| FreshManifest / Resume / ResumeGone | `crates/sweep/src/execution.rs:404–417` generates a fresh ID or rediscovers now-current pending work. `execution/collection.rs:245–252` publishes manifest; `crates/engine/src/inventory/postgres/work/manifest.rs:16–31` inserts immutable account identity under lease lock without inserting pending roots. The successful resume edge abstracts the separate guarded SQL in `postgres/work/resume.rs:21–37,42–65`; a live lease, missing legacy manifest or SQL failure can refuse that edge. |
| Seed / conflict | `crates/sweep/src/execution/collection.rs:279–305` discovers regions, seeds and drains. `crates/engine/src/inventory/postgres/work.rs:23–48` validates nonempty work, takes the lease lock and compares account/current expected sweep before inserting. `postgres/work/seed.rs:32–49` preserves duplicate existing scopes and distinguishes excluded roots from pending ones. |
| Finish / stop / retry | `postgres/work.rs:65–79` transitions a scope to terminal; Finish abstracts the last pending item leaving the queue. `src/serve_command/enabled.rs:202–230,253–276,315–327` distinguishes interruption/failed/completed statuses and passes shutdown cancellation through to collection. Stop represents an interruption between durable stages; it does not delete pending work or manifest. Cadence—not an immediate retry promise—can bring the same actor back after success/failure. |

The bounds are two daemons, two account identities and three logical sweep IDs;
source starts with an empty queue and assumes valid, stable account identity,
unique fresh IDs and well-formed manifests. This is about committed runnable
IDs, not daemon exclusivity: two callers can plan Fresh and publish different
same-account manifests, and two callers may attempt the same selected sweep;
the qualified generation/lease/page checks are modeled elsewhere. A runnable
seed is represented by one committed set member, including a possible newly
discovered root; an idempotent duplicate cannot reopen the same terminal root.
This model abstracts partial seed batches, queue generations, active legacy
rows without a manifest, live lease refusal, database/commit uncertainty,
credentials, network, post-run freshness/status counters and liveness.
`StagedWork` is not on the serve call path: it is volatile fresh-only memory
shadow, whereas serve invokes the durable PgStore-backed sweep
(`enabled.rs:319–325`, `crates/engine/src/inventory/staged_work.rs:33–44`,
`memory_sweep/store.rs:197–207`). Do not imply staged or memory work resumes.

With pinned TLC 1.8.0, one worker, finite check deadlock disabled (terminal states
are intentional): Same.cfg 5,472 distinct; Different.cfg 1,503 distinct. Both
preserve unique runnable ID per account and selection's manifest owner.
NoFence.cfg expected mutation failure at 168 distinct (same-account conflicting
seed); Contention.cfg expected diagnostic failure at 168 (losing fresh start is
reported, rather than silently accepted). HintDrift.cfg expected diagnostic
failure at 1,100 (old sweep finishes, next same-account sweep becomes pending,
and runtime selects the new ID). DistinctReach.cfg expected diagnostic failure
at 141 (two different accounts remain runnable concurrently). These expected
diagnostic failures assert the opposite of an intended reachable source path;
they are not new Rust defects. No Verus, native PostgreSQL or live AWS ran.

Reproduce: from this directory run
`java -Xmx192m -XX:+UseSerialGC -cp /path/to/tla2tools.jar tlc2.TLC -workers 1 -config Same.cfg ServeAccountAdmission.tla`;
substitute each config above. Keep TLC logs, state directories and trace files
out of the patch.
