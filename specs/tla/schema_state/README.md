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
- `ext`: set of extension steps committed (`legacy`, `dispersed`, `cursor`, `edge`, `tagsrc`,
  one per step in `extensions.rs`).
- `crashes`: crash budget used.

Per installer `phase`: `idle` -> (`fresh` | `populate` | `refused`) -> `populate` -> `ext` -> `publish` -> `done`.
A crash from any of `fresh`, `populate`, `ext`, `publish` returns the installer to `idle`.

## Transitions

| Action | From -> To (installer phase) | Trigger / guard | Source |
|---|---|---|---|
| `Read(i)` | idle -> fresh / populate / refused | Plan from snapshot: `stored="none"` -> fresh; `published` -> refused; `stored=digest(i)` -> populate (Resume); else refused | `schema.rs:82-88` (`initialize`: state read line 83, digest line 85, `plan` line 88), `schema.rs:36-52` (plan arms), `schema.rs:43` (Ready refused), `schema.rs:47-48` (mismatch / no digest refused) |
| `FreshCommit(i)` | fresh -> populate, or fresh -> refused | If `stored="none"`: write digest in one tx, which creates the namespace and all shared tables; otherwise `CREATE SCHEMA` conflicts and the installer refuses | `schema.rs:125-145` (initialize_shared; `CREATE SCHEMA` line 127, persist_registry line 142, commit line 143); `persist_registry` digest insert line 152 |
| `Populate(i)` | populate -> populate (adds one missing batch) | Some batch not yet fully present; batch commits atomically | `schema.rs:106-109` (chunks of 200); `kinds.rs:7-52` (create_batch, present check lines 13-22, atomic tx 36-50); `kinds.rs:54-61` (xact advisory lock `schema_init`) |
| `PopulateDone(i)` | populate -> ext | All kinds present | `schema.rs:106-110` (populate returns, then `ensure_extensions`) |
| `ExtStep(i,s)` | ext -> ext (adds step s) | Step `s` not yet committed; each step is idempotent with a re-check under its own lock | `extensions.rs:69-105` (ensure, call sites 77-103), `:189-222` (legacy, kinds lock with re-check), `:172-187` (dispersed, NOWAIT SHARE lock), `:112-170` (cursor and edge: same concurrent-index helper, session advisory lock with re-check), `:226-231` (tagsrc, `ADD COLUMN IF NOT EXISTS`) |
| `ExtDone(i)` | ext -> publish | All extension steps committed | `schema.rs:110` |
| `Publish(i)` | publish -> done (sets `published`) | `INSERT schema_version ... ON CONFLICT DO NOTHING`; idempotent | `schema.rs:114-123` |
| `Crash(i)` | fresh / populate / ext / publish -> idle | Process death; budget `MaxCrashes`. Committed steps survive, in-flight step is lost | No direct source. Modelled as the interruption between atomic transactions (`kinds.rs:54-55` comment; `extensions.rs:110-111` on CIC cancellation) |

Read path (not modelled as actions or invariants; `ReadyComplete` stands in for it):
`postgres.rs:43-72` (`is_ready` serves only when `state == Ready`), `connection.rs:39-59`
(`check_version`: Incomplete returns `InitializationIncomplete`), `postgres.rs:202-210`
(`reopen`: `check_version`, then `load_registry`, then `ensure_extensions`).

## Invariants and properties

Checked as state invariants:
- `TypeOK`: type correctness.
- `BatchAtomic`: a kind batch is either fully present or fully absent. True by construction,
  because `Populate` only adds whole batches. It is not an independent check of the Rust code;
  a probe in which `Populate` adds one kind at a time violates it (see TLC results).
- `ReadyComplete`: `published => stored in Digests /\ kinds = Kinds /\ ext = ExtSteps`.
  Ready implies namespace, digest, every kind table, and every extension step.
- `DigestMatch`: an installer in `done` was configured with the stored digest, and the schema is published.
  Non-vacuous: `done` is reachable (a probe asserting that no installer is ever `done` fails).

Checked as action property:
- `NoOverwrite`: `[][stored # "none" => stored' = stored]_vars`.
  Once a digest is recorded it never changes; a mismatched or stale installer must refuse.

Checked as liveness (under weak fairness on each installer's progress actions, crashes bounded):
- `EventuallyPublished`: `<>published`. Non-vacuous: a probe in which `Publish` never sets
  `published` violates it.

## TLC results

Counts are from the final run after the review fixes. For the failing runs TLC stops at the first
violation, so the distinct/generated counts vary from run to run with worker scheduling; the trace
length is the stable number.

| Config | Setting | Result | Distinct states | Depth |
|---|---|---|---|---|
| `SchemaInstall.cfg` | i2 digest differs (`mismatch`), MaxCrashes=2 | PASS (all invariants, `NoOverwrite`, `EventuallyPublished`) | 1488 (4289 generated) | 18 |
| `SchemaInstall_same.cfg` | both installers same digest, MaxCrashes=2 | PASS | 1816 (6009 generated) | 21 |
| `SchemaInstall_mut_publishfirst.cfg` | mutant: publish straight from populate | FAIL: `ReadyComplete` violated; 4-state trace (Read i1, FreshCommit i1, Publish i1 with `kinds={}`) | 18 at stop (22 generated) | 4 |
| `SchemaInstall_mut_overwrite.cfg` | mutant: fresh commit overwrites existing digest | FAIL: `NoOverwrite` violated; 5-state trace (Read i1, Read i2, FreshCommit i1, FreshCommit i2 over stored d1) | 37 at stop (48 generated) | 5 |

Scratch probes (run in a temporary copy, not kept in this directory), to check that the
properties are not vacuous:
- `Publish` never sets `published`: `EventuallyPublished` violated (so liveness is not trivially true).
- `Populate` adds one kind instead of a batch: `BatchAtomic` violated at depth 4.
- Invariant "no installer is `done`": violated (so the `DigestMatch` antecedent is reachable).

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
   error message is misleading for the Incomplete case. `create_fresh` is called only from
   `cmdb-bench` and tests (`postgres.rs:93-110`); production callers use `is_ready` then `create`.
2. `ensure_tag_source` (`extensions.rs:226-231`) runs `ALTER TABLE ... ADD COLUMN IF NOT EXISTS`
   with no advisory lock, unlike `ensure_legacy` and `ensure_dispersed`. It is idempotent,
   and the ALTER's table lock serializes concurrent openers, so I did not model it as a bug.
   Worth a glance if this path is ever run concurrently under load.
3. A crash during `CREATE INDEX CONCURRENTLY` leaves an INVALID index. `READY` checks
   `indisvalid` (`extensions.rs:61-64`), `ensure_concurrent_index` re-checks it under the
   session advisory lock (`:135-155`) and drops and recreates it. This relies on re-running
   `ensure`; the populate-before-publish ordering keeps Ready from being published over an
   invalid index.
4. A `NOWAIT` lock failure in `ensure_dispersed` (`extensions.rs:180-182`, `?`-propagated
   through `ensure` at `:83-85`) returns an error from `create`. It does not wait and retry
   inside the install. The committed steps survive and a re-run resumes. Safe, but the
   installer exits with an error rather than continuing.
5. Production open-or-create (`src/serve_command/store.rs:13-18`,
   `src/sweep_command/enabled/backend.rs:222-230`, `src/fleet_command/enabled.rs:213-220`) is
   `is_ready` (None unless Ready) then `create`. If another installer publishes between the two
   calls, `create` fails with "inventory schema already exists" (`schema.rs:43`) instead of
   opening the now-ready schema. Safe (refused, not corrupted), but it is a spurious error for
   the losing caller. This is the same refusal the model shows as `refused` for a Ready state.

## Simplifications

- Two installers, two digests, two kind batches (`{k1,k2}`, `{k3}`), five extension steps
  (all five from `extensions.rs` are modelled). Real code chunks kinds by 200.
- On a fresh install, `ensure` is a no-op: `shared::TABLES` (`schema/shared.rs:8-46`) already
  creates every index and column the extension steps would add. The steps matter only for
  upgrades from older schemas. The model runs them on every install, which is conservative.
- The `state()` read and the `plan()` decision are modelled as one atomic step (`Read`). In the
  code, `state()` is 2-3 separate autocommit statements (`schema.rs:55-74`) and the digest is a
  further read (`schema.rs:85`). This is benign: the state only moves Absent -> Incomplete ->
  Ready, the digest never changes, and the real `CREATE SCHEMA` (`schema.rs:127`) re-checks
  existence at commit time. The snapshot can be stale, which is the TOCTOU window that matters
  (covered by `FreshCommit`'s `CREATE SCHEMA` conflict).
- `create_fresh` (`schema.rs:94-100`) is not a separate action. Its effect is `Read` yielding
  fresh (namespace absent) followed by `FreshCommit`; it skips the digest plan.
- Each DDL transaction is atomic. Advisory-lock waits, `NOWAIT` lock failures (see Observation
  4), and CIC lock contention are not modelled as separate states. A `NOWAIT` failure is an
  error exit in the code; the model does not represent it.
- Liveness assumes weak fairness on progress actions, and that crashes are finite (`MaxCrashes`).
  A permanently refused installer (for example a mismatched binary against an incomplete
  install) is not a liveness violation; the model does not assume the operator resolves it.
- Open/serve paths are not modelled as actions. `reopen` runs `ensure_extensions` only after
  `check_version` has passed, so it runs only on Ready schemas, where it is a no-op.
  `ReadyComplete` stands in for "readers only see complete schemas".
- Digest values are abstract strings; the real digest is a 32-byte hash of the registry.

## Review

Reviewed 2026-12-08 against the Rust source (`schema.rs`, `schema/kinds.rs`,
`schema/extensions.rs`, `schema/shared.rs`, `postgres.rs`, `connection.rs`, and the production
callers listed in Observation 5).

Verified: every transition's guard and effect against its cited code; the `plan()` arms; the
`CREATE SCHEMA` conflict as the Fresh guard; the batch and kind-lock behaviour; the publish
ordering; the extension ready-check and re-check logic; and the invariant and liveness statements.

Changed:
- Extension steps: `edge` and `tagsrc` were abstracted out, though both gate Ready. Added them
  (`ExtSteps` now has five members). State counts rose from 480/592 to 1488/1816.
- The mutant counts in the old TLC table (90 and 188 distinct, depth 8 and 12) were wrong. TLC
  stops at the first violation. Corrected to the trace lengths (4 and 5 states).
- "Read path ... checked as an invariant" was inaccurate. It is not checked; `ReadyComplete`
  stands in. Reworded.
- The `state()` / `plan()` atomicity claim was wrong. `state()` is several statements. Reworded
  with the reason the staleness is benign.
- "NOWAIT lock failures show up as the step simply not happening yet" was wrong. The error
  propagates and the install call returns. Corrected (Observation 4).
- Added the probes that show `EventuallyPublished`, `BatchAtomic`, and the `DigestMatch`
  antecedent are non-vacuous. `BatchAtomic` is noted as true by construction.
- Added Observation 5 (open-or-create race) and the fresh-install no-op note.

Not changed: the protocol logic, the mutant definitions, the `Dig`/`Mode` setup, and the three
Observations 1-3 (checked; they stand).

Final TLC results per cfg (after the fixes):

| Config | Result | Distinct (generated) | Depth |
|---|---|---|---|
| `SchemaInstall.cfg` | No error (all invariants, `NoOverwrite`, `EventuallyPublished`) | 1488 (4289) | 18 |
| `SchemaInstall_same.cfg` | No error | 1816 (6009) | 21 |
| `SchemaInstall_mut_publishfirst.cfg` | `ReadyComplete` violated, 4-state trace (expected) | 18 at stop (22) | 4 |
| `SchemaInstall_mut_overwrite.cfg` | `NoOverwrite` violated, 5-state trace (expected) | 37 at stop (48) | 5 |

`sany SchemaInstall.tla`: clean.
