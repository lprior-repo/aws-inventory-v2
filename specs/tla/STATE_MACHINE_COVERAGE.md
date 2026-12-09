# Rust state-machine coverage ledger

The codebase audit records source correspondence, not just TLC results. A protocol can be **identified** by source reading, **modeled and checked** in a bounded abstraction, or **verified in the runtime** by a matching implementation test or a refinement proof. Do not infer the last from the first two. Generated glue needs separate generator and expansion coverage. See BACKLOG.md for other identified and ongoing protocols.

The source pin for this wave is main `7294d32f4685577e08d9d2655b8878f3f43467ed`. Each linked model includes its source anchors, assumptions, and saved negative controls. This is a model-only wave and does not close whole-repository coverage. See also the [05:40 UTC audit](HOURLY_FINDINGS_2026-12-09_0540.md) pinned to a later revision.

| Tracked protocol | Coverage added | Remaining outside the abstraction |
| --- | --- | --- |
| #19 Single catalog file publication | [Bounded two-writer ownership and byte comparison](catalog_file_publication/README.md) | Native crash recovery, durable rename and multi-file transactions |
| #21 Native export checkpoint/recovery | [Bounded publication and resume](export_checkpoint/README.md) | Native filesystem/power-loss testing; automatic residual cleanup |
| #27 Fleet source configuration cells | [Bounded borrowing, pinning, and single initialization](fleet_source_cells/README.md) | Per-target cells, refresh tracker, exact concurrency and runtime parity |
| #28 Explicit graph rebuild / sweep exit | [Bounded caller outcomes](graph_rebuild_caller/README.md) and [page budget/retry progress](graph_rebuild_page_budget/README.md) | Graph backend/fence, runtime parity and progress under ongoing writes |
| #31 Sweep session open, resume and seeding | [Bounded manifest and queue admission](sweep_session/README.md) | Full PostgreSQL isolation and runtime end-to-end |
| #35 Harness PostgreSQL owner | [Bounded ownership receipts and cleanup](harness_postgres_owner/README.md) | Full backend integration, exogenous process and I/O behavior |
| #37 Parallel fleet account scheduling | [Bounded admission, drain and join](fleet_parallel/README.md) | Account runner and cancellation after SDK I/O authorization |
| #39 Generated overlay set publication | [Bounded sequential publication, retry, and coherence](overlay_publication/README.md) | Production behavior unchanged; no crash-atomic artifact-set claim |
| #36 Native snapshot lease and cursor | [Bounded transaction ownership, failure, and cursor binding](native_snapshot/README.md) | Native PostgreSQL/runtime checks and product decision on retryable failures |
