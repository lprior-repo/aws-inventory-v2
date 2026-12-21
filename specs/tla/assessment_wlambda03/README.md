# Revised protocol freeze — wlambda03 scope only

Source: `crates/assessment/src/waste/wlambda03.rs` (`classify`,
`select_priced`). Pricing uses the selected check's allocation and measured
peak: `floor(billed_GB_seconds * (allocated_MB - measured_MB) *
resolved_USD_10_decimal_units_per_GB_second / (allocated_MB * 10000))`. The
`10000` divisor converts the source price-list's 10-decimal USD units to USD
micros only after applying the selected allocation share. It never claims the
whole bill or prices from a hygiene signal alone. Missing rate/observation and
malformed quantity are not assessed; arithmetic overflow is not assessed.

IDs are isolated: `wlambda03.low_measured_memory` reads memory evidence;
`wlambda03.overallocated_ephemeral_storage` reads storage evidence. Consumer
selection deduplicates by `(subject, check)`, allows both distinct checks,
and preserves actual verified amounts.

TLA inputs carry allocation, measured peak, billed quantity, observation,
resolved rate, the selected quote scope, and threshold. Scenarios cover two
independent checks, priced → missing evidence → repriced recovery, priced →
active-counterexample rejection → repriced recovery, and below/exact/above
threshold deltas. A storage quote with an ambiguous price
scope is not assessed and emits no savings; GB-seconds alone do not identify
the billable dimension.
Safety cfgs check classifications, amounts, call history, consumer equality,
and no publication from unverified results. Each expect-violation config
asserts `NotReached{Happy,Failure,Edge}` (corresponding to the scenario witness)
and must produce its named witness counterexample. Root Verus proof imports the
production `wlambda03.rs` module and witnesses call executable `classify`.
No Verus or TLC results are claimed here; director must run proof and six TLC
configs before freeze. The public policy module can now build the existing savings CSV
from current finding-bound recommendations; no shared orchestrator calls this path yet.
The currently visible AWS Price List `IndexedRate` exposes `description` but not typed
`operation` or `usageType` metadata. Quote authorization therefore uses exact
whole-word description qualifiers: compute without ephemeral/storage for memory;
ephemeral plus storage without compute for storage. A shared Lambda SKU/rate
with only a generic GB-second description remains unpriced (no savings) until
the offer contains specific scope evidence; a check name or GB-second unit
alone never authorizes the match.

