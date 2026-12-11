# Production controller recovery

When a replacement owner finds a previously running job, the live PostgreSQL
controller uses `crates/control/src/store/recovery.rs` to classify that job.
Cancellation wins; otherwise a job at or above the current retry budget fails;
otherwise it returns to the queue. Verus and Flux check the function the service
calls. Normal Rust compiles that same body without a verifier dependency.

The Moon gate compares the native helper and its receipt labels against the
TLA+ recovery projection over 200 input tuples, checks 80 signed native boundary
pairs, and requires both Verus and Flux to reject each of three mutations:
exclusive threshold, equality-only exhaustion, and exhaustion taking
precedence over cancellation. The other callers, SQL, and clock/lease ordering
are outside the mathematical proof; the focused PostgreSQL recovery tests
exercise the actual controller transaction separately.

Use ordinary Rust 1.100.0, pinned Moon 2.6.6, and the local verifier tools
documented under [fleet lease expiry](../fleet_lease_live_bridge/README.md):
`TLA2TOOLS_JAR`, `VERUS_BIN`, `VERUS_RUSTUP_HOME`, `FLUX_SYSROOT`, and
`FLUX_RUSTUP_HOME`.

    PYTHONOPTIMIZE=2 moon run :formal-control-recovery --force

For a standalone checkout, use official TLC 1.8.0; official Verus
`0.2026.12.06.d8ac11a` with isolated Rust 1.100.1; and the official
[Flux Linux x86-64 nightly archive](https://github.com/flux-rs/flux/releases/tag/nightly)
for commit `6f28665babc3ee1b37868e40e410e635985060ba`, SHA-256
`535326fa79a56de829225cb5c44456d82cde39279e6ce2734e6553400aca41f7`.
Use the extracted Flux sysroot with separate `nightly-2026-11-23` rustup home.
