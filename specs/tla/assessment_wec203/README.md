`AssessmentWec203` models the wec203 EC2 waste boundary: the two check IDs
(`legacy-gap`, `burstable-premium`), their eligibility gates, exclusions,
the metered observation window in milliseconds, and the scaled savings
projection. Arithmetic matches `crates/assessment/src/waste/wec203_core.rs`:
amounts are integers at the money scale of 10_000_000_000, the priced
threshold is one currency unit, and a delta prices only when it is strictly
positive and at least the threshold. Missing evidence is `Missing`, never
zero, and unknown stays `not-assessed` with no savings.

At the Rust report boundary, `recommendation_projection` permits a priced
monthly label only when the measured observation lookback is exactly 720
hours. The evidence does not establish exact hourly, weekly, quarterly, or
annual calendar boundaries, so these labels are rejected rather than assigned
invented durations. Thus 720-hour evidence cannot be published with an annual
label and unchanged amount. The public integration regression
`recommendation_projection_rejects_period_not_supported_by_measured_window`
checks this guard and successful monthly CSV output for both check IDs. The TLC `NoPeriodRelabeling` invariant separately records the fixed-window
publication rule for modeled priced results. The burstable premium remains
unpriced because caller-provided credit amounts are not authoritative CUR
records bound to a subject and period; the model includes an adverse positive
credit quote to preserve that behavior.

The `happy`, `failure`, `edge`, and `conflict` configurations check `TypeOK`,
`EligibilityIsolatesCheck`, `ThresholdEitherSide`, `NoPeriodRelabeling`,
`NotAssessedHasNoSavings`, `ExcludedBlocksGuidance`,
`PricedSavingsEqualsDelta`, `DuplicateEvidenceOneItemPerID`,
`HistoryMatchesCalls`, `ConsumerBoundaryMatchesPublic`, and
`NoUnverifiedPublication`. The `*.expect-violation.cfg` files target the
negated `NotReached*` witnesses as reachable observations, including the
conflict recovery witness; `witnesses.tsv` records expected tool outcomes,
not runs performed for this change. No TLC execution is claimed here. These
are bounded safety/reachability checks, not Rust implementation proof; the
Rust boundary and its pure decision core are separate implementation
evidence.
