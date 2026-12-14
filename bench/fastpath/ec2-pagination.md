# EC2 pagination experiments

The default scraper walks the complete regional inventory. Keep the unfiltered
walk as the reference for every filter experiment. Changing the order of calls
can change which resources are visible during a run.

## Filter experiments

The two harness examples require an explicit live profile and regions. They
issue read-only AWS calls and report operation timings without PostgreSQL.
Run against an authorized account. Replace the shell variables with the
profile and regions under test.

```sh
cargo run --release -p inventory-harness --no-default-features --features ec2-benchmark \
    --example ec2_root_task_shards -- --live "$PROFILE" "$REGION_A" "$REGION_B"
cargo run --release -p inventory-harness --no-default-features --features ec2-benchmark \
    --example ec2_group_shards -- --live "$PROFILE" "$REGION_A" "$REGION_B"
```

- Root volume replacement tasks can outlive their instances. A list of current
  instance IDs cannot establish completeness. The tested wildcard filters
  returned `InvalidParameterValue` in both slow regions. An empty response
  with a continuation token still requires another request.
- Security group rules can be grouped by exact group ID. Include group discovery
  in the timing. Count the requested fanout only if a region actually runs
  that many nonempty filter sets. Require identical identities and modeled
  payloads and a faster time than both surrounding unfiltered walks.
- A rejected request, duplicate, token cycle, or changed result invalidates a
  comparison. Review each row of the matrix, including inconclusive samples.

## Token replay

Two traced sweeps on different days walked the same number of empty pages in
each of 17 regions: six in us-east-1, four in us-west-2, eu-west-2 and
ap-northeast-2, two in us-west-1 and three elsewhere. The page boundaries are
fixed positions. A single page took 0.3 to 11.6 seconds on a quiet network.
In us-east-1 the slow pages were different ones in each sweep, which suggests
the delay belongs to the request and not to the position.

The root-task harness tests whether those positions can be requested at once.
`--replay` walks a region twice and compares the tokens, then requests every
page concurrently with the first walk's tokens, immediately and again after a
60 second hold. It prints page counts and timings only.

```sh
cargo run -p inventory-harness --no-default-features --features ec2-benchmark \
  --example ec2_root_task_shards -- --live --replay "$PROFILE" "$REGION_A" "$REGION_B"
```

The `verdict` row reads `parallel` when both walks returned identical tokens
and every replayed page returned the rows and continuation of the serial walk.

A parallel walk stays exhaustive only under one rule: accept a page when the
page before it returned exactly the token that was used to request it. Any
other answer discards the speculative pages after it and resumes the serial
walk from the fresh token. Do not build on tokens that differ between two
walks or stop working after the hold.

## Empty-page read-ahead

Build the control and candidate separately so both binaries are available.

```sh
cargo build --locked --release --features sweep --bin aws-inventory --target-dir target/control
cargo build --locked --release --features experimental-ec2-read-ahead \
    --bin aws-inventory --target-dir target/read-ahead
```

Both binaries use the same exhaustive EC2 requests. The candidate can stage up
to four successors behind a pending PostgreSQL write for a standalone
`DescribeReplaceRootVolumeTasks` chain with no explicit page slots. It follows
one token at a time and stops looking ahead at a data page. Writes and lease
renewals use the authoritative receipt from the preceding write.

Alternate control, candidate, candidate, control. Give every invocation a
fresh empty database with synchronous commit, fsync and full-page writes on.
Time from process launch through the durable flush of the final inventory
transaction. Verify the database again after restart. Compare all scope
identities and outcomes, resource keys and payloads, and pending work.
Record other CPU usage and separate host-wide SYN retransmissions from
sampled retries on the scraper's sockets. A faster incomplete scan cannot
validate the release target.

The unit-test build exercises read-ahead. With the PostgreSQL test fixture
configured, run the focused tests and bounded model with these commands.

```sh
cargo test -p inventory-sweep --lib execution::draining::admission::sparse -- --include-ignored
bash scripts/verify-tla.sh specs/tla/sparse_pagination
```
