# AssessmentWs306 — S3 duplicate replica tier premium / temporary export expiry

Stable ID: `aws-inventory-v2-aiws306`. Production module:
`crates/assessment/src/waste/ws306.rs` (register in
`crates/assessment/src/lib.rs` as `pub mod ws306;` during integration).
Consumer boundary: `report::csv::savings` (`SavingsRecommendationInput`,
`encode_savings_csv`), bead `aws-inventory-v2-aitsavings`.

## Checks

- `ws306.duplicate_replica_tier_premium`: an S3 replica object whose replica
  tier is priced above its source tier. Priced amount = the monthly premium
  over the proven tiered GiB, only when both tier rates, the quantity and a
  positive observation interval are proven evidence. Missing replica tier,
  source tier, quantity, rate or observation interval, and zero or negative
  intervals, yield `not-assessed` — never a guessed price. Restoring a positive
  interval recovers the computed premium.
- `ws306.temporary_export_expiry`: a temporary export whose observed age
  exceeds its proven retention TTL. Hygiene flag only: the priced premium is
  always zero, so no billing claim ever arises from the expiry alone. Unknown
  TTL is never recast as expired (`not-assessed`). Replica observation
  intervals are not evidence for this check and cannot suppress a valid TTL
  decision.

## Scenarios

- happy: same replica priced twice → identical results, no double counting.
- failure: replica priced, then the infrequent-access rate disappears →
  not-assessed, publication empty.
- edge: expired export flags with zero premium → publication empty.

## Invariants

EligibilityIsolatesCheck, ThresholdEitherSide, NotAssessedHasNoSavings,
PricedPremiumEqualsDelta, ExpiryNeverPrices, TtlUnknownNeverExpired,
ObservationIntervalRejectedAndRecovered, ReplicaIntervalDoesNotContaminateExport,
HistoryMatchesCalls,
ConsumerBoundaryMatchesPublic, NoUnverifiedPublication.

Witnesses: see `witnesses.tsv`; the `expect-violation` configs reach the
corresponding `HappyWitness`/`FailureWitness`/`EdgeWitness` states.
