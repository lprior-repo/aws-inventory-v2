`AssessmentWec203` models the wec203 EC2 waste boundary: the two check IDs
(`legacy-gap`, `burstable-premium`), their eligibility gates, exclusions,
the metered observation window, and the scaled savings projection. The model
uses exact cents for the $1 threshold and represents observation intervals as
whole hours plus a millisecond remainder, so exact-hour validation remains
explicit without a large millisecond constant. Missing
evidence is `Missing`, never zero, and unknown stays `not-assessed` with no
savings.

At the Rust report boundary, `recommendation_projection` permits a priced
monthly label only when the measured observation lookback is exactly 720
hours. The evidence does not establish exact hourly, weekly, quarterly, or
annual calendar boundaries, so these labels are rejected rather than assigned
invented durations. Thus 720-hour evidence cannot be published with an annual
label and unchanged amount. The public integration regression
`recommendation_projection_rejects_period_not_supported_by_measured_window`
checks this guard and successful monthly CSV output for both check IDs. The TLC `NoPeriodRelabeling` invariant separately records the fixed-window
publication rule for modeled priced results. The current producer does not expose complete CPU-credit balance and charge coverage for the full window. Consequently every burstable classification stays `NotAssessed` with no savings claim, even when a provisional CUR2 row has positive surplus-credit charges. A target profile is still required to describe a comparable alternative; neither a row nor a caller-supplied credit quote alone establishes the contract's positive case. The model's `NotAssessedReason` records whether the target, hours, or charge is absent/invalid; a complete-looking caller quote without authoritative source coverage gets `missing-authoritative-credit-source`.

The `happy`, `failure`, `edge`, and `conflict` configurations check `TypeOK`,
`EligibilityIsolatesCheck`, `ThresholdEitherSide`, `TargetTypeAndSizeAreRequired`,
`NoPeriodRelabeling`,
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
