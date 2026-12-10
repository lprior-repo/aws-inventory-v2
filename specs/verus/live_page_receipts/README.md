# Live page receipt parity

This check complements `specs/tla/native_snapshot/LivePageDelivery.tla`. It compares terminal receipts and which scripted futures actually poll, not whole asynchronous trace refinement.

| Exact Rust source at main `4dab443bcd953d2a62a06a56b15ee74096411831` | Model boundary |
|---|---|
| `crates/inventory-read/src/reader.rs:117–128`, `Reader::live_page` | Open snapshot, build page, await finish, then emit public page |
| `reader.rs:203–232`, `native_page` | Budget and input-cursor rejection precede read; output-cursor error follows read but precedes finish |
| `crates/inventory-read/src/error.rs:76–85`, `cancel_read` | Biased selection prefers observed cancellation; an already-cancelled ready port is not polled |
| `crates/inventory-read/src/native.rs:186–192`, `NativeSnapshot::finish` | Receive one consuming finish; native deadline expiry maps to snapshot-expired error |

`check.rs` extracts and compiles the four production bodies from the working tree and requires their exact body digests before compilation. It reports current line spans even if unrelated insertions shift them. The SQL and cursor ports are deliberately scripted. For each of 640 tuples the native check executes exact Rust and Tokio with a paused test clock, the model emits TLC's computed receipt, and the separately verified executable Verus adapter emits its receipt. The check compares the three sets both ways, requires one record per tuple, and validates the exact decoded page rows, next key, retained-byte count and contract on native success. `O/R/F` are *polled scripted ports*, not launched or completed PostgreSQL side effects.

Verus proves the finite adapter's label precedence, exact success gate, and port-poll prerequisites for all byte inputs under the stated ranges. The external-body driver just enumerates inputs and writes output. The model's positive run has 1,495 distinct states. Four deliberate reachability probes cover successful finish, finish timeout, in-flight finish cancellation and biased ready-finish cancellation. The early-return change is caught in all three forms; the five native cases with otherwise successful open/read/encode are all changed. No production code is changed.

The check does not prove Tokio scheduling for arbitrary interleavings, the real cursor codec or budget validator, SQL errors or visibility effects, transaction outcome after cancellation, observers beyond the public result, or PostgreSQL rollback/durability. Timeout and poll receipts here have controlled schedules. An in-flight cancellation is scripted by cancelling once when the port polls and then suspending.

Set `TLC_JAR` (official 1.8.0), `VERUS_BIN` (official `0.2026.12.06.d8ac11a`), and `VERUS_RUSTUP_HOME` (isolated installed pinned Rust 1.100.1). Native Rust 1.100.0 and the already populated Cargo cache are required. Run with `moon run :formal-live-page-receipts` or `cargo run --locked --offline --manifest-path specs/checks/Cargo.toml --bin live-page-receipt-gate -- .`. The check verifies the tool digests and compares all 15 reduced dependency package tuples against the workspace lock. Each subprocess has a 150-second deadline and a five-second kill grace. The gate stages its extracted source and native proof dependencies in a disposable temporary directory and does not use the network or GitHub Actions.

## Production proof seam

The public result is currently released by the sequence
`cancel_read(cancel, snapshot.finish()).await?; Ok(result)` in
`Reader::live_page`. A follow-up source proof can make that narrow
transition explicit with an internal finish-success witness, produced
only after the existing cancellable finish returns `Ok(())` and
required to release an opaque pending page. Keep the biased select,
deadline mapping, and single consuming finish in the async shell; do not
reimplement them in a second runtime or treat a successful proof of the
witness as a proof of a SQL transaction. The current gate pins, extracts,
and runs the actual four production bodies but verifies a separate
finite Verus adapter, not the production async body itself.
