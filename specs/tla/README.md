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

## Index

| Directory | State machine | Primary source |
|---|---|---|
| `control_job_lifecycle/` | Fleet control job lifecycle + service lease fencing | `crates/control/src/store/` |
| `work_queue_lease/` | Postgres work_queue claim / lease / resume | `crates/engine/src/inventory/postgres/lease.rs`, `work/` |
| `commit_lifecycle/` | Group-commit writer lifecycle (Decided/Deferred/Contended) | `crates/engine/src/inventory/postgres/commit/` |
| `writer_owner/` | In-process writer task ownership and shutdown | `crates/inventory-writer/src/owner.rs` |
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
