# Retained work-queue deadline in production Rust

The single executable implementation is
[the production continuation_deadline helper](../../../crates/engine/src/inventory/work/continuation_deadline.rs).
The kept_until_from wrapper calls it and preserves the existing typed overflow
error. Both verifier contracts assert the value is present exactly when both
signed sums fit in i64, and then equals the greater of the sums. Neither
contract asserts anything about PostgreSQL transactions or time sources.

With the pinned tools from the repository root, run:

    moon run :formal-pg-work-deadline --force

Set VERUS_BIN, VERUS_RUSTUP_HOME, FLUX_SYSROOT and FLUX_RUSTUP_HOME to the pinned
tool installations. The driver checks the actual source file under Rust 1.100.0,
Verus 0.2026.12.06.d8ac11a, and Flux 6f28665. It tests 1,331 ordinary Rust
inputs against widened arithmetic and requires both verifiers to reject the
wrong-maximum and missing-increment controls. It does not compile a copied
positive body.

The existing inventory-writer PostgreSQL tests exercise the surrounding
behavior: renewed_deadline_survives_keep_and_is_returned_to_next_page,
late_semantic_failure_rolls_back_then_isolates_without_duplicate_publication,
and kept_cursor_continues_through_next_buffered_page.
The separate Rust-only authority-pages gate pins the revised production files
and compares native PostgreSQL authority receipts against TLA+ and Verus.
That fixture does not exercise continuation arithmetic.
