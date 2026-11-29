# Credential bridge validation

Validated on 2026-11-28 with Rust 1.100.0 and the repository lockfile. External package versions were unchanged; Cargo added the authorized local fleet workspace entries.

## Executed gates

- `cargo test -j3 -p inventory-aws --no-default-features --features sweep-credentials --lib model_credentials`: 21 passed, zero failed, one manual timing probe ignored by the normal suite.
- Strict source Clippy without default features passed with warnings, unsafe, unwrap/expect/panic, unchecked indexing/string slicing/arithmetic/conversion, ignored results, locks across await, unused async, and large futures denied.
- The same expanded lint gate with `sweep-credentials` reached two engine findings outside this module: string slicing in `graph/reference/identity/keys.rs` and async-without-await in `inventory/postgres.rs::validate_catalog`. These were reported to the engine owner for its integration gate.
- `rustfmt --edition 2024 crates/aws/src/model_credentials.rs` completed successfully.

## Observed behavior

| Scenario | Observed result |
|---|---|
| 32 concurrent cold callers | Exactly one provider invocation; every caller completed |
| 101 sequential resolutions through shared clones | Exactly one provider invocation |
| Two explicit STS roles, using real local HTTP | Two signed regional STS requests and one shared source-provider invocation |
| Role construction before resolution | Zero source-provider invocations |
| 40 failed resolutions within the failure window | Exactly one provider invocation |
| Provider stalls beyond a 10ms virtual deadline | Timeout, cancelled provider future, zero active calls, refresh permit restored |
| Caller drops an in-flight resolution | Provider future drops; all admission/refresh permits return; next caller succeeds |
| Finite TTL expires for non-expiring credentials | Next resolution reloads the provider |
| Actual expiration margin reached | No cached identity is returned |
| Wall clock jumps forward/backward | Wall and monotonic deadlines prevent extending validity |
| Provider error includes private material | Display, Debug and the exposed error chains omit it |

## Timing smoke probe

The ignored `credential_cache_timing_probe` was executed directly from its already-built test executable. One 100,000-iteration observation in the unoptimized test profile measured 3,051ns per direct provider-plus-signing-conversion operation and 269ns per cached lookup. The fake provider performs explicit atomic accounting, so these numbers describe this test workload only. They are not optimized-build, AWS latency, allocation-profiler, tail-latency, target-host or fleet-throughput evidence. The contract tests' provider-call counts establish the work eliminated independently of these timings.

The cache stores one bounded credential pair per shared profile/role, allows one provider call at a time, and caps admitted refresh callers. It performs no background spawning. Provider I/O runs in the caller-owned future under its resolution deadline. Root-level admission must wrap cache misses; arbitrary upstream profile chains may make multiple underlying service calls within one admitted resolution.
