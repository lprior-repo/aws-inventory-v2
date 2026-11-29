# AWS Inventory in Rust

Native Rust AWS inventory collector: a model-driven wire engine (SigV4, pooled
HTTP transport, protocol codecs) driven by the pinned official AWS API models,
a bounded group-commit PostgreSQL writer, a fleet runner across many accounts,
and a PostgreSQL keyset reader/exporter.

PostgreSQL 18 or newer is required.

## Build

Rust 1.100 stable (`rustup toolchain install 1.100.0`), a C toolchain, and CMake.
Run commands from the repository root so `.cargo/config.toml` applies.

The pinned AWS API models are the `.local/aws-models` submodule. Generate the
catalog before the first build:

```bash
git lfs install
git submodule update --init --depth 1 .local/aws-models
scripts/bootstrap-catalog.sh
cargo build --locked --release --features fleet
```

`scripts/bootstrap-catalog.sh` writes `catalog/aws-api.catalog` and the other
generated catalog outputs (all Git-ignored) plus an untracked `MANIFEST.sha256`.

## Check

```bash
cargo check --workspace --all-targets --all-features
cargo test --workspace
```

## Run

```bash
export INVENTORY_DATABASE_URL=postgres://...
aws-inventory fleet plan --accounts accounts.json --home-region us-east-1 > plan.json
aws-inventory fleet run --plan plan.json
aws-inventory fleet e2e --plan plan.json --output-dir NEW_DIRECTORY
```

`fleet run` accepts optional `--budget` and `--writer-options` JSON files; omitted
fields use bounded defaults. `fleet e2e` combines collection, writer drain,
statistics refresh, account-scoped SQL probes and checksummed record exports.
Set export budgets directly with flags such as `--export-max-rows`; use
`--skip-export` to verify SQL readiness without writing record exports.

## License

MIT. See [LICENSE](LICENSE).
