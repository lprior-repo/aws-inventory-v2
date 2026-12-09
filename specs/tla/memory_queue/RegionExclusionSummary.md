# D7: Region exclusion is not an incomplete observation

The memory queue and PostgreSQL intentionally use the same completion-count
semantics. This does not mean a coverage row disappears after publication.

| Transition / observation | Source |
| --- | --- |
| Seed a known unavailable scope; keep it out of the ready index | `crates/engine/src/inventory/memory_queue.rs::insert_seeds`; the typed seed flag is `WorkSpec::is_region_unavailable` |
| Claim an ordinary scope, then discover an explicit Region exclusion before sending a page request | `crates/sweep/src/execution/page.rs::stage_lease` uses availability and the exact `WorkSpec::REGION_UNAVAILABLE_DETAIL` |
| Finish an explicit Region exclusion: release the lease, leave the queue outcome unset | `crates/engine/src/inventory/memory_queue.rs::finish` |
| Finish an ordinary unobserved scope: release the lease, store `Unobserved` | Same finish method; `crates/sweep/src/execution/page/settlement.rs::finish_error` produces a different detail for DNS NXDOMAIN |
| Report ordinary unobserved scopes, not explicit exclusions | `crates/engine/src/inventory/memory_queue.rs::summary` counts recorded outcomes; `crates/engine/src/inventory/postgres/summary.rs::SUMMARY` filters the sentinel for the same counter |
| Preserve the exclusion as coverage | `crates/engine/src/inventory/memory_sweep/store.rs::finish_scope` stages the full finish; seed traces retain flagged `WorkSpec`s; `crates/engine/src/inventory/postgres/commit/memory_replay.rs` replays them, and `crates/engine/src/inventory/postgres/work/seed.rs::insert` records seeded exclusions |

The model fixes one scope for each of the three dispositions and explores all
interleavings of seed, claim, and finish. It checks the queue's pending and
unobserved counts by their unique contributing scopes. It does not model
PostgreSQL replay, durable coverage, registry validation, lease clocks,
pagination, other outcomes, or AWS calls. See `MemoryQueue.tla` for the wider
queue lifecycle.

Run with TLC 1.8.0: `tlc -config RegionExclusionNormal.cfg RegionExclusionSummary.tla`.

| Config | Expected / observed result |
| --- | --- |
| RegionExclusionNormal | Pass, 32 distinct states |
| RegionExclusionCountLate | Expected `SummaryExact` violation at 13 distinct states (late sentinel incorrectly counted) |
| RegionExclusionDropOrdinary | Expected `SummaryExact` violation at 16 distinct states (ordinary unobserved lost) |
| RegionExclusionMixedReach | Expected reachability witness at 32 distinct states (both exclusions settle, one ordinary unobserved, no work pending) |
