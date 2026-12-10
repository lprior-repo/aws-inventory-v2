# Harness finish result receipt

Pinned AWS Inventory main `81e736a3376f11e06fa77967969cee9bdac4772c`.
`crates/harness/src/head_to_head.rs:292–303` decides the terminal result
at startup cleanup, comparison/stop cleanup, and database cleanup ledger
folding. This complements the existing `head_to_head_stop` phase model:
the latter models whether cleanup settles and a report may be ready, not
which error is returned when multiple things fail.

The driver extracts and runs the exact generic `finish_result` function.
It pins both that file and the file declaring `HarnessError`. The standalone
native adapter reproduces the Display rules for selected Invalid and I/O
variants and checks output variant and exact display text for nine pairs:
success, Invalid and I/O on each input, with distinct operation/cleanup
fixture messages. Single failures preserve their variant; dual failures
return Invalid with the primary error first and cleanup error second.
TLC checks 18 distinct states and independently enumerates the nine receipts.
The compiled independent Verus adapter proves classification over the three
modeled input kinds, and its receipts match native Rust and TLC both ways.
Dropping the secondary error fails the TLC invariant and Verus postcondition,
and changes precisely the four dual-failure native rows.

This is bounded source-to-model receipt evidence, not a proof of the Rust
function, of arbitrary error payload formatting or of all HarnessError
variants. It does not run signal scheduling, process/SQL cleanup, report JSON
or file publication, nor guarantee teardown on infrastructure failures.

Run with Rust 1.100.0 on PATH, TLC 1.8.0 as TLA2TOOLS_JAR, and the pinned Verus
binary as VERUS_BIN with its isolated Rust 1.100.1 under VERUS_RUSTUP_HOME:
`python3 specs/verus/harness_finish_receipt/check.py` from the checkout.
