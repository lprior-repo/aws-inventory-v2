# Operation audit: what limits each listing

This covers the 49 operations in the `fastsweep` registry, including identity and Region
bootstrap and the opt-in Resource Explorer listing. Page settings come from the registry
and its pinned Smithy models (`FASTPATH_MODELS`). Published service limits are linked below.

A listing in one Region is a chain: each response supplies the token for the next request.
Different chains can run concurrently. For a deep chain, use the largest useful page first.
A filter that partitions every result exactly once can allow several chains to run in
parallel. Another possibility is a bulk list followed by batched detail requests, but this
checkout does not use such a path for CloudWatch Logs. Neither form raises the service's
request quota.

Eight EC2 operations can split on resource ID, including `DescribeRouteTables` by
`route-table-id`. The last successful scope's page and row counts inform the next plan so a
large scope does not revert to one chain just because each shard fit in one page.

## Page sizes and rate limits

**Page** is the request target or, for a fixed cap, the most the service returns. A service
can return fewer items and still issue a continuation token. **Limit** is the published rate
where noted; `capacity / refill` denotes a token bucket with a per-second refill rate.

| Service | Operation | Page | Split | Limit |
|---|---|---|---|---|
| EC2 | DescribeRegions | one response | none needed | 100 / 20 |
| EC2 | DescribeInstances | 1000 | `reservation-id` | 100 / 100 with pagination |
| EC2 | DescribeVpcs | 1000 | not implemented | 100 / 20 |
| EC2 | DescribeSubnets | 1000 | `subnet-id` | 100 / 20 |
| EC2 | DescribeSecurityGroups | 1000 | `group-id` | 100 / 20 |
| EC2 | DescribeVolumes | 500 | `volume-id` | 100 / 100 with pagination |
| EC2 | DescribeNetworkInterfaces | 1000 | `network-interface-id` | 100 / 20 |
| EC2 | DescribeRouteTables | 100 | `route-table-id` | 100 / 20 |
| EC2 | DescribeInternetGateways | 1000 | not implemented | 100 / 20 |
| EC2 | DescribeNatGateways | 1000 | not implemented | 100 / 20 |
| EC2 | DescribeSnapshots | 1000 | `snapshot-id` | 100 / 20 |
| EC2 | DescribeImages | 1000 | `image-id` | 100 / 100 with pagination |
| EC2 | DescribeKeyPairs | one response | none needed | 100 / 20 |
| EC2 | DescribeAddresses | one response | none needed | 100 / 20 |
| EC2 | DescribeLaunchTemplates | 200 | not implemented | 100 / 20 |
| IAM | ListRoles, ListUsers, ListPolicies, ListGroups, ListInstanceProfiles | 1000 | none in use | |
| STS | GetCallerIdentity | one response | none needed | |
| DynamoDB | ListTables | 100 | none in use | |
| SQS | ListQueues | 1000 | name prefix available, not used | |
| SNS | ListTopics, ListSubscriptions | fixed 100 | none in use | |
| KMS | ListKeys | 1000 | none in use | |
| KMS | ListAliases | 100 | none in use | |
| ECS | ListClusters | service default | none in use | 50 / 20 for cluster reads |
| CloudWatch Logs | DescribeLogGroups | 50 | name prefix, opt-in | 10/s, adjustable |
| CloudFormation | DescribeStacks | no page-size parameter | none in use | |
| RDS | DescribeDBInstances, DescribeDBClusters | 100 | none in use | 300 / 12 shared by RDS API actions |
| ELBv2 | DescribeLoadBalancers, DescribeTargetGroups | 400 | none in use | 40 / 10 shared by ELB API actions |
| Secrets Manager | ListSecrets | 100 | name prefix available, not used | |
| Systems Manager | DescribeParameters | 50 | name prefix, opt-in | 10/s default, 100/s with higher throughput |
| ECR | DescribeRepositories | 1000 | none in use | |
| Step Functions | ListStateMachines | 1000 | none in use | |
| Kinesis | ListStreams | 10000 | none in use | |
| ElastiCache | DescribeCacheClusters | 100 | none in use | |
| Resource Explorer | ListViews | 50 | none in use | |
| Resource Explorer | ListResources (opt-in) | 1000 | none in use | |
| S3 | ListBuckets | 10000 | none in use | |
| Route 53 | ListHostedZones | service default | none in use | |
| CloudFront | ListDistributions | service default | none in use | |
| Lambda | ListFunctions | service cap of 50, even when `MaxItems` is larger | none in use | 15/s shared by most Lambda control-plane calls |
| EKS | ListClusters | 100 | none in use | |
| EFS | DescribeFileSystems | service default | none in use | |
| API Gateway | GetRestApis | 500 | none in use | |

EC2 limits apply per action, per account and Region, not across all EC2 operations. AWS
uses smaller buckets for certain unfiltered, unpaginated requests and separate buckets
for eligible filtered describes. A wildcard filter alone does not qualify for those
higher-rate ID-filter buckets.

## Why name splits are opt-in

Splitting a Logs listing adds requests to the same quota bucket, including requests for
empty prefixes. AWS also documents that `DescribeParameters` pages over the account's
parameters before applying a filter. Both name scopes run whole by default. Use
`--adaptive-name-shards` to opt in to prefix splitting and periodic whole-scope reconciliation.

For a long listing at the documented default rate, 50 full rows per request would yield
about 500 log groups or SSM parameters per second, or 750 Lambda functions per second.
These are steady-state throughput estimates, not cold-sweep guarantees: responses may be
shorter, other callers can share the quota, and sequential request latency can lower the
real rate. `fastsweep` seeds the SSM lane at 10 TPS; to simulate the higher throughput quota
on the mock side, override the bucket with `--throttle-bucket ssm:DescribeParameters=100/100`.

## Sources

- [EC2 API throttling](https://docs.aws.amazon.com/ec2/latest/devguide/ec2-api-throttling.html)
- [CloudWatch Logs quotas](https://docs.aws.amazon.com/AmazonCloudWatch/latest/logs/cloudwatch_limits_cwl.html)
- [Parameter Store quotas](https://docs.aws.amazon.com/general/latest/gr/ssm.html#parameter-store) and [filtered listing behavior](https://docs.aws.amazon.com/systems-manager/latest/userguide/parameter-store-troubleshooting.html#ps-throttling-1)
- [Lambda ListFunctions](https://docs.aws.amazon.com/lambda/latest/api/API_ListFunctions.html) and [Lambda quotas](https://docs.aws.amazon.com/lambda/latest/dg/gettingstarted-limits.html)
- [RDS API throttling](https://docs.aws.amazon.com/AmazonRDS/latest/UserGuide/rds-api-throttling.html)
- [ELB API throttling](https://docs.aws.amazon.com/elasticloadbalancing/latest/userguide/elb-api-throttling.html)
- [ECS request throttling](https://docs.aws.amazon.com/AmazonECS/latest/developerguide/request-throttling.html)
