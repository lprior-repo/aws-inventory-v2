# Release test review

**Hold release.** On December 12, 2026, the native AWS emulator test failed
both the cold time budget and the requirement to verify a complete inventory.

## Cold command to PostgreSQL on eight physical cores

The [cold benchmark](docs/PERFORMANCE_SUITE.md#cold-command-to-durable-inventory)
uses the full catalog with all 17 enabled regions. The collector, PostgreSQL
18.7 and emulator 1.0.348 shared eight physical cores and 64 GiB of RAM
with no swap in their scope. Each run launched a release collector into a
new database on native disk. Fsync, full page writes and synchronous commits
were on. Setup of the server and emulator is outside the clock. Process
startup, the schema, collection, reporting and teardown are inside it. Graph
delivery was deferred. Each cold run left 32,929 projection entries and no
outstanding collection work.

| Collector | Cold minimum | Cold median | Cold maximum | Warm median |
|---|---:|---:|---:|---:|
| Original, three pairs | 17.396 s | 18.420 s | 19.983 s | 7.243 s |

The original release binary was the 128-page build identified below. The
original median internal time through commit was 18.265 seconds. It
excludes launch and final reporting. The external timer is the acceptance
measurement. The original cold trials completed 14,615 of 29,923 scopes,
so none met the completeness requirement.

The reference writer reuses private PostgreSQL temporary tables across
transactions, clears them between pages and skips deleting prior evidence
for a newly inserted source. A single account, region and kind can use
three direct index probes. All 45 selected PostgreSQL tests passed, including
an injected queue failure followed by retry, two pages in one transaction
and 1,024 sources whose target arrives later. The latter checks all 1,025
outbox endpoints after acknowledging the first publication. Engine library
Clippy passed with warnings denied. The additional ReferenceWorkspace
model explored 160 states. Omitting the between-page cleanup violated
PageIsolation as expected.

A follow-up run passed 245 engine integration tests on fresh PostgreSQL
and FalkorDB instances. Two more projection tests passed separately, using
a loopback ECS sweep to populate the outbox. The ECS sweep stored 12 rows
and reported three unsupported scopes. The offline test preserved all
pending revisions. The connected test acknowledged delivered revisions.
Two stale retry assertions now check the exact transient retry category
and the retained server hint. The graph replay test requires a fresh,
empty graph server on each invocation.

A property test ran 256 generated edit sequences against a single writer
connection. It checked the stored edge, insert count and affected target
publications after each addition, removal, replacement or missing target.
The original 14 reference tests passed on an isolated source copy and
caught all eight local mutations. These covered stale staging, both
pagination cutoffs, skipping incoming candidates or existing edges,
missing evidence cleanup, skipping new reference inserts and dropping the
old target from deletion notifications.

## Full emulator benchmark with graph delivery

Six cold and warm pairs used emulator 1.0.348, PostgreSQL 18.7 on native disk
with fsync and synchronous commits enabled, and FalkorDB on a shared 32-thread
Ryzen 9 9950X3D host. The fleet-enabled release collector selected 2,417
callable plans, 1,630 root stages and all 17 enabled regions. The fixture
was seeded in us-east-1. No live account or external AWS endpoint was used.

Each pair used a fresh PostgreSQL database. The warm process reused the
cold inventory. The same host ran all services. Compilation and TLC finished
before these measurements. Times show medians with the full range.

| Measurement | Cold | Warm |
|---|---:|---:|
| Collector wall time | **24.302 s** (22.181–33.961) | **7.156 s** (6.769–11.903) |
| Collection through finalization, before graph drain | 19.167 s (17.305–22.879) | 6.998 s (6.614–11.695) |
| First AWS request to last response | 16.793 s (15.250–20.633) | 5.760 s (5.474–9.948) |
| API attempts | 30,272 | 30,272 |
| Complete scopes / total | 14,615 / 29,923 | 14,615 / 29,923 |
| Unsupported / failed / inaccessible | 9,540 / 5,734 / 34 | 9,540 / 5,734 / 34 |
| Outstanding graph entries / remaining work | 0 / 0 | 0 / 0 |
| Verified seed parity | No | No |

Of 1,189 fixture steps, the emulator accepted 1,171, rejected 12 and skipped
six dependent steps. All twelve invocations retained 32,929 inventory rows. Each run
reported 4,228 ARN scope mismatches outside the seed region, 1,365
serialization failures, 51 ambiguous service failures and other errors.
Accepting a foreign-region ARN as local would violate the identity contract.
The failed sweeps left no completed sweep for the parity query. The verifier
now checks the newest row and explicitly rejects an incomplete one. It also
checks the stored relationships after each successful invocation. The full
seed oracle contained 898 resources and six subnet-to-VPC relationships.
None of the incomplete invocations can establish that those links passed.

The cold collection alone exceeded 12 seconds on every trial. The AWS
request interval includes waits for durable writes and work scheduling.
The balance of the wall time includes startup, reporting, projection and
shutdown. Neither interval isolates one subsystem.

An earlier build with individual graph acknowledgements measured 76.061 s
cold and 9.113 s warm in one pair under concurrent build load. These runs
differ in host load and code, so they cannot attribute an improvement to
one optimization.

The [strict benchmark](docs/PERFORMANCE_SUITE.md) reported
`sweep.budget_passed=false` and `collector.success=no`. Git metadata was
unavailable. The measured fleet release collector SHA-256 was
`936b76cf54d5e7c08a7cd4fc650e3287b5406d1af34363f394ee879df08b676b`.

## Standalone writer comparison

Standalone PostgreSQL collection can now commit up to 128 pages in one
transaction, matching one lane's queue depth. The fleet default remains 32.
Both paths retain two lanes, a 5 ms collection window, a 64 MiB batch cap
and a 256 MiB total payload cap. No durability setting changed.

Each row shows medians for three fresh databases and their warm repeats,
in execution order. The first set used the earlier parity verifier. The
last three sets used the same rebuilt verifier with relationship checks.
The verification runs outside the collector timer.

| Page cap | Cold | Warm |
|---|---:|---:|
| 32, initial | 26.310 s | 8.025 s |
| 128, first | 23.992 s | 10.014 s |
| 32, repeat | 25.299 s | 8.391 s |
| 128, repeat | 24.612 s | 6.912 s |

Pooling the two sets per page cap gives 25.805 s cold and 8.264 s warm at
32 pages, compared with 24.302 s and 7.156 s at 128 pages. Both larger-batch
sets improved the cold median. The slowest cold and warm observations also
occurred at 128 pages. Host variability and the small sample limit any
claim about tail latency. Both caps produced the same scope totals.

All 38 writer library tests and 28 PostgreSQL integration tests passed.
A single-lane fixture with an extended collection window submitted 129
pages, flushed and checked two successful batches with a maximum of 128,
all 129 durable acknowledgements, resource and outbox counts and zero
reserved bytes after draining.

## Emulator compatibility

A separate diagnostic on the earlier build inspected all 29,923 cold outcomes in PostgreSQL
while projection was running. The counts below explain the unsupported
results. Reproduce the region issue separately with
[`scripts/check-emulator-regions.sh`](scripts/check-emulator-regions.sh).
The pinned emulator returned an ECS cluster created in us-east-1 in a
us-west-2 listing signed with the same temporary credentials. This
reproduces one cause of an ARN mismatch. Other services need individual
verification.

| Emulator error | Scope count |
|---|---:|
| NotImplemented | 8,791 |
| UnknownService | 460 |
| InvalidAction | 221 |
| UnknownOperationError | 34 |
| UnknownOperationException | 17 |
| UnsupportedOperation | 17 |
| **Total unsupported** | **9,540** |

A separate run of the earlier release collector under concurrent build
and TLC load hit the group writer admission deadline. No unaccepted page
was reported as successfully committed. The diagnostic runs do not supply
an isolated latency estimate.

## PostgreSQL work claims

With statement statistics enabled in a separate run of the grouped
projection build, 2,493 claim calls used 17.323 seconds of cumulative
execution time and 37,814,584 shared buffer hits in the cold sweep.
Exclusive and shared advisory lock calls took 9.484 and 3.785 cumulative
seconds. These calls overlap across workers. They cannot be summed or
subtracted from wall time.

An experimental branch added a pending-only index and a deadline index.
It avoided filtering 8,200 live leases in a synthetic queue. Retesting the
two release binaries in reverse order with the same PostgreSQL profiling
settings showed lower cumulative claim time but slower full sweeps.
Without profiling, the experimental cold median was 33.581 seconds
compared with 26.310 seconds for the original 32-page build. The collector keeps
the original single mixed scan. Neither experimental
index is required.

| Profiled comparison at 32 pages | Original | Experimental |
|---|---:|---:|
| First cold sweep, cumulative claim query time | 18.233 s | 7.240 s |
| First cold sweep, shared buffer hits for claims | 44,169,176 | 5,310,036 |
| Three cold sweeps, median wall time | 26.329 s | 28.140 s |
| Three warm sweeps, median wall time | 7.603 s | 7.740 s |

The five retained plan and property tests passed, including 1,024 generated
queues with concurrent locks. All 21 work-queue and index integration
tests passed after the experimental indexes were removed. The lease model checks that only completed
items and live leases are excluded from the candidate set. An intentionally
strict deadline comparison violated `ClaimSetExact` at equality as expected.

In a separate source copy, the PostgreSQL property caught all seven
manual SQL mutations. They omitted expired or ready work, admitted active
or completed rows, reversed priority, exceeded the limit or waited on a
locked row. These seven are separate from the cargo-mutants results below.

## Projection changes in the measured build

The runner now acknowledges the successful prefix of a drain in one
PostgreSQL transaction, with at most 1,000 exact key and revision pairs.
The new required `ProjectionStore::ack_projection_batch` method is implemented
by both in-tree stores. External implementations must add the same method.

Two passing local debug runs measured 500 individual acknowledgements at
203.300 ms and 306.366 ms. One transaction for 500 other rows took 1.285 ms
and 3.075 ms respectively. These are ordered database samples on a shared
machine. They exclude graph delivery and cannot predict whole-sweep time.

A third run measured 389.308 ms individually and 2.124 ms grouped.
For fresh, isolated resources the runner can now create up to 64 nodes at
once. A debug run took 422.815 ms to project 1,000 such resources from
PostgreSQL into FalkorDB through durable acknowledgement. Existing nodes,
tags and relationships require normal reconciliation.

All 15 focused PostgreSQL and FalkorDB checks passed. An injected database
error rolled back both deletions, and replay produced exactly two graph
nodes. A second scenario failed the middle of three reads. Only the first
resource reached the graph, and a retry applied the remaining two. Other
checks covered swapped revisions, concurrent updates, duplicate replay,
oversized groups and rebuild markers. The engine, graph and writer passed
125 executed library checks. Clippy passed on the five affected store,
graph, writer, read and view libraries.

The updated outbox model explored 109,848 states under the base configuration
and 25,772 with destination changes. The split-commit mutant still violated
`RebuildPersisted` as expected. A new invalid group receipt violated
`NoUnsentGroupAck`. See the
[reproduction commands](docs/PERFORMANCE_SUITE.md#projection-acknowledgement-and-replay-checks).

## Native fixture cross-check

After regenerating the harness SDK, the separate us-east-1 check ran all 17
fixtures and matched 56 exact resource identities, 11 edges and 1,657 probe
outcomes. The 128-page release collector took 2.400 seconds. The gate still failed
because the collector reported incomplete scopes. A match to a known
emulator failure is useful regression evidence and cannot establish
inventory completeness.

A separate ECS integration check seeded one authenticated emulator
and ran both the default grouped writer and `--direct-page-commits` in
fresh databases. Both modes matched the seed oracle and produced the
same exit status, resource identities, edges and encoded scope outcomes
on the measured release build. This checks consistency for ECS only.

## Findings

1. **Blocker · Whole-account coverage and time.** The strict path in
   `crates/cmdb-bench/src/sweep.rs` requires successful, verified cold and
   warm collections. A timeout or an exit reporting incomplete scopes cannot
   substantiate the 12-second claim. The local probe report already records
   emulator failures for RPC v2 CBOR operations and unsupported services.
   For example, the local SDK serializes Shield ListAttacks with RPCv2
   CBOR. The pinned emulator declares AWS JSON 1.1 for Shield and expects
   an X-Amz-Target header. Adding that header would still leave the wrong
   path and body. The single-region gate in
   `crates/harness/tests/integration/seed_inventory.rs` measures a smaller
   workload and cannot replace the account benchmark.
2. **Blocker · Bounded verification.** A configuration is counted only after
   exhaustive completion or the exact diagnostic in the area's `witnesses.tsv`.
   Interrupted checks and unexpected deadlocks are unresolved. The negative
   controls establish that the models expose faults. They do not establish
   Rust correctness or any latency bound.
3. **High · Persistence under load.** Debug collector runs on the seeded
   emulator timed out acquiring PostgreSQL connections during individual
   page transactions. `crates/inventory-writer/src/standalone.rs:62` routes
   durable commits and outcomes through the group writer. It flushes the
   owning lane before lease renewal or release, then all lanes before the
   summary. An isolated database regression exercises mixed page and terminal
   acknowledgements. Timing must include shutdown and outbox delivery.
4. **High · Measurement scope.** `crates/cmdb-bench/src/sweep/args.rs:205`
   removes the region filter for the strict benchmark. Tests exercise the
   ordinary and strict argument lists. The comparison key includes region
   selection. The tested fixtures cover one home region. This sample cannot
   establish a bound for arbitrary account sizes or live AWS throttling.
5. **Medium · Gate visibility.** The real PostgreSQL and emulator tests use
   explicit fixture commands. An ordinary green unit test run skips them.
   A filtered run with zero executed tests provides no evidence.

## Executed checks

- The combined all-feature library run passed 2,316 tests, with 241
  ignored and 148 filtered out. Filters excluded the manifest, Smithy
  compilation, relations test, packaging and catalog bootstrap modules
  that can require Git operations. Selected database and native suites
  were run separately. Counts from overlapping runs are not additive.
- Locked workspace checks passed for all targets and features. Clippy
  passed for workspace libraries, binaries and examples with all features
  and warnings denied. The initial 77 handwritten Rust files
  and the follow-up files passed their targeted rustfmt checks.
- All 5,529 generator-managed files match their hashes. The native
  fixture inputs add CreateRouteTable, DescribeAvailabilityZones,
  PutCompositeAlarm and CreateDBParameterGroup to the harness. The
  production SDK dispatch manifest is unchanged.
- The four benchmark contract tests and both SDK dispatch coverage tests
  passed. The native check builds every fixture and checks every operation
  against the generated registry, including names assembled at runtime.
- All 29 harness verification tests passed with PostgreSQL enabled. One
  database test supplied three incorrect relationships, varying the target
  region, account or relation. The verifier rejected that snapshot, accepted
  the exact edge after correction and rejected it again when an endpoint
  lacked a current observation. Separate cases rejected an absent or
  ambiguous oracle endpoint and a wrong target ID.
- Across verification runs, 169 positive checks and 328 expected diagnostic
  witnesses completed out of 499 configurations. The clock, counter and
  progress projections explored 1,255, 513 and 126 states respectively.
  The clock includes zero as a real sample and requires the latest
  successful commit timestamp at exit. It also checks that a response
  follows a request and that reported phase times do not exceed exit.
  Publishing an early exit violated `ExitAfterPhases` as expected.
  The large `FleetService.cfg` and `MetricsControl.cfg`
  searches timed out. TLC simulation with seed 12122026, depth 100 and
  2,000 traces per original configuration found no violation. These
  simulations and the smaller smoke checks leave both exhaustive runs open.
  A six-minute fleet rerun reached 1,064,096 distinct states with 554,202
  queued. The last progress report from a 20-minute run of the revised
  metrics model showed 345,041 distinct states with 207,377 queued.
  Further 22.5-minute searches with three workers per model while the
  release build ran reached 3,241,407 fleet and 186,566 metrics states.
  Both timed out. The additional workspace check and its negative control
  above are separate from the original 499 configurations.
- The baseline `WriterBatch.cfg` previously counted a failed location
  invariant as an expected result. A settled item remained in the original
  list during rejection isolation. The corrected model checks the pending
  suffix against the active locations. All 3,990 baseline states passed.
  The replay mutant specifically violates `NoDuplicateWrites` after an
  ambiguous transaction already committed. The broader writer model
  explored 453,876 states.
- The follow-up metrics and control run passed 29 tests with none ignored.
  The two progress tests passed three additional runs each. The scheduler
  can finish both child requests in one pass, so an empty refill probe may
  observe no outstanding child. The tests check the exact page, scope and
  finish sequence separately from the timing of queue snapshots. The
  capacity-one test checks the drop bounds against the actual empty claims.
  A four-worker clock test checks the reported times after joining workers.
  Two new properties ran 1,024 cases each. They compared every prefix of
  reordered response times with its maximum and checked saturated counters
  against a 128-bit sum. The timestamp generator includes zero and the
  largest valid timestamp below the unrecorded sentinel.
- The repaired sweep model explored 241,611 distinct states. A PostgreSQL
  regression reproduces an expired lease at the generation cap and checks
  that a second claimable row also rolls back. All 25 queue and exclusion
  tests passed. The WorkMail case checks that deleting a user removes its
  ownership links and preserves six historical records whose child scopes
  could no longer run. It verifies the exact source, payload, last observed
  sweep, miss count, surviving owners and canonical permissions.

- The SDK code-generation suite passed 56 tests. The SDK runtime suite
  passed 83 tests, including generated 404 near misses, loopback authority
  rejection and signed-account routing. The interceptor test checks the
  preserved account header and the original URI on nonmatching services.
- The targeted sweep run passed 20 tests with `PROPTEST_CASES=1024`.
  These include separation of provider and customer ARNs, checked
  aggregate byte charging, cancellation and dispatch diagnostics.
- A PostgreSQL fixture verified that an empty sweep history fails, an
  incomplete latest sweep cannot inherit an older success, and completion
  makes the new sweep eligible for oracle comparison.
- Four scoped cargo-mutants runs exercised SDK error mapping (12 caught,
  one unviable), loopback routing (22 caught, three unviable) recovery
  decisions and receipts (five caught, one unviable) and isolated graph
  writes (18 caught). All 57 viable mutants
  were caught. This sample does not measure repository-wide mutation coverage.
- The control suite passed 37 tests including the recovery boundary for every
  possible retry budget. PostgreSQL fixture runs passed 44 reader tests and
  28 writer integration tests, including durable acknowledgements for mixed
  writes and rejection of stale leases. The benchmark sweep and comparison modules passed
  56 tests with three ignored and the Git metadata tests excluded.
  Six harness outcome tests passed, including rejection of remaining work
  and invalid exit status when graph delivery is deferred.
- The original full benchmark could not match setup-only and observed steps
  sharing the same service, operation and ID. The affected setup IDs and
  references now carry a `setup_` prefix. Coverage still rejects ambiguous
  mappings. The full debug run then reached all 17 enabled regions and
  encountered a PostgreSQL pool timeout on the direct write path.
- The complete `cmdb-ui` test run passed 479 tests with none ignored. The
  library passed 190 tests, the binary passed 285, and four more checked
  estate availability and the absence of a listening socket. This run
  used PostgreSQL and required a running FalkorDB server. The Makepad
  library also passed Clippy. Four native PostgreSQL tests
  covered filtering before pagination, the exclusive cutoff, global counts and
  a recent failure preserving the last successful observation.
  Native Makepad scripts passed 184 operator, 13 restart, 41 library and
  44 topology checks. The compact inspector regression in
  `crates/cmdb-ui/tests/operations/operator.makepad` preserves the selected
  ID, opens and closes Details and restores both rails at the wider size.
  Visual review covered 955×519 and 1440×900. This does not establish
  competitive feature parity or accessibility on every platform.

## Desktop and emulator cross-check

The release Makepad binary ran in the Linux desktop session on Vulkan.
The five-second capture loaded 500 resources and 502 edges and recorded
three successful clicks. The 95th percentile interval between draws was
17.735 ms. The offscreen operator, restart, library and topology scripts
also ran against the release binary. Their 282 steps are separate from
the 479 Rust tests.

The latest 500-node, 502-edge Vulkan check recorded a cold 95th percentile
of 16.713 ms and a maximum interval of 299.306 ms. A warm repeat measured
16.709 ms and 17.073 ms respectively. The graph guidance and count labels
now have a 7:1 contrast regression test. All four native interaction scripts
passed again on this build.

Two additional offscreen cold-cache runs each showed one long draw
interval in the first half-second, 299 ms and 284 ms respectively.
Both warm repeats stayed below 18 ms per draw. The cause of the cold
stall is unresolved. The desktop also logged an AT-SPI property warning
and denied access to gamepad devices. The tested interactions completed,
but these runs do not establish screen reader or gamepad support.

An authenticated loopback emulator supplied the ECS cluster
`audit-checkout` in us-east-1. The release collector returned exit code 2
with 11 complete checks, three unsupported checks and an empty graph
outbox. PostgreSQL stored one cluster and 11 account settings. FalkorDB
contained 12 nodes. The initial UI probe incorrectly expected all 12 to
be deployed resources. The corrected 23-step check verified one deployed
cluster, 12 stored records, the three unsupported checks, search by name,
and the cluster ARN in the detail and configuration views. With the
graph name omitted the inventory stayed available and the graph view
explained the missing setting.

This small cross-check verifies the handoff from the collector to the
desktop. It does not address the full-account coverage or duration failures.

## Performance and architecture review

The Holzman Rust references `latency-throughput-playbook.md`,
`runtime-performance-architecture.md`, `zero-cost-abstractions.md` and
`nasa-jpl-standards.md` informed the review. The collector uses bounded
queues and batches, typed durable acknowledgements and a
bounded writer drain. It retains the original lease checks and commit
ordering. The direct path remains available for a controlled comparison
with `--direct-page-commits`. A cumulative sum of concurrent commit times
is not wall-clock duration.

The Rust file-size check covers the main workspace. The independent
benchmark workspaces under `bench/` contain ten pre-existing Rust files
above 1,000 lines. Generated SDK dispatch sources also produce formatting
differences in a workspace-wide rustfmt check. The review does not
authorize bulk changes to generated code or the separate benchmark trees.

STATUS: REJECTED
