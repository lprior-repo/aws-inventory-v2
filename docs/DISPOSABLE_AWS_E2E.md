# Controlled live AWS release check

Use a disposable, non-production AWS account and one enabled commercial AWS
Region. Do not use an employer, organization management, or production account.
This is an operator-run check, not permission to provision resources or start a
live scan. The local emulator remains the deterministic regression gate; a
live receipt proves only the approved account, Region, operation, and fixture.

## Authorize and seed

- Have the account owner approve the account, Region, operator, run window, and
  cleanup deadline. Use a dedicated same-account named profile backed by
  [federated temporary role credentials](https://docs.aws.amazon.com/IAM/latest/UserGuide/best-practices.html);
  refresh it before the trial. Use a separate profile for fixture provisioning
  and teardown. The inventory role must not be able to create resources, read
  guest or application data, or assume other roles.
- For this probe review only `ec2:DescribeInstances` and `ec2:DescribeRegions`
  against the [EC2 authorization reference](https://docs.aws.amazon.com/service-authorization/latest/reference/list_ec2.html).
  Use the required resource scope for each action and restrict the request to
  the approved Region. Do not attach broad `ReadOnlyAccess` just to turn a
  failure green. [STS identity](https://docs.aws.amazon.com/cli/latest/reference/sts/get-caller-identity.html)
  proves the credential target, not EC2 authorization.
- Seed one disposable, non-sensitive EC2 instance (or use an existing fixture
  in that account). Use a synthetic name and tags; keep the exact expected
  inventory ID in the private fixture manifest, confirmed independently of
  the collector. Do not leave test resources running between runs. Check for
  attached resources during teardown; stopping an instance is not cleanup.
  [AWS Budgets notifications](https://docs.aws.amazon.com/cost-management/latest/userguide/budgets-managing-costs.html)
  can be delayed and are not a hard cap.

## Preflight and collect

From a clean execution shell, disable command tracing and remove static,
web-identity, container-credential, role and endpoint overrides inherited from
other work. Do not supply `--endpoint` or `--ca-bundle` for this live probe. Use a
reviewed profile and AWS config containing no custom endpoints or credential
processes; do not fall back to a default profile. Use `aws login` or `aws sso
login` as appropriate; see the [existing setup](FLEET_E2E.md#run-against-a-configured-aws-account).
Run the blocks in one Bash shell; substitute the five approved values without
pasting credentials into commands. Use the exact release binary and catalog.

```bash
set -euo pipefail
set +x
umask 077
export AWS_IGNORE_CONFIGURED_ENDPOINT_URLS=true AWS_EC2_METADATA_DISABLED=true
: "${AWS_INVENTORY_PROFILE:?}" "${TARGET_ACCOUNT_ID:?}" \
  "${AWS_INVENTORY_HOME_REGION:?}" "${EXPECTED_STS_ARN_PREFIX:?}" \
  "${EXPECTED_INVENTORY_ID:?}"
[[ "$TARGET_ACCOUNT_ID" =~ ^[0-9]{12}$ ]]
[[ "$EXPECTED_STS_ARN_PREFIX" == "arn:aws:sts::$TARGET_ACCOUNT_ID:assumed-role/"*/ ]]
mkdir -p .local/runs
work="$(mktemp -d "$PWD/.local/runs/release-live.XXXXXXXX")"
aws sts get-caller-identity --profile "$AWS_INVENTORY_PROFILE" \
  --region "$AWS_INVENTORY_HOME_REGION" --no-cli-pager --output json > "$work/identity.json"
jq -e --arg account "$TARGET_ACCOUNT_ID" --arg role "$EXPECTED_STS_ARN_PREFIX" \
  '.Account == $account and (.Arn | startswith($role))' "$work/identity.json" >/dev/null

bin=./target/release/aws-inventory
catalog=catalog/aws-api.catalog
printf '["%s"]\n' "$TARGET_ACCOUNT_ID" > "$work/accounts.json"
printf '%s\n' '{"execution_workers":1,"active_accounts":1,"max_pages":20,"account_timeout_seconds":120,"shutdown_grace_seconds":20,"page_memory_bytes":134217728}' > "$work/budget.json"
"$bin" fleet plan --accounts "$work/accounts.json" \
  --home-region "$AWS_INVENTORY_HOME_REGION" --region "$AWS_INVENTORY_HOME_REGION" \
  --source-profile "$AWS_INVENTORY_PROFILE" --service ec2:DescribeInstances \
  --budget "$work/budget.json" > "$work/plan.json"
"$bin" fleet validate --plan "$work/plan.json" --catalog "$catalog" > "$work/admission.json"
```

Inspect the validated account, operation/dependencies, and machine-derived
page-memory and account-worker budgets. Keep `INVENTORY_DATABASE_URL` private
and point it to a newly created empty DB for **cold**. Use that database for
**warm**, with a second fresh process executing a new sweep. Warm means retained database state, not reused
process connections or a resume. Configure a private `psql` service for the
same database and verified TLS; pass its non-secret name in
`INVENTORY_DB_CHECK_SERVICE`. Do not use this database for concurrent writers.
Use a new output directory per attempt and stop at the first failed check
without expanding scope.

```bash
current_seed_sweep() {
  PGSERVICE="${INVENTORY_DB_CHECK_SERVICE:?}" psql -X -Atq -v ON_ERROR_STOP=1 \
    -v account="$TARGET_ACCOUNT_ID" -v region="$AWS_INVENTORY_HOME_REGION" \
    -v seed="$EXPECTED_INVENTORY_ID" -v prior="$1" <<'SQL'
WITH pair AS (
    SELECT sweep_id, completed FROM inventory.sweeps WHERE account = :'account'
)
SELECT current.sweep_id
FROM pair current
WHERE current.completed = 1 AND current.sweep_id <> :'prior'
  AND (SELECT count(*) FROM pair) = CASE WHEN :'prior' = '' THEN 1 ELSE 2 END
  AND (:'prior' = '' OR EXISTS (
    SELECT 1 FROM pair WHERE sweep_id = :'prior' AND completed = 1
  ))
  AND EXISTS (
    SELECT 1
    FROM inventory.resources r
    JOIN inventory.resource_scopes s USING (account, region, kind, id)
    JOIN inventory.work_queue w
      ON w.sweep_id = current.sweep_id AND w.scope_key = s.scope_key
    JOIN inventory.scope_outcomes o ON o.sweep_id = w.sweep_id AND o.scope_key = w.scope_key
    WHERE r.account = :'account' AND r.region = :'region'
      AND r.kind = 'AWS::EC2::Instance' AND r.id = :'seed'
      AND s.observed_sweep = current.sweep_id AND s.missing_complete = 0
      AND w.state = 2 AND w.authority_generation = w.generation
      AND w.generation > 0 AND w.authority_complete = 1
      AND o.outcome = 'complete'
  );
SQL
}

verify_live() {
  local run="$1" prior="$2" sweep
  "$bin" fleet e2e --plan "$work/plan.json" --catalog "$catalog" --resume fresh \
    --output-dir "$work/$run" --export-projection headers \
    --export-max-rows 200 --export-max-bytes 4194304 \
    > "$work/$run.stdout" 2> "$work/$run.stderr" || return
  (cd "$work/$run" && sha256sum --check checksums.sha256) > "$work/$run.checksums" || return
  jq -e '
    .status == "complete" and .collection_complete and .sql_ready
    and .export_requested and .export_complete and .selected_accounts == 1
    and (.account_checks | length == 1 and .[0].readable and .[0].sample_rows > 0)
    and (.exports | length == 1 and .[0].rows > 0)
    and (.phases.time_until_sql_ready_ms | type == "number")
  ' "$work/$run/e2e.json" >/dev/null || return
  jq -e --arg account "$TARGET_ACCOUNT_ID" '
    .complete and .selected_accounts == 1 and (.accounts | length == 1
      and (.[0] | .account == $account and .outcome == "complete" and .counts_complete
        and .scopes_complete > 0 and .scopes_incomplete == 0
        and .work_remaining == 0 and .pages > 0 and .api_attempts > 0))
  ' "$work/$run/fleet.json" >/dev/null || return
  "$bin" read page --database-env INVENTORY_DATABASE_URL \
    --account "$TARGET_ACCOUNT_ID" --region "$AWS_INVENTORY_HOME_REGION" \
    --kind AWS::EC2::Instance --text "$EXPECTED_INVENTORY_ID" --page-rows 10 \
    > "$work/$run.seed-page.json" || return
  jq -e --arg id "$EXPECTED_INVENTORY_ID" \
    'any(.rows[]; .id == $id)' "$work/$run.seed-page.json" >/dev/null || return
  sweep="$(current_seed_sweep "$prior")" || return
  test -n "$sweep" || return
  printf '%s\n' "$sweep" > "$work/$run.sweep-id"
}
verify_live cold-001 ''
verify_live warm-001 "$(< "$work/cold-001.sweep-id")"
```

An accepted plan, partial run, checksum alone, or successful SQL query with
zero fixture rows is not a pass. Before comparing runs, check matching
`plan_fingerprint` and `catalog_digest` within the pair. A warm inventory
retains existing rows; the seed lookup alone does not prove a new collection.
The separate SQL check requires that the exact instance was observed by a
completed scope in the new sweep and that the two sweeps differ. Each pair
requires its own empty database before the cold run. This additional
verification is outside the reported in-process timing.
Keep raw identity, plans, database, logs, exports and receipts in the private
workspace. Share only an allowlisted summary: commit, catalog digest, fixture
revision or alias, run class, exit status, verified seed match and checksums
as booleans, counts, and phase timings. Do not include account/ARN/instance
IDs, endpoint and profile names, credentials, or raw metadata.

## Friday, December 4 release/performance gate (proposal)

1. Freeze the candidate SHA and compare to a pinned baseline on the same host,
   toolchain, PostgreSQL version, fixture, Region, plan/budget and export mode.
   Require clean offline checks and the existing pinned emulator contract
   tests; these cover cases not exercised by one real EC2 fixture.
2. Require a live cold/warm pair with zero failed, partial, or cancelled runs
   and all receipt assertions above. If authorized and stable, obtain five
   measured runs per class and candidate/baseline; each cold run needs a new
   database. Keep all samples, report median and maximum separately, and report
   retries/throttles. A single pair is a smoke gate, not a benchmark.
3. Use `phases.time_until_sql_ready_ms` for the primary metric (including
   statistics and a read probe), record export and total-body timing separately,
   and measure external wall time if claiming end-user latency. Compare only
   matching coverage and positive work. Proposed threshold: each candidate
   class median no more than the greater of baseline median × 1.10 or baseline
   median + 250 ms. A sub-20-second target is not a claim for full-account inventory:
   only mark it proven for the exact tested workload when evidence supports it.
4. If live access, repeatable performance results, or matching seed/coverage
   cannot be established, mark that gate blocked. Record measured scope and raw
   evidence privately; do not substitute an emulator result for an AWS pass or
   infer fleet-wide speed from this one operation and account. Afterward, the
   owner removes the fixture and dependent resources, ends/revokes access as
   appropriate, stops the private database, and handles artifact retention.
