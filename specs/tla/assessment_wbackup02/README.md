# AssessmentWbackup02 — ID-specific wbackup02 assessment workflow

TLA+ model of the `wbackup02` slice (expired recovery point + redundant
cross-region copy) and its intake workflow: per-period ledger observation →
classification → history append → priced-only publication.

- Spec: `AssessmentWbackup02.tla` (`AssessmentID == "aws-inventory-v2-wbackup02"`).
- Scenarios (`CONSTANT Scenario`): `happy`, `failure`, `edge`, `recovery`, and
  `scope-recovery`, selected per cfg.
- Configs: `<scenario>.safety.cfg` (all invariants hold, deadlock-free) and
  `<scenario>.expect-violation.cfg` (adds the `NotReached*` witness invariant,
  whose violation proves the witness state is reachable).
- `witnesses.tsv` maps each expect-violation cfg to its witness invariant.

## Invariants checked (safety, all configs)

| Invariant | Meaning (source link) |
|---|---|
| `TypeOK` | Variables stay in bounded domains. |
| `EvidenceWellFormed` | Evidence domains are finite and bounded. |
| `OnlyPricedPublication` | Only priced results publish, at or above the threshold (`wbackup02.rs:threshold_classification`). |
| `ConsumerClassificationAndFactReasonStayDistinct` | The policy consumer retains typed exclusions/missing-signal classification while the shared fact schema continues to express unpriced results as `FieldAbsent`. |
| `OverflowNeverPrices` | `bytes*rate` overflow → `not-assessed-overflow`, amount absent (`wbackup02.rs:checked_product` → `NotAssessedReason::ArithmeticOverflow`). |
| `MissingPriceIsAbsent` | Missing storage-rate evidence is not assessed and emits no savings amount. |
| `MissingScopeCannotPrice` | Missing or unknown resource scope blocks a source-priced result from becoming a savings claim. |
| `KnownIneligibleScopeCannotPrice` | Known-ineligible scope is not eligible for savings publication. |
| `MissingOrUnknownScopeNeverPublishes` | Returned results with absent or unknown scope never carry a priced class, gross basis, or savings amount. |
| `KnownIneligibleScopeNeverPublishes` | Returned results with known-ineligible scope never carry a priced class, gross basis, or savings amount. |
| `ThresholdBoundaryExact` | Cost exactly at 100 prices; below-threshold cost has no published amount (`min_priced_monthly_cost`). |
| `DayThresholdExact` | 31 days past expiry flags, 30 does not (`expiry_threshold_days == 31`). |
| `OverflowGateExact` | Overflow rejected, boundary-product still prices — gate is exact, not conservative. TLC's finite integer range requires a scaled bounded proxy (`I128Limit == 100,000,000`); `OverflowModelBytes` is the first `bytes` value where the model's checked product exceeds this bound. The production-linked Verus contract on `checked_product` proves the actual i128 fit condition. |
| `PricedSavingsEqualsCost` | Priced savings is exactly bytes × rate (the computed cost). |
| `CheckIsolation` | Each check keeps its own evidence, amounts and exclusions. |
| `ExcludedHasNoSavings` | Legal hold / vault lock / DR role never emit savings. |
| `HistoryMatchesCalls` | History is exactly one result per call in order. |
| `PublicationMatchesCurrent` | Publication mirrors the current result only. |

## Mirrors Rust

`crates/assessment/src/waste/wbackup02.rs` — `classify` (expired: protection →
lifecycle → window → day threshold → overflow gate → cost threshold;
redundant: copy region → DR role → inventory → window → overflow gate → cost
threshold) and `crates/assessment/src/waste/wbackup02/intake.rs` — observation
intake, history append, priced-only publication.

## TLC result

The recovery scenario models both checks transitioning priced → missing price
(absent, no recommendation) → priced again. The scope-recovery scenario models
both checks transitioning priced → missing or unknown scope (no recommendation),
and known-ineligible scope (not eligible), → priced again after eligible scope
returns. Its witness trace explicitly checks that rejected scope cannot publish
gross savings before recovery.

Run all ten configs using
`scripts/verify-tla.sh specs/tla/assessment_wbackup02` (JDK 21+, tla2tools).
Overflow uses a scaled proxy, as described above; exact i128 behavior is linked
to the Rust `checked_product` implementation by the Verus contract and
boundary/overflow witnesses in `specs/verus/proofWbackup02.rs`.
