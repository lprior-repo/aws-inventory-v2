# Projection rebuild page budget and retry restart

Scope: one stable snapshot's page count across repeated, fault-free,
serialized projection attempts, with a durable full-rebuild outbox row and a
graph modified in place. This is neither an acknowledgement/identity model
nor a proof of exact Redis/PostgreSQL behaviour. There are no updates,
ownership changes, network failures, tags, per-resource edge pagination or
cross-store transactions. "Page" is a compact counter abstraction; an exact
bound can still succeed because the terminal probe can establish exhaustion.

| Transition | Source on main 9510bf0 |
| --- | --- |
| Start/retry: clear graph and open snapshot; each pass starts its cursor at None | crates/engine/src/inventory/projection/runner/rebuild.rs:80–94, 118–122 |
| Write bounded node pages; only complete nodes enable the edge pass | runner/rebuild.rs:88–94, 118–135, 146–161 |
| Distinguish exact boundary (empty one-row probe) from another page | runner/rebuild.rs:134–137 |
| Finish snapshot; insufficient page budget retains full rebuild marker | runner/rebuild.rs:95–103; projection/runner.rs:129–137 |
| Successful completion can acknowledge after both passes and snapshot finish | runner/rebuild.rs:95–103 |
| Incomplete is reported, not retried inside that caller drain; a new run starts over | src/graph_rebuild.rs:29–40, 63–70 (separate invocations are fair in this model) |

With budget two, an exact-bound snapshot passes liveness and safety
(10 distinct states). With three pages, acknowledgement liveness fails
despite fair attempts (6 states); safety still holds (6 states) and the
reachable-incomplete challenge fails as required (6 states). The
counterexample repeats clear, the same two node pages, budget detection,
and incomplete return; the edge pass never starts. Official TLC 1.8.0, one
worker, JAR SHA-256 28db9aefb82351b746c3d87cfab58a9c82ae704ebcc9ee7544b79e68462d6f1b.

The runtime budget is 10,000 resource pages per pass and the CLI uses
batch size 1,000; therefore a stable snapshot with more than 10 million
resources lies outside this rebuild path's guaranteed-convergence domain
(assuming each nonterminal page is full). Do not remove bounded-work guards
to address this. A future design needs explicit scale and restart policy,
such as durable generation/continuation state with a fenced completion
boundary, or supported capacity with nondestructive preflight and a
distinct terminal capacity outcome. This model adds no runtime change.
