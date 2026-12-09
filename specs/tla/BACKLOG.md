# TLA+ modelling backlog

Produced by a second, code-reading sweep (2026-12-08) over every hand-written crate, split
into six slices (engine; sweep; fleet/control/CLI; core/read/graph; harness/bench/ui;
aws/catalog/sdk). Each slice agent listed stateful or concurrent protocols not covered by the
first 16 models. Status: `modelling` = agent running, `queued` = next wave, `skip` = low value
or covered elsewhere.

## HIGH

| # | Protocol | Source | Status |
|---|---|---|---|
| 1 | Sweep worker quiescence / lost-wakeup (Notify) | `crates/sweep/src/execution/draining/parallel/activity.rs` | done → `sweep_worker_quiescence/` (pass) |
| 2 | Sweep page admission + biased commit/stage race + permit handoff | `crates/sweep/src/execution/draining/admission.rs` | modelling → `sweep_page_admission/` |
| 3 | Sweep page-slot reservation + claim coalescing | `crates/sweep/src/execution/shared.rs:290-380`, `draining.rs:178-224` | modelling → `sweep_page_slots/` |
| 4 | Sweep shutdown / cancellation drain | `crates/sweep/src/execution/draining/settlement.rs`, `parallel.rs` | modelling → `sweep_shutdown/` |
| 5 | Tag-endpoint multi-page accumulation (crash-resumable) | `crates/sweep/src/execution/page/tag_endpoint*` | done → `sweep_tag_accumulation/` (pass; D15) |
| 6 | Sweep scheduler refill loop | `crates/sweep/src/execution/scheduler.rs` | done → `sweep_scheduler/` (Bug 1.10) |
| 7 | Graph projection fence + multi-query write + timeout ambiguity | `crates/graph-store/src/fence.rs`, `falkor.rs` | modelling → `graph_fence/` |
| 8 | Inventory-writer group-commit lifecycle, poisoning, AccountBarrier | `crates/inventory-writer/src/{owner,lane,producer,commit}.rs` | modelling → `writer_group_commit/` |
| 9 | Adaptive concurrency (AIMD) limiter | `crates/engine/src/limiter/{adaptive,bucket,admission,execution}.rs` | modelling → `adaptive_limiter/` |
| 10 | Learned-quota registry across jobs (permit accounting) | `crates/engine/src/limiter/{retained,registry}*` | modelling → `quota_registry/` |
| 11 | Tag observation coverage per resource (DB rows) | `crates/engine/src/inventory/postgres/commit/tags.rs` | modelling → `tag_observation_rows/` |
| 12 | Warm-service job execution/finalization + cancel notify | `crates/fleet/src/service/{execution,monitor}.rs`, `service.rs` | modelling → `warm_service_jobs/` |
| 13 | Account deadline / cancel / drain classification | `crates/fleet/src/orchestration.rs`, `orchestration/deadline.rs` | modelling → `fleet_account_deadline/` |
| 14 | cmdb-ui worker revision gating (serial/page/graph lanes) | `crates/cmdb-ui/src/worker/{protocol,runner,lifecycle}.rs` | modelling → `cmdb_ui_worker_revisions/` |
| 15 | Harness install: receipt publication + owned-dir claim/quarantine + lock | `crates/harness/src/install/graph/{receipt,ownership,build_cleanup}.rs` | modelling → `harness_install/` |
| 16 | cmdb-ui saved-workspace persistence (CAS, temp+rename) | `crates/cmdb-ui/src/workflows.rs:281-466` | queued |
| 17 | sdk-runtime connection admission, pool generations, idle eviction | `crates/sdk-runtime/src/transport.rs:411-872` | queued |
| 18 | catalog-tool IAM multi-artifact install with rollback | `crates/catalog-tool/src/iam_policy.rs:339-434` | queued |
| 19 | catalog-tool lock-file + compare-and-rename publisher | `crates/catalog-tool/src/smithy/fields/publish.rs` | queued |
| 20 | Memory-shadow staged publication (feature-gated) | `src/sweep_command/enabled/backend.rs:31-193` | queued |

## MEDIUM

| # | Protocol | Source | Status |
|---|---|---|---|
| 21 | Export checkpoint / resume / publish | `crates/inventory-read/src/export/*` | queued |
| 22 | sdk-runtime per-origin connect circuit breaker | `transport.rs:1075-1224` | queued |
| 23 | sdk-runtime discovery client singleflight | `crates/sdk-runtime/src/context.rs:37-382` | queued |
| 24 | Serve cross-daemon sweep ownership + staged work | `src/serve_command/enabled.rs`, `engine/src/inventory/{sweep_history,staged_work}.rs` | queued |
| 25 | Control server/client auth + report stream | `crates/control/src/{server,client,auth}.rs` | queued |
| 26 | Control store init advisory locks | `crates/control/src/store.rs:60-230` | queued |
| 27 | Fleet credential source cache + refresh admission | `crates/fleet/src/runner/credentials.rs`, `admission.rs` | queued |
| 28 | Graph rebuild / drain exit-code semantics | `src/graph_rebuild.rs`, `src/sweep_command/enabled.rs` | queued |
| 29 | Reader backend watchdog / termination | `crates/engine/src/sql/{run,reader}.rs` | queued |
| 30 | Retry FSM (attempts/throttles/timeouts) | `crates/engine/src/limiter/{execution,retry}.rs` | modelling (in `adaptive_limiter/`) |
| 31 | Sweep session lifecycle / resume handshake | `crates/sweep/src/execution/collection*` | queued |
| 32 | Child probe wave fixpoint (possible dropped frontier) | `crates/sweep/src/probe/children.rs` | queued |
| 33 | Endpoint lease cache + known-absent memo | `crates/sweep/src/execution/{discovery,availability}.rs` | queued |
| 34 | Harness inventory-seed step runner (mutates AWS) | `crates/harness/src/inventory_seed/runner.rs` | queued |
| 35 | Harness Postgres DB owner worker | `crates/harness/src/postgres/{worker,creation}.rs` | queued |
| 36 | NativeSnapshot lease + cursor binding | `crates/inventory-read/src/native.rs`, `cursor.rs` | queued |
| 37 | Parallel account scheduling | `crates/fleet/src/parallel.rs` | queued |
| 38 | Head-to-head run with signal interruption | `crates/harness/src/head_to_head.rs` | queued |
| 39 | Overlay generated-set write ordering | `crates/catalog-tool/src/overlay/generate/publish.rs` | queued |

## LOW / skip

Record structure validator (`core/src/record/structure.rs`, better fuzzed), execution-stage
DAG (pure), model-source / required-input traversals (pure), COPY streaming (transactional),
connection setup (covered by schema model), learned_rates table (no reader or writer — dead
schema?), camera motion, small caches and counters, bench report publish, codegen writes,
package archive, two-file manifest publish, signal latch, report publication.
