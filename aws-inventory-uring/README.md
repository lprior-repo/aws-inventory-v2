# `aws-inventory-uring`

Standalone thread-per-core `io_uring` networking, AWS wire protocol, Smithy codegen, and drop-in fast-path dispatch stack for migrating `aws-inventory-v2` off `aws-sdk-*` and the 69 `inventory-sdk-services-group-*` crates.

## Architecture Map

The workspace contains four layered crates with zero `aws-sdk-*` or `aws-smithy-*` runtime dependencies:

```text
sdk-services-fastpath   Drop-in adapter matching inventory-sdk-services / inventory-sdk-runtime
        │               (FastContext, FastPage, SdkServiceError, FIELD_REGISTRY_DIGEST, hot-path
        │                + generated 352-service dispatch table)
        ▼
    aws-wire            Sans-I/O AWS wire protocols & HTTP transport
        │               - http1 / http2 (RFC 7541 HPACK with x-amz-security-token dynamic indexing)
        │               - sigv4 (AWS4-HMAC-SHA256 + per-day SigningKeyCache) + creds + endpoints
        │               - xml / json / cbor SIMD-accelerated single-pass decoders + WirePresenceMask
        │               - error classification parity across all 7 AWS protocols + pool
        ▼
    uring-net           Thread-per-core Linux io_uring transport
                        - reactor (CPU-pinned UringReactor, SQ/CQ batching, UringSocket)
                        - bufpool (page-aligned fixed buffers for IORING_REGISTER_BUFFERS)
                        - tls (sans-I/O rustls state machine) + dns
                        - pacer (DialGate adaptive live-rate halving on slow TCP/TLS)

    aws-codegen         Standalone Smithy JSON -> aws-wire Rust code generator
                        (protocol.rs, emit_xml.rs, emit_json.rs, emit_cbor.rs, lib.rs)
                        Generates compact modules + dispatch table for all 352 AWS services.
```

| Crate | Path | Responsibility |
| --- | --- | --- |
| `uring-net` | `crates/uring-net` | CPU-pinned `io_uring` reactor, registered fixed buffer pool, sans-I/O `rustls`, async DNS, and `DialGate` connect/TLS pacer |
| `aws-wire` | `crates/aws-wire` | HTTP/1.1 & HTTP/2 framing, HPACK dynamic indexing of `x-amz-security-token`, SigV4 signing + key cache, credentials, endpoint resolution, SIMD XML/JSON/CBOR decoders, and AWS wire error classification |
| `aws-codegen` | `crates/aws-codegen` | Parses Smithy JSON models + `published.tsv` and emits compact `aws-wire` Rust modules for all 7 AWS protocols (`awsJson1_0`, `awsJson1_1`, `restJson1`, `awsQuery`, `ec2Query`, `restXml`, `rpcv2Cbor`) |
| `sdk-services-fastpath` | `crates/sdk-services-fastpath` | Drop-in replacement for `inventory-sdk-services` and `inventory-sdk-runtime` (`FastContext`, `FastPage`, `SdkServiceError`, `FIELD_REGISTRY_DIGEST`, `supports`, `invoke`) |

## Building & Running Tests

From `/tmp/aws-inventory-uring`:

```bash
# Type-check all 4 crates
cargo check --workspace --all-targets

# Run all unit tests plus the integration/parity suite
cargo test --workspace

# Run only the parity test suite
cargo test -p sdk-services-fastpath --test parity
```

Key parity tests in `crates/sdk-services-fastpath/tests/parity.rs`:
- `xml_decode_and_presence_parity_scalar_vs_simd` — XML entity unescaping, `WirePresenceMask`, and scalar vs. SIMD cursor parity.
- `json_decode_and_presence_parity_scalar_vs_simd` — JSON span/string decoding, `WirePresenceMask`, and scalar vs. SIMD parity.
- `cbor_decode_and_presence_parity_with_json_reference` — `rpcv2Cbor` single-pass JSONB emission and presence parity.
- `sigv4_signing_and_hpack_security_token_dynamic_indexing` — SigV4 signing, `SigningKeyCache` hit verification, and HPACK dynamic-table byte savings on `x-amz-security-token`.
- `dial_gate_halves_rate_on_slow_tcp_and_slow_tls_signals` — `DialGate` live-rate halving on slow TCP and slow TLS signals, pinned-rate stability, and `MIN_RATE` floor.
- `wire_error_classification_parity_across_protocols_and_fastpath` — AWS error code/status/`Retry-After`/header-body-disagreement parity across protocols and `SdkServiceError`.

## Running `aws-codegen` for All 352 Services

`aws-codegen` exposes `aws_codegen::generate_workspace` (plus `generate_service_module` and `generate_dispatch`) over your Smithy JSON service models directory (pinned by `models.lock` in `aws-inventory-v2`) and `published.tsv`:

1. Fetch or point to your local Smithy models checkout (e.g., via `bench/fastpath/scripts/fetch-models.sh` or your `aws-models` checkout matching `models.lock`).
2. Invoke `aws_codegen::generate_workspace(&models_dir, &published_tsv, &out_dir)` from a small driver or `build.rs` targeting `crates/sdk-services-fastpath/src/generated/` (and `generated_dispatch.rs`).
3. Enable the `generated-dispatch` feature on `sdk-services-fastpath` to compile all 352 generated services into the fast-path dispatch table:

```bash
cargo check -p sdk-services-fastpath --features generated-dispatch
```

## Migrating `aws-inventory-v2` Off `aws-sdk-*`

Use the included idempotent migration script (`migrate-off-sdk.sh`):

```bash
# Preview changes without modifying the target repository
./migrate-off-sdk.sh --dry-run

# Phase 1: Copy all 4 crates into ~/src/isoloated/cold-sweep-12s,
# add `no_thp` to `mimalloc`, and register the 4 crates in root Cargo.toml
./migrate-off-sdk.sh

# Phase 2 (after running aws-codegen for all 352 services):
# Swap inventory-sdk-services -> sdk-services-fastpath and drop the 69
# crates/inventory-sdk-services-group-* crates
./migrate-off-sdk.sh --drop-sdk-groups
```

Override the target repository path with `--target <DIR>` or `TARGET_DIR=<DIR>`.

## Benchmarking with `quick.sh`

After migrating into `~/src/isoloated/cold-sweep-12s` and building with the fast/release profile (`mimalloc` with `no_thp` enabled):

```bash
cd ~/src/isoloated/cold-sweep-12s

# Build the optimized sweep binary
cargo build --profile fast --features sweep

# Run the cold-sweep benchmark loop via quick.sh
./quick.sh
```

For full 8-core pinned Linux emulator sweeps with a disposable PostgreSQL fixture, you can also run:

```bash
./scripts/bench-full-linux.sh target/fast/aws-inventory /tmp/bench-uring-work --runs 3
```

Key runtime tuning knobs exposed by the new stack:
- `INVENTORY_DIAL_RATE` — pin `DialGate` dials/sec (unset for adaptive live-rate halving).
- `INVENTORY_COMPRESS_SESSION_TOKEN` — toggle HPACK dynamic-table indexing for `x-amz-security-token`.
