# Profiling one cold inventory process on Linux

Use a fresh private output directory for each run. Keep the database URL in the
existing inventory configuration. Raw logs and perf recordings can contain
account identifiers or process memory. Keep them local. The two HTML viewers
work offline.

## Measure the right interval

Start a monotonic timer immediately before launching the CLI. Use a fresh
database in a running cluster with synchronous commit, fsync and full page
writes enabled. Sample the WAL flush LSN from a separate connection. Identify
the end LSN of the final inventory transaction, bracket the flush with adjacent
samples and verify the row digests after restart. Report the bracket, process
exit, outstanding work and noncomplete outcomes separately. Pending projection
is additional work. CPU profiles, tracing and instrumentation change this interval.
Run them separately from baseline trials.

For an eight-core experiment, confirm topology, sibling load and clock behavior
first. For example, on this host CPUs 0–7 share one L3 and have distinct physical
cores. Use the same scope for the CLI and a dedicated PostgreSQL instance if
the budget applies to both. Starting a CLI in a scope alone leaves an existing
database server outside it. Record external CPU load before and during each
run. Alternate control and candidate order. Compare the same account, catalog,
region set, success and failure categories, resource keys and payloads. Retain
empty pages with continuation tokens. A fast rejection is a failed experiment.

## CPU samples and hardware counters

Run from the repository root. Build a separate release executable with symbols.
Use the executable path printed by Cargo if the target directory is customized.

```bash
umask 077
out=$(mktemp -d)
CARGO_TARGET_DIR=target/profile cargo rustc --locked --release -p aws-inventory \
  --features sweep --bin aws-inventory -- -C strip=none
bin=target/profile/release/aws-inventory
scripts=bench/fastpath/scripts
readelf -SW "$bin" | grep .symtab
bash "$scripts/profile_sweep.sh" cpu "$out/cpu" -- "$bin" sweep --profile "$AWS_PROFILE"
bash "$scripts/profile_sweep.sh" counters "$out/stat" -- "$bin" sweep --profile "$AWS_PROFILE"
```

Each invocation runs the sweep once and propagates its status after successful
processing. Choose separate databases for cold runs. The CPU viewer uses
99 Hz user-mode cycles and 16 KiB DWARF stack samples. Keep the executable
available to perf. Inspect unresolved leaves in cpu.json and consult perf
warnings about lost samples. The script checks stack headers against the
parsed count. If perf leaves empty stacks it tries an offline Samply import
and addr2line. Preserve the converter diagnostics for omitted frames and
samples. For an existing recording, rerun without calling AWS again.

```bash
samply import --save-only -o "$out/cpu/import.json.gz" "$out/cpu/perf.data"
mkdir -m 700 "$out/cpu-render"
python3 "$scripts/samply_stacks.py" "$out/cpu/import.json.gz" --binary "$bin" |
  cargo run --quiet --offline --locked --manifest-path "$scripts/perf-flamegraph/Cargo.toml" -- "$out/cpu-render" --require-complete
```

Only process trusted local recordings from the same machine and binary.
Use a fresh private output directory on a filesystem that supports hard links.
The Rust renderer refuses to overwrite cpu.json or cpu.html. It limits input
to 64 KiB per line, 16 million lines, and 4,096 frames per sample.
Read cpu.html from the bottom upward and select
a frame to zoom. Width represents sample count. Inlined calls, kernel code,
off-CPU waits and a separate database process are outside this view.
Counter availability and cache event definitions vary by CPU and kernel.
Check event running percentages. User-mode context switches may read zero.
Use scheduler samples below to examine runnable delay.

## AWS attempts and database receipts

```bash
RUST_LOG=inventory_timing=trace NO_COLOR=1 "$bin" sweep --profile "$AWS_PROFILE" \
  >"$out/sweep.log" 2>&1
cargo run --offline --locked --manifest-path bench/fastpath/trace-export/Cargo.toml -- "$out/sweep.log" "$out/events"
```

Open events/timeline.html or analyze events/events.csv. Times use a monotonic
clock starting inside CLI sweep setup. An attempt covers one SDK invocation.
A logical call includes executor wait, attempts, backoff and decoding. An
attempt can return an error that the logical call classifies as absence.
A dropped attempt ended before the SDK replied. The executor can do this
on timeout, cancellation or bucket rejection. The event alone cannot
distinguish those causes.
Call IDs pair attempts to logical calls. Page readiness measures successful
preparation up to dispatch, including endpoint resolution and absence checks.
Attempts and calls carry a class from a fixed list: ok, absent, throttled,
transient, timeout, denied, permanent, endpoint_absent, unsupported,
prerequisite, exhausted, retry_after, retry_after_rejected, cancelled, config,
dropped or other. It never contains error text. A call that ends in a reviewed
absence is ok at the call and absent at its last attempt.

Add `inventory_sched=trace` to RUST_LOG for scheduler probes. The exporter
ignores this target, so read it with grep.

- `workers` is written once per drain with the effective page worker count.
- `claim` names the claiming thread and gives leases wanted and returned, the
  wait for a page reservation and the store round trip.
- `requeued` marks a committed page that has a successor but kept no lease. It
  goes back to the durable queue. `asked_to_keep=false` means the page loop did
  not request retention. `true` means the store did not grant it.
- `lane_commit` gives one writer batch: items, the linger spent gathering and
  the transaction. A page's own commit span also covers its wait in the lane.
- `dial_rate` is written when the uncapped transport changes its pace for new
  connections: the new and previous rate per second, and the connects and slow
  connects in the window that caused the change. No event means the pace stayed
  at its starting value. Set `INVENTORY_DIAL_RATE` to fix the pace at a
  measured rate; it then never changes.
- `dial` is written once per quarter second in which the uncapped transport
  dialed: the pace, the dials that left, finished connects, slow connects and
  dials abandoned while they waited for a departure. `http1` and `http2` are
  running totals of hosts by the protocol their first connection negotiated.
Startup splits transport creation, provider setup, credential resolution,
catalog preparation, the database probe and store opening. Commits record store API duration and
can overlap successor calls. Their keys identify operation and region only.
Avoid pairing overlapping child scopes by time alone. Use WAL evidence for
durability. The exporter checks the final attempt and store commit counts,
rejects unpaired attempts, and excludes unrelated output. It requires a
finished standalone sweep with a metrics line. Use the standalone PostgreSQL
path and disable other logging targets.
The offline exporter rejects logs above 256 MiB or 500,000 timing events.

## TCP and scheduler samples

```bash
systemd-run --user --scope --quiet -p AllowedCPUs=0-7 -p MemoryMax=64G -p MemorySwapMax=0 \
  taskset -c 0-7 python3 "$scripts/cold_trace.py" --output "$out/tcp.json" \
  --interface "$INTERFACE" -- "$bin" sweep --profile "$AWS_PROFILE"
```

Use cgroup v2 and a recent iproute2 with socket cgroup filtering. Pass the
actual executable directly for process CPU and scheduler polling. Socket
samples cover the cgroup and destination port. Interface and kernel counters
cover the host. SYN and established socket polls sample different instants
and can include the same socket. Do not add these totals. The sum of maximum
observed retry counts by socket cookie misses short-lived connections.
Check errors, missing fields, probe time, interval and sampled coverage.
Thread run-queue wait is cumulative across sampled threads, can overlap, and
can miss short-lived tasks. Zero values may indicate disabled scheduler stats.

## Isolated probes

```bash
cargo bench --locked --profile fast -p inventory-sdk-runtime \
  --bench transport --bench critical_path -- --sample-size 20 --warm-up-time 1 --measurement-time 3
cargo test --locked -p inventory-sdk-runtime --lib h2_burst -- --nocapture
python3 -B "$scripts/test_profiling.py"
cargo run --locked -p inventory-harness --no-default-features --features ec2-benchmark \
  --example ec2_root_task_shards -- --live --trace "$AWS_PROFILE" us-east-1 us-west-2
```

The first three commands are offline tests once dependencies and the generated
catalog/aws-api.catalog are present. The catalog benchmark excludes file I/O.
The HTTP/1.1 loopback benchmark compares sequential pooled calls with rebuilding
the client and TLS connection for every request. Its difference includes both
setup costs. The HTTP/2 test compares two concurrent bursts. Neither measures
WAN latency. The final command makes real read-only EC2 requests, one
unfiltered chain per region. An empty reference cannot establish sharding parity.
