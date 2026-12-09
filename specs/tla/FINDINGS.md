# TLA+ model-checking findings: aws-inventory-v2

Consolidated write-up of every issue surfaced while modelling the repo's state
machines in TLA+ and checking them with TLC. Per-model details (state tables,
source `file:line` per transition, counterexample traces) live in each
subdirectory's `README.md`.

Severity key:
- **Bug (confirmed)**: TLC counterexample, and the cited Rust code was re-read
  to confirm the behaviour the model represents.
- **Bug (likely)**: TLC counterexample or code reading, not yet confirmed
  end-to-end.
- **Design question**: behaviour is consistent but may not match intent; needs
  an owner decision.
- **Observation**: minor or cosmetic, recorded for review.

> Status: in progress. Models still running are listed at the bottom.

---

## 1. Bugs

### 1.1 Work-queue lease deadlines use two different clocks — Bug (confirmed)
Model: `work_queue_lease/` (`WorkQueueLease_skew.cfg`)

- Claim eligibility and the new deadline use the **caller's** `now_ms`:
  `crates/engine/src/inventory/postgres/lease.rs:14` (`lease_until<=$2`, `lease_until=$3`).
- Renew uses **Postgres** `clock_timestamp()`:
  `crates/engine/src/inventory/postgres/summary.rs:33-37`.
- Commit validation compares against the caller's `observed_at_ms`:
  `crates/engine/src/inventory/postgres/commit/validation.rs:7`.
- Resume uses the resumer's `now()`: `work/resume.rs:33`.

**Failure:** a *claimer* whose clock runs ahead reclaims a row whose lease is still
live by DB time (TLC: `NoTwoBelievedLiveLeases` violated, shortest trace 4 states, one
worker clock +1). The generation fence still rejects the superseded holder's
renew/release/commit/finish, so DB state stays consistent (`AtMostOneFencedHolder`
holds), but **two workers do the same AWS work concurrently** during the overlap.

*(Review: confirmed with evidence. `$2` comes from `claim_some`
(`crates/sweep/src/execution/draining/admission.rs:14`) → `now_ms()` = `SystemTime::now()`
(`draining.rs:297-303`): a local wall clock, passed through unchanged. No other guard
prevents the reclaim. The fleet coordinator uses the DB clock but fences only the account
coordinator, and the unguarded claim paths (`lease.rs:42,52,110`) skip it entirely. The
relevant clock is the claimer's, not the holder's.)*

**Fix (suggested; validated in model only):** take claim timestamps from the DB clock,
e.g. compute `now` with `clock_timestamp()` inside the claim CTE, matching renew. In the
model this removes the violation (246,506 distinct, all invariants pass). Resume
(`resume.rs:33`) has the same mismatch and should get the same fix.

**Related (found in review):** a page continuation writes the keep deadline computed from
the worker's *copy* of `lease_until` (`inventory/work.rs:251-252`) straight into
`work_queue.lease_until` (`commit/queue.rs:10`), so it can **lower** a deadline that a
concurrent renew had just extended. Reachable in the model at Lease 2 and Lease 3; same
duplicate-work class, no DB safety violation.

### 1.2 Retained fleet lease can be re-claimed by the same warm service — Bug (confirmed)
Model: `fleet_lease/` (`FleetLease_retained.cfg`)

- On a shutdown-deadline timeout the runner deliberately keeps the lease until
  expiry: `crates/fleet/src/runner/lease.rs:42-48` ("Retain ownership until
  expiry while admitted effects may still be settling").
- The owner UUID is generated once per `PgRunner`: `crates/fleet/src/runner.rs:113`.
- The warm service builds one `PgRunner` for its whole lifetime and reuses it
  across jobs: `crates/fleet/src/service.rs:74`.
- `decide()` returns the live fence unchanged when the owner matches:
  `crates/engine/src/inventory/postgres/fleet/coordinate.rs:113-123`.
- `FleetOwner` docs say a new independent run should use a new UUID:
  `crates/engine/src/inventory/postgres/fleet/types.rs:4-5`.

**Failure:** the next job for the same account immediately re-claims the lease
with the **same epoch** while effects from the timed-out job may still be
settling — exactly what the retention was meant to prevent (TLC:
`RetainedRespected` violated, depth 5 via `WorkIncomplete` → `ClaimExisting`; also via
the grace path). `coordinate.rs:113-123` returns the live fence **without extending it**,
so the re-claimed lease still expires at the old deadline; another host can then claim
it while the first host keeps committing pages (page commits are unfenced, see 1.3).
TLC `FleetLease_reclaim.cfg`: `AtMostOneWriter` violated at depth 11 even with
grace = cadence. *(Review: confirmed; consequence is worse than first stated.
`service.rs:74` is the only `PgRunner::new` call site and `service/execution.rs:35-64`
reuses it per job.)*

**Fix (suggested):** generate a fresh `FleetOwner` per job/run rather than per
`PgRunner`, or refuse same-owner re-claim after a `shutdown_deadline_leases_may_remain` exit.

### 1.3 Page commits are not fenced on the coordinator lease; a draining host can write after expiry — Bug (confirmed as a fence gap; harm mitigated)
Model: `fleet_lease/` (`FleetLease_overlap.cfg`)

- Page commits (`commit_page`, `commit_page_keeping`, `finish_scope`, buffered writer)
  take no `FleetLease`, in both Held and Draining: `crates/engine/src/inventory/postgres/fleet/wrapper.rs:85-87`
  → `commit.rs:37-60`.
- After a renewal failure the runner cancels and waits up to `shutdown_grace`:
  `crates/fleet/src/runner/lease.rs:38-48`. A renewal *error* returns immediately,
  without waiting for the cadence (`lease.rs:40`).
- Validation bounds grace and lease separately, with no `grace < lease − cadence`
  check: `crates/fleet-core/src/budget.rs:162-166`. Defaults: lease 120 s (`budget.rs:41`),
  grace 60 s (`:38`), cadence 40 s (`lease.rs:59-65`).

**Failure:** host A (stale epoch) still commits pages while host B holds the new epoch.
Overlap is up to `grace − cadence` (20 s with defaults) on timer paths and up to `grace`
on the rejection path (TLC: `AtMostOneWriter` violated, depth 12).
**Mitigation:** `commit/validation.rs:7` checks the per-scope work token and
`lease_until`, and B cannot claim a scope whose work lease is still live
(`postgres/lease.rs:14`), so same-scope double writes are blocked. No concrete
corruption path was found for account-wide state. Severity is lower than first stated.

**Fix (suggested):** validate `shutdown_grace + cadence < lease`, and/or fence page commits on the coordinator epoch.

### 1.4 Retiring a parent forces `missing_complete=2` onto child rows with no observed/authority check — Bug (code confirmed; impact depends on data flow)
Model: `resource_observation/` (`Cfg_ObservedZeroMissing.cfg`, `Cfg_MissOnlyOnComplete.cfg`; fix in `Fixed_Bugs.cfg`)

- `SOURCES` arm 2 stages every child row whose parent is in `inventory_retire_keys`:
  `crates/engine/src/inventory/postgres/completion/deletion.rs:23`.
- Then `UPDATE resource_scopes ... SET missing_complete=greatest(missing_complete,2)`
  over all staged rows: `deletion.rs:65`. There is no check that the row was
  observed this sweep and no check that the child's own scope had complete authority.
- `completion/facets.rs:16-20` then retires that scope's links and facets.

**Failure:** a child row observed this sweep (missing 0), or living in a partial/failed
scope, is forced to "missing twice" and its facet data retired. Breaks
`ObservedKeepsZeroMissing` and `MissOnlyOnComplete`. The normal miss path is sound
(each increment needs complete, prefix-complete authority, `authorities.rs:15`); only
this parent-retirement arm bypasses it.

*(Review: mechanically confirmed. Realism split in two:*
- *Partial-scope variant: **confirmed with consistent AWS sources**. A partial scope's
  row under a parent that has gone away is forced to 2 and its facets deleted. Low to
  medium severity; this may be intended as "membership retirement under a gone parent".
  Needs a design call.*
- *Observed-child variant: **downgraded to conditional**. It needs the parent to be absent
  from a complete scope for two consecutive complete sweeps while the child's scope still
  lists the child under it, i.e. cross-source disagreement or a race.*

*Not modelled, but noted: `scope_member_deletion` (`completion.rs:72-81`) also sets
`missing=2` on the listing scope's authority and can feed `SOURCES` arm 1.)*

**Fix (validated in model with `Guarded=TRUE`):** exclude from arm 2 rows observed in
the current sweep and rows whose own scope outcome is not complete.

### 1.5 Observed child can be deleted along with its retired parent — Bug (conditional; mechanically confirmed in review)

*(Review: the full `survivors` SQL was re-modelled. The base arm needs no link or a
non-candidate parent (`deletion.rs:18`); the recursive arm needs a survivor parent. So
r2 is not rescued when its only live row is linked to the retired r1. An extra unlinked
live row would rescue it. The precondition is the same cross-source disagreement as the
observed-child variant of 1.4.)*
Model: `resource_observation/` (`Cfg_ObservedNotDeleted.cfg`)

- `TREE` adds children of candidates recursively, and `survivors` only rescues a child
  under specific parent-link conditions: `deletion.rs:15-20`. A child observed this
  sweep under a parent link written in that same sweep (`commit/resource_write.rs:156-158`)
  is not a survivor if its parent is a root.

**Failure (trace):** r1 observed in sweep 1, then missed by complete scope s2 in
sweeps 2 and 3, so it becomes a root in sweep 3. r2 is observed in sweep 3 under s1,
whose parent is r1. Both are deleted. This needs a child scope to list a member
under a parent that its own scope reports missing twice, so it requires inconsistent
or racing AWS sources. Fixed by the same guard as 1.4.

### 1.6 Harness proxy: a failed timed-resume rebind kills the whole proxy owner — Bug (code confirmed; harness-only)
Model: `proxy_owner/` (`ProxyOwner_bindfail.cfg`)

- Timed resume (`RefuseFor` deadline reached) calls `self.rebind().await?` in the main
  loop: `crates/harness/src/proxy/owner.rs:82-84`. A bind error (`owner.rs:136`)
  propagates and ends the owner, cancelling all live sessions.
- The same failure via API `Control::Resume` (`owner.rs:124`) is only returned to the
  caller and the owner keeps running.

**Failure (TLC trace, 9 states):** session refused → `RefuseFor` until T → tick to T →
bind fails (port taken by another process) → owner fatal. Inconsistent with the API
path. **Fix:** handle the timed-resume error like the API path (record
`last_error`, stay Refusing or retry).

Related design question: `owner.rs:80` (`self.spawn(result?)`) makes any single
`accept()` error fatal, including transient ones such as EMFILE/descriptor exhaustion
(TLC: `ProxyOwner_acceptfail.cfg`, 3-state trace).

### 1.7 SQL policy lexer diverges from PostgreSQL on `<digit>e'...'` — Not exploitable on the deployed PostgreSQL 18 (defence-in-depth only)

**Deployment note (2026-12-08):** production runs PostgreSQL 18. Since PostgreSQL 15 the
scanner rejects numeric literals immediately followed by identifier characters
("trailing junk after numeric literal"), so `1e'...'` and `1pg_advisory_lock(...)` are
syntax errors on PG 18 and never reach execution. The lexer disagreement remains real
in the Rust and would matter only on PG ≤ 14, or if the policy were reused for other
dialects. Optional hardening: reject `[0-9][A-Za-z_]` in the lexer to mirror PG 15+.

*(Review: the Rust behaviour is confirmed by hand trace and TLC: the witness lexes as
"ok". Downgraded because no PostgreSQL grammar production accepts an integer followed
directly by a string constant, so PG ≤ 14 most likely raises a syntax error before
anything runs, and PG 15+ is believed to reject `1e` at the scanner. The PG claims are
from memory; no server was available. Related shapes such as `1pg_advisory_lock(14)` and
`$$x$$pg_advisory_lock(14)` share the "name not checked after digit/dollar-close"
property. Fixing the lexer to match PG is still recommended as defence in depth.)*
Model: `sql_policy_lexer/` (`SqlPolicyLexer_witness.cfg`)

- E-string start detection is suppressed when the preceding byte is a digit:
  `crates/engine/src/sql/policy.rs:149`, `token_start` at `:281-288`.
- PostgreSQL ≤ 14 tokenizes `1e'...'` as integer `1` followed by an E-string, in which
  `\'` is an escaped quote. The Rust lexer applies standard-string rules, so it thinks the
  literal closes early and treats a following `pg_advisory_lock(...)` as *inside* a literal.
- Witness: `SELECT 1e'\'' pg_advisory_lock(14) --'`.

**Impact:** potential denylist bypass in the read-only SQL policy. The denylist is the only
guard for advisory locks and `set_config`; `BEGIN TRANSACTION READ ONLY` (`run.rs:80`) does
not block those. **Caveat:** the project targets PostgreSQL 16-18, where `1e` is believed to
be rejected as trailing junk (unverified: no Postgres available), and no complete
executable statement was established. Treat as a lexer mismatch to fix (e.g. treat
`[0-9]e'` conservatively as an E-string, or reject it).

The lexer otherwise matches all 76 asserted outcomes in `crates/engine/tests/sql_policy.rs`
and is exhaustively correct (per the model) for all inputs up to length 4.

### 1.8 cmdb-ui Operations panel: rapid target switches during a slow load wedge the panel in Error — Bug (code confirmed; UI)
Model: `cmdb_ui_states/` (`OperationsPanel.cfg`; fix in `OperationsPanel_fixed.cfg`)

- The worker command channel is `sync_channel(1)`; `refresh` uses `try_send`.
- On `Err` the panel sets `state = Error(...)` **and `loaded = true`**:
  `crates/cmdb-ui/src/operations.rs:597-611`, so `activate()` never retries.

**Failure (TLC, 4 steps; confirmed in review):** activate → set target A (worker takes it
and is busy for up to 20 s; it drains commands only after the current load returns,
`operations.rs:438,449-453`) → set B (fills the 1-slot buffer; `set_database` resets
`in_flight` without cancelling, `:545-548`) → set A → `try_send` returns `Full` → Error with
`loaded=true` (`:606-609`), so tab re-entry via `activate()` (`:562`) never retries. Any later
explicit refresh (Refresh button, view change `:667`, database change `:555`, search change
`:624-631`) does recover. *(Review: corrected "only the Refresh button recovers".)* **Fix (validated in model,
`Fixed=TRUE`):** replace the buffered pending command instead of refusing (latest-wins),
or don't set `loaded=true` on a Full refusal.

### 1.9 cmdb-ui Investigation panel can hang in Loading forever if the reader fails to start — Bug (likely; low likelihood)
Model: `cmdb_ui_states/` (`InvestigationPanel_gen0.cfg`, `InvestigationPanel_silent.cfg`)

- If the reader runtime fails to build it publishes `Failed{generation: 0}`
  (`crates/cmdb-ui/src/investigate/worker.rs:50-52,155-163`); `poll()` drops it because
  the generation is never 0 once a reader exists (`investigate.rs:472`).
- If the thread spawn fails (`.ok()`), no event is sent at all.
- `ensure_reader` never restarts the reader.

**Failure:** panel stays in Loading until the app restarts (TLC: `LiveLoading` violated in
both configs; safety holds). **Fix:** publish the failure with the current generation and
let `ensure_reader` restart a dead reader.

### 1.10 Sweep scheduler admits pages after the first error — Bug (code confirmed; low to moderate)
Model: `sweep_scheduler/` (`SweepScheduler_admit_after_error.cfg`)

- The refill loop checks `first_error` only in the `while` guard
  (`crates/sweep/src/execution/scheduler.rs:56`).
- While the claim is awaited, the biased `select!` keeps draining completed pages, and
  `record_page` can set `first_error` (`:69-75`).
- The `Ok(leases)` arm then pushes every returned lease into `in_flight` with no
  `first_error` check (`:84-88`).

**Failure (TLC, 13 states):** page 1 commits; a claim is pending; page 2 fails and records
the error; the claim returns lease 3, which is admitted and processed. Up to
`concurrency - before` extra pages run after the first error. That means wasted AWS calls
and writes after the sweep has already failed. Related: the concurrency bound relies on
the claim contract `leases ≤ limit`, which `draining.rs:210-215` enforces but the scheduler
does not.

**Fix:** in the `Ok` arm, if `first_error` is set, release the leases instead of
processing them (mirroring the over-reserve handling at `draining.rs:210-215`).

---

## 2. Design questions

| # | Area | Behaviour | Source |
|---|---|---|---|
| D1 | Cadence scheduler | Cadence is pass-**start** based (`next_due = start + interval`); there is no per-profile gate on `last_completed`, so a profile finishing late in a pass can be swept again sooner than `interval` after its completion. This matches the tested contract (`cadence.rs:153-240`: starts 0,100,200; overruns start immediately), so it is a design note, not a defect. TLC counterexample to the stricter contract in `cadence_scheduler/tlc_candidate_spacing.log` (depth 7). | `crates/engine/src/cadence/scheduler.rs:177,190` |
| D2 | Cadence scheduler | Deferred work is dropped in a round that makes no progress. | `scheduler.rs:72` |
| D3 | Projection outbox | *(Review: original concern resolved.* The rebuild ack clears the marker only when the RB row's revision matched (`outbox.rs:112-115`). `mark_rebuild` and the ack both run under the single-deliverer lock 14,3 (`projection_delivery.rs:28`), and a rebuild requested mid-rebuild inserts a new RB revision that survives. No request is lost.*)* **New:** a crash between the RB-ack commit and `persist_identity` (`runner.rs:95,252-265`) leaves the RB row gone with a stale identity, so `rebuild_required` stays true until an operator rebuilds (`src/graph_rebuild.rs:28-41`). The graph itself is complete: this is a stuck over-report, not stale data. TLC: `RebuildPersisted` violated in `ProjectionOutboxDest.cfg`. | `crates/engine/src/inventory/postgres/outbox.rs:101-126`, `projection_state.rs:35-39` |
| D4 | Control jobs | `acquire` sets `accepting=true` unconditionally, so a drain does not survive a lease handover. | `crates/control/src/store/lease.rs:25` |
| D5 | Control jobs | `release()` does not recover a Running job: until next acquire, status shows running=1 with no live owner (safe via fencing, but visible). | `crates/control/src/store/lease.rs:58-65` |
| D6 | Control jobs | Lowering retention across restart leaves `admit` returning QueueFull until prune. | `crates/control/src/store/jobs.rs:76-84` |
| D7 | Memory queue | Unobserved finish with `REGION_UNAVAILABLE_DETAIL` parks the scope: no outcome, not counted in `summary()`; for a scope not marked region-unavailable it silently disappears from counts. | `crates/engine/src/inventory/memory_queue.rs:331-335,398-419` |
| D8 | Sweep pages | Repeated-token digest covers the whole merged request, so a multi-token tuple where one token cycles runs to `max_pages` instead of stopping early (bounded). | `crates/sweep/src/execution/page/cursor.rs` |
| D9 | Sweep pages | Mid-pagination Absent with a prefix → Partial, but EndpointAbsent → Unobserved. Inconsistent rules (both non-Complete). | `crates/sweep/src/execution/page/settlement.rs:24-26,50-57` |
| D11 | Resource deletion | Parent-cascade (`TREE`) deletes a child whose only live row is in a partial/failed/unworked scope, ignoring the child's own scope outcome. **Realistic without any source disagreement** (review): a stale parent link from an earlier sweep, the child's scope partial for two sweeps, and the parent retired → the child is deleted. Still fails under the 1.4 guard (`Guarded_NoLiveIncompleteScope.cfg`). Intended? | `completion/deletion.rs:15-20` |
| D12 | Resource deletion | Deletion does not check `sweeps.completed`; the drain deletes in incomplete sweeps when the scope's authority is complete. `sweeps.completed` (`success.rs:4`) ignores unobserved scopes and is vacuously true with no work. | `completion/success.rs:4` |
| D13 | Credentials cache | Clock assumption, not a general expiry guarantee: the local wall-clock sample determines both refresh cutoffs. TLC can serve provider-expired credentials when local lag exceeds the configured margin (depth 7, `credentials_cache/run_B_skewlag.log`); this does not establish that AWS accepts them. Default margin is 60 s; zero is allowed. A nonzero margin alone is insufficient unless it covers the expected clock error. | `crates/aws/src/model_credentials/cache.rs:36-65`, `options.rs:15-35` |
| D14 | Credentials cache | Availability trade-off, not a safety violation: after `refresh()` succeeds, `resolve()` rechecks the cache before returning. If the entry has reached its refresh cutoff, an otherwise valid credential can yield `Expired`. The result does not by itself mean the provider expiry passed; do not remove the freshness check merely to suppress it. | `crates/aws/src/model_credentials.rs:117-122`, `model_credentials/cache.rs:36-65,100-116` |
| D15 | Tag accumulation | A "Complete" tag observation is the union of all pages (including across a crash and resume), not a point-in-time snapshot, so a tag removed between pages is kept. A conflicting value for one key across pages fails the whole sweep (`settlement.rs:9-44`). Acceptable if AWS tag endpoints return a stable view; unverified. | `crates/sweep/src/execution/page/tag_endpoint/accumulation.rs` |
| D10 | Sweep pages | With one older sweep that has pending work, `Fresh` skips discovery and allocates a new ID; neither backend makes it a second active sweep. In memory, manifest creation returns `ActiveSweepConflict`. PostgreSQL can commit a manifest with no work, but nonempty seeding rejects the conflicting sweep ID before inserting work. Discovery still sees the older pending sweep; `MultipleActiveSweeps` requires multiple active queue IDs, not multiple manifests. The backends reject at different stages. | `crates/sweep/src/execution/collection/fleet.rs:59-75`; `crates/engine/src/inventory/memory_sweep/store.rs:178-184`; `crates/engine/src/inventory/postgres/work/manifest.rs:22-31`, `work.rs:23-35`, `accounts.rs:16-47` |

## 3. Observations

| # | Area | Note | Source |
|---|---|---|---|
| O1 | Schema install | `create_fresh` reports Incomplete as "already exists" rather than resuming — safe, misleading message. | `crates/engine/src/inventory/postgres/schema.rs:94-100` |
| O2 | Schema install | `ensure_tag_source` runs `ADD COLUMN IF NOT EXISTS` without the advisory lock the other ensure-steps take (likely safe via ALTER TABLE lock). | `schema/extensions.rs:226-231` |
| O18 | Schema install | Production open-or-create (`is_ready` then `create`) can return a spurious "inventory schema already exists" if another installer publishes between the two calls. Safe (refuses), not corruption. *(Found in review.)* | `src/serve_command/store.rs:13-18`, `schema.rs:43` |
| O19 | Schema install | A `NOWAIT` lock failure during an ensure-step propagates as an install error (not a silent retry). | `schema/extensions.rs:83-85,180-182` |
| O3 | Endpoint templates | `template.rs` has no unit tests (only integration coverage). | `crates/catalog-tool/src/endpoints/template.rs` |
| O4 | Endpoint templates | Two further partial `{region}`-only substitutions exist besides `template.rs`: `expanded_matches` (no `{{` escapes) and the runtime `substitute_region` (literal `str::replace`; rejects leftover braces, so no silent divergence) plus `sweep/.../discovery.rs:199`. Consistent today only because `derive.rs:173-175` emits just that placeholder. *(Review: refined; the earlier "lowercase `{region}` vs `Region` unbound fault" concern is retracted, since the runtime does not use `template.rs` for derived URLs.)* | `crates/catalog-tool/src/endpoints/exceptions.rs:248-261`, `crates/core/src/catalog/runtime/types/plan.rs:79-89` |
| O5 | Memory queue | Under a regressed clock an expired lease stays unclaimable until the clock passes the deadline again (delay only). | `memory_queue.rs:173-183` |
| O6 | Memory queue | `advance keep` computes the deadline as `max(observed + LEASE, current + 1)`; with a stale observation it extends the lease by only 1 ms past the current deadline. *(Review: corrected; it never shortens the lease.)* | `crates/engine/src/inventory/work.rs:255-267` |
| O20 | Commit lifecycle | The reference gate and lifecycle lock are taken before `validate_leases`, so a committer whose lease has expired can take the exclusive fence and run DRAINS before getting its StaleLease error. Safety holds; it blocks shared committers meanwhile. | `crates/engine/src/inventory/postgres/commit/locking.rs:102-104,125` |
| O21 | Commit lifecycle | Lease validation accepts `state IN(1,2)`, so terminal fencing relies on every terminal path setting `lease_until=0`. Correct today, but fragile. | `commit/batching/leases.rs:192`, `commit/validation.rs:240`, `queue/terminal/pages.rs:156`, `queue/terminal.rs:70-73`, `work.rs:76` |
| O22 | Commit lifecycle | Deferred settle reuses terminal flags computed at lifecycle time; safe only because the later FOR UPDATE validation pins the rows. | `commit/lifecycle.rs:139-148` |
| O7 | Bench process | If `start_kill()` errors, no kill is sent from this function; relies on `kill_on_drop(true)`. | `crates/cmdb-bench/src/suite/process.rs:291` |
| O8 | Bench process | Unconfirmed kill on a DB workload leaves the database registered (intentional per comment). | `process.rs:215-230` |
| O9 | Harness e2e | On timeout, `child.kill().await?` can replace the "exceeded" error with the kill error. | `crates/harness/src/e2e/collector.rs:138-143` |
| O10 | Harness e2e | Baseline/Sweep soft failures don't stop the run; rejection only at Counts (costs a full seed). | `crates/harness/src/e2e/` |
| O11 | Bench DB | Autovacuum disabled only for resources, tags, resource_scopes and the DynamoDB table. `inventory.tag_observations` is written by the seed (`engine/.../commit/tags.rs:15,65`) and joined by the read path (`inventory-read/src/pg/queries.rs:10,95-163`) but keeps autovacuum, so read benchmarks can be perturbed. *(Review: confirmed and made specific.)* | `crates/cmdb-bench/.../fixture.rs:129` |
| O13 | Harness proxy | Drain-timeout abort branch is effectively unreachable: `session::run`'s cancel select covers every await. `Counters.finished` excludes aborted tasks. | `crates/harness/src/proxy/session.rs:55-64` |
| O14 | Harness proxy | `body_framing` runs before status checks, so a header conflict on 1xx/204/304 is reported as a Framing error (defensible). | `crates/harness/src/proxy/message.rs:65` |
| O15 | SQL policy | Trailing backslash in an E-string sets `skip=1` with no following byte; result is still "unterminated" (harmless). | `crates/engine/src/sql/policy.rs:61` |
| O16 | SQL policy | Prefix check admits `WITH`/`EXPLAIN` statements that may contain DML; only `BEGIN TRANSACTION READ ONLY` limits them. | `crates/engine/src/sql/run.rs:80` |
| O17 | cmdb-ui estate | `estate_error` (connections or catalog-unavailable error) is not gated by loading, unlike `inventory_error`, so a reload with zero nodes keeps showing Failed and never shows Loading (cosmetic). | `crates/cmdb-ui/src/app/workspace.rs:335-339` |
| O23 | Sweep quiescence | Waiter registration before the final queue lookup (`activity.rs:37-39`) only prevents a *missed notification* (a parked sibling not helping), not a hang: producers re-claim their own children (`scheduler.rs:109-130`). `work.await?` (`activity.rs:42`) skips `leave()` and relies on every error path cancelling the executor (`draining.rs:154-156`, `parallel.rs:91-93,168-170`). |  `crates/sweep/src/execution/draining/parallel/activity.rs` |
| O12 | Sweep pages | `work_available=true` after a repeated-token terminal commit wakes idle siblings once (benign). | `crates/sweep/src/execution/page.rs:38` |

---

## 4. Model results

Results after the independent review pass (2026-12-08). "Reviewed" means a second agent
re-checked every action against the Rust, fixed the model where needed, and re-ran
every config.

| Model | Result | Distinct states | Findings | Reviewed |
|---|---|---|---|---|
| `schema_state/` | Pass | 1,488 / 1,816 | O1, O2, O18, O19 | yes |
| `endpoint_template/` | Pass (MaxLen 6 and 7, independent oracle) | 308,533 / 1,881,501 | O3, O4 | yes |
| `cadence_scheduler/` | Pass (+1 expected-fail stricter contract) | 174,634 | D1, D2 | yes |
| `memory_queue/` | Pass (safety + liveness) | 5,397,024 / 2,171 | D7, O5, O6 | yes |
| `pipeline_stages/` | Pass (3 specs) | 59 / 279 / 156 | O7–O11 | yes |
| `projection_outbox/` | Pass (safety + liveness); dest-change config **fails RebuildPersisted** | 39,505 / 10,749 (1.18M larger) | D3 | yes |
| `control_job_lifecycle/` | Pass (safety + liveness) | 81,843 / 42,711 | D4, D5, D6 | yes |
| `work_queue_lease/` | Pass synced clocks + liveness; **Fail under skew** (4-state trace) | 237,804 / 241,520 (9.7M larger) | Bug 1.1 | yes |
| `sweep_page/` | Pass | 7,009 / 7,009 | D8, D9, D10, O12 | yes |
| `fleet_lease/` | Hypothetical fenced + as-built G=C pass; **Fail overlap, reclaim, retained** | 769,159 / 79,897 | Bugs 1.2, 1.3 | yes |
| `resource_observation/` | Safe core pass; **3 bug properties fail**; pass with guard (D11 still fails) | 1,207 / 1,216 | Bugs 1.4, 1.5; D11, D12 | yes |
| `credentials_cache/` | Pass (safety + liveness; MaxWaiters 1 and 2); **Fail under clock lag** | 1,362,983 / 2,015,501 | D13, D14 | yes |
| `proxy_owner/` | Pass (safety + liveness); **Fail with bind/accept faults** | 204,978 / 1,117,707 | Bug 1.6; O13, O14 | yes |
| `sql_policy_lexer/` | Pass exhaustive (len ≤ 4) + 96 Rust test oracles; witness fails (expected) | 320,759 / 943 | 1.7 (not exploitable on PG 18); O15, O16 | yes |
| `cmdb_ui_states/` | Estate pass; Operations **fails NoRefusal**, passes with fix; Investigation **fails LiveLoading** | 7,148 / 5,368 / 201 / 167 | Bugs 1.8, 1.9; O17 | yes |
| `commit_lifecycle/` | Pass (safety + liveness; batch safety) | 657,212 / 50,048 | O20, O21, O22 | in progress |
| `sweep_worker_quiescence/` | Pass (2w, 3w, 3w+cancel; safety + liveness) | 594 / 7,027 / 8,587 | O23 | pending |
| `sweep_scheduler/` | Pass main; **Fail NoAdmitAfterError** (13-state trace) | 3,207 | Bug 1.10 | pending |
| `sweep_tag_accumulation/` | Pass (3 pages, 2 crashes; crash-equivalence holds) | 96,569 | D15 | pending |

## 5. Coverage and limits

These models cover the 16 stateful or concurrent protocols identified in the hand-written
crates (~60-80 files), not every line of the codebase. Out of scope: the generated SDK
dispatch crates, catalog overlays and kind maps, decoders, readers and exporters, the
graph-store Cypher layer, and CLI parsing. Each model is a bounded abstraction (small
numbers of workers, items and clock ticks), and TLC proves properties for those bounds
only. Each model's README lists its simplifications.
