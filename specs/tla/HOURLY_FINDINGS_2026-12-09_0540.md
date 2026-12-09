# AWS Inventory formal audit: 2026-12-09 05:40 UTC

Source pin: `9510bf0874fe4be2d7c1e8935efb0324b6e0b1c1`. This is bounded
model and source-review evidence, not proof of repository-wide Rust refinement.
The [findings follow-up](FINDINGS_FOLLOW_UP.md) tracks separately reviewed runtime
patches. This audit does not change or merge those patches.

| Lane | Evidence and open boundary |
| --- | --- |
| Sweep and admission | `crates/engine/src/limiter/adaptive.rs:40–79` samples the epoch independently of the permit CAS and publishes a new epoch before the reduced target; `bucket.rs:102–113` serializes throttle feedback, not admission. The existing once-per-epoch claim does not imply that a new-epoch request was admitted under the lowered target. Model these transitions separately in the in-progress adaptive limiter work (#9/#30); no runtime change here. |
| Fleet | [Source-cell model](fleet_source_cells/README.md) covers keyed cell pinning, initialization and bounded rejection. The existing credential-value cache models a different layer. |
| PostgreSQL | Exact [draft #272](https://github.com/lprior-repo/aws-inventory-v2/pull/272) rechecked at 471 states. Its one-miss alternate and same-round child protections are reachable. The native `crates/engine/src/inventory/postgres/` transaction tests still need a separate-authority, partial-completion case and explicit same-sweep child observation. Work-to-source authority aggregation and same-sweep replay are outside the bounded model. |
| Projection | [Rebuild page-budget model](graph_rebuild_page_budget/README.md) separates exact-bound completion from fault-free but nonconverging retries above the cap. The runtime fix must preserve bounded work and must not publish an incomplete graph as complete. |
| UI | `crates/cmdb-ui/src/worker/runner.rs:139–151` sends a revisioned snapshot and a session-scoped estate result separately; `worker/protocol.rs:53–106` applies different acceptance rules and bounds the drain. Consequently `cmdb_ui_states/EstateState.tla` now models them separately, with the former atomic assumptions checked as reachable counterexamples. This correction does not reclassify intentional stale filtering as a Rust bug. |
| Catalog | [Single-file publication model](catalog_file_publication/README.md) verifies cooperative exclusion and fresh byte comparison separately from multi-file publication. A process exit can leave a temporary marker; the helper does not guarantee progress past it. |

TLC safety, expected-negative, and reachability results are scoped in each model
README. No production services, AWS calls, or native crash injection were used.
