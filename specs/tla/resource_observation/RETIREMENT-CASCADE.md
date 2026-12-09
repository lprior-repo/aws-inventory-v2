# Parent-retirement cascade: paired PostgreSQL model

RetirementCascade is a focused companion to ResourceObservation, whose historical Guarded experiments encode a different policy. This model starts after authoritative misses are applied and covers the parent-driven branch of PgStore retirement. It does not replace the historical configurations or relabel their counterexamples.

## Source mapping

- The root set and candidate closure follow completion/deletion.rs ROOTS, ROOTS_SMALL, and the first recursive term in TREE: start with resources without live scope rows, then walk outgoing parent links. One account is fixed; row and link identifiers represent exact composite keys.
- The survival closure follows the second recursive term in TREE. A live scope row keeps the child if it is currently observed, lacks independently complete prefix authority, has no parent for its scope, or has a parent outside the candidate set. An already surviving parent then protects descendants through live rows of that exact scope. Iterating the monotone sets at most the number of resources reaches a fixed point; ClosureReached checks it on every fixture.
- Src1 covers the unchanged ordinary source-retirement arm for a two-miss facet completed this sweep. Src2 covers only surviving children whose exact scope was not observed this sweep, was independently complete with a complete prefix, and has no parent outside the retired set. Forced misses derive only from Src2. An independently complete-but-absent child can still retire when its parent retires; this is not a new universal two-miss policy.
- Scope authority means one exact stored ownership scope, including the parent key and any bound-input identity. In production, work/transitions.rs ownership_scope_bytes encodes those components; completion/authorities.rs combines authority by that byte key. Distinct scopes are exercised with alternate parents. The same-scope alternate-parent fixture is a defensive legacy shape, not claimed reachable through normal Rust writes.

## Reproduce

From this directory, use the repository's TLC tool:

    java -XX:+UseParallelGC -cp /path/to/tla2tools.jar tlc2.TLC -workers 1 -config RetirementCascade.cfg RetirementCascade.tla

Use the four alternative configurations below as intentionally failing mutation checks. Each switches off one check without modifying production source.

| Configuration | Expected result | Fresh TLC evidence |
|---|---|---|
| RetirementCascade.cfg | Four invariants pass | 13 initial fixtures; 26 distinct, 39 generated, depth 2, queue exhausted |
| RetirementCascadeOldSurvivors.cfg | UncertainLiveRowsSurvive fails | Currently observed child would be deleted |
| RetirementCascadeOldSources.cfg | ForcedMissGrounded fails | Currently observed facet would get a forced miss |
| RetirementCascadeNoAlternateParent.cfg | ForcedMissGrounded fails | Defensive same-scope alternate parent survives |
| RetirementCascadeNoPrefix.cfg | UncertainLiveRowsSurvive fails | Complete outcome with an incomplete prefix is insufficient |

The 13 fixtures include current observation, partial outcome, complete outcome with incomplete prefix, missing authority, independently complete absence, an already stale row, observed/partial/complete source facets on a surviving resource, alternate real and defensive parents, and two-level survival and retirement. Expected result sets are stated independently of the closure and source computations.

## Limits

This finite snapshot model does not replay runtime or SQL. It assumes the post-MISSES rows and staged authorities. It does not prove authority construction, transaction isolation, PostgreSQL cascades, source facet recomputation, projection/outbox delivery, graph persistence, or large-account performance. The separate earlier scope-member deletion in completion.rs remains outside this proof. The model does not show that retained children eventually get independently observed or deleted. Use it as a bounded parent-retirement contract alongside the real PgStore regression.
