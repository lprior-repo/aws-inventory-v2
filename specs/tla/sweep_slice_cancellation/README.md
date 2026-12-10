# Sweep slice cancellation sampling
Source: 4dab443bcd953d2a62a06a56b15ee74096411831.

This supplements, rather than replaces, the existing sticky-expiration model.
It asks when a worker has actually observed cancellation relative to calling
the expiry callback. It does not represent actual queue claims, page effects,
database commits, liveness, scheduling, or atomic memory ordering.

| Model action | Exact source |
| --- | --- |
| Read | crates/sweep/src/execution/draining/slice_latch.rs:8, left side of short circuit |
| Check | same line, right side; draining.rs:172 binds executor.is_cancelled |
| Sample | slice_latch.rs:11; draining.rs:173 binds now_ms().is_ok_and(...) |
| Publish | slice_latch.rs:12–13 |
| Allow | slice_latch.rs:17 |

TLC 1.8.0 (workers=1): positive 277 generated / 152 distinct / depth 11.
Removing cancellation check violates CancellationSkipsSample at depth 5.
Forbidding late Allow with the real guard violates NoLateAllow at depth 5:
after Read and a clear Check, cancellation may arrive before expiry Sample.
The helper does not revoke permission already sampled at its cancellation guard.
Do not infer that an API request is nevertheless sent: the model stops at
this helper, and later stages can observe cancellation independently.

native.rs loads exact.rs (byte-for-byte production helper); rustc --test
--edition 2024 passes two existing tests and two additional callback controls.

LocalProjection in TLC and inv in slice_cancellation_verus.rs use the same
per-worker phase, observed-cancellation membership, and sample count. The
Verus proof establishes preservation over one local transition, with actions
on other workers projecting to stutter; global cancellation and clock changes
do not modify the local projection. It does not import or prove the production
atomic helper, or mechanically translate TLA+. Two proofs verified under
Verus 0.2026.12.06.d8ac11a / Rust 1.100.1. Removed guard fails both expected
postconditions in local_projection; independent native removed-guard run
fails both cancellation tests (2 passed, 2 failed). The positive existing
source helper SHA-256 is 3f284fbec80e53608a0c7c2e11eaf66fe8bd720ab3f8e05d7997c08ffe138696.

## Run locally

Prerequisites: JDK, sha256sum, and the official TLC 1.8.0 jar (SHA-256
`28db9aefb82351b746c3d87cfab58a9c82ae704ebcc9ee7544b79e68462d6f1b`);
Verus `0.2026.12.06.d8ac11a` with Rust 1.100.1 in a separate rustup home,
and native Rust 1.100.0 on PATH. Set `TLA2TOOLS_JAR` and `VERUS_BIN` to absolute
paths; use a Verus wrapper that selects its isolated Rustup home and toolchain.
Run `moon run :formal-sweep-slice-cancellation` from the checkout. The checked
Rust runner creates and cleans its own temporary output directory, enforces a two-minute deadline, and pins production
source and tool inputs before testing.

The checker copies the production helper
byte-for-byte from the checkout under test, runs both original helper tests
and the two new callback controls, then verifies that removing the specific
guard trips the native tests, the TLA+ invariant, and the named Verus
postcondition. It does not invoke GitHub Actions, PostgreSQL, or AWS. Its
mutation anchors and expected exit statuses fail closed when source or tools
change unexpectedly.
