# TLA+ models of aws-inventory-v2 state machines

Each subdirectory models one state machine (or a small family) found in the Rust
code, with a `.tla` spec, a `.cfg` TLC model, and a `README.md` describing the
states, the transitions (with source `file:line`), the invariants checked, and
the TLC result.

## Tooling

- JDK 21+ (e.g. Eclipse Temurin)
- `tla2tools.jar` (TLA+ tools v1.8.0+): https://github.com/tlaplus/tlaplus/releases

Run a model from its directory:

```sh
java -XX:+UseParallelGC -cp tla2tools.jar tlc2.TLC -workers auto -config Spec.cfg Spec.tla
```

### Repository checks

Run `scripts/verify-tla.sh` for the entire collection or pass area paths or
individual configuration files. Set `TLC_WORKERS=1` for reproducible witness
searches. Each invocation records TLC output and traces under
`target/tla/<area>/`. Constants, fairness assumptions and state bounds are
local to each module and configuration.

The runner resolves same-name modules, unique prefixes, single-module
directories and explicit historical names. It ignores generated TTrace
modules. Positive cases require successful, exhaustive TLC completion.
Each area's `witnesses.tsv` lists, per configuration file name, either the
TLC exit code (11, 12 or 13) and exact first diagnostic for historical
regressions, negative controls and reachability probes, or exit code 0 and
a human-readable label for a positive witness. Exit-0 rows require TLC exit
0 and its exhaustive no-error completion line; the label is descriptive and
is not matched against the log. A config ending in `.expect-violation.cfg`
must declare the expected violation and cannot use an exit-0 row. Every
such config needs an explicit entry. There is no shared manifest; add rows
to the area's own file.
An unrelated exception, parse failure,
timeout or unexpectedly passing witness fails the run.

Reproducing a documented failure mode establishes that the model exposes
it. Check the corresponding Rust behavior and the area's refinement notes
before using the result as release evidence.

## Quick regression checks

Run these while changing claim, recovery, progress or cancellation code.
The full run also checks repeated claims, the API-to-writer handoff and service
shutdown. To run just the fleet service checks and their negative controls, use
`scripts/verify-tla.sh specs/tla/fleet/FleetService*.cfg`.

```sh
scripts/verify-tla.sh specs/tla/{fleet/FleetService,work-queue/WorkQueue,sweep-execution/{MetricsControl,SweepExecution}}.smoke.cfg
```

| Model | What the quick run covers | What needs the larger run |
|---|---|---|
| [FleetService](fleet/) | Two owners, one attempt, expiry, cancellation and takeover | Renewal, a second attempt, stale returns, writer flush and shutdown |
| WorkQueue | Two workers, parent and child, one clock tick and two generations | Repeated expiry and later generations |
| MetricsControl | Saturation, one ordinary counter, commit counter and finish delivery | Independent counter interleavings and different timestamps |
| SweepExecution | Two workers, a single root and child, two permits, generation overflow and shutdown | Multiple roots, wider batches and longer shutdown grace |

## Index

| Directory | State machine | Primary source |
|---|---|---|
| [fleet_page_admission](fleet_page_admission/) | Shared capacity and account-local cancellation | `crates/sweep/src/execution/shared.rs` |
| [sweep_page_slots](sweep_page_slots/) | Reservation, claim coalescing and permit return | `crates/sweep/src/execution/draining.rs` |
| [limiter](limiter/) | AIMD concurrency controller, admission queue, server-paced cooldown and epoch fence | `crates/engine/src/limiter/` |
| [fleet](fleet/) | Service claims, API execution, writer flush, shutdown and account coordination | `crates/fleet/src/service.rs`, `crates/control/src/store/` |
| `control_job_lifecycle/` | Fleet control job lifecycle + service lease fencing | `crates/control/src/store/` |
| `work_queue_lease/` | Postgres work_queue claim / lease / resume | `crates/engine/src/inventory/postgres/lease.rs`, `work/` |
| `commit_lifecycle/` | Group-commit writer lifecycle (Decided/Deferred/Contended) | `crates/engine/src/inventory/postgres/commit/` |
| `writer_owner/` | In-process writer task ownership and shutdown | `crates/inventory-writer/src/owner.rs` |
| [assessment_aio09](assessment_aio09/) | EKS extended-support lifecycle pricing, evidence admission and rate recovery | `crates/assessment/src/ops/eks_extended_cost.rs` |
| [head_to_head_stop](head_to_head_stop/) | Head-to-head stop boundary: dataset snapshot, stack startup, comparison, cleanup, final signal poll and report publication | `crates/harness/src/head_to_head.rs` |
| [record_builder](record_builder/) | Record builder node stack: map/list frames under byte, node, depth and operation budgets; failures are terminal unless the bug knob suppresses them | `crates/core/src/record/builder.rs` |
| [cost_command](cost_command/) | `cost` command: CUR 2.0 export read, exact cost conversion, per-currency conservation and candidate join | `src/cost_command.rs` (planned) |
| [query_library](query_library/) | `query list/show/execute` and MCP `named_query` over the 100 library questions: one-snapshot capture, honest scope coverage, refuse-not-truncate | `src/query_command.rs`, `src/mcp_command.rs` (planned) |
| [client_report](client_report/) | `report --format json\|csv\|pdf`: one source (PostgreSQL snapshot or as-of `.snap`), estate classification, cost section and library query answers, refuse-not-truncate, no-replace atomic output | `src/report_command.rs` (planned) |
| `memory_queue/` | In-memory work queue backend | `crates/engine/src/inventory/memory_queue.rs` |
| `cadence_scheduler/` | Cadence scheduler (Idle/Pass/Stopped) | `crates/engine/src/cadence/scheduler.rs` |
| `schema_state/` | Schema install (Absent/Incomplete/Ready) | `crates/engine/src/inventory/postgres/schema.rs` |
| `sql_policy_lexer/` | SQL policy lexer | `crates/engine/src/sql/policy.rs` |
| `credentials_cache/` | Credentials cache (Empty/Ready/Failed) | `crates/aws/src/model_credentials/cache.rs` |
| `endpoint_template/` | Endpoint template expander | `crates/catalog-tool/src/endpoints/template.rs` |
| `fleet_lease/` | Fleet runner lease acquisition/renewal/fencing | `crates/fleet/src/runner/lease*`, `crates/engine/src/inventory/postgres/fleet/` |
| `proxy_owner/` | Harness proxy listener/session lifecycle | `crates/harness/src/proxy/` |
| `sweep_page/` | Sweep pagination cursor + PageStage | `crates/sweep/src/execution/page*` |
| `cmdb_ui_states/` | UI Operations/Panel/Estate states | `crates/cmdb-ui/src/` |
| `pipeline_stages/` | E2E workflow / bench phases / child process | `crates/harness/src/e2e/`, `crates/cmdb-bench/src/` |
| `resource_observation/` | Resource observation / missing-deletion lifecycle | `crates/engine/src/inventory/postgres/completion/` |
| `projection_outbox/` | Projection outbox delivery to graph store | `crates/engine/src/inventory/postgres/projection_*.rs` |
