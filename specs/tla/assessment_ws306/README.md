# AssessmentWs306 — S3 duplicate replica tier premium / temporary export expiry

Stable ID: `aws-inventory-v2-aiws306`. Production module:
`crates/assessment/src/waste/ws306.rs`, including the pure
`record_finding` adapter from scoped S3 object evidence to a report finding.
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

- happy: repeat a valid replica object twice; without an authoritative scoped
  quote both results are not-assessed, and publication stays empty.
- failure: assess a replica with a positive interval, remove that required
  interval, then restore it. All three results remain not-assessed because no
  scoped rates are available; no earlier result or amount is published.
- edge: a proven expired export produces a hygiene flag with no billing claim.

`AssessmentWs306.tla` models the production no-quote contract. Verifier-only
price fixtures exercise arithmetic but are not evidence of an available
production quote.

## Invariants

EligibilityIsolatesCheck, ThresholdEitherSide, NotAssessedHasNoSavings,
PricedPremiumEqualsDelta, ExpiryNeverPrices, TtlUnknownNeverExpired,
ObservationIntervalRejectedAndRecovered, ReplicaIntervalDoesNotContaminateExport,
HistoryMatchesCalls,
ConsumerBoundaryMatchesPublic, NoUnverifiedPublication.

Witnesses: see `witnesses.tsv`; the `expect-violation` configs reach the
corresponding `HappyWitness`/`FailureWitness`/`EdgeWitness` states.
