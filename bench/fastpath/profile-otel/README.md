# Profiling run trace

To capture an opt-in OpenTelemetry run envelope while invoking an existing profiler, use:

```sh
cargo run --locked --offline --manifest-path bench/fastpath/profile-otel/Cargo.toml -- \
  cpu /path/to/new-span.otlp.json -- bench/fastpath/scripts/profile_sweep.sh cpu /path/to/new-profile -- COMMAND [ARGS...]
```

The mode is a fixed label: `cpu`, `counters`, `cold`, `calls`, or `microbench`. The wrapper creates one private, non-overwriting [OTLP/HTTP JSON](https://opentelemetry.io/docs/specs/otlp/#json-protobuf-encoding) trace payload per run. By default it sends nothing over the network. Set `AWS_INVENTORY_PROFILE_OTLP_PORT=4318` to also submit the same span over OTLP/HTTP to a loopback-only collector using `/usr/bin/curl`. The local file is kept even if delivery fails; the exporter checks HTTP acknowledgement, not collector storage. The child gets a W3C-format `AWS_INVENTORY_PROFILE_TRACEPARENT`; the inventory runtime does not consume that value yet. Existing profile files and output remain separate. Raw commands, arguments, paths, account identifiers, logs, and stack data are not part of the span. Run the tools without this wrapper for performance baselines. Use a trusted output directory that supports hard links; the wrapper preserves the child exit status if telemetry publication fails.
