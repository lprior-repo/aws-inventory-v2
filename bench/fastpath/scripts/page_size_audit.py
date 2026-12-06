#!/usr/bin/env python3
"""List paginated operations whose page-size maximum comes from a shared model shape.

Smithy puts `smithy.api#range` on a shape, and every member that targets the shape inherits
it. When one shape (KMS LimitType, 1-1000) serves several operations whose documented maxima
differ (ListAliases: 1-100), the model is wrong for the narrower ones. This script flags each
such member and marks the ones our build.rs sizes. Each flag needs a check against the
operation's documented range; the script cannot see the docs.

  FASTPATH_MODELS=<api-models-aws>/models python3 -I scripts/page_size_audit.py [SERVICE ...]

With no SERVICE argument every model directory is scanned.
"""

import glob
import json
import os
import sys
from collections import Counter

MODELS = os.environ.get("FASTPATH_MODELS")

# Operations the sweep registry lists (build.rs), as (model dir, operation).
REGISTRY = {
    ("ec2", "DescribeInstances"), ("ec2", "DescribeVpcs"), ("ec2", "DescribeSubnets"),
    ("ec2", "DescribeSecurityGroups"), ("ec2", "DescribeVolumes"),
    ("ec2", "DescribeNetworkInterfaces"), ("ec2", "DescribeRouteTables"),
    ("ec2", "DescribeInternetGateways"), ("ec2", "DescribeNatGateways"),
    ("ec2", "DescribeSnapshots"), ("ec2", "DescribeImages"), ("ec2", "DescribeLaunchTemplates"),
    ("sqs", "ListQueues"), ("kms", "ListKeys"), ("kms", "ListAliases"),
    ("api-gateway", "GetRestApis"), ("ecs", "ListClusters"), ("route-53", "ListHostedZones"),
    ("cloudfront", "ListDistributions"), ("efs", "DescribeFileSystems"),
    ("rds", "DescribeDBInstances"), ("rds", "DescribeDBClusters"),
    ("elasticache", "DescribeCacheClusters"), ("elastic-load-balancing-v2", "DescribeLoadBalancers"),
    ("elastic-load-balancing-v2", "DescribeTargetGroups"), ("ssm", "DescribeParameters"),
    ("secrets-manager", "ListSecrets"), ("kinesis", "ListStreams"),
    ("lambda", "ListFunctions"), ("dynamodb", "ListTables"), ("iam", "ListRoles"),
    ("iam", "ListUsers"), ("iam", "ListPolicies"), ("iam", "ListGroups"),
    ("iam", "ListInstanceProfiles"), ("sns", "ListTopics"), ("sns", "ListSubscriptions"),
    ("ecr", "DescribeRepositories"), ("sfn", "ListStateMachines"), ("eks", "ListClusters"),
    ("cloudformation", "DescribeStacks"), ("cloudwatch-logs", "DescribeLogGroups"),
    ("resource-explorer-2", "ListViews"), ("resource-explorer-2", "ListResources"),
    ("s3", "ListBuckets"), ("sts", "GetCallerIdentity"),
}


def model_file(svc):
    versions = sorted(os.listdir(os.path.join(MODELS, svc, "service")))
    latest = os.path.join(MODELS, svc, "service", versions[-1])
    found = glob.glob(os.path.join(latest, f"{svc}-*.json"))
    if len(found) != 1:
        raise SystemExit(f"{svc}: expected one model file in {latest}, found {len(found)}")
    return found[0]


def audit(svc):
    with open(model_file(svc), encoding="utf-8") as f:
        shapes = json.load(f)["shapes"]
    # How many paginated operations use each shape as their page-size member. More than one
    # means the shape's range is shared by operations that may document different maxima.
    uses = Counter()
    for op in shapes.values():
        paged = op.get("traits", {}).get("smithy.api#paginated") if op.get("type") == "operation" else None
        if paged and "pageSize" in paged:
            member = shapes[op["input"]["target"]].get("members", {}).get(paged["pageSize"])
            if member is not None:
                uses[member["target"]] += 1
    rows = []
    for sid, op in shapes.items():
        if op.get("type") != "operation":
            continue
        paged = op.get("traits", {}).get("smithy.api#paginated")
        if not paged or "pageSize" not in paged:
            continue
        name = sid.rsplit("#", 1)[-1]
        input_shape = shapes[op["input"]["target"]]
        member_name = paged["pageSize"]
        member = input_shape.get("members", {}).get(member_name)
        if member is None:
            rows.append((name, member_name, "?", None, None, "page size member missing"))
            continue
        target = member["target"]
        own = member.get("traits", {}).get("smithy.api#range", {}).get("max")
        shared_max = shapes.get(target, {}).get("traits", {}).get("smithy.api#range", {}).get("max")
        if own is None and shared_max is None:
            source = "none in model"
        elif own is not None:
            source = "member range"
        else:
            source = "shape range"
        flag = ""
        if source == "shape range" and uses[target] > 1:
            flag = f"SHARED shape ({uses[target]} paginated ops)"
        registry = (svc, name) in REGISTRY
        rows.append((name, member_name, source, own if own is not None else shared_max,
                     registry, flag))
    return rows


def main(argv):
    if not MODELS:
        raise SystemExit("set FASTPATH_MODELS to the models directory")
    services = argv or sorted(
        d for d in os.listdir(MODELS) if os.path.isdir(os.path.join(MODELS, d, "service"))
    )
    for svc in services:
        for name, member, source, value, registry, flag in audit(svc):
            # Show shared shapes everywhere, and registry ops whose maximum is not on the member.
            if not flag and not (registry and source != "member range"):
                continue
            print(
                f"{svc:26} {name:28} {member:12} max={value!s:6} via={source:12} "
                f"registry={'yes' if registry else 'no ':3} {flag}"
            )


if __name__ == "__main__":
    main(sys.argv[1:])
