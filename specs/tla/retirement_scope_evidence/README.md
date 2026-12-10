# PostgreSQL retirement uses scope evidence, not the sweep marker (D12)

Pinned Rust source: `83d21e3e7ab991a0cbb44912f26ee8482a15e60a`. This is a bounded companion to [PostgreSQL sweep completion](../postgres_sweep_completion/README.md) and [parent-retirement cascade](../resource_observation/RETIREMENT-CASCADE.md), not a request to change the policy. The history marker summarizes current queue results. A terminal sweep with a partial independent scope can still provide complete evidence for another scope. Treating every unmarked sweep as nonauthoritative would discard that evidence; treating a marked sweep as uniformly authoritative would ignore scope-level prefix and generation checks.

| Model boundary | Implementation |
| --- | --- |
| `Skip` vs `Stage` | `crates/engine/src/inventory/postgres/completion.rs:33–49,91–102`: pending work blocks this drain. Otherwise, the marker update is attempted before staging authority, counting misses, and retiring resources. `success::record` returns unit; no completed-marker check or affected-row branch gates the remainder. |
| `Stage` marker | `completion/success.rs:4–16`: an initially unmarked sweep marks successful when no current positive-generation queue row has a non-complete (including missing/default-partial) outcome. The marker does not check prefix authority. B is always modeled current; A may be noncurrent. |
| `Stage` miss / retire | `completion/authorities.rs:9–16,28–37` filters current positive-generation work, then requires complete outcome and complete prefix for the tracked source, excluding a current sighting or a previously counted same-sweep miss. `completion/deletion.rs:12–22,36–49,77–89`: the tracked root has exactly one scope and no parents, so after its second eligible miss it has no live scope and is retired. The model's `misses = 2` is a threshold witness before deletion, not a claim that a deleted scope row is still persisted or that its miss count can be queried. |
| `Commit` / `Abort` | `commit.rs:217–236,245–264`: drain and outbox updates are within the transaction. The abstraction publishes the staged effect atomically or leaves prior observations unmodified on abort; it does not equate a lost COMMIT acknowledgement with rollback. |

Separate regression [#294](https://github.com/lprior-repo/aws-inventory-v2/pull/294) runs this case on two disposable PostgreSQL 18.7 databases in both terminal orders: no reconciliation before drain, only A retires, B's durable evidence is unchanged, and the sweep marker remains unset. Requiring the success marker before retirement was an intentional negative control, not a production change. Existing tests cover separate pieces: `crates/engine/tests/postgres_page/exclusions.rs:30–68` shows retirement with an *excluded* child and a **successful** marker (not this failed-marker scenario), and `crates/engine/tests/serve_resolution.rs:159–187` checks failed/pending sweep history without the two-scope retirement case. TLC remains independent of the scoped native regression; it is not a proof of the engine or of all reachability.

## TLC 1.8.0

| Configuration | Expected outcome | Distinct states |
| --- | --- | ---: |
| Positive | Type, transaction visibility, and independently enumerated eight-fixture outcome invariants pass | 30 |
| NoUnmarkedRetirement | Source counterexample: A retires while independent current B is partial, so history is not marked | 17 |
| RequireCompletedFault | Hypothetical marker gate fails `ExactScopeOutcome`: it suppresses A's second valid miss | 17 |
| IgnorePrefixFault | Hypothetical prefix omission fails `ExactScopeOutcome`: even a marked sweep cannot attest to A's missing prefix | 23 |
| RetirementAbortReach | Expected reachability: same A/B reconciliation can stage and abort without publication | 18 |

The fixture is one account, one regular drain and one previously seen single-scope root. It assumes no prior same-sweep counting, no parent/member cascade and no duplicate normalized authorities. The only current-sighting fixture reflects an observed row with misses reset to zero; the two noncurrent/prefix-deficient shapes are checked as persisted-state inputs, not claimed to be generated or reachable by all collectors. Empty/excluded-only success, marker timestamp, transaction retry, graph/facet delivery, storage concurrency, and broad TLA+/Rust refinement remain outside scope. This is not a new deletion rule, an authorization signal, or completeness proof.

Use official `tla2tools.jar` SHA-256 `28db9aefb82351b746c3d87cfab58a9c82ae704ebcc9ee7544b79e68462d6f1b`. Copy the model and configurations to scratch, then run `java -Xmx192m -cp /path/to/tla2tools.jar tlc2.TLC -workers 1 -config Positive.cfg RetirementScopeEvidence`. The other configurations intentionally fail their expected invariant; an unrelated TLC error is not a pass.
