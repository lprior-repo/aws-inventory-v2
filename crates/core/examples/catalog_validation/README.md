# Catalog validation benchmark receipts

The Rust comparator is read-only over its input JSONL:

    cargo run -p inventory-core --example compare_catalog_validation -- baseline.jsonl candidate.jsonl --output comparison.json

On Unix, the Rust runner launches already-built release benchmark binaries:

    cargo run -p inventory-core --example run_catalog_validation -- BASELINE_BINARY CANDIDATE_BINARY CATALOG OUTPUT_DIR --samples 5

Build both child binaries with the same release settings, on the same host.
Keep other workloads off the CPU during the run. The runner alternates AB/BA
and starts a fresh process per sample. Each process has a two-minute timeout
and is run in its own process group; timeout kills that group. The supplied
benchmark executables are trusted programs that must not detach descendants
from the group. The 1 MiB per-stream capture limit is applied on readback,
not as a disk quota. Child CPU is measured with the Unix cumulative child
counter sampled around each serial child and reported in seconds. Only
child-reported phase durations drive threshold comparisons; wall time includes
the runner's bounded wait polling and is recorded separately.

The output directory contains baseline/candidate JSONL, paired-run receipts,
input and binary hashes, and the comparison. A threshold miss writes a
comparison and exits 1; an invalid invocation exits 2. This example is not a
benchmark result itself.

Use a new or empty output directory. A nonempty directory is rejected without
overwriting files, even if it only contains an older comparison. A failed run
may leave partial logs in the new directory, but cannot present a prior run's
reports as current. Each process writes separate capture files. Its output
must contain ordered, typed metadata and exactly one row each for service and
runtime validation. The file digest and byte count must match the pinned file,
and the file is hashed again at the end.

Progress stdout uses Rust formatting with JSON arrays, not Python tuple repr.
Consume the JSON artifact files for machine-readable results. Logical CPU
count uses Rust available parallelism, which can reflect affinity/cgroups and
differ from the previous host-wide count. The readback cap is not a disk cap.
