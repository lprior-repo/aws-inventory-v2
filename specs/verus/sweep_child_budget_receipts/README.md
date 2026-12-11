# Sweep child context byte-charge receipts

Pinned AWS Inventory main 81e736a3376f11e06fa77967969cee9bdac4772c,
crates/sweep/src/execution/page/child/context_budget.rs:35–45.
A charge updates used iff checked addition succeeds and does not exceed
32 MiB. A rejection leaves the previous count intact and returns the expected
operation error. The driver extracts the exact production charge body and
constant. It checks two ordered charges over six input classes, including real
usize::MAX in Rust/Verus. Its TLC representative is above the cap: overflow
and above-cap outcomes have the same receipt. Counters never exceed the cap.

The independent Verus adapter proves the resulting charge receipt for all
representable byte inputs, conditional on a bounded incoming count; it does
not directly prove the extracted body. The adapter, TLC, and extracted
native receipts compare in both directions on all 36 bounded cases. The
strict-cap mutant rejects exact fill and is caught by all three checks.

Production callers charge before constructing enumeration child work
(enumeration.rs:25–35) and dedicated tag child work (tag_endpoint/children.rs:18–35).
Neither caller executes its child construction after a failed charge.

Two calls deliberately exercise rejection followed by another charge,
to prove preserved state rather than production retry. Initial ancestry
validation, skip-request counts, queue admission, allocation, and async or
durable effects are outside scope. Run Moon task
formal-sweep-child-budget-receipts with pinned TLC 1.8.0, Rust 1.100.0,
and Verus 0.2026.12.06.d8ac11a on isolated Rust 1.100.1.

The launcher is standalone Rust. Run it from the checkout root; it uses
`sha256sum` for input pins and `timeout` for each local tool. Set
`TLA2TOOLS_JAR`, `VERUS_BIN` (the actual binary beside `rust_verify`), and
`VERUS_RUSTUP_HOME` to the pinned local installations.
