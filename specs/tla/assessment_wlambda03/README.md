# Revised protocol freeze — wlambda03 scope only

Source: `crates/assessment/src/waste/wlambda03.rs` (`classify`,
`select_priced`). Pricing uses the selected check's allocation and measured
peak: `floor(billed_monthly_GB_seconds * (allocated_MB - measured_MB) /
allocated_MB) * resolved_USD_micros_per_GB_second`. It never claims the whole
bill or prices from a hygiene signal alone. Missing rate/observation and
malformed quantity are not assessed; arithmetic overflow is not assessed.

IDs are isolated: `wlambda03.low_measured_memory` reads memory evidence;
`wlambda03.overallocated_ephemeral_storage` reads storage evidence. Consumer
selection deduplicates by `(subject, check)`, allows both distinct checks,
and preserves actual verified amounts.

TLA inputs carry allocation, measured peak, billed quantity, observation,
resolved rate, and threshold. Scenarios cover two independent checks, priced →
missing evidence → repriced recovery, and below/exact/above threshold deltas.
Safety cfgs check classifications, amounts, call history, consumer equality,
and no publication from unverified results. Each expect-violation config
asserts `NotReached{Happy,Failure,Edge}` (corresponding to the scenario witness)
and must produce its named witness counterexample. Root Verus proof imports the
production `wlambda03.rs` module and witnesses call executable `classify`.
No Verus or TLC results are claimed here; director must run proof and six TLC
configs before freeze. Shared consumer/registry integration remains unimplemented;
registration is needed for both stable check IDs.

