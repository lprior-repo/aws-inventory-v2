# CostTrendAib20 — bounded model of the aib20 aggregate cost trend point decision

Source: `crates/assessment/src/finance/cost_trend.rs` (`make_point`,
`calculate_drift`), decision core in
`crates/assessment/src/finance/cost_trend/decision.rs`
(`point_value_arm`, `point_value_arm_spec`, `drift_allowed`).

## States

- `phase`: `decide` -> `settled`.
- `coverage[p]` in `{complete, partial, unobserved, missing}` per period (3 bounded periods).
- `values[p]` in `{-10, 0, 10}` (signed minor units; refunds preserved).
- `presence[p]` records whether a ledger total exists, independently of its signed net;
  a present `0` is therefore distinct from an absent total.
- `arms[p]`: published point arm, derived by `PointArm(p)` mirroring
  `point_value_arm_spec`: unobserved/missing+present = `conflict`; unobserved without
  a total = `gap-unobserved`; partial+present = `observed`; complete without a total =
  `observed-zero`; partial without a total = `gap-partial`; else `gap-missing`.
- `accepted`: no period published `conflict`.

## Transitions

- `Decide`: single bounded derivation step computing all arms and acceptance.
- `Settle`: terminal stuttering.

## Invariants checked (`CostTrendAib20.cfg`)

- `TypeOK`: bounded types.
- `GapNeverZero`: gap markers never coincide with successful arms.
- `ZeroRequiresComplete`: `observed-zero` only for complete coverage with no ledger total.
- `UnknownCoverageWithCostsIsConflict`: missing or unobserved coverage carrying a
  present total is a typed conflict, never accepted (adverse requirement).
- `PartialPresentRemainsObserved`: partial coverage with a present total remains
  observed for aggregation; annualization separately rejects the incomplete window.
- `ZeroNetGapRejected`: a present zero-net total in missing or unobserved coverage is
  a conflict, not an absent total.
- `AcceptedHasNoConflict`: acceptance implies no conflict arm anywhere.
- `ArmsAreDisjoint`: point arm derivation is a total deterministic function.
- `PointArmsMatchCoverage`: independently enumerates all eight coverage/presence cases,
  including partial without a ledger total as a genuine gap, never an observed value.
- `AcceptanceMatchesCoverage`: acceptance is equivalent to the absence of any
  present total with missing/unobserved coverage, independent of the chosen arm.

## Witness probes (`expect-violation` configs)

- `CostTrendAib20.missing-costs.expect-violation.cfg`: missing coverage carrying ledger costs is rejected.
- `CostTrendAib20.zero-net-gap.expect-violation.cfg`: a present zero-net total in missing coverage is rejected.

- `happy`: fully observed year publishes observed points and is accepted
  (`NotReachedHappy` reachable).
- `edge`: a missing source period publishes `gap-missing`, not a successful zero
  (`NotReachedEdge` reachable).
- `failure`: an unobserved source with costs is rejected, never accepted
  (`NotReachedFailure` reachable).

Expected TLC exit codes and first diagnostics are recorded in `witnesses.tsv`.
Run `check.sh` (needs `TLC_JAR`) or `scripts/verify-tla.sh specs/tla/assessment_aib20`.
