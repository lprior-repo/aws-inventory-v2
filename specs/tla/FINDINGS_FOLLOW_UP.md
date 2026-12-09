# Findings follow-up

This ledger pairs the [findings](FINDINGS.md) with implementation and evidence. A linked pull request is not proof of landing or of native end-to-end validation. The [coverage ledger](STATE_MACHINE_COVERAGE.md) distinguishes source review, bounded models, and verified runtime behavior.

| Finding | Follow-up | Scope still open |
| --- | --- | --- |
| 1.1 | Integrated [#271](https://github.com/lprior-repo/aws-inventory-v2/pull/271); [#262](https://github.com/lprior-repo/aws-inventory-v2/pull/262) claim/resume clock; [#266](https://github.com/lprior-repo/aws-inventory-v2/pull/266) exact persisted continuation deadline | Commit observation clock remains separate |
| 1.2 | [#263](https://github.com/lprior-repo/aws-inventory-v2/pull/263) unique owner per independent account run | Same-attempt semantics unchanged |
| 1.3 | Integrated [#271](https://github.com/lprior-repo/aws-inventory-v2/pull/271); [#265](https://github.com/lprior-repo/aws-inventory-v2/pull/265) fences direct/grouped writes | Renewal/release unchanged; admitted transactions can settle before takeover |
| 1.4, 1.5, D11 | [#261](https://github.com/lprior-repo/aws-inventory-v2/pull/261) parent cascade guard | Separate scope-member retirement [bounded model](scope_member_retirement/README.md); D12 remains open |
| 1.6 | [#260](https://github.com/lprior-repo/aws-inventory-v2/pull/260) timed rebind fallback | Fatal accept handling is separate |
| 1.7 | No validated runtime change in this batch | Separate defensive follow-up |
| 1.8, 1.9 | [#259](https://github.com/lprior-repo/aws-inventory-v2/pull/259) UI refresh and startup recovery | Native UI smoke and unexpected disconnect/panic semantics |
| 1.10 | [#270](https://github.com/lprior-repo/aws-inventory-v2/pull/270) refuses work returned by a pending claim after the first recorded error | Already admitted work drains; release still uses ordinary settlement and may fail or time out |
| D3 | [#264](https://github.com/lprior-repo/aws-inventory-v2/pull/264) atomic rebuild acknowledgement and destination identity | No cross-store atomicity claim |
| D10, D13, D14 | [#258](https://github.com/lprior-repo/aws-inventory-v2/pull/258) model/source notes clarified | Documentation, not runtime changes |
| Scope-member retirement | [#276](https://github.com/lprior-repo/aws-inventory-v2/pull/276) adds real PostgreSQL coverage for separately owned children | Regression coverage, not a new runtime rule |
| Standalone slice exhaustion | [#281](https://github.com/lprior-repo/aws-inventory-v2/pull/281) prevents a stale sample from clearing an observed deadline | Already-admitted work may still finish after the cutoff |
| Inclusive deadline | [#285](https://github.com/lprior-repo/aws-inventory-v2/pull/285) verifies the executable threshold predicate with Verus | Not a proof of clock, scheduling, or atomic publication behavior |
| Stale topology impact | [#283](https://github.com/lprior-repo/aws-inventory-v2/pull/283) discards invalidated replies after navigation | Focused Makepad tests, not end-to-end GUI coverage |
| Saved workspace | [#267](https://github.com/lprior-repo/aws-inventory-v2/pull/267) blocks rewrite after partial load | Native UI check remains separate |

[#257](https://github.com/lprior-repo/aws-inventory-v2/pull/257) and [#268](https://github.com/lprior-repo/aws-inventory-v2/pull/268) add bounded models and checks. They do not establish full Rust refinement. Other design questions remain open unless independently resolved.

The [live-page receipt check](native_snapshot/README.md#separate-live-page-receipt-boundary) distinguishes in-memory page encoding from returning a result after PostgreSQL finish. The catalog bootstrap still publishes individual stages into a shared root: local existing-catalog acceptance does not prove one coherent generation after a late failed bootstrap; local verification must stop on bootstrap error. This is a source-review observation, not a verified release defect.
