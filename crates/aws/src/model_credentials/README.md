# Cached credentials for native inventory

`ProfileCredentials` is available with `inventory-aws` default features disabled. It uses the existing AWS configuration and STS provider dependencies without enabling service adapters.

Load a default/profile source once with `ProfileCredentials::load(profile, Some(home_region))`. Reuse `source_config()` to create `RoleCredentialsOptions` through `load_role(&source_config, &role, cache_options)`. Role construction validates its bounded configuration and builds the regional STS provider; the STS request occurs when `resolve()` is polled. Clones share one cache.

The fleet admission sequence is `try_cached()`; if empty, acquire the outer credential concurrency/rate permit, check `try_cached()` again, and call `resolve()` while retaining that permit. Explicit role providers use one SDK attempt. Arbitrary default/profile provider chains can perform additional upstream operations, including STS, SSO, web identity, metadata lookup, or a credential process. The outer permit therefore bounds explicit role resolutions conservatively; it is not an exact counter of every upstream request in every possible source chain.

A cache stores one provider credential and one already-adapted signing identity. Expiring credentials refresh before their actual expiration. Both wall time and a monotonic deadline prevent a clock change from extending cache validity. Non-expiring credentials use a finite TTL. Failed refreshes receive a short local backoff. The cache never falls back to expired or expiring signing credentials after a refresh failure.

One refresh permit serializes provider calls for each shared source/role. A separate admission limit bounds queued refresh callers; excess callers receive `CredentialError::Busy`. Configuration and provider waits have explicit deadlines. Cancellation drops the caller-owned provider future and releases its permits; there are no background refresh tasks to drain. SDK timeouts remain cooperative, and cannot forcibly preempt a user-supplied provider that blocks synchronously.

`CredentialError::is_retryable()` classifies transient provider failures, timeout, admission pressure and stale credentials. Invalid configuration, missing providers, invalid signing material and unavailable cache state are permanent. Provider material is omitted from Display, Debug and error chains. The SDK provider exported by `source_config()` also converts failures into redacted errors.

The defaults are a 30-second configuration deadline, 30-second resolution deadline, 60-second expiration margin, 300-second non-expiring TTL, one-second failure backoff and 64 admitted refresh callers. All options are validated. Existing shorter SDK transport timeouts are preserved. The cache is independent of account verification; callers must verify the assumed identity before attributing inventory records.

Focused gates:

```bash
cargo test --locked -j3 -p inventory-aws --no-default-features --features sweep-credentials --lib model_credentials
cargo clippy --locked -j3 -p inventory-aws --no-default-features --features sweep-credentials --lib -- -D warnings
```

The ignored `credential_cache_timing_probe` compares the prior direct-provider-plus-signing-conversion path with synchronous cached lookup using an in-memory provider. It is a local cache microbenchmark, not AWS latency or fleet throughput evidence.
