#!/usr/bin/env bash
# Verify the regional isolation required by the full emulator benchmark.
set -euo pipefail
umask 077

: "${INVENTORY_EMULATOR_BINARY:?Set INVENTORY_EMULATOR_BINARY to the local emulator executable}"
aws_cli=$(command -v aws)
command -v jq >/dev/null
work=$(mktemp -d)
pid=
cleanup() {
    if [[ -n "$pid" ]]; then
        kill "$pid" 2>/dev/null || true
        wait "$pid" || true
    fi
    rm -rf -- "$work"
}
trap cleanup EXIT
trap 'exit 130' INT TERM

# The first poll can run before the child opens its redirection.
: >"$work/start.log"
env -i PATH=/usr/bin:/bin HOME="$work" EMULATOR_TELEMETRY=off \
    "$INVENTORY_EMULATOR_BINARY" --port 0 --bind 127.0.0.1 --auth on \
    --telemetry off --idle-timeout 120 </dev/null >"$work/start.log" 2>&1 &
pid=$!
endpoint=
for ((attempt=0; attempt<200; attempt++)); do
    kill -0 "$pid" || { echo "Emulator exited during startup" >&2; exit 2; }
    endpoint=$(jq -Rnr 'first(inputs | fromjson? | .fields.endpoint_url | strings | select(length > 0)) // empty' "$work/start.log")
    [[ -n "$endpoint" ]] && break
    sleep 0.1
done
[[ "$endpoint" =~ ^https://127\.0\.0\.1:([0-9]+)$ ]] || {
    echo "No loopback emulator endpoint" >&2
    exit 2
}
auth="$work/.aws/emulator/${BASH_REMATCH[1]}"
[[ -s "$auth/ca.pem" && -s "$auth/emulator_credentials" ]] || {
    echo "Missing temporary emulator CA or credentials" >&2
    exit 2
}

ecs() {
    local region=$1
    shift
    env -i PATH=/usr/bin:/bin HOME="$work" AWS_EC2_METADATA_DISABLED=true \
        AWS_CONFIG_FILE="$work/.aws/config" AWS_DISABLE_HOST_PREFIX_INJECTION=true \
        AWS_SHARED_CREDENTIALS_FILE="$auth/emulator_credentials" \
        "$aws_cli" --no-cli-pager --output json --endpoint-url "$endpoint" \
        --ca-bundle "$auth/ca.pem" --region "$region" ecs "$@"
}

arn=$(ecs us-east-1 create-cluster --cluster-name inventory-region-check |
    jq -er '.cluster.clusterArn | select(contains(":ecs:us-east-1:"))')
contains_cluster='
    .clusterArns | arrays |
    if all(.[]; type == "string") then index($arn) != null
    else error("invalid cluster ARN list") end'
east=$(ecs us-east-1 list-clusters | jq -r --arg arn "$arn" "$contains_cluster")
west=$(ecs us-west-2 list-clusters | jq -r --arg arn "$arn" "$contains_cluster")
[[ "$east" == true && "$west" =~ ^(true|false)$ ]] || {
    echo "Invalid ECS listing or missing same-region control" >&2
    exit 2
}
if [[ "$west" == true ]]; then
    echo "ECS region isolation failed. A us-east-1 cluster appeared in us-west-2." >&2
    exit 1
fi
echo "ECS region isolation passed for us-east-1 and us-west-2."
