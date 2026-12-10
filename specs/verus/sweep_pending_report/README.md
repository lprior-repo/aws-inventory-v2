# Pending work and slice reportability

Pinned source: AWS Inventory v2 main `81e736a3376f11e06fa77967969cee9bdac4772c`.
The native fixture compiles the verbatim helper body (including the exact
error text) from `crates/sweep/src/execution/draining.rs:263–277`, with minimal
fixture type shells. Only its returned result and updated `work_remaining`
are modeled; no production runtime code changes.

| TLA+ action or receipt | Exact Rust boundary |
|---|---|
| Init `row = <<pending, latch, prior>>` | Pending/latch/prior inputs before `record_pending`, 263–267. Code 2 represents `u64::MAX` in the finite receipt, not the number 2. |
| Emit 0, prior | `pending == 0`; bypass the body at 268; 276 returns success without a write. |
| Emit 1, prior | `pending != 0 && !slice_exhausted`; 269–273 return the exact incomplete-completion error before modifying the field. |
| Emit 0, pending | `pending != 0 && slice_exhausted`; 274 replaces the old count, and 276 returns success. |
| Done | Model-only terminal stutter; no corresponding effect. |

Every Rust path appears as one of these receipt cases, and each model case
has an executed native witness. With previous count from the default summary,
zero means zero; the explicit previous count of 7 tests that no write occurred,
not an assertion that the caller can supply a nonzero previous count today.
The Verus executable uses an independent postcondition over all u64 counts
and compares its 12 compiled witness receipts against actual TLC output and
the byte-pinned native helper. This checks a bounded correspondence, not an
automated translation or whole-program refinement.

Caller context outside the projection: `draining.rs:75–80` rejects observed
cancellation before reading the latch and applying the persisted summary;
242–260 first reads the store, populates the outcome counters and checks their
sum, then calls this helper. Neither that error order, cancellation/latch
sampling, transaction isolation/freshness, durable settlement, concurrent queue
writes, nor subsequent generation publication is asserted here.
This supplements the scheduler and sticky-latch models.

Run with native Rust 1.100.0 on PATH, `TLA2TOOLS_JAR` for official TLC 1.8.0,
`VERUS_BIN` for official Verus 0.2026.12.06.d8ac11a, and `VERUS_RUSTUP_HOME`
with its separate Rust 1.100.1:
`moon run aws-inventory:formal-sweep-pending-report --force`.

The production guard yields 36 generated / 24 distinct states, 12 receipts.
The permissive guard mutates only the expected four nonzero/unlatched native
receipts, violates TLC's `Reportability`, and fails the Verus postcondition.

The standalone Rust launcher checks the SHA-256 pins using `sha256sum`
and bounds each local tool invocation with `timeout`.
