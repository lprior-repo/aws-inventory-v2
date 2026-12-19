`AssessmentWec203` models the wec203 EC2 waste boundary: the two check IDs
(`legacy-gap`, `burstable-premium`), their eligibility gates, exclusions,
the metered observation window in milliseconds, and the scaled savings
projection. Arithmetic matches `crates/assessment/src/waste/wec203_core.rs`:
amounts are integers at the money scale of 10_000_000_000, the priced
threshold is one currency unit, and a delta prices only when it is strictly
positive and at least the threshold. Missing evidence is `Missing`, never
zero, and unknown stays `not-assessed` with no savings.

The `happy`, `failure`, and `edge` configurations check `TypeOK`,
`EligibilityIsolatesCheck`, `ThresholdEitherSide`,
`NotAssessedHasNoSavings`, `ExcludedBlocksGuidance`,
`PricedSavingsEqualsDelta`, `DuplicateEvidenceOneItemPerID`,
`HistoryMatchesCalls`, `ConsumerBoundaryMatchesPublic`, and
`NoUnverifiedPublication`. The `*.expect-violation.cfg` files target the
negated `NotReached*` witnesses as reachable witnesses for the
`HappyWitness`, `FailureWitness`, and `EdgeWitness` observations;
`witnesses.tsv` records the expected tool outcomes, not runs performed for
this change. No TLC execution is claimed here. These are bounded
safety/reachability checks, not Rust implementation proof; the Rust boundary
and its pure decision core are separate implementation evidence.
