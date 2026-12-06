# Disposable benchmark fixture

This Unix-only operator tool is not part of the collector build. Run the examples
from the repository root with Rust and SQLite 3.38 or newer (including its
development files). Obtain the account owner's approval for the account, Region,
resource counts, run window, cost exposure, and cleanup before any live command.

Use a disposable commercial AWS account and an enabled Region with quota
headroom. The Rust fixture binary calls the AWS service APIs directly. Use a
separate temporary `FIXTURE_PROFILE` for provisioning and teardown. Set
`FIXTURE_ROLE_NAME` to the IAM role name that profile assumes (not its path or
ARN), and use the read-only `AWS_INVENTORY_PROFILE` for the benchmark. Set
`TARGET_ACCOUNT_ID` and `AWS_INVENTORY_HOME_REGION` as in the
[fleet runbook](../../docs/FLEET_E2E.md). For Step Functions and Lambda, supply
existing same-account execution role ARNs in `SFN_ROLE_ARN` and
`LAMBDA_ROLE_ARN`. Each role must trust its service (`states.amazonaws.com`
or `lambda.amazonaws.com`); the fixture does not need runtime data permissions.
The fixture operator needs `iam:PassRole` on those exact roles, permission to
list regional resources, and permission to create, tag, read tags, and delete
the selected fixture types. Ownership checks need `states:ListTagsForResource`,
`lambda:GetFunction`, `lambda:ListTags`, `dynamodb:ListTagsOfResource`, and
`events:ListTagsForResource` for the selected services. Lambda also needs
`lambda:PutFunctionConcurrency`. Restrict the operator role to the manifest's
account, Region, and exact run prefix. Require the matching `InventoryBenchmark`
resource tag in IAM on mutations wherever the service supports that condition.
Do not use a shared writable namespace: AWS does not provide an atomic tag
check-and-delete across these services. The tool does not create or remove roles.

| Fixture | Mixed run | Idle configuration |
| --- | ---: | --- |
| [Step Functions](https://aws.amazon.com/step-functions/pricing/) | 4,000 | Standard, one `Succeed` state, no executions or logging |
| [Lambda](https://aws.amazon.com/lambda/pricing/) | 4,500 | Inline ZIP code, invocation blocked by zero reserved concurrency, no triggers or provisioned concurrency |
| [DynamoDB](https://aws.amazon.com/dynamodb/pricing/) | 400 | Empty on-demand tables, no streams, backups or data-plane calls |
| [EventBridge](https://aws.amazon.com/eventbridge/pricing/) | 100 | Disabled default-bus rules, no targets or schedules |

These configurations avoid direct idle charges. **Do not treat that as a
zero-dollar account guarantee.** Check for [AWS Config
recording](https://aws.amazon.com/config/pricing/), [paid CloudTrail
delivery or Lake](https://aws.amazon.com/cloudtrail/pricing/), automatic backup
and organization/account automation before applying. Create/delete and scan
activity can feed those services. The selected inventory calls below
are control-plane listings, not workflow executions, invocations, table scans
or event publishing. An unrestricted inventory plan is not covered by this
cost assumption.

Start with `--sfn 2 --lambda 2 --ddb 2 --rules 2` to prove deployment, collection,
and teardown. Then make a new manifest for the mixed run below, or use a
single-service run such as `--sfn 9000` or `--lambda 9000` with the corresponding
role. Omitted counts are zero. A [Step Functions
quota](https://docs.aws.amazon.com/step-functions/latest/dg/service-quotas.html)
of 100,000 registered workflows does **not** mean fast provisioning: the
default create, delete and ownership-tag read buckets each start with up to
100 tokens and refill at one request per second per account/Region. A 9,000
workflow run takes hours at those defaults. Use `--sfn-write-rps` and
`--sfn-write-burst` only to match the approved create or delete quota for that
command; use `--sfn-tag-rps` and `--sfn-tag-burst` for the separate tag quota.
For more aggregate throughput, use independent manifests in approved Regions.
Lambda create and zero-concurrency setup consume two requests per new function
from the shared [15 requests/second control-plane quota](https://docs.aws.amazon.com/lambda/latest/dg/gettingstarted-limits.html):
9,000 functions take at least about 20 minutes before listings, retries and
propagation. Also check Lambda code storage, [DynamoDB table
quotas](https://docs.aws.amazon.com/amazondynamodb/latest/developerguide/ServiceQuotas.html)
and [EventBridge per-bus rule headroom](https://docs.aws.amazon.com/eventbridge/latest/userguide/eb-quota.html).

```bash
cargo build --locked --release --manifest-path bench/aws-benchmark-fixture/Cargo.toml \
  --target-dir target/fixture
fixture_bin=./target/fixture/release/aws-benchmark-fixture
umask 077
mkdir -p .local/runs
work="$(mktemp -d "$PWD/.local/runs/fixture.XXXXXXXX")"
fixture="$work/fixture.json"
"$fixture_bin" plan "$fixture" \
  --account "$TARGET_ACCOUNT_ID" --region "$AWS_INVENTORY_HOME_REGION" \
  --operator-role "$FIXTURE_ROLE_NAME" \
  --sfn 4000 --sfn-role "$SFN_ROLE_ARN" \
  --lambda 4500 --lambda-role "$LAMBDA_ROLE_ARN" --ddb 400 --rules 100
"$fixture_bin" render "$fixture" > "$work/resources.json"
```

`plan`, `render`, and `status` are offline. `plan` creates a private
`fixture.json.sqlite3` ledger beside the manifest. Use `status` for counts by
service and state, or query the ledger's `resources` table for exact names.
`apply` and `destroy` require this original seeded ledger; they never recreate
it, and check for it before contacting AWS.
Keep both files on a local filesystem. Review the account, Region and exact
resource names before applying. Each service runs independently, with up to 128
concurrent resource workflows per service by default (`--parallelism`).
Apply with the fixture profile and start the timed sweep only after it reports
all fixture resources visible:

```bash
"$fixture_bin" apply "$fixture" --profile "$FIXTURE_PROFILE"
```

For the mixed fixture, use the four list operations explicitly. EventBridge
also lists buses to discover the default bus. Use the current catalog:
its reviewed Lambda listing drops environment and image configuration.
For a single-service comparison, retain only the matching selector. Compare
candidate and baseline against the **same deployed fixture**, separate
database/run outputs, and identical selectors. Do not include provision or
teardown time in scan measurements.

```bash
bin=./target/release/aws-inventory
jq '[.account]' "$fixture" > "$work/accounts.json"
"$bin" fleet plan --accounts "$work/accounts.json" \
  --home-region "$AWS_INVENTORY_HOME_REGION" --region "$AWS_INVENTORY_HOME_REGION" \
  --source-profile "$AWS_INVENTORY_PROFILE" \
  --service sfn:ListStateMachines --service lambda:ListFunctions \
  --service dynamodb:ListTables --service eventbridge:ListRules > "$work/plan.json"
"$bin" fleet validate --plan "$work/plan.json"
# Use the fleet runbook's dedicated PostgreSQL setup, then time only collection.
time "$bin" fleet e2e --plan "$work/plan.json" --resume fresh \
  --skip-export --output-dir "$work/scan-001"
```

Check for complete coverage in `fleet.json` and verify the fixture's
`awsi-bench-…` prefix in PostgreSQL; account-wide counts can include unrelated
records. Keep the manifest unchanged for teardown, even after a failed or
interrupted apply:

```bash
"$fixture_bin" destroy "$fixture" --profile "$FIXTURE_PROFILE"
"$fixture_bin" status "$fixture"
```

Live commands use one STS-verified temporary credential set. If it expires,
renew the profile and resume using the same manifest and ledger; do not switch
identities. Normally STS must return the manifest's account and operator role.
If the account owner specifically authorizes root for a smoke
test, pass `--root-smoke` with the named root profile to both `apply` and
`destroy`. This requires the manifest account's exact root identity and at
most two resources per service. Use the assumed role for larger runs.
Destroy deletes only exact manifest names with a matching
`InventoryBenchmark` tag, then verifies that the service listings contain no
remaining names under the run prefix. It never force-deletes EventBridge
rules or removes targets.

SQLite commits each resource's intent before the SDK can send the request.
Acknowledged requests and verified inventory are recorded separately. Commits
are batched with WAL and full synchronization; network requests do not hold a
database transaction. Keep the manifest and ledger after interruption and rerun
`apply` or `destroy` with the same files. On recovery, the tool probes previously
touched resources by exact name even if they are missing from the initial list.
An unacknowledged create triggers a 60-second recovery pause. If its exact
ownership probe still finds nothing, destroy verifies and records the other
deletions and returns an incomplete result. The unknown create remains in
the ledger for future probes. Investigate the original request before
discarding the manifest and ledger. If deliberately recreating the approved
fixture is acceptable, run apply with the same manifest, then destroy the
verified resources. Finish any pending deletions before applying again.

Do not modify fixture resources, reuse the namespace in another tool, or run
from copies of the manifest. EventBridge `PutRule` is an upsert and AWS does not
offer a conditional create. There is no automatic expiry. Version 1 manifests
from the previous stack-based tool are rejected.
