# EC2 pagination experiments

The sweep discovers EC2 root-volume replacement tasks by calling
`DescribeReplaceRootVolumeTasks` once per instance returned by
`DescribeInstances` in the same region. A region with no instances makes no
root-volume replacement task request. Tasks belonging to instances that
`DescribeInstances` no longer returns are not collected.

The sweep follows any continuation token returned by a filtered task request.
It does not walk the operation as an unfiltered, region-wide root.

## Filter experiments

The harness example uses an explicit live profile and regions. It issues
read-only AWS calls and reports operation timings without PostgreSQL. Run
against an authorized account. Replace the shell variables with the profile
and regions under test.

```sh
cargo run --release -p inventory-harness --no-default-features --features ec2-benchmark \
    --example ec2_root_task_shards -- --live "$PROFILE" "$REGION_A" "$REGION_B"
cargo run --release -p inventory-harness --no-default-features --features ec2-benchmark \
    --example ec2_group_shards -- --live "$PROFILE" "$REGION_A" "$REGION_B"
```

- Security group rules can be grouped by exact group ID. Include group discovery
  in the timing. Count the requested fanout only if a region actually runs
  that many nonempty filter sets. Require identical identities and modeled
  payloads and a faster time than both surrounding unfiltered walks.
- A rejected request, duplicate, token cycle, or changed result invalidates a
  comparison. Review each row of the matrix, including inconclusive samples.

## Root-task harness

The root-task harness remains an independent live-call experiment. It can
compare explicit filters and replay paginated responses, but it does not
represent the sweep's per-instance request strategy.
