# SchemaInstall: inventory Postgres schema install / resume / publish

TLA+ model of the install protocol in `crates/engine/src/inventory/postgres/schema.rs`
(plus the extension steps in `schema/extensions.rs` and the batch DDL in `schema/kinds.rs`).
Two installers race; each may crash at any non-terminal point; the model checks that
Ready implies a complete, digest-matched schema and that a mismatched installer refuses
rather than overwriting.

Files:
- `SchemaInstall.tla`: the spec.
- `SchemaInstall.cfg`: main run (two installers, digests differ, crash budget 2).
- `SchemaInstall_same.cfg`: same digest for both installers.
- `SchemaInstall_mut_publishfirst.cfg`, `SchemaInstall_mut_overwrite.cfg`: sanity mutants (expected to fail).

Run: `tlc SchemaInstall.tla SchemaInstall.cfg` (from this directory). Deadlock checking is off
because terminal states (schema Ready, other installer refused) are legitimate.

## States

Global:
- `stored`: `"none"` (no `inventory` namespace) or the digest committed with the shared DDL.
  Corresponds to `SchemaState::Absent` when `"none"`.
- `published`: `schema_version` row exists. This is the Ready marker.
  Together with `stored`, it gives `Absent` / `Incomplete` / `Ready`.
- `kinds`: set of kinds whose tables and `kind_schemas` rows are committed (batch-atomic).
- `ext`: set of extension steps committed (`legacy`, `dispersed`, `cursor`; `tagsrc` and
  `edge` are abstracted out, see Simplifications).
- `crashes`: crash budget used.

Per installer `phase`: `idle` -> (`fresh` | `populate` | `refused`) -> `populate` -> `ext` -> `publish` -> `done`.
A crash from any of `fresh`, `populate`, `ext`, `publish` returns the installer to `idle`.

## Transitions

| Action | From -> To (installer phase) | Trigger / guard | Source |
|---|---|---|---|
| `Read(i)` | idle -> fresh / populate / refused | Plan from snapshot: `stored="none"` -> fresh; `published` -> refused; `stored=digest(i)` -> populate (Resume); else refused | `schema.rs:82-88` (state read and `plan` call), `schema.rs:36-52` (plan arms), `schema.rs:43` (Ready refused), `schema.rs:47-48` (mismatch / no digest refused) |
| `FreshCommit(i)` | fresh -> populate, or fresh -> refused | If `stored="none"`: write digest in one tx, which creates the namespace and all shared tables; otherwise `CREATE SCHEMA` conflicts and the installer refuses | `schema.rs:125-145` (initialize_shared; `CREATE SCHEMA` line 127, persist_registry line 142, commit line 143); guard in `schema.rs:94-97` (create_fresh) |
| `Populate(i)` | populate -> populate (adds one missing batch) | Some batch not yet fully present; batch commits atomically | `schema.rs:106-109`; `kinds.rs:7-52` (create_batch, present check lines 13-22, atomic tx 36-50); `kinds.rs:54-61` (xact advisory lock `schema_init`) |
| `PopulateDone(i)` | populate -> ext | All kinds present | `schema.rs:106-110` (populate returns, then `ensure_extensions`) |
| `ExtStep(i,s)` | ext -> ext (adds step s) | Step `s` not yet committed; each step is idempotent with a re-check under its own lock | `extensions.rs:69-105` (ensure), `:189-222` (legacy, under kinds lock with re-check), `:172-187` (dispersed, NOWAIT SHARE lock), `:112-170` (cursor/edge concurrent index, session advisory lock with re-check), `:226-231` (tag source, not modelled as a separate step) |
| `ExtDone(i)` | ext -> publish | All extension steps committed | `schema.rs:110` |
| `Publish(i)` | publish -> done (sets `published`) | `INSERT schema_version ... ON CONFLICT DO NOTHING`; idempotent | `schema.rs:114-123` |
| `Crash(i)` | fresh / populate / ext / publish -> idle | Process death; budget `MaxCrashes`. Committed steps survive, in-flight step is lost | No direct source. Modelled as the interruption between atomic transactions (`kinds.rs:54-55` comment; `extensions.rs:110-111` on CIC cancellation) |

Read path (not an action, checked as an invariant): `postgres.rs:43-72` (`is_ready` serves
only when `state == Ready`), `connection.rs:39-59` (`check_version`: Incomplete returns
`InitializationIncomplete`), `postgres.rs:202-210` (`reopen`).

## Invariants and properties

Checked as state invariants:
- `TypeOK`: type correctness.
- `BatchAtomic`: a kind batch is either fully present or fully absent.
- `ReadyComplete`: `published => stored in Digests /\ kinds = Kinds /\ ext = ExtSteps`.
  Ready implies namespace, digest, every kind table, and every extension step.
- `DigestMatch`: an installer in `done` was configured with the stored digest, and the schema is published.

Checked as action property:
- `NoOverwrite`: `[][stored # "none" => stored' = stored]_vars`.
  Once a digest is recorded it never changes; a mismatched or stale installer must refuse.

Checked as liveness (under weak fairness on each installer's progress actions, crashes bounded):
- `EventuallyPublished`: `<>published`.

## TLC results

| Config | Setting | Result | Distinct states | Depth |
|---|---|---|---|---|
| `SchemaInstall.cfg` | i2 digest differs (`mismatch`), MaxCrashes=2 | PASS (all invariants, `NoOverwrite`, `EventuallyPublished`) | 480 (1193 generated) | 16 |
| `SchemaInstall_same.cfg` | both installers same digest, MaxCrashes=2 | PASS | 592 (1617 generated) | 19 |
| `SchemaInstall_mut_publishfirst.cfg` | mutant: publish straight from populate | FAIL: `ReadyComplete` violated at depth 4 (Read i1, FreshCommit i1, Publish i1 with `kinds={}`) | 90 | 8 |
| `SchemaInstall_mut_overwrite.cfg` | mutant: fresh commit overwrites existing digest | FAIL: `NoOverwrite` violated at depth 5 (i2 fresh-commits d2 over stored d1) | 188 | 12 |

The two passing runs confirm the protocol-level properties. The two failing mutants show
that `ReadyComplete` and `NoOverwrite` are not vacuous. The `PublishFirst` mutant is
a sanity check that the publish-last ordering matters. The real code's order is
`populate -> ensure -> publish` (`schema.rs:106-111`).

## Findings

No violation of the modelled properties in the Rust logic as written. Under the model's
assumptions, Ready cannot be reached with partial tables or extensions, a digest mismatch
refuses rather than overwrites, and a Resume with the stored digest completes after crashes.

Observations (not counterexamples; judgement calls for a reviewer):
1. `create_fresh` (`schema.rs:94-100`) refuses any non-`Absent` state, including
   `Incomplete`, with "inventory schema already exists". `initialize` resumes an
   Incomplete install, so an interrupted install with a matching digest must go through
   `create`, not `create_fresh`. This is safe (it refuses instead of corrupting), but the
   error message is misleading for the Incomplete case. Caller in `postgres.rs:93-110`.
2. `ensure_tag_source` (`extensions.rs:226-231`) runs `ALTER TABLE ... ADD COLUMN IF NOT EXISTS`
   with no advisory lock, unlike `ensure_legacy` and `ensure_dispersed`. It is idempotent,
   and the ALTER's table lock serializes concurrent openers, so I did not model it as a bug.
   Worth a glance if this path is ever run concurrently under load.
3. A crash during `CREATE INDEX CONCURRENTLY` leaves an INVALID index. `READY` checks
   `indisvalid` (`extensions.rs:61-64`) and repairs it on the next run, which is what the
   model assumes. This relies on re-running `ensure`; the populate-before-publish ordering
   keeps Ready from being published over an invalid index.

## Simplifications

- Two installers, two digests, two kind batches (`{k1,k2}`, `{k3}`), three extension steps.
  Real code chunks kinds by 200 and has five extension steps (`tagsrc`, `edge` abstracted).
- The `state()` read and the `plan()` decision are one atomic step (`Read`). The snapshot
  is still stale by the time it is used, which is the TOCTOU window that matters (covered by
  `FreshCommit`'s `CREATE SCHEMA` conflict).
- Each DDL transaction is atomic. Advisory-lock waits, `NOWAIT` lock failures
  (`extensions.rs:180`), and CIC lock contention are not modelled as separate states.
  Lock failures show up as the step simply not happening yet.
- Liveness assumes weak fairness on progress actions, and that crashes are finite (`MaxCrashes`).
  A permanently refused installer (for example a mismatched binary against an incomplete
  install) is not a liveness violation; the model does not assume the operator resolves it.
- Open/serve paths are not modelled as actions. `ReadyComplete` stands in for "readers only see
  complete schemas".
- Digest values are abstract strings; the real digest is a 32-byte hash of the registry.
