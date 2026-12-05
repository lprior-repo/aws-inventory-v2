# Experimental volatile sweep

The `memory-shadow` Cargo feature exposes an opt-in single-account sweep mode:

```sh
cargo run --locked --features memory-shadow -- sweep \
  --database "$INVENTORY_SWEEP_DATABASE" \
  --profile inventory-readonly \
  --region us-east-1 \
  --memory-shadow
```

The mode requires a fresh account with no persisted sweep history, does not
support `--resume` or sliced invocations, and leaves the ordinary durable
sweep path as the default. Collection stays in volatile memory until it is
complete. An incomplete or interrupted collection publishes no inventory. A
complete collection is replayed through the existing PostgreSQL row writers,
scope completion, and projection outbox in one transaction. The CLI reports
durable completion only after `COMMIT` returns successfully.

`--memory-shadow-max-items` and `--memory-shadow-max-bytes` set logical input
ceilings. The item ceiling applies separately to queue scopes, seed work, and
staged work (up to 50,000 in each section). The byte ceiling is split between
queue state, seed work, and staged work; it is not an RSS cap. A failed
collection or process exit before
publication loses the volatile scan and should be run again through the
default durable path.

For a local comparison, run the ignored
`sweep_pagination_contract::memory_shadow_keeps_interrupted_scan_volatile_then_durable_sweep_publishes_exact_rows`
integration test with `memory-shadow` enabled and a loopback
`INVENTORY_POSTGRES_URL`. It uses a local signed TLS endpoint peer and never
contacts AWS. PostgreSQL publication duration is reported as
`memory_shadow_publication=durable_complete publish_ms=…`; performance results
must include this measurement alongside the volatile collection duration.
