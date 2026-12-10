# Fastpath benchmark summaries

Run from the fastpath workspace with existing JSONL results:

```sh
cargo run --locked --offline --manifest-path scripts/summary/Cargo.toml -- ci /path/to/results
```

The optional directory defaults to the current directory. `ci` reads any
available `platform.jsonl`, `cpu.jsonl` and `e2e.jsonl` and writes Markdown.
`bench` is the original detailed report produced by `scripts/bench.sh`, which
passes its results directory automatically. The reporter does not run
benchmarks, launch servers or access the network. Its small standalone
workspace avoids building or resolving the AWS benchmark binaries.

`scripts/sweep_bench.sh` uses the same reporter's `sweep` mode. It renders
the existing sweep JSON/TSV files; the report rechecks complete/partial
status against the recorded exit code and calculates counter deltas from
the before/after mock snapshots.
