# Resource observation / deletion lifecycle

TLA+ model of how a resource is observed, counted as missing, and deleted across sweeps.
Spec: `ResourceObservation.tla`. Checked with TLC (`MaxSweeps = 3`, 2 resources, 2 scopes).

## Current multi-sweep model

Run `scripts/verify-tla.sh specs/tla/resource_observation`. The main
`ResourceObservation.cfg` uses `Guarded = TRUE`. This follows the recursive
`TREE` query and second arm of `SOURCES` in
[deletion.rs](../../../crates/engine/src/inventory/postgres/completion/deletion.rs).
A live child observed in the sweep survives parent retirement. So does a
live child whose own scope lacks a complete outcome with prefix authority.
For an independently surviving resource, forcing a parent-owned facet to
missing requires that authority and no current observation. The safety
monitor treats a complete outcome without prefix authority as insufficient.

The model explores three drains, two resources and two scopes, with at most
one parent per scope. It checks safety only. The sibling `RetirementCascade`
model covers alternative parents. Neither is a proof of the SQL execution
or concurrent PostgreSQL isolation. `ReachDeletion.cfg` exercises deletion
with the production guards enabled. Configurations with `Guarded = FALSE`
reproduce the old behavior to test sensitivity to removal of the guards.

## Historical analysis before the survivor and authority fixes

The source descriptions, original results and review below refer to the
previous queries. In particular, the partial-scope counterexample for
`Guarded_NoLiveIncompleteScope.cfg` describes the earlier guard, which
protected only observed rows.

### Source files

| Area | File |
|---|---|
| Table defs | `crates/engine/src/inventory/postgres/schema/shared.rs` (resources :14, resource_facets :15, sweeps :16, resource_scopes :19, tag_observations :21, unresolved_refs :23, resource_parents :24, scope_outcomes :25) |
| Drain order | `crates/engine/src/inventory/postgres/completion.rs` (`excluded_roots` :14, `drain` :33-61, work gate :41, `scope_member_deletion` :63-89) |
| Authorities / misses | `completion/authorities.rs` (WORK :9, MISSES :15, MEMBER_MISSES :16, `stage` :18, `reduce` :51-64, `misses` :81) |
| Deletion roots, tree, sources, remove | `completion/deletion.rs` (ROOTS :12, TREE :15-20, SOURCES :21-24, `stage` :26-69, UPDATE :65, `remove` :71-84, DELETE :82) |
| Facet/parent retirement | `completion/facets.rs` (`retire` :10, parent-link delete :16-18, facet delete :19-20) |
| Sweep completion | `completion/success.rs` (MARK :4, `record` :6) |
| History unobserved | `completion/unobserved.rs` (HISTORY :34, `record` :37, insert/UPDATE :93) |
| Scope outcome enum | `crates/core/src/inventory/observation.rs` (enum :100-108, `as_str` :110-121) |
| Observation upserts | `commit/resource_write.rs` (resource_scopes INSERT :73, reset :80/:129, parents() :156-158), `commit/resources.rs:17` (LOAD: `seen` and `parents` CTEs for existing resources) |
| Reference reconcile | `references.rs` (`reconcile` :12), `references/guard.rs` (`has_related_rows` :58), `references/write.rs` (`batch` :101, `statuses` :147) |

## States

Per resource: `res[r]` (inventory.resources row present).

Per scope row `<<r,s>>` (resource_scopes):
- Absent: no row.
- Live(m), m in {0,1,2}: row present, `missing_complete = m`. Observation sets m = 0 (resource_write.rs:80,129; resources.rs:17).

Per parent link `<<child, s>>` (resource_parents): present or absent. Only scope `s1` has a parent (`r1`), and only `r2` is a member of `s1`.

Per scope outcome of the latest sweep: complete / partial / failed / unworked. Every non-complete outcome (partial, failed, and also inaccessible and unsupported, observation.rs:100-108) is the same to the SQL (`outcome <> 'complete'`, authorities.rs:9-14, success.rs:4). `unworked` means no work item, so no authority. The per-scope prefix flag (`work_queue.authority_complete`, authorities.rs:9) is a nondeterministic input per sweep.

Per sweep: `sweep` counter, `done` (= `sweeps.completed`).

Reference: one `unresolved_refs` row `r2 -> r1`, with `refRes` in {none, unresolved, resolved}.

## Transitions

One sweep is one atomic `Drain(outcomes, prefix, observations)` step. The work phase is nondeterministic. The drain runs only when no work is pending (completion.rs:41). Phases are listed in SQL order.

| From -> To | Trigger | Source |
|---|---|---|
| Absent -> Live(0) (scope row) and Absent -> present (resource) | Observation of `(r,s)` in a worked scope | resource_write.rs:73-80, :122-129; resources.rs:17 |
| Live(m) -> Live(0) | Re-observation in the same or later sweep resets the counter | resource_write.rs:80, :129; resources.rs:17 |
| Live(m) -> Live(m+1) capped at 2 | MISS: scope authority complete AND prefix, row not observed this sweep | authorities.rs:15 (MISSES) |
| Live(m) -> Live(2) (forced) | Child row of a retired parent, in SOURCES arm 2, regardless of observation or child authority | deletion.rs:23 (arm 2), :65 (greatest(...,2)), facets.rs:16-20 (link and facets retired) |
| Live(m) -> Live(2) (forced, not modeled) | `scope_member_deletion`: child scope row whose scope_members all vanished under the listing scope's complete authority, `observed_sweep <> sweep` | completion.rs:72-81 (not modeled, see Simplifications) |
| Parent link added | Observation of a member of a scope with a parent: every observed member gets its link (model: `addL = ob \cap LinkPairs`). FK to the parent resource: link to an absent parent fails the commit (model: drain not enabled) | resource_write.rs:156-158; resources.rs:17 |
| Parent link removed | Child row is a retire source (SOURCES arm 1 or 2); resource deleted (FK cascade) | facets.rs:16-18; shared.rs:24 |
| Present -> Absent (resource) | Resource in retire keys: ROOTS (all rows >=2), or TREE (child of a candidate parent via a link, not a survivor) | deletion.rs:12, :15-20, :18 (survivors), :82 (DELETE); completion.rs:50-56 |
| Row -> Absent | Resource deletion cascades to rows, links, refs | shared.rs:19, :24, :23 (ON DELETE CASCADE) |
| sweep.done := all worked scopes complete | MARK | success.rs:4 |
| ref: unresolved / resolved / none | Reconcile for changed keys (observed, deleted, or retire sources): resolved iff target present (abstraction, see Simplifications) | references/write.rs:101-171, guard.rs:58, references.rs:12; projection.rs:9-12 |

## Invariants

Checked as state invariants unless noted.

| Name | Meaning | Reviewer note |
|---|---|---|
| TypeOK | Type correctness | |
| FKIntegrity | rows and links imply present resources; links only on parented scopes | true by construction of the cascade; checks the cascade transcription |
| RefConsistent | ref row exists iff source present; resolved iff target present | the "resolved" half is a model abstraction (see Simplifications) |
| DoneSound | `done` implies every worked scope complete | **Tautological** in this model: `done' = doneNew` uses the same formula. It only re-checks the MARK transcription. |
| NoDeleteWithLiveIncompleteScope | No resource deleted while one of its live rows sits in a scope whose outcome this sweep is not complete | design question (Finding 3) |
| ObservedNotDeleted | A resource observed in the latest sweep is not deleted by it | Finding 1 |
| ObservedKeepsZeroMissing | A row observed in the latest sweep keeps `missing_complete = 0` | Finding 2 |
| MissOnlyOnComplete (action) | `missing_complete` increases only in a sweep whose scope outcome is complete | Finding 2 |

## TLC results

TLC version and parameters: `tlc` wrapper, `MaxSweeps = 3`, 2 resources, 2 scopes. Each configuration checks one property so each trace is isolated. Re-run after the review (see `## Review`).

| Config | Property | Result (after review) |
|---|---|---|
| Cfg_SafeCore.cfg | TypeOK, FKIntegrity, RefConsistent, DoneSound | **Pass.** No error. 166241 generated, 1207 distinct, 0 left. |
| ReachDeletion.cfg | NoDeletion (sanity: deletion reachable) | Violated, as expected. 59648 generated, 756 distinct at violation. |
| Cfg_ObservedNotDeleted.cfg | ObservedNotDeleted | **Violated.** 59756 generated, 769 distinct at violation. Finding 1. |
| Cfg_ObservedZeroMissing.cfg | ObservedKeepsZeroMissing | **Violated.** 60310 generated, 791 distinct at violation. Finding 2. |
| Cfg_MissOnlyOnComplete.cfg | MissOnlyOnComplete (action) | **Violated.** 66959 generated, 821 distinct at violation. Finding 2. |
| Cfg_NoLiveIncompleteScope.cfg | NoDeleteWithLiveIncompleteScope | **Violated.** 59760 generated, 770 distinct at violation. Design question, Finding 3. |
| Guarded_NoLiveIncompleteScope.cfg (`Guarded = TRUE`) | NoDeleteWithLiveIncompleteScope | **Violated.** 66653 generated, 807 distinct at violation. Finding 3 survives the guard. |
| ResourceObservation.cfg | all of the above, in one run | Stops at first violation (ObservedNotDeleted): 59885 generated, 770 distinct. |
| Fixed_Bugs.cfg (`Guarded = TRUE`) | ObservedNotDeleted, ObservedKeepsZeroMissing, MissOnlyOnComplete, TypeOK, FKIntegrity, RefConsistent, DoneSound | **Pass.** No error. 166250 generated, 1216 distinct, 0 left. TLC prints an optimistic collision estimate (1.1E-11) that is informational, not an error. |

Under the hypothetical guard (`Guarded = TRUE`, see Finding 2), NoDeleteWithLiveIncompleteScope still fails. That is Finding 3, a design question, not a guard issue.

Before the review, the same configs gave: SafeCore 82045 generated / 1836 distinct, Fixed_Bugs 82030 / 1821. The distinct counts changed because `addL` is now derived (no unlinked observed children) and the prefix flag is modeled; the verdicts did not change.

## Answer to the key question

- Deletion as missing (ROOTS) needs every scope row of the resource at `missing_complete >= 2`. In the modeled part, each step to 2 needs a complete, prefix-complete authority for that scope in that sweep (authorities.rs:15). So a MISS-driven deletion is backed by complete scope outcomes. Partial, failed and unworked outcomes never increment through MISSES.
- This is not the whole story. `scope_member_deletion` (completion.rs:72-81, not modeled) sets `resource_scopes.missing_complete = 2` and `completed_sweep` on child-scope rows using the authority of the scope that lists the member (`inventory.scope_members`, MEMBER_MISSES authorities.rs:16), not the child scope's own outcome. Those rows can then feed SOURCES arm 1 (completed_sweep = this sweep) and retire their facets. So "every missing-deletion is backed by the row's own scope" is false for that path.
- The sweep-level `completed` flag does not gate deletion. The drain runs and deletes even when the sweep is not completed (completion.rs:33-61 has no check on `sweeps.completed`). Deletion is gated per scope, not per sweep.
- Deletion through the parent tree and forced child-row updates (Findings 1-3) is not gated on the child's own scope outcome.

## Findings (potential bugs, rely on the code as written)

Review status (2026-12-08): each finding was re-derived from the SQL. Verdicts are in `## Review`.

1. **Observed child deleted with its parent (ObservedNotDeleted).** Trace (4 states, the TLC counterexample; `s1` may have any outcome in sweeps 1-2 since `r2` has no row yet):
   - Sweep 1: `r1` observed in `s2` (complete).
   - Sweep 2: `s2` complete, `r1` not observed, so `r1.s2` miss = 1.
   - Sweep 3: `r2` observed under `s1` (the scope whose parent is `r1`). The parent link is written in this sweep's commit (resource_write.rs:156-158 or resources.rs:17), before the drain. `s2` complete and `r1` not observed, so `r1.s2` miss = 2 and `r1` is a root (deletion.rs:12).
   - TREE (deletion.rs:15-20) makes `r2` a candidate through the link to `r1`. `r2`'s only row has missing 0, but because the link's parent is a candidate it is not a survivor (deletion.rs:18). The recursive arm (deletion.rs:19) cannot rescue it either, because `r1` is not a survivor. Both `r1` and `r2` are deleted, although `r2` was observed in the latest sweep. If `r2` also had an unlinked row (e.g. in `s2`) it would survive through that row (deletion.rs:18, first arm), but its linked `s1` row would still be forced to 2 by arm 2 (Finding 2).
   - Precondition: `r2` is observed under `r1` in the same sweep in which `r1` becomes a root. `r1` must have been absent from a complete scope in two consecutive complete sweeps, while `r2`'s scope lists `r2` under `r1` in the latest one. Cross-source disagreement (or a race) is required. A link written in an earlier sweep does not trigger this by itself (see Finding 3 for the non-inconsistent variant).

2. **Forced missing counter on child rows (ObservedKeepsZeroMissing, MissOnlyOnComplete).** deletion.rs:23 (arm 2) collects child rows of any retired parent, with no check of observation or of the child's scope outcome. deletion.rs:65 then sets `missing_complete = greatest(missing_complete, 2)` on those rows, and facets.rs:16-20 deletes the parent link and the facet rows for the same (child, scope). Consequences:
   - An observed child can be forced to 2 (ObservedKeepsZeroMissing). Same precondition as Finding 1: the parent must be retired in the sweep where the child was observed under it.
   - A child whose own scope is partial or failed can be forced to 2 with no complete authority (MissOnlyOnComplete). This needs no cross-source disagreement: a link written by an earlier observation, a child scope that is now partial, and a parent retired by its own complete scope. The forced 2 then acts as retirement of the membership under a parent that is gone, which may be intended, but it violates the "missing only on complete" reading, and the facets for that partial scope are deleted.
   - Trace for the unguarded case: `r1` root, `r2` observed in `s1` and linked to `r1`. `r2` survives via `s2`, and its `s1` row is forced to 2.
   - Hypothetical fix, tested in `Fixed_Bugs.cfg` (`Guarded = TRUE`): (a) treat rows observed this sweep as survivors, (b) exclude observed rows and rows whose own scope is not complete from arm 2 (deletion.rs:23). With both, the three properties pass.

3. **Design question: cascade deletion ignores the child's own scope outcome (NoDeleteWithLiveIncompleteScope).** A child whose only live row is in a partial or failed scope is deleted when its parent is deleted (TREE, deletion.rs:15-20). Realistic path, no cross-source disagreement needed: sweep k observes `r2` under `r1` (link written); later `s1` is partial (so `r2` is not re-observed and its row is not missed); `r1` then becomes absent from a complete scope for two sweeps and is retired; `r2` is a candidate through the stale link and its only row is in a non-complete scope, so it is deleted. If cascading from a parent is intended, this is fine, but it contradicts the "partial/failed never deletes" reading of the requirements. It still fails under the Guarded fix.

Observations that are not bugs as far as the model shows:
- `sweeps.completed` (success.rs:4) is set when no authoritative work item is non-complete. `unobserved` scopes (no work item) do not block it. Also, an empty sweep counts as completed. This does not affect deletion.
- `scope_member_deletion` (completion.rs:63-89) is a separate hierarchy with its own missing counter. It is not modeled (see Answer to the key question).

## Simplifications

- Two resources (`r1` parent of scope `s1`, `r2` member of `s1`, `s2` a plain scope), two scopes, `MaxSweeps = 3`. Parent tree depth is one (only `r2 -> r1`). The recursive survivor arm (deletion.rs:19, second arm of `survivors`) is modeled as one step (`Surv`, second part): a child of a survivor parent with a live row survives. Deeper chains (grandchildren, multiple recursion rounds) are not modeled.
- Each scope is one work item, so `source` equals `scope_key`. Ownership-source reduction (authorities.rs:51-64, `reduce` AND-combining) is not modeled. The prefix flag is modeled as a free boolean per sweep (`pre`), so authority = complete AND prefix, as in MISSES.
- Outcomes: complete, partial, failed (collapsed to "not complete", as SQL does), and unworked (no work item). `inaccessible` and `unsupported` are not modeled (both are non-complete, so collapsing them is safe). Unobserved history rows (unobserved.rs) are not modeled as outcomes; they are never work items, so they never give authority.
- The `excluded_roots` path (completion.rs:14-31, a never-started queue) is not modeled. It writes unobserved history and success but does not run the retirement. The model's all-unworked drain is the normal `drain` path.
- Observations are nondeterministic in each worked scope. A parent is never a member of its own child scope. Every observed member of a parented scope gets its link (`addL = ob \cap LinkPairs`, resources.rs:17). Observation of a child whose parent is absent is not enabled (the FK fails the commit).
- SOURCES arm 1 joins `resource_facets` on `source_key` (deletion.rs:22). The join is not modeled: arm 1 is over-approximated as if a facet always exists. Facet rows are written together with the scope row by observation, and facets are not modeled separately. Facet retirement (facets.rs:19-20) is not modeled, so the facet-based consequences of Findings 2 and 3 are not checked.
- `scope_members` / member misses (authorities.rs:16, completion.rs:63-89, including the forced `resource_scopes` updates at completion.rs:79-81) are not modeled. This is the main unmodeled path that can set `missing_complete = 2` without the row's own scope authority.
- Tag coverage (`tag_observations`: coverage, dedicated_sweep, dedicated_coverage; commit/tags.rs) is not modeled.
- References: one `unresolved_refs` row. The real resolution (references/matching.rs, authorization.rs) depends on matching fields, candidate kinds, reviewed-rule grants joined through `resource_facets`, and `ambiguous` status (schema shared.rs:23). The model abstracts all of this as "resolved iff target present". Reconcile runs for changed keys (observed, deleted, or retire sources, projection.rs:9-12); the model's `changed` set includes the retire sources for that reason.
- `last_seen` (MISSES sets it to `at`, authorities.rs:15) and sweep timestamps are not modeled.
- Liveness is not checked. With a bounded horizon of 3 sweeps, only safety and an action property are meaningful.
- The drain is atomic. The real drain runs only when no work is pending (completion.rs:41), so this matches.

## Files

- `ResourceObservation.tla`: the spec (`Guarded` constant: FALSE = code as written, TRUE = hypothetical fix).
- `ResourceObservation.cfg`: all properties (stops at first violation).
- `Cfg_SafeCore.cfg`, `Cfg_ObservedNotDeleted.cfg`, `Cfg_ObservedZeroMissing.cfg`, `Cfg_MissOnlyOnComplete.cfg`, `Cfg_NoLiveIncompleteScope.cfg`, `ReachDeletion.cfg`: one property per run.
- `Fixed_Bugs.cfg`: guarded variant.
- `Guarded_NoLiveIncompleteScope.cfg`: NoDeleteWithLiveIncompleteScope under the guard (Finding 3 check).

## Review

Reviewed 2026-12-08 by an independent reviewer against the Rust source (not against the earlier README).

What was verified:
- Every action (MISS, observation upsert and link write, ROOTS, TREE, survivors base and recursive arm, SOURCES arms 1 and 2, the greatest(...,2) UPDATE, facet and link retirement, cascade, reference reconcile, MARK) was checked against the SQL and the cited lines, including the full TREE/survivors SQL with its OR/EXISTS branches. The modeled `survivors` matches the SQL for depth one: base = live row with no link or a link to a non-candidate parent; recursive arm = live child of a survivor parent. The SQL's `ROOTS` and `ROOTS_SMALL` are equivalent.
- Observation writes the scope row and link for every observed member: the LOAD `seen`/`parents` CTEs cover existing resources (resources.rs:17), and resource_write.rs covers new ones. The drain runs after all work (completion.rs:41).
- The SOURCES UPDATE and the retirement order were checked: SOURCES, the forced update, and facets all run after MISSES and before the cascade, which is what the model does.

What was changed (all in this directory):
- `ResourceObservation.tla`:
  - Parent links are now derived: `addL = ob \cap LinkPairs`. The SQL writes a link for every observed member of a parented scope, so the old nondeterministic `addL` allowed observed children with no link (an impossible transition). An observation whose parent is absent is disabled, which models the FK failure of the commit.
  - The prefix flag (`work_queue.authority_complete`, a conjunct of MISSES) is now a nondeterministic per-sweep input `pre`. Previously MISSES was over-approximated as "complete" only.
  - `changed` for reference reconcile now includes the retire sources (projection.rs:9-12).
  - Corrected citations: MISSES is authorities.rs:15 (was :189), facets retirement is facets.rs:16-20 (was :189-192 / :17), and a note that DoneSound is tautological.
- `README.md`: corrected citations (facets.rs:16-20, guard.rs:58, write.rs:101-171, unobserved.rs:34/37/93, authorities.rs:51-64, completion.rs:41/33-61/50-56, references/write.rs:147); corrected the claim that the recursive survivor arm is "always empty" (it is modeled, one level); corrected the claim that every missing-deletion is backed by the row's own scope (`scope_member_deletion`, completion.rs:72-81, is not modeled and does not use the row's own authority); updated the Finding 1 trace to the TLC counterexample; added the guarded design-question cfg.

Corrections to the earlier README claims that were not model changes:
- "Each step to 2 needs a complete authority for that scope" is true only for the modeled MISS path (see above).
- The TLA comment cited MISSES at authorities.rs:189. The file has 103 lines; the constant is at :15.
- The `unobserved.rs` HISTORY/record/insert lines were off.

Final TLC results (edited spec, `MaxSweeps = 3`, `TLC_WORKERS=2`): see the table under "TLC results". All verdicts match the pre-review README except the state counts, which changed as explained there.

Finding verdicts:
- **1.4 (SOURCES arm 2 stages children of retired parents, forces missing_complete=2 with no observed or child-authority check, retires their facets)**: mechanically confirmed (consistent with TLC's `ObservedKeepsZeroMissing` and `MissOnlyOnComplete` counterexamples). No filter in the SQL prevents an observed child from being staged: the arm selects links by retired parent and non-retired child only (deletion.rs:23). Realism is split:
  - Observed-child variant (ObservedKeepsZeroMissing): **conditional bug**. It needs the parent to be retired in the same sweep in which its child is observed under it. That requires the parent to be absent from a complete scope in two consecutive complete sweeps while the child's scope lists the child under that parent in the latest one, that is, cross-source disagreement or a race. Downgraded from bug to conditional bug.
  - Partial-scope variant (MissOnlyOnComplete): **confirmed with consistent sources** (hand-derived from the same formulas; the TLC counterexample is the cross-source variant). Sweep 1 observes `r1` in `s2`, `r2` in `s1` (linked to `r1`), and `r2` in `s2`. Sweep 2: `s1` partial, `s2` complete without `r1` and without `r2`, so `r2.s2` misses once. Sweep 3: `s1` partial, `s2` complete without `r1`, and `r2` observed in `s2` again. `r1` is retired by its own complete scope, `r2` survives via its live `s2` row, and its `s1` row (partial) is forced to 2 with its facets deleted. This is a real but low-to-medium severity issue: it removes data for a non-complete scope, and it may be intended as retirement of a membership under a gone parent. Design decision needed.
- **1.5 (an observed child deleted with its retired parent via TREE; does survivors rescue it?)**: **confirmed mechanically, conditional on the same precondition as 1.4 (observed-child variant).** The full survivors SQL does not rescue `r2` when `r2`'s only live row is linked to the candidate `r1`: the base arm requires no link or a non-candidate parent (deletion.rs:18), and the recursive arm requires the parent to be a survivor, and `r1` has only a missing-2 row. If `r2` had another unlinked live row, it would survive through that row. The retirement itself is not gated on observation, so the trace holds.
- **Cascade design question (Finding 3)**: **confirmed, and realistic without any source disagreement**. Sweep 1 observes `r1.s2` and `r2.s1` (link). Sweep 2: `s1` partial, `s2` complete without `r1`. Sweep 3: `s1` partial, `s2` complete without `r1`. `r1` is retired (miss 2), `r2` becomes a candidate through the stale link, and its only row is in a partial scope, so it is deleted (blocked ghost set). The guard does not change this, because `r2` is not observed in sweep 3 (Guarded_NoLiveIncompleteScope.cfg fails). The TLC counterexample found by BFS is a shorter variant with cross-source disagreement; the stale-link variant follows from the same formulas and was confirmed by hand, not by a dedicated TLC run.

Known remaining gaps (not modeled; see Simplifications): `scope_member_deletion` (completion.rs:72-81), which can set `missing_complete = 2` and `completed_sweep` on child scope rows and thereby feed SOURCES arm 1 without the row's own authority; facet-level effects; `excluded_roots` (completion.rs:14-31); deeper parent trees (an intermediate node observed in the same sweep its parent is retired, for example) and ambiguous reference resolution.

Scratch files: TLC TTrace artifacts created during the runs were deleted from this directory. The scratch copy of the original spec and the scratch cfg outside the repo were deleted.
