# TailRows — request ordering for a cold sweep

## Verdict

Worth doing: reordering so the 2,733 row-yielding requests (11.2% of 24,354) are sent before the 21,621 empty ones moves the last row landing from 10.96 s to a 6.07 s bound (−4.89 s, −45%), per-row p50 from 4.59 s to 2.84 s, with zero bytes saved and zero change to total sweep time (drain is uplink-bound and order-independent).

## Evidence

### Sources and method
- Read-only evidence: `.local/runs/cold12/gate4-adaptive/` — `kinds.txt` (kind|scopes|rows|last-row-seconds), `cli.err` (trace, `inventory_sched`/`inventory_timing`), `summary.txt`.
- Trace decoded to TSVs with `extract.awk`/`decode.awk` (in `analysis/tailrows/`): `calls.tsv` (24,354 requests: svc, op, region, start_us, elapsed_us, attempts, class), `commits.tsv` (21,292; rows per commit), `scopes_dec.tsv` (26,902 work-queue rows decoded from `wq.hex`: idx, region, svc, op, parent_idx, depth, rows, first/last-send). t0 = 1797372960.2175 epoch; all times relative to sweep start.
- All numbers below were computed from these files with the gawk scripts listed in Prototype; none are estimates unless marked.

### Late-kind table (30 latest last-row landings, kinds.txt col 4)

Cause codes: **L** = root/child sent late (random md5 queue order); **D** = duplicate-context re-run lands late (context nonce re-enqueues the same logical scope; second run spread across the sweep); **S** = slow service latency (sent early, el_max 2.9–4.2 s); **F** = high-volume fan-out chain (many children × per-child latency); **2** = 2-hop chain. Retries/throttles touch none of the top-30 (3 row-calls retried; all 38 throttles are sagemaker ap-northeast-3/eu-west-3). Far region contributes to latency tails, never an independent cause.

| kind | rows | land s | ops (n, send window, el_max) | cause |
|---|---|---|---|---|
| AWS::SNS::Topic | 4 | 10.956 | GetTopicAttributes (4, 10.5, 0.23), GetDataProtectionPolicy (4, 10.5, 0.18); parent ListTopics us-east-2/us-west-2 sent 10.40/10.44 (last 2 of 17) | L |
| AWS::SNS::Subscription | 4 | 9.272 | GetSubscriptionAttributes (4, 9.0); ListSubscriptions (34 = 17 regions × 2 runs, 1.7–9.7) | L+D |
| AWS::CodeDeploy::DeploymentConfig | 289 | 8.553 | GetDeploymentConfig (289, 5.5–7.7, 0.62); parent ListDeploymentConfigs 4.35–5.30 | F+L |
| AWS::IAM::ManagedPolicy | 11 | 8.350 | ListPolicies (1, global, 7.82) → GetPolicy (11, 8.22) | L |
| AWS::ApiOnly::IAMPolicyVersion | 22 | 8.350 | ListPolicyVersions (11, 8.22, 0.06); 9 children of GetPolicy | 2+L |
| AWS::IAM::RolePolicy | 29 | 8.148 | ListRolePolicies (56, 7.4–7.6, 0.45); 40 children of GetRole | F+L |
| AWS::ApiOnly::OrganizationsCreateAccountRequest | 6 | 8.045 | ListCreateAccountStatus (1, 7.93) → DescribeCreateAccountStatus (6, 8.06) | L |
| AWS::IAM::SAMLProvider | 1 | 8.028 | ListSAMLProviders (1, global, 7.87) | L |
| AWS::ApiOnly::AccountAccountInformation | 1 | 8.022 | GetAccountInformation (1, global, 7.87) | L |
| AWS::IAM::Role | 56 | 8.009 | ListRoles (1, 7.21) → GetRole (56, 7.4–7.5, 0.32); 40 children | F+L |
| AWS::Scheduler::ScheduleGroup | 17 | 7.893 | ListScheduleGroups (17, 2.4–4.1, el_max 3.76, 1 retry) | S |
| AWS::ApiOnly::BedrockGetTrustedAccessProgramResponse | 68 | 7.766 | GetTrustedAccessProgram (68 children, 2.8–6.0, 0.93); parent ListTrustedAccessPrograms el_max 3.04 | F+S |
| AWS::DAX::ParameterGroup | 17 | 7.731 | DescribeParameterGroups (17, 2.3–3.9, el_max 3.85, 2 retries) | S |
| AWS::ApiOnly::IdentityStore | 1 | 7.722 | DescribeIdentityStore (1, global, 7.64) | L |
| AWS::Route53Resolver::ResolverRuleAssociation | 17 | 7.563 | ListResolverRuleAssociations (17, 4.3–4.7, 0.76) | L |
| AWS::ApiOnly::TimestreamInfluxDBParameterGroup | 336 | 7.526 | GetDbParameterGroup (336 children, 3.7–6.2, 0.66); parent ListDbParameterGroups 1.8–3.6 | F |
| AWS::ApiOnly::ManagedNotificationChannelAssociation | 38 | 7.305 | ListNotificationConfigurations (1, global, 4.46) → ListManagedNotificationChannelAssociations (17, 6.1–6.2, 0.56) | F+L |
| AWS::ApiOnly::EventBridgeEventBus | 18 | 7.305 | DescribeEventBus (18, 3.9–6.6, el_max 2.97); parent cloudwatch-events ListEventBuses | F+L |
| AWS::CloudTrail::Channel | 17 | 7.154 | DescribeTrails/ListChannels (2.8–5.0) → GetChannel (17, 4.8–6.9, 0.30) | F+L |
| AWS::KMS::Alias | 194 | 7.150 | ListAliases (17, 3.5–3.9, el_max 3.22) | S |
| AWS::Config::ConfigRule | 357 | 7.150 | DescribeConfigRules (31 calls, 2.0–7.1; duplicate re-run at 5.2–7.1) | D |
| AWS::SMSVOICE::OptOutList | 6 | 6.761 | DescribeOptOutLists (6, 4.2–6.0, 0.87) | L+S |
| AWS::ApiOnly::CloudWatchOmniIntelligenceConfiguration | 12 | 6.694 | GetIntelligenceConfiguration (12, 1.6–2.5 — early, el_max 4.19) | S |
| AWS::ApiOnly::CloudWatchOmniView | 420 | 6.664 | ListViews (12, 2.2–5.1, 0.87) | L+S |
| AWS::DynamoDB::Table | 1 | 6.576 | DescribeTable (1, 6.45; child of ListTables) | L |
| AWS::ApiOnly::ConfigRuleEvaluationStatus | 357 | 6.558 | DescribeConfigRuleEvaluationStatus (24 calls, 1.4–6.5; duplicate re-run) | D |
| AWS::MediaLive::CloudWatchAlarmTemplate | 911 | 6.543 | ListCloudWatchAlarmTemplates (16, 2.0–3.6, el_max 2.95) | S |
| AWS::ApiOnly::DynamoDBKinesisStreamingDestination | 1 | 6.543 | DescribeKinesisStreamingDestination (1, 6.45; 2-hop child) | 2+L |
| AWS::StepFunctions::Activity | 3 | 6.498 | ListActivities (17, 1.8–6.2; duplicate re-run) → DescribeActivity (3, 6.28) | D+F |
| AWS::ResourceExplorer2::View | 2 | 6.498 | ListViews (17, 2.2–6.4; duplicate re-run) | D |

Cause tally: L 13, D 5, S 6, F 7, 2-hop 2 (overlapping; a kind can have several). Chain depth is ≤1 everywhere (25,719 roots, 1,183 children, all depth 1) and children are claimed immediately after the parent commits (GetSubscriptionAttributes 9.0 s right after ListSubscriptions ~8.99 s; GetTopicAttributes 10.48–10.55 right after ListTopics 10.40–10.44) — children are never the bottleneck; late root sends are.

### Perfect-ordering bound (bound3.awk, pct.awk, rowpct.awk)

- 2,733 of 24,354 requests yield rows (1,543 roots + 1,190 children) — consistent with the 89% empty-response background.
- Measured release schedule (sorted `calls.tsv` start_us): ord[1]=0.314 s, ord[1543]=2.540 s, ord[2733]=3.258 s, ord[24354]=19.988 s. Under perfect ordering every row-yielding request is in flight by 3.258 s.
- Bound = max over row calls of (release slot + latency), children released at max(next root slot, parent bound completion):
  - root bound **5.282 s** = cloudwatchomni GetIntelligenceConfiguration us-west-2 (slot 1.419 s at rank 3 + 3.863 s latency);
  - child bound **6.069 s** = eventbridge DescribeEventBus ap-northeast-3 (slot 3.103 s + 2.966 s); only 3 children exceed the root bound;
  - **overall bound = 6.069 s** (measured, `gawk -f bound3.awk`).
- Observed last row landing = 10.956 s (kinds.txt AWS::SNS::Topic). **Saving = 10.956 − 6.069 = 4.887 s (44.6%).**
- Latency floor: slowest row call = 4.187 s (cloudwatchomni ap-southeast-1), earliest slot = 0.314 s → floor ≈ 4.50 s; the 6.07 s bound sits 1.57 s above the floor because children can only start after their parent.
- Per-row percentiles (rowpct.awk, rows weighted by commit row count, 11,436 rows matched):

  | | p50 | p90 | p99 | max |
  |---|---|---|---|---|
  | observed | 4.592 s | 6.543 s | 8.147 s | 10.952 s |
  | perfect order | 2.843 s | 3.649 s | 4.372 s | 6.069 s |
  | saving | −1.75 s | −2.89 s | −3.78 s | −4.88 s |

  (Assignment background p50 5.0 / p90 6.2 / p99 7.6 s is the same quantity on DB-row timestamps; my per-call percentiles: observed 5.073/7.716/10.126/13.103, bound 2.879/3.700/4.789/6.069.)
- Total sweep wall time is unchanged (~23.4 s drain; last request released 19.99 s): ordering changes no bytes and no drain rate. The value is entirely in when rows land.

### Per-rule independent bounds (rulebound.awk: that rule's row calls released first, longest-first, same schedule)

| rule | ops moved | today (s) | bound (s) | gain (s) |
|---|---|---|---|---|
| sns ListTopics/ListSubscriptions → Get* | 42 | 10.96 | 1.77 (+~1 s children) | −8.2 (last kind) |
| iam + account + organizations + identitystore | ~190 | 8.35 | 1.96 | −6.4 |
| codedeploy List → GetDeploymentConfig | 289 | 8.55 | 2.63 | −5.9 |
| config DescribeConfigRules + EvaluationStatus | 55 | 7.15 | 1.64 | −5.5 |
| timestream-influxdb List → GetDbParameterGroup | 336 | 7.53 | 3.48 | −4.0 |
| bedrock List → GetTrustedAccessProgram | 85 | 7.77 | 3.78 | −4.0 |
| eventbridge DescribeEventBus chain | 18 | 7.31 | 3.83 | −3.5 |
| medialive ListCloudWatchAlarmTemplates | 16 | 6.54 | 3.37 | −3.2 |
| kms ListAliases | 17 | 7.15 | 4.15 | −3.0 |

Per-rule bounds are independent (only that service moved early); the overall 6.07 s bound requires all 2,733 row calls in the first prefix — a global row-probability seed, which rules R1–R3 approximate from cold knowledge.

## Estimated saving

- **Bytes per sweep: 0** (ordering only; the same 55–68 MB drains at the same 1,200–1,900 req/s).
- **Row-landing time** (measured, bound arithmetic above):
  - last row: 10.956 → 6.069 s = **−4,887 ms (−44.6%)**;
  - p50: 4.592 → 2.843 s = **−1,749 ms**; p90: −2,894 ms; p99: −3,775 ms.
- **Total sweep time: ~0 ms** (order-independent drain).
- Per-rule gains: table above (independent; union approaches the 6.07 s bound).

## Ordering rules (ranked, cold-feasible — no previous-run knowledge)

1. **R1 — Global/default services first.** Single-endpoint services and default resources that exist in every account: iam (ListRoles/ListPolicies/ListSAMLProviders), organizations, account, cloudfront, route53, waf, shield, identitystore. Moves 10 of the top-30 late kinds (8.0–8.35 s → ~2 s). Gain −6.4 s for that family. Cold knowledge: the service catalog (global endpoints), not a prior run.
2. **R2 — Row-heavy fan-out chains early.** Roots whose children always yield a row: sns ListTopics/ListSubscriptions→Get*, codedeploy ListDeploymentConfigs→GetDeploymentConfig (289 rows), timestream-influxdb ListDbParameterGroups→GetDbParameterGroup (336), config DescribeConfigRules→DescribeConfigRuleEvaluationStatus (357+357), medialive ListCloudWatchAlarmTemplates (911 rows), bedrock ListTrustedAccessPrograms→Get*. Gain −3.2 to −8.2 s per service. Cold knowledge: chain shape + default resources.
3. **R3 — High-latency ops first.** el_max 2.9–4.2 s: cloudwatchomni (GetIntelligenceConfiguration/ListViews), dax DescribeParameterGroups, scheduler ListScheduleGroups, kms ListAliases, eventbridge DescribeEventBus. Started at slot 1 they land −3.0 to −4.0 s earlier. Cold knowledge: per-op latency prior.
4. **R4 — Re-run/early-start scopes first.** Already implemented (`ORDER BY last_complete ASC`): the late ConfigRule/ConfigRuleEvaluationStatus/ResourceExplorer2/sfn landings are context-nonce duplicate re-runs and are already prioritized; ordering cannot remove the duplication itself.
5. **R5 — Keep and extend the existing long-chain early-start seed** (`seeding.rs` `is_long_chain`, ec2 DescribeVpcs etc.) to the R2 chains.

## Prototype

- Worktree `~/src/isoloated/TailRows` (base 38937b2ee5), scripts in `analysis/tailrows/` (untracked; no Rust changed — acceptance says no code change required).
- Files: `extract.awk`, `decode.awk` (trace → TSV), `bound3.awk` (root+child bound), `pct.awk` (per-call percentiles), `rowpct.awk` (per-row percentiles), `rulebound.awk` (per-rule bounds), `kind_report.sh` (per-kind table), plus derived tables (`top30_full.txt`, `final_table.tsv`, `kind_table.txt`, `opstats.tsv`, `opdepth.tsv`, `kind_ops.tsv`).
- Commands run (all in `/tmp/tailrows`, gawk):
  - `gawk -f bound3.awk commits.tsv calls.tsv scopes_dec.tsv` → `roots=1543 children=1190 BOUND_ROOT=5.282 BOUND_CHILD=6.069 OVERALL=6.069`.
  - `gawk -f pct.awk commits.tsv calls.tsv scopes_dec.tsv` → `OBSERVED p50=5.073 p90=7.716 p99=10.126 max=13.103 / BOUNDED p50=2.879 p90=3.700 p99=4.789 max=6.069`.
  - `gawk -f rowpct.awk commits.tsv calls.tsv scopes_dec.tsv` → `OBSERVED p50=4.592 p90=6.543 p99=8.147 max=10.952 / BOUNDED p50=2.843 p90=3.649 p99=4.372 max=6.069` (rows=11,436).
  - `gawk -f rulebound.awk` → per-rule bounds in the table above.

## Risks

- The bound reuses the measured release schedule (~1,200–1,900 req/s uplink-bound); a faster uplink or earlier start shifts every number proportionally.
- The child bound is conservative (children released only after all root row calls; parent completion used when resolvable) — the true bound is ≤ 6.07 s, so the −4.89 s saving is a floor.
- Row-probability ordering needs static per-service knowledge (global endpoints, default resources, chain shapes); that is a catalog to maintain, though it is cold-feasible.
- Duplicate-context re-runs (sns ListSubscriptions 2×, config 2×) are a nonce problem, not an ordering problem; ordering does not remove them and R4 only partially mitigates.
- Per-row percentiles use commit start+elapsed, not DB-row timestamps (assignment background differs by ~0.4 s); 11,436 of 13,029 commit rows matched a row call (duplicate triples collapse) — percentile shape is robust to this.
- The 6.07 s bound assumes the first 2,733 release slots go to row calls; in practice the seed list must be built before the sweep starts, which costs a little startup time (not measured).
