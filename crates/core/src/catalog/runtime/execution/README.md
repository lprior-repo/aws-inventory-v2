# Prepared execution index

`ExecutionIndex` prepares a validated, selected `RuntimeCatalog` once and borrows
it for the lifetime of a collection session. Accounts share immutable plan,
stage, root, binding graph, bootstrap, and consumer metadata. Account credentials,
rate feedback, pagination, retries, leases, and results remain outside this pure
synchronous module.

## Identity and reuse

`PlanId` and `StageId` are dense ordinals local to one index. They are deliberately
not serializable. Durable work continues to identify a service, operation, and
optional branch by their stable names. Rebuilding or selecting a catalog can
change ordinals. `matches_catalog` verifies that a supplied catalog is the exact
borrowed instance; content equality does not imply interchangeable local IDs.

An operation with branches has one stage per branch. An operation without
branches has one implicit stage. `stages_for_plan`, `stage_id`, and `plan_id`
provide translations; typed-ID lookups and all candidate iterators allocate no
query buffers. The name-based candidate adapters preserve the previous consumer
index's catalog order, branch matching, wildcard parents, same-service skip
filtering, and separate binding-authority view.

## Dependency meaning

`roots` contains independent enumeration stages under their effective branch
bindings. Bootstrap and tag endpoint plans are not independent enumeration
roots. `requires_region_discovery` is true when any such root has regional scope;
account and home-region roots alone do not require an enabled-region fan-out.

`parents`, `dependents`, `topology`, and `depth` describe concrete binding
provenance, including same-operation branch chains. Depth is the longest concrete
binding path and preserves the decoder's facet precedence semantics.

This graph is **not an all-parents-complete readiness gate**. An alternative
producer can independently trigger a child, and existing row-driven scheduling
continues to enforce the child's actual binding requirements. A wildcard parent
identity has no concrete graph edge but remains dependent and remains a consumer
of every producer. Tag endpoint parent declarations belong to consumer metadata;
they do not add binding-precedence edges.

## Resource bounds and failures

Construction checks `ExecutionIndexLimits` before allocating each collection.
Defaults admit 65,536 plans, 262,144 stages, 4,194,304 expanded binding rows, and
4,194,304 consumer links. Edge and link budgets apply **before deduplication**,
so repeated declarations cannot bypass construction limits. Wildcard consumers
consume the link budget. Zero edge/link budgets support independent catalogs;
plan/stage limits must be positive and within the published validation bounds.

Arrays use fallible reservation. Missing producers, duplicate singleton
bootstrap purposes, cycles, excessive binding transformation depth, and a graph
depth beyond `u16` return typed errors. The index never truncates requested
metadata. Retained sizes are available through `stats`; bounds count elements,
not an allocator-independent byte guarantee.

Graph construction sorts and deduplicates bounded adjacency rows, then traverses
the graph without recursion. It does not replace the existing decoder's
validation/topology algorithm. A measured decoder bottleneck and equivalence
evidence are required before changing that separate path.

## Evidence

The focused core tests compare the complete restored catalog's candidate sets,
ordering, roots, and plan depth against the previous implementation. Generated
bounded graph cases compare cycle and depth outcomes against an independent scan
model. Compiler fixtures cover alternate producers, branch chains, skip behavior,
cross-service naming, and exact construction limits.

`examples/execution_index_bench.rs` measures preparation and lookup independently
against a frozen legacy consumer implementation. It reports sample count,
identical query/result work, and p50/p95/p99 durations. The prepared build does
more work than the legacy build; per-account reuse and typed lookups are separate
effects and must be reported separately.

## Runtime metadata version 7

`CallablePlan::quota_group` exposes a reviewed operation's service-local group,
defaulting to the service-wide group used by existing catalogs. Limiter keys must
retain the service namespace: a generic label such as `read` in two different
services does not declare a shared quota. Optional plan field 27 carries
the override in metadata version 7. Readers continue accepting versions 4–6,
reject the new field under those versions, and validate group syntax and the
reviewed-input receipt. The compiler does not infer AWS quota numbers or assert
that all operations have reviewed quota grouping.

`examples/catalog_quota_compare.rs` validates an intentional v6-to-v7 upgrade.
It checks both runtime readers and receipts, compares the complete base catalog,
all non-quota plan fields, schemas, relationships, coverage, decisions, and pinned
source provenance. Only runtime version, quota field 27, embedded-source hash,
and reviewed-input hash may differ. It prints raw catalog hashes and every added
quota override.

The PostgreSQL registry identifies a catalog by its raw digest. A schema-equivalent
v7 catalog still has a different digest. New databases can initialize with v7;
an existing v6 database needs an explicit, separately reviewed catalog migration.
This module does not bypass that guard or migrate existing stored resources.
