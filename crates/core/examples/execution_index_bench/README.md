# Prepared catalog benchmark

Run from the workspace root with the pinned Rust toolchain and a restored catalog:

```bash
cargo run --locked --release -p inventory-core --no-default-features \
  --example execution_index_bench -- catalog/aws-api.catalog 31 16
```

The optional integers are sample count and full-catalog query rounds per sample.
The program performs three warm-up samples, then prints JSON lines with construction
and query p50/p95/p99 times in nanoseconds. It reports the query and returned-consumer
counts so an apparent improvement cannot hide less work. Decode time is a separate,
single first-use observation after reading the file. It excludes file I/O and is
neither a latency distribution nor a measurement of cold CLI startup.

The workloads are:

- `legacy`: the consumer index from commit `96f081bb`, copied into benchmark/test-only
  support with its test module removed.
- `prepared_names`: the shared execution index queried with service, operation, and
  branch names, matching the existing sweep call sites.
- `prepared_ids`: the shared execution index queried with already-resolved stage IDs.

Prepared construction includes roots, bootstrap lookup, a binding dependency graph,
topology, and both consumer adjacency tables. Legacy construction only builds the
consumer index. Compare them as different preparation costs; the fleet design
amortizes preparation once across accounts. These numbers do not measure AWS quotas,
network calls, PostgreSQL throughput, or end-to-end collection time.

All candidate queries return borrowed catalog plans or compact IDs. The benchmark
does not add an allocator, change release settings, or require CPU-specific code.
For a retained measurement, save stdout together with the exact command, commit,
toolchain, CPU, catalog digest, and host workload. Hardware counters and allocation
profiling are separate evidence; elapsed time alone does not establish either.

`tests/catalog_execution_index.rs` compares every compiled producer and branch
against the legacy consumer implementation, including binding-only queries that
must retain skipped children for authority analysis. Unit/property tests compare
the prepared graph against a bounded scan model and exercise capacity, cycles,
duplicate edges, source-depth bounds, and deterministic consumer merging.
