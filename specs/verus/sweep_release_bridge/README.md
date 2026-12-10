# Sweep post-release result: Rust, TLA+, and Verus

This checks only the final match in `settle_batch`, reached after cancellation
was observed and the bounded release of the worker's owned leases returned
success. It does not check the uncancelled return, the earlier work drain,
timeout or error precedence during lease release, or persistent store effects.

The harness extracts the match from production Rust. Its native driver ports a
small typed subset of the input surface and retains the real match arms and
infallible API-cancellation conversion. It checks entire typed results before
projecting to the four categories used in reachable `SweepReleaseReceipt`
states. TLC explores the actual Production configuration, not a handwritten
lookup table. A nested API timeout, a cancellation-looking denial, distinct
payloads in one error variant, a drain timeout, and two successful summaries
remain distinguishable during the typed check.

Verus uses the extracted branches with explicit conversion and opaque payload
adapters. It proves that work success and API cancellation yield cancellation,
and that any other error comes back unchanged. An API-timeout mutation fails the
typed check, the comparison to TLC categories, and the Verus postcondition.
An error-payload mutation leaves TLC categories unchanged, but fails the typed
and Verus checks. The TLA+ model does not encode or prove payload equality.

Run on Linux with Moon 2.6.6, rustc, official TLC 1.8.0 and Verus
0.2026.12.06.d8ac11a. The tool paths must be absolute:

```sh
TLA2TOOLS_JAR=/abs/tla2tools.jar VERUS_BIN=/abs/verus \
  moon run aws-inventory:formal-sweep-release
```

## Release replies: preserve the first hard error

Run `moon run :formal-sweep-release-fold` with the same explicit tool paths.
The checker extracts the actual reply-normalization match and the
`Result::and` expression from `settle_owned`. It instruments a temporary
copy of the production TLA+ `Release` action after calculating `first'`, then
compares the complete set of reached `(prior outcome, raw reply, next outcome)`
triples to native Rust in both directions. Both success and stale are modeled
as separate inputs; two different hard replies make error priority observable.

Native Rust uses standard `Result::and`. Verus verifies the extracted branches
with a small separately verified adapter implementing the `and` contract, and
preservation of the exact modeled hard-error value for arbitrary payloads in the
adapter. The adapter is not a proof of the standard library. Both the native/TLC
comparison and the proof reject treating stale as hard and replacing the first
hard error with a later one. The production model and application source are
unchanged. This establishes one local transition relation, not order of future
polls, cancellation timing, lease ownership, or whether a database release
committed when its reply did not arrive.

The two Moon tasks run one standalone Rust checker in `result` and `fold`
modes. It pins the exact original snippets before projection, and uses
`sha256sum` and `timeout` for pin verification and bounded tool execution.
Set `VERUS_RUSTUP_HOME` to the Verus Rust 1.100.1 installation and use the
actual pinned `VERUS_BIN` beside `rust_verify`; native Rust stays at 1.100.0.
