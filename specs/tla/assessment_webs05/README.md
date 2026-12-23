# webs05 EBS retention waste model

`AssessmentWebs05.tla` gives a bounded transition model of the pure
`waste::webs05` classifier (`crates/assessment/src/waste/webs05.rs`,
`classify`, table-driven per stable ID), including the typed unknown result for a
monthly rate resolved in a different region plus the public result/consumer
boundary: each call evaluates one (check, evidence) input, appends the exact
outcome to `history`, mirrors it into `public_result`/`consumer_result`, and
publishes savings only for a priced match whose amount exactly matches the
current finding's recorded positive gross USD-micros basis.

The production batch boundary groups observations by the complete
`ResourceKey` plus check ID. `ScopedIdentityBatch` models the same local EBS
volume ID in two regions: identical replay collapses, while identical and
different evidence for the other region remain distinct. It verifies both
scoped-key collision orders, separate policy IDs on one resource in both
orders, and conflicting evidence for one scoped key in both arrival orders.
This identity batch check is intentionally orthogonal to the single-observation
classifier transition below.

The spec mirrors the Rust gate order exactly: protection, retention, kind,
per-check signal, observation interval, dependency scope, threshold, then the
known rate's region match and pricing join. `PriceOutcome` follows the cargo `price` fn: zero or negative
quantity/rate are invalid, priced quantity must equal the proven provisioned
size, and an incomplete price scope or mismatched priced quantity is an
explicitly unpriced match with savings 0 — never a fabricated amount. The
production projection also requires the finding's recorded positive gross
USD-micros to equal the outcome micros exactly; `ProvenanceMismatchRejected`
models an otherwise priced outcome whose recorded basis is inflated, and
ensures it is not published.

## Scenarios and configurations

Seven bounded scenario constants, each with a `.safety.cfg` checking safety
predicates, including a scenario completion condition, and a `.expect-violation.cfg`
checking that its positive witness is reachable through the expected exit-12
counterexample. The
finite model bounds use observed days {-1, 30, 31, 32, 40}, windows
{-1, 30, 31, 90}, quantities {-1, 100} GiB and rates {-1, 5,000}
USD-micros/GiB-month; savings publications range only over the
witness outcome (500,000 USD-micros) and the mismatched recorded basis
(5,000,000 USD-micros). Threshold checks include exact 31-day values and one-day-below
near misses (stopped 30 and unclaimed 30 days); unclaimed reference closure
also requires the complete 90-day lookback.

| Scenario | Calls | Safety predicate; reachable witness in the expected-violation config |
|---|---|---|
| `happy` | two identical priced stopped-instance calls | `HappyCompletionCorrect`; `HappyWitness` + `NotReachedHappy` |
| `failure` | priced call, running-instance counterexample (`RunningInput`), then window withdrawn (`RemovedWindowInput`) | `FailureActiveTransition` + `FailureWindowTransition`; `NotReachedFailure` |
| `recovery` | priced, mismatched recorded basis (publication rejected), then fresh exact-basis priced match | `RecoveryWitness`; `NotReachedRecovery` |
| `unclaimed-recovery` | priced unclaimed disk, retained exclusion, then fresh unclaimed match | `UnclaimedRecoveryWitness`; `NotReachedUnclaimedRecovery` |
| `active-recovery` | priced stopped instance, running counterexample, then fresh stopped match | `ActiveRecoveryWitness`; `NotReachedActiveRecovery` |
| `edge` | exact stopped and unclaimed >30-day thresholds, followed by their one-day-below cases | `EdgeStoppedThresholdTransition` + `EdgeUnclaimedThresholdTransition`; `NotReachedEdge`
| `region-recovery` | correctly priced, region-mismatched rate, then fresh same-region pricing | `PriceRegionBinding`; `NotReachedRegionRecovery`

## Invariants

- `HappyCompletionCorrect` — every happy-scenario call is the configured
  stopped-volume input, publishes its exact amount, and the completed state
  satisfies `HappyWitness`.
- `TypeOK`, `EvidenceTypes` — state and evidence domain bounds.
- `EligibilityIsolatesCheck` — wrong kind excludes; each ID's missing signal
  state is unknown, never a second match. Stopped retention requires proven
  attachment; unclaimed-disk assessment requires complete Kubernetes references.
- `HygieneFlagsSuppressMatch` — protected/retained are exclusions.
- `ThresholdEitherSide` — a match requires `observed >= Threshold`; the exact
  31-day boundary matches and 30 days is a near-miss.
- `NotAssessedHasNoSavings` — unknown and unpriced results publish nothing.
- `PriceRegionBinding` — a known monthly rate whose region differs from the
  resource region yields `price-region-mismatch` and cannot be priced or
  published; priced output requires exact region equality.
- `PricedSavingsEqualsProduct` — savings is exactly `quantity * rate`.
- `ProvenanceMismatchRejected` — a priced result publishes only when its
  micros equal the current finding's recorded positive gross basis; a mismatched
  basis publishes nothing, and the recovery scenario demonstrates a later
  fresh exact-basis observation restores publication without adopting the
  rejected basis.
- `PublicationHistoryMatchesCalls` — each call's publication is recorded
  against that call's own evidence and current publication equals the latest
  projection (or empty before any call).
- `HistoryMatchesCalls` — history equals the inputs' outcomes, and each
  priced entry carries its own check ID (no re-attribution across IDs).
- `ConsumerBoundaryMatchesPublic` — the consumer sees the same result.
- `NoUnverifiedPublication` — publication is the priced savings exactly when
  the current result is a priced match whose recorded basis agrees, empty
  otherwise. The model's `current_input` is updated atomically with each
  `Evaluate`, so publication is bound to the current observation, not history.

## Evidence

`witnesses.tsv` records the expected TLC exit code (12) and first diagnostic
for each `.expect-violation.cfg`; for failure and edge, `NotReached*` must fail
only after their complete reachable witness is reached. All seven safety configurations and all seven expected-violation configurations passed `scripts/verify-tla.sh` for this change.
These are bounded safety/reachability checks, not Rust implementation proof;
the Rust boundary is exercised by `crates/assessment/src/waste/webs05/tests.rs`
and the savings projection by `crates/assessment/tests/webs05_savings.rs`.
