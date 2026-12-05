#!/usr/bin/env bash
# Fetches the pinned Smithy models that bench/fastpath/fastpath/build.rs reads, as a sparse
# partial clone of aws/api-models-aws. Used by CI; the same list is what build.rs needs.
#
#   bench/fastpath/scripts/fetch-models.sh DEST_DIR
#
# Creates DEST_DIR/api-models-aws. Then FASTPATH_MODELS=DEST_DIR/api-models-aws/models.
set -euo pipefail
dest=${1:?usage: fetch-models.sh DEST_DIR}
pin=a1da0bc9d6861a87acff780146319b8a05e48b59
services=(
  ec2 iam sts s3 route-53 cloudfront lambda dynamodb sqs sns kms ecs
  cloudwatch-logs cloudformation rds elastic-load-balancing-v2 eks secrets-manager ssm
  ecr sfn kinesis elasticache efs api-gateway resource-explorer-2
)
paths=()
for s in "${services[@]}"; do paths+=("models/$s"); done

mkdir -p "$dest"
cd "$dest"
rm -rf api-models-aws
git init -q api-models-aws
cd api-models-aws
git remote add origin https://github.com/aws/api-models-aws
git sparse-checkout set "${paths[@]}"
git fetch -q --depth 1 --filter=blob:none origin "$pin"
git checkout -q FETCH_HEAD
test "$(find models -mindepth 1 -maxdepth 1 -type d | wc -l)" -ge "${#services[@]}"
