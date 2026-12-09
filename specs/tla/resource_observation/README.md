# Resource observation / deletion lifecycle

TLA+ model of how a resource is observed, counted as missing, and deleted across sweeps.
Spec: `ResourceObservation.tla`. Checked with TLC (`MaxSweeps = 3`, 2 resources, 2 scopes).

## Source files

| Area | File |
|---|---|
| Table defs | `crates/engine/src/inventory/postgres/schema/shared.rs` (resources :14, resource_facets :15, sweeps :16, resource_scopes :19, tag_observations :21, unresolved_refs :23, resource_parents :24, scope_outcomes :25) |
| Drain order | `crates/engine/src/inventory/postgres/completion.rs` (`excluded_roots` :14, `drain` :33-60, `scope_member_deletion` :63-89) |
| Authorities / misses | `completion/authorities.rs` (WORK :9, MISSES :15, MEMBER_MISSES :16, `stage` :18, `misses` :81) |
| Deletion roots, tree, sources, remove | `completion/deletion.rs` (ROOTS :12, TREE :15-20, SOURCES :21-24, `stage` :26-69, UPDATE :65, `remove` :71-84) |
| Facet/parent retirement | `completion/facets.rs` (`retire` :10, parent-link delete :189-190, facet delete :191-192) |
| Sweep completion | `completion/success.rs` (MARK :4, `record` :6) |
| History unobserved | `completion/unobserved.rs` (HISTORY :17, `record` :20, insert/UPDATE :76) |
| Scope outcome enum | `crates/core/src/inventory/observation.rs` (enum :100-108, `as_str` :110-121) |
| Observation upserts | `commit/resource_write.rs` (resource_scopes INSERT :73, reset :80/:129, parents() :156-158), `commit/resources.rs:17` |
| Reference reconcile | `references.rs` (`reconcile` :12), `references/guard.rs` (`has_related_rows` :24), `references/write.rs` (`statuses` :61) |

## States

Per resource: `res[r]` (inventory.resources row present).

Per scope row `<<r,s>>` (resource_scopes):
- Absent: no row.
- Live(m), m in {0,1,2}: row present, `missing_complete = m`. Observation sets m = 0 (resource_write.rs:80,129).

Per parent link `<<child, s>>` (resource_parents): present or absent. Only scope `s1` has a parent (`r1`), and only `r2` is a member of `s1`.

Per scope outcome of the latest sweep: complete / partial / failed / unworked. Partial and failed are the same to SQL (anything not `'complete'`, authorities.rs:189 and success.rs:4). `unworked` means no work item, so no authority.

Per sweep: `sweep` counter, `done` (= `sweeps.completed`).

Reference: one `unresolved_refs` row `r2 -> r1`, with `refRes` in {none, unresolved, resolved}.

## Transitions

One sweep is one atomic `Drain(outcomes, observations, parent_links)` step. The work phase is nondeterministic. The drain runs only after all work (completion.rs:98). Phases are listed in SQL order.

| From -> To | Trigger | Source |
|---|---|---|
| Absent -> Live(0) (scope row) and Absent -> present (resource) | Observation of `(r,s)` in a worked scope | resource_write.rs:73-80, :122-129; resources.rs:17 |
| Live(m) -> Live(0) | Re-observation in the same or later sweep resets the counter | resource_write.rs:80, :129 |
| Live(m) -> Live(m+1) capped at 2 | MISS: scope authority complete, row not observed this sweep | authorities.rs:15 (MISSES), gated by `a.complete AND a.prefix` |
| Live(m) -> Live(2) (forced) | Child row of a retired parent, in SOURCES arm 2, regardless of observation or child authority | deletion.rs:23 (arm 2), :65 (greatest(...,2)), facets.rs:191-192 (facets retired) |
| Parent link added | Observation of a member of a scope with a parent (new rows: `WHERE is_new ... ON CONFLICT DO NOTHING`; existing rows: same clause in the LOAD statement) | resource_write.rs:156-158; resources.rs:17 |
| Parent link removed | Child row is a retire source; resource deleted (FK cascade) | facets.rs:189-190; shared.rs:24 |
| Present -> Absent (resource) | Resource in retire keys: ROOTS (all rows >=2), or TREE (child of a candidate parent via a link, not a survivor) | deletion.rs:12, :15-20, :18 (survivors), :82 (DELETE); completion.rs:113 |
| Row -> Absent | Resource deletion cascades to rows, links, refs | shared.rs:19, :24, :23 (ON DELETE CASCADE) |
| sweep.done := all worked scopes complete | MARK | success.rs:4 |
| ref: unresolved / resolved / none | Reconcile for changed keys (observed or deleted): resolved iff target present | references/write.rs:61-81, guard.rs:24, references.rs:12 |

## Invariants

Checked as state invariants unless noted.

| Name | Meaning |
|---|---|
| TypeOK | Type correctness |
| FKIntegrity | rows and links imply present resources; links only on parented scopes |
| RefConsistent | ref row exists iff source present; resolved iff target present |
| DoneSound | `done` implies every worked scope complete |
| NoDeleteWithLiveIncompleteScope | No resource deleted while one of its live rows sits in a scope whose outcome this sweep is not complete |
| ObservedNotDeleted | A resource observed in the latest sweep is not deleted by it |
| ObservedKeepsZeroMissing | A row observed in the latest sweep keeps `missing_complete = 0` |
| MissOnlyOnComplete (action) | `missing_complete` increases only in a sweep whose scope outcome is complete |

## TLC results

TLC version and parameters: `tlc` wrapper, `MaxSweeps = 3`, 2 resources, 2 scopes. Each configuration checks one property so each trace is isolated.

| Config | Property | Result |
|---|---|---|
| Cfg_SafeCore.cfg | TypeOK, FKIntegrity, RefConsistent, DoneSound | **Pass.** No error found. 82045 states generated, 1836 distinct, 0 left. |
| ReachDeletion.cfg | NoDeletion (sanity: deletion reachable) | Violated, as expected. Deletion is reachable. |
| Cfg_ObservedNotDeleted.cfg | ObservedNotDeleted | **Violated.** 31194 generated, 1170 distinct at violation. See Finding 1. |
| Cfg_ObservedZeroMissing.cfg | ObservedKeepsZeroMissing | **Violated.** See Finding 2. |
| Cfg_MissOnlyOnComplete.cfg | MissOnlyOnComplete (action) | **Violated.** See Finding 2. |
| Cfg_NoLiveIncompleteScope.cfg | NoDeleteWithLiveIncompleteScope | **Violated.** Design question. See Finding 3. |
| ResourceObservation.cfg | all of the above, in one run | Stops at first violation (ObservedNotDeleted). |
| Fixed_Bugs.cfg (`Guarded = TRUE`) | ObservedNotDeleted, ObservedKeepsZeroMissing, MissOnlyOnComplete, TypeOK, FKIntegrity, RefConsistent, DoneSound | **Pass.** No error found. 82030 states generated, 1821 distinct. |

Under the hypothetical guard (`Guarded = TRUE`, see Finding 2), NoDeleteWithLiveIncompleteScope still fails. That is Finding 3, a design question, not a guard issue.

## Answer to the key question

- Deletion as missing (ROOTS) needs every scope row of the resource at `missing_complete >= 2`. Each step to 2 needs a complete, prefix-complete authority for that scope in that sweep (authorities.rs:15). So a direct missing-deletion is always backed by complete scope outcomes. Partial, failed and unworked outcomes never increment.
- The sweep-level `completed` flag does not gate deletion. The drain runs and deletes even when the sweep is not completed (completion.rs:98-117 has no check on `sweeps.completed`). Deletion is gated per scope, not per sweep.
- Deletion through the parent tree and forced child-row updates (Findings 1-3) is not gated on the child's own scope outcome.

## Findings (potential bugs, rely on the code as written)

1. **Observed child deleted with its parent (ObservedNotDeleted).** Trace (4 states):
   - Sweep 1: `r1` observed in `s2` (complete).
   - Sweep 2: `s1` partial, `s2` complete, `r1` not observed, so `r1.s2` miss = 1.
   - Sweep 3: `r2` observed under `s1` (the scope whose parent is `r1`). The parent link is written in this sweep's commit (resource_write.rs:156-158 or resources.rs:17), before the drain. `s2` complete and `r1` not observed, so `r1.s2` miss = 2 and `r1` is a root (deletion.rs:12).
   - TREE (deletion.rs:15-20) makes `r2` a candidate through the link to `r1`. `r2`'s only row has missing 0, but because the link's parent is a candidate it is not a survivor (deletion.rs:18). Both `r1` and `r2` are deleted, although `r2` was observed in the latest sweep.
   - Precondition: a child scope still lists a member under a parent that its own scope reports missing twice. This needs inconsistent sources or a race. Links are only inserted (ON CONFLICT DO NOTHING) and are removed only by facets.rs:189-190 or cascade, so a link can outlive the observation that wrote it.

2. **Forced missing counter on child rows (ObservedKeepsZeroMissing, MissOnlyOnComplete).** deletion.rs:23 (arm 2) collects child rows of any retired parent. deletion.rs:65 then sets `missing_complete = greatest(missing_complete, 2)` on them. It does not check whether the child row was observed in this sweep, nor whether the child's scope authority is complete. Consequences:
   - An observed child can be forced to 2 (ObservedKeepsZeroMissing).
   - A child whose own scope is partial can be forced to 2 with no complete authority (MissOnlyOnComplete). Here facets for that scope are also retired (facets.rs:191-192), so data for a non-complete scope is removed.
   - Trace for the unguarded case: `r1` root, `r2` observed in `s1` and linked to `r1`. `r2` survives via `s2`, and its `s1` row is forced to 2.
   - Hypothetical fix, tested in `Fixed_Bugs.cfg` (`Guarded = TRUE`): (a) treat rows observed this sweep as survivors, (b) exclude observed rows and rows whose own scope is not complete from arm 2 (deletion.rs:23). With both, the three properties pass.

3. **Design question: cascade deletion ignores the child's own scope outcome (NoDeleteWithLiveIncompleteScope).** A child whose only live row is in a partial or failed scope is deleted when its parent is deleted (TREE, deletion.rs:15-20). The child's presence was not confirmed in this sweep. If cascading from a parent is intended, this is fine, but it contradicts the "partial/failed never deletes" reading of the requirements. It still fails under the Guarded fix.

Observations that are not bugs as far as the model shows:
- `sweeps.completed` (success.rs:4) is set when no authoritative work item is non-complete. `unobserved` scopes (no work item) do not block it. Also, an empty sweep counts as completed. This does not affect deletion.
- `scope_member_deletion` (completion.rs:63-89) is a separate hierarchy with its own missing counter. It was not modeled.

## Simplifications

- Two resources (`r1` parent of scope `s1`, `r2` member of `s1`, `s2` a plain scope), two scopes, `MaxSweeps = 3`. Parent tree depth is one (only `r2 -> r1`), so the recursive survivor step in deletion.rs:18 is always empty in this model.
- Each scope is one work item, so `source` equals `scope_key`. Ownership-source reduction (authorities.rs:225-238, `reduce` AND-combining) is not modeled.
- Outcomes: complete, partial, failed (collapsed to "not complete", as SQL does), and unworked (no work item). `inaccessible` and `unsupported` are not modeled. Unobserved history rows (unobserved.rs) are not modeled as outcomes.
- Observations are nondeterministic in each worked scope. A parent is never a member of its own child scope.
- Facets are not modeled separately; they are tied to scope-row presence. Facet retirement is noted in the findings but not checked.
- `scope_members` / member misses (authorities.rs:16, completion.rs:63-89) are not modeled.
- Tag coverage (`tag_observations`: coverage, dedicated_sweep, dedicated_coverage; commit/tags.rs) is not modeled.
- References: one `unresolved_refs` row, resolution recomputed for changed keys. Ambiguous resolution and multiple candidate targets (matching.rs) are not modeled.
- `last_seen` (MISSES sets it to `at`, authorities.rs:15) and sweep timestamps are not modeled.
- Liveness is not checked. With a bounded horizon of 3 sweeps, only safety and an action property are meaningful.
- The drain is atomic. The real drain runs only when no work is pending (completion.rs:98), so this matches.

## Files

- `ResourceObservation.tla`: the spec (`Guarded` constant: FALSE = code as written, TRUE = hypothetical fix).
- `ResourceObservation.cfg`: all properties (stops at first violation).
- `Cfg_SafeCore.cfg`, `Cfg_ObservedNotDeleted.cfg`, `Cfg_ObservedZeroMissing.cfg`, `Cfg_MissOnlyOnComplete.cfg`, `Cfg_NoLiveIncompleteScope.cfg`, `ReachDeletion.cfg`: one property per run.
- `Fixed_Bugs.cfg`: guarded variant.
