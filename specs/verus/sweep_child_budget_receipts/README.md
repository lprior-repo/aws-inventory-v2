# Sweep child context byte-charge receipts

The runtime wrapper in `crates/sweep/src/execution/page/child/context_budget.rs`
calls the annotated `charge_math.rs` exactly once. The same function runs in
ordinary builds and carries the Verus and Flux contracts. Both prove that a
charge is accepted exactly when the mathematical sum fits the cap, and that a
rejection returns the original byte count without wrapping, including for
`usize::MAX`. The wrapper leaves its count and skip count unchanged on
rejection and returns the existing aggregate byte-bound error. Constructor
ancestry validation still precedes checked multiplication.

The native fixture compiles byte-identical copies of the complete wrapper and
its helper. Its stand-in ancestry only supplies the encoded-length result and
reports wrapper state and exact error labels. It checks 36 ordered pairs and
compares the complete receipt set to TLC. The independent historical Verus
adapter remains a bounded projection and its compiled receipts also match TLC.
The strict-cap mutant removes exact-fill acceptance, and is detected by
native receipts, the TLA+ invariant, and both live-source verifiers. This does
not prove the surrounding catalog binding, queue, or async effects.

Production callers charge before constructing enumeration child work
(enumeration.rs:25–35) and dedicated tag child work (tag_endpoint/children.rs:18–35).
Neither caller executes its child construction after a failed charge. Two
calls deliberately exercise rejection followed by another charge to prove
preserved state rather than production retry.

Run Moon task `formal-sweep-child-budget-receipts` with pinned Moon 2.6.6,
TLC 1.8.0, Rust 1.100.0, Verus 0.2026.12.06.d8ac11a on isolated Rust 1.100.1,
and Flux 6f28665 on isolated nightly-2026-11-23. The standalone Rust launcher
uses `sha256sum` for input pins and `timeout` for each local tool. Run from
the checkout root with `TLA2TOOLS_JAR`, `VERUS_BIN` (the actual binary beside
`rust_verify`), `VERUS_RUSTUP_HOME`, `FLUX_SYSROOT`, and `FLUX_RUSTUP_HOME`.
