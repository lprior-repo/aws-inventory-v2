# ailib08 load-balancer inventory query pack

## Contract and Rust refinement

`AssessmentAilib08.tla` models the bounded projection-admission-publication boundary for the five offline questions in `crates/assessment/src/query/library/ailib08.rs`. `Project` corresponds to `CapturedProjection::project`: matching repeated identities are canonicalized, while a conflicting payload repeat produces `conflicting_identity` and no projection rows. Only a `ready` projection can reach `Run`, which corresponds to `InventoryPack::run` / `InventoryLibrary::run`: exact registrations plus complete selected coverage admit the query; results are published together only on admission, and a rejected run publishes `EmptyResults`. Captured input mutations invalidate the projection, idle execution, and clear prior results.

The bounded fixture has two accounts, three account/Region scopes, and four load balancers: two in account A/east, one in account B/east, and one in account B/west. It models active and provisioning states and two explicit missing-detail reasons. `RemoveOneScope` marks account A/east incomplete while retaining the other two complete scopes and fixture rows, and clears published results while idle. `ReorderInput` reverses the resource sequence; `RepeatIdentity` adds a duplicate of the same payload. `CanonicalIndices` models deduplication of matching identities. `ConflictRepeatIdentity` changes the duplicate's state payload without changing its account/Region/kind/ARN identity, clears results, and returns projection to `pending`; `Project` then selects exact `conflicting_identity` rejection. TLC checks `ProjectionPrecedesAdmission`, `ConflictingIdentityRejected`, and idle `ConflictingIdentityHasNoPublication`. The result abstraction checks identifiers, per-account and per-Region counts, account/Region/state groups, and missing-detail tuples. This is a finite behavioral abstraction, not a model of the SQL engine or a proof of Rust implementation behavior.

The real SQL and exact rows are exercised by `crates/assessment/tests/ailib08.rs`: it resolves the load-balancer ARN and nested `State.Code` from the AWS API catalog, makes a captured two-account fixture, asserts independently authored exact rows and result schemas for all five questions through both the direct pack and consuming `InventoryLibrary` boundary, checks rejection with missing coverage and successful recovery, checks reordered/repeated input, and directly calls public `CapturedProjection::project` with an externally constructed conflicting payload repeat, requiring exactly `ProjectionError::ConflictingIdentity` and no `Ok` projection rows. Rust test commands were not run for this assignment. The proof harness was normalized with `verusfmt 0.7.0`; the final `verusfmt --check specs/verus/assessment_ailib08.rs` returned 0. The scoped no-cheating Verus result (17 verified, 0 errors) is owner-reported; this added composition was not independently proved here.

The Verus harness `specs/verus/assessment_ailib08.rs` imports the production `decision_core.rs` directly. `production_admission_composes_kind_coverage_and_identity_checks` composes the production kind comparison, coverage fold, identity consistency predicate, and final `projection_is_safe` decision; it asserts acceptance for complete matching evidence and rejection for conflicting identity and incomplete coverage. Other harness functions exercise selected scopes, reorder/repeat, and projection decisions. This is a composition of production decision primitives, not a proof of the Rust `CoverageReport` iteration, capture parsing, projection, SQL outputs, or whole query path; the integration test exists but remains unrun here.

## Bounded TLC evidence

Bounds: accounts `{111111111111, 222222222222}`; Regions `{us-east-1, us-west-2}`; exactly three scopes; four fixture identities, with at most one repeated identity (input length 4–5); five result families. No symmetry reduction, state constraints, action constraints, fairness assumptions, or temporal/liveness claims. TLC deadlock checking is on. The safety configuration selects `Scenario = "adverse"`, includes ordinary filter, recovery, reordering, and repeat transitions, and checks the finite reachable graph exhaustively.

Tool: `/home/lewis/.local/libexec/verification-bin/java` and `/home/lewis/.local/share/mise/installs/github-tlaplus-tlaplus/1.8.0/tla2tools.jar`.

Commands run from this directory during the prior run used raw output and TLC state stores under `/tmp`; they are not preserved in this worktree. The current focused rerun likewise stored logs and states only under `/tmp/ailib08-idle-final/` (witness logs `/tmp/ailib08-idle-final-*.log`):

```sh
J=/home/lewis/.local/libexec/verification-bin/java
T=/home/lewis/.local/share/mise/installs/github-tlaplus-tlaplus/1.8.0/tla2tools.jar
for c in happy adverse boundary; do
  $J -cp "$T" tlc2.TLC -workers 1 -metadir "/tmp/ailib08-idle-final/$c" \
    -config "AssessmentAilib08.$c.expect-violation.cfg" AssessmentAilib08.tla
done
$J -cp "$T" tlc2.TLC -workers 1 -metadir /tmp/ailib08-idle-final/safety \
  -config AssessmentAilib08.safety.cfg AssessmentAilib08.tla
```

| Configuration | Exit | Result |
|---|---:|---|
| `AssessmentAilib08.happy.expect-violation.cfg` | 12 | Expected `NotReachedHappy` invariant violation; 14 generated / 12 distinct states, depth 3. |
| `AssessmentAilib08.adverse.expect-violation.cfg` | 12 | Expected `NotReachedAdverse` invariant violation; 1,681 generated / 276 distinct states, depth 6. |
| `AssessmentAilib08.boundary.expect-violation.cfg` | 12 | Expected `NotReachedBoundary` invariant violation; 2,226 generated / 257 distinct states, depth 7; reaches both stable matching repeats and exact conflict projection rejection. |
| `AssessmentAilib08.safety.cfg` | 0 | Exhaustive pass, no error; 15,302 generated / 1,308 distinct states, depth 14; no deadlock. |

The three exit-12 outcomes are reachability witnesses, not failed safety checks: each config intentionally asserts the corresponding `NotReached*` invariant so TLC emits a trace when its witness is reached. `witnesses.tsv` records each exact expected diagnostic. Every configuration checks `IdleHasNoPublication` (`idle` implies `EmptyResults`). The safety config additionally checks projection-before-admission, exact conflicting-identity projection rejection, and no publication while conflict execution is idle, as well as `TypeOK`, stale-publication safety, exact full-fixture output, filter/account separation, covered-row provenance, deduplication, unknown-versus-zero, removal, order/repeat stability, and recovery. The recorded TLC result is finite-model evidence only; it is not Verus, Kani, Rust-test, or full implementation proof evidence.
