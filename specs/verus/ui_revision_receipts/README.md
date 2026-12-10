# UI revision admission receipts

This checks serial revision increments and overflow for completed,
noninterleaved producer calls. It supplements rather than replaces the
worker shutdown, state and drain models.

| Transition | Production source | Receipt |
|---|---|---|
| Refresh | `crates/cmdb-ui/src/worker/protocol.rs:27–32` | successful increment, both revisions published |
| Expand, including graph invalidation | `protocol.rs:34–38`, `crates/cmdb-ui/src/worker.rs:250–255` | successful increment, graph alone published |
| Revision exhausted | `protocol.rs:44–50` | original error string, serial/page/graph unchanged |
| Command handoff boundary | `worker.rs:215–225,237–247` | caller reserves, then returns from `?` on exhaustion without sending; here reviewed in source, not executed |

`exact.py` extracts the entire production protocol module up to its test
declaration; SHA-256
`67350d7320b6dfc91ec3287c79072424f2ce58c97d352de061f1ffbe3a4b3eea`.
The native harness uses actual AtomicU64 and production methods, with opaque
payload stubs and seeded values at `u64::MAX-3` through `u64::MAX`.
TLC represents these four consecutive numbers as 0 through 3. Starting
with the lowest serial and equal revisions reaches all 10 boundary states
and all 30 operation receipts; the checker compares the complete sets in
both directions, not just state counts. Invalidation has the same reducer
effect as expand, without asserting a command is enqueued.

Verus proves a sequential receipt projection of the extracted production
`checked_add` callback and `saturating_add` result adapter instead of
verifying atomic operations or UI execution. The verified executable must emit the same 30 receipts as both native
Rust and TLC. The spec independently
requires mathematical +1 below max, and a rejected receipt with all three
slots unchanged at max; this latter clause quantifies over all u64 slot
values. Native, TLC and Verus all reject saturation masquerading as a
successful increment (12 native/TLC boundary transitions). TLC additional
controls reject expand advancing the page slot and witness reachable
exhaustion with distinct page and graph revisions.
No concurrent producer calls, observer interleavings during multiple atomic
stores, Tokio permit behavior, GUI, or liveness proof is asserted.

Run `python3 specs/verus/ui_revision_receipts/check.py` with pinned
Rust 1.100.0 active and `TLA2TOOLS_JAR`, `VERUS_BIN`, `VERUS_RUSTUP_HOME` set.
The verifier uses isolated Rust 1.100.1 and checks hashes of the official
TLC 1.8.0 jar and Verus binaries. All check files are generated in a temp
directory; no hosted CI or live AWS is involved.
