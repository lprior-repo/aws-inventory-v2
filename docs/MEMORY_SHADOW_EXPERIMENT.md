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
