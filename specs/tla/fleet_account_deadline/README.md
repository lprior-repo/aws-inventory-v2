# Fleet account deadline: observed settlement receipt

Source pin: 4dab443bcd953d2a62a06a56b15ee74096411831.
This model checks only the work-settled arm of
crates/fleet/src/orchestration.rs:178–184, specifically the exact classification
function on lines 198–222. It does not model waiting, observer join failure,
which select arm wins, timeout grace, task drop, or lease cleanup itself.
Those remain uncovered by this check.

Inputs are two observed booleans (caller cancelled, deadline expired), plus
one successful result or one of seven error outcomes crossed with four error
code classes. IDs 1–7 follow the Outcome declaration on lines 7–15 of
crates/fleet-core/src/outcome.rs: Complete, Partial, Failed, Cancelled, TimedOut,
Busy, ContractMismatch. Success is (0,0), not the error representation
(Complete, code). Codes 1–4 are cancelled, account_deadline,
shutdown_deadline_leases_may_remain, and all other codes. Code 4 uses a single
representative in the executable tables; the exact Rust function either
passes any such string through unchanged or discards it in favor of an expected
canonical code. Success is only observed as success/error here, not as report
payload; the unobstructed Rust branch returns the original result verbatim.

TLC was 1.8.0, jar SHA-256
28db9aefb82351b746c3d87cfab58a9c82ae704ebcc9ee7544b79e68462d6f1b.
The positive model produces 232 distinct states (348 generated), 116 terminal
input/output rows. DropAmbiguity.cfg must fail AmbiguityPreserved; it reached
130 states before the violation. A native Rust 1.100.0 (0ef1bc386) oracle
compiled the exact production classifier text with nominal receipt types and
agreed on all 116 terminal receipt classes, not just invariant truth values.
TLC PrintT emits each tuple as (original receipt, caller flag encoded 0/1,
deadline flag encoded 0/1, resulting receipt); compare tuples as a set ignoring
formatting. Execute TLC from a scratch directory to keep generated states and
counterexample artifacts out of the checkout.

To regenerate the exact-body native oracle from a checkout, compile
native_oracle.rs with rustc --edition 2024 outside the checkout, run the
resulting executable with the checkout as its sole argument, and redirect
stdout to oracle.rs. Compile that generated file with rustc --edition 2024
and run its resulting executable. The generator fails on missing source
anchors; Rust compilation fails if the spliced function no longer fits the
nominal receipt boundary. The rows are byte-identical to those emitted by
the compiled Verus executable on the pinned source.

Run `moon run :formal-fleet-settlement-receipts` with pinned native Rust, TLA2TOOLS_JAR, VERUS_BIN and VERUS_RUSTUP_HOME.
