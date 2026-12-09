# Findings follow-up

This ledger pairs the [findings](FINDINGS.md) with implementation and evidence. A linked pull request is not proof of landing or of native end-to-end validation. The [coverage ledger](STATE_MACHINE_COVERAGE.md) distinguishes source review, bounded models, and verified runtime behavior.

| Finding | Follow-up | Scope still open |
| --- | --- | --- |
| 1.1 | [#262](https://github.com/lprior-repo/aws-inventory-v2/pull/262) claim/resume clock; [#266](https://github.com/lprior-repo/aws-inventory-v2/pull/266) exact persisted continuation deadline | Commit observation clock remains separate |
| 1.2 | [#263](https://github.com/lprior-repo/aws-inventory-v2/pull/263) unique owner per independent account run | Same-attempt semantics unchanged |
| 1.3 | [#265](https://github.com/lprior-repo/aws-inventory-v2/pull/265) fences direct/grouped writes | Renewal/release unchanged; admitted transactions can settle before takeover |
| 1.4, 1.5, D11 | [#261](https://github.com/lprior-repo/aws-inventory-v2/pull/261) parent cascade guard | Separate scope-member retirement and D12 not resolved |
| 1.6 | [#260](https://github.com/lprior-repo/aws-inventory-v2/pull/260) timed rebind fallback | Fatal accept handling is separate |
| 1.7 | No validated runtime change in this batch | Separate defensive follow-up |
| 1.8, 1.9 | [#259](https://github.com/lprior-repo/aws-inventory-v2/pull/259) UI refresh and startup recovery | Native UI smoke and unexpected disconnect/panic semantics |
| 1.10 | No runtime fix in this batch | Verify scheduler refill after the first error |
| D3 | [#264](https://github.com/lprior-repo/aws-inventory-v2/pull/264) atomic rebuild acknowledgement and destination identity | No cross-store atomicity claim |
| D10, D13, D14 | [#258](https://github.com/lprior-repo/aws-inventory-v2/pull/258) model/source notes clarified | Documentation, not runtime changes |
| Saved workspace | [#267](https://github.com/lprior-repo/aws-inventory-v2/pull/267) blocks rewrite after partial load | Native UI check remains separate |

[#257](https://github.com/lprior-repo/aws-inventory-v2/pull/257) and [#268](https://github.com/lprior-repo/aws-inventory-v2/pull/268) add bounded models and checks. They do not establish full Rust refinement. Other design questions remain open unless independently resolved.
