# Inventory group writer

## Runtime mapping

Standalone PostgreSQL sweeps use `Writer::start` with `WriterOptions::standalone()` unless `--direct-page-commits` is set. The default writer sends page and scope-finish commits through bounded lane queues to `PgStore::commit_work_batch`; each caller awaits its typed durable acknowledgement. The direct flag keeps the old per-page `PgStore` path for comparison. Claims, seeding, lease renewal, and projection operations still call the underlying store directly. `sweep_summary` flushes the writer first, and the command drains and joins writer lanes before closing the store. See `crates/inventory-writer/src/standalone.rs`, `src/sweep_command/enabled/backend.rs`, and `src/cli/sweep.rs`.

Standalone collection and the fleet defaults each have two lanes with queue capacity 128 per lane. Standalone batches can contain up to 128 items. The fleet default in `WriterOptions::default()` remains 32 items. Both have a 64 MiB batch limit and a 5 ms collection window. Total retained payload is capped at 256 MiB and enqueue admission at 30 s. Lane selection hashes account, region, and service. One atomic batch cannot contain two items for the same sweep and scope. Items that do not fit start a later batch. These settings are separate from PostgreSQL pool capacity.

The fleet adapter is `BufferedFleetStore` in `crates/inventory-writer/src/wrapper.rs`. It retains `PgFleetStore` authorization checks before enqueuing writes, tracks accepted writes against an account barrier, flushes a scope before lease renewal/release, and waits for account work before reading the summary. Standalone `WriterHandle` has no fleet coordinator fence because its underlying store is the ordinary `PgStore`.

## Models

| Model | Abstract behavior | Runtime correspondence |
| --- | --- | --- |
| `Writer.tla` | Admission and capacity, lane queues, page/finish batching, typed acknowledgement, rejection isolation, ambiguous outcomes, fencing, cancellation, drain, and account barrier | Shared group writer protocol; the checked positive config is deliberately tiny (one item, one lane). It is a protocol model, not a source-level proof. |
| `WriterBatch.tla` | One-lane page batching, validation, atomic commit, rejection isolation, ambiguous commit and replay | Core page batch outcome protocol. During rejection isolation, the original batch remains the ordered work list while `fallbackIndex` identifies the unprocessed suffix; already settled rejected items are no longer pending or byte-held. The baseline config disables retry after an ambiguous result; the `ambiguous-replay` config is an explicit unsafe-replay mutant. |

`Writer.cfg` checks `TypeOK`, `ResourceInvariants`, `DrainSettlesAccepted`, `DrainEventuallyCompletes`, `AccountFlushEventuallyReturns`, and deadlock. `Writer.fence.expect-violation.cfg` and `Writer.fleet.expect-violation.cfg` disable the corresponding check to expose stale-write or stale-fleet-admission counterexamples. `WriterBatch.cfg` checks `TypeOK`, `ResourceInvariants`, `AcceptedEventuallySettled`, and deadlock. The ambiguous-replay mutant keeps the other resource checks and separately checks `NoDuplicateWrites`; its witness chooses an ambiguous commit that landed durably, retries it, then reaches a second durable write for that item. The positive batch model now passes with the same bounds; the prior violation was a model error: its location invariant treated every original batch entry as pending even after ordered rejection isolation had settled an earlier item. Config bounds are one or two items, one lane, queue capacity 1, payload capacity 1 or 2, and batch limit/bytes at most 2; generation is bounded to 2. They do not represent production throughput or all interleavings at configured capacities.

## Fairness and limits

The models use weak fairness for continuously enabled admission, worker progress, backend completion/release, acknowledgement, and shutdown actions. Their liveness conclusions assume those actions eventually run. The TLA timer-expiry and backend-release actions abstract real clocks and SQLx/PostgreSQL latency; they do not prove a wall-clock bound or that a database call returns. `WriterBatch` has one sequential worker; `Writer` has parameterized lane state, but the positive config explores one lane and one item. The models abstract payloads to unit byte costs, do not model actual SQL statements or pool contention, and do not prove Rust implementation equivalence.

## Rust evidence to consult

These are concrete regression tests in the writer crate; this document does not claim that they were run as part of this change:

- `acknowledgements_and_fifo_barrier_wait_for_durable_batch`, `full_batches_preserve_page_and_acknowledgement_order`, and `arrivals_inside_the_flush_window_share_one_durable_commit` cover acknowledgements and grouping.
- `individual_keep_intervals_survive_grouping`, `definitely_rolled_back_stale_or_validation_failure_isolates_valid_siblings`, and `lost_commit_acknowledgement_never_triggers_replay` cover per-item lease metadata and failure outcomes.
- `duplicate_scope_is_not_placed_twice_in_one_atomic_batch`, `payload_limit_flushes_before_oversized_combination`, and `shared_child_row_bound_splits_batches_without_rejecting_valid_pages` cover batch limits.
- `close_drains_accepted_pages_and_barrier_but_rejects_new_admission`, `forced_drain_aborts_joins_and_releases_all_retained_payload`, `barrier_timeout_does_not_cancel_or_claim_rollback_of_inflight_commit`, `account_barrier_completes_while_an_unrelated_writer_lane_is_blocked`, and `raw_submission_reuses_live_account_tracker` cover lifecycle and barriers.
- `crates/harness/tests/integration/seed_inventory.rs::given_seeded_ecs_when_writer_modes_sweep_then_durable_results_and_exits_match` is an opt-in PostgreSQL/emulator integration comparison. It seeds one ECS cluster and service once, sweeps that same emulator endpoint into separate fresh databases using the default grouped writer and `--direct-page-commits`, then checks each run's exit contract, seeded identities and edges, probe-consistent scope outcomes, and equality of durable resource, edge, and scope-outcome snapshots. Run it with `INVENTORY_POSTGRES_URL` set to a PostgreSQL 18+ administrative URL and `INVENTORY_EMULATOR_BINARY` set to the pinned emulator executable:

  ```sh
  cargo test -p inventory-harness --features native-emulator-tests --test integration given_seeded_ecs_when_writer_modes_sweep_then_durable_results_and_exits_match -- --ignored
  ```

  This covers the standalone command selection and drain path against PostgreSQL; it does not establish throughput or that grouped commits were large enough to exercise a multi-item database batch in this small ECS fixture.
