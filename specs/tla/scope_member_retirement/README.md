# Scope-member retirement

Source: `9510bf0874fe4be2d7c1e8935efb0324b6e0b1c1`. One account, one child scope row and two independent membership keys. Models only the scope-member path, not the separate resource parent cascade or the decision to physically delete a resource.

| Transition | Runtime anchor |
| --- | --- |
| Seen resets a membership's miss streak | `crates/engine/src/inventory/postgres/commit/scope_members.rs:8–13,21–39`; duplicates collapse before upsert. The membership is emitted from a work-only listing row by `crates/sweep/src/execution/page/assembly/chunk.rs:70–105`, not necessarily from a deployed parent resource. |
| Only complete, prefix-complete authoritative absence increments the streak | `crates/engine/src/inventory/postgres/completion/authorities.rs:9–16,32–37,51–76`; authority uses current generation, aggregated completeness, and excludes already-accounted sweeps. A model step abstracts a distinct settlement round. |
| Last vanished member can force the unobserved child's scope miss count to two | `crates/engine/src/inventory/postgres/completion.rs:41–57,72–81`; SQL excludes any still-live alternative for the affected child, uses the same account and snapshot, and does not independently require child authority. `completion/deletion.rs:12–14` is a later scope-presence check, not modeled here. |

TLC positive: 471 distinct states, no violation. Controls remove alternative protection, ignore same-round child observation, or count partial absence; they reject `NoForceWithAlternative`, `NoForceWhenObserved`, or `CompleteMissOnly`, respectively. The reachability config negates the last-member forcing outcome and confirms it can occur. Two is a threshold, not physical resource deletion.

Existing PostgreSQL integration checks the ordinary alternative/last-member path in `crates/engine/tests/postgres_page/transactions.rs:85–155`. This PR does not claim additional runtime tests. The next useful cases are re-observation between misses, an exactly-one-miss alternative, and incomplete authority. Index/transaction concurrency, unknown ancestry, and live AWS are outside this model.
