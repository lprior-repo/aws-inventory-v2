# Single-entry graph deletion receipt

Pinned source: AWS Inventory v2 main 4dab443bcd953d2a62a06a56b15ee74096411831. This is the disjoint deletion branch excluded from incremental_projection, not #301's pagination budget model. No production changes.

| Model | Production source |
|---|---|
| Tombstone starts at delete | crates/engine/src/inventory/projection/runner.rs:179–185. Valid key assumed; a deleted entry does not open a snapshot. |
| Begin/read/finish; then delete | runner.rs:199–203. A nondeleted entry can read a missing record. Finish must succeed before delete is issued; errors propagate before any graph delete or ACK. |
| Delete | runner.rs:183,203. Successful backend reply permits ACK. Possible effect with unconfirmed reply is an external environment assumption and is not an asserted runtime observation. |
| Ack | runner.rs:187–190; crates/engine/src/inventory/postgres/outbox.rs:98–125. Model counts an attempt/return, not durable row deletion. SQL compares key and revision, so a successful ACK can report zero affected; SQL error/commit ambiguity is outside this model. |
| External failures | Propagated via the question-mark boundaries; maps to typed errors/outcomes only at this control-flow projection. Model does not verify graph shutdown or later batches. |

One fixed entry and fixed owner; only tombstone or missing-snapshot routes. No live graph or SQL test. Early invalid key/ACK constructor, revision races, retry, recreation, visibility, liveness and internal graph lock/transport effects are outside this model. Terminal stutter is a model convenience, not another call.

The checker requires pinned TLC 1.8.0. The good configuration explored 28 generated / 17 distinct, named failure controls rejected finish bypass, ACK before delete receipt and snapshot use on the tombstone route. Three reachability controls show both ACK returns and an unconfirmed applied delete without an ACK attempt.

## Run all checks

From the composed checkout, export `TLC_JAR` (official TLC 1.8.0 jar) and
`VERUS` (absolute path to a wrapper for official Verus 0.2026.12.06.d8ac11a),
with Java, Python, and native Rust 1.100.0 on PATH. The wrapper should select
its own isolated Rustup home and Rust 1.100.1. Then run `moon run :formal-graph-delete`. The equivalent direct invocation
is `python3 specs/verus/graph_delete_receipts/check.py --repo . --tlc "$TLC_JAR" --verus "$VERUS"`.
`RUSTC` and `JAVA` optionally select executables. All intermediate files are isolated
in temporary directories.

The checker verifies the composed checkout's exact Git blob, extracts the two
production async bodies unchanged, and runs 72 scripted native port combinations.
ACK receives the exact key and revision. A zero-row ACK is still a receipt, not
proof that a row was removed. Duplicate environment combinations on the tombstone
route check that scripted snapshot faults cannot be observed when opening is skipped.

The independently implemented Verus adapter checks inductive obligations including
the possibility that a graph effect happened but its reply was unconfirmed. That
possibility has the same production-observable trace as a failed delete. In each
checker a named negative control catches premature ACK, deletion before snapshot
finish, and snapshot opening on the tombstone path. TLC separately checks reachability.

These are bounded TLA+ checks, a Verus proof of an abstract adapter, and exact-source
native tests against scripted I/O, not a universal Rust refinement proof. This
packet does not establish durable removal, production backend behavior, or arbitrary
async scheduling behavior and does not build the full crate.
