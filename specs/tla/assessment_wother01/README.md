# AssessmentWother01 — idle-resource classification and publication model

`AssessmentWother01.tla` is a finite, deterministic model of the assessment idle-resource
pipeline: one evaluation pass walks a fixed `Calls` sequence (`AssessmentWother01.tla:281`),
classifies each resource as `idle`, `no-finding`, `not-assessed`, or `not-eligible`
(`ClassifyCache` / `ClassifyRedshift`), and maintains a `publication` sequence with
per-check/per-subject replacement semantics (`Evaluate`, `AssessmentWother01.tla:332`;
`Published`, `AssessmentWother01.tla:314`). The `Scenario` constant selects one of the
bounded fixtures declared in `Scenarios` (`AssessmentWother01.tla:4-6`); each scenario drives
a single deterministic trajectory from `Init` (`AssessmentWother01.tla:304`) to `phase = "done"`
via `Spec` (`AssessmentWother01.tla:407`).

Two resource checks are modeled: the ElastiCache check (`CacheCheck`, `ProcessedCommands` per
`CacheNode`) and the Redshift check (`RedshiftCheck`, `CPUUtilization` plus `DatabaseConnections`
per cluster). Input validity gates (`AccountIdValid`, `SeriesValid`, `CacheValid`,
`RedshiftValid`) decide `not-assessed`; protection/retention gates decide `not-eligible`;
all-samples-at-threshold decides `idle`; anything else is `no-finding`. The `cache-missing-window`
case exercises the coverage-only publication path (`window_start_ms < 0` ⇒ `not-assessed` but
still published with `state = "coverage-only"`, `unknown_resources = 1`).

## Invariants and witnesses

`TypeOK` (`AssessmentWother01.tla:412`) bounds the state space and is checked in every config.
Each `*Witness` predicate (`AssessmentWother01.tla:361-405`, `:671-803`) describes the exact
terminal state of one scenario; the matching `NotReached*` predicate is its negation
(`AssessmentWother01.tla:763-810`). Because each scenario is deterministic, the witness holds
at the terminal state, so `NotReached*` is violated and TLC exits 12 with
`Error: Invariant <NotReached*> is violated.` — recorded per config in `witnesses.tsv`.

`PartialReplacementInvariant` (`AssessmentWother01.tla:523`) was corrected to match the model's
actual publication behavior: under `partial-first` the idle result is published on the second
call (`publication = <<Published(history[2])>>`, `publication_history = <<<<>>, <<Published(history[2])>>>`),
and under `partial-last` the first-call idle result is superseded by the active result, leaving
`publication = <<>>`. The previous `publication = <<>>` conjunct contradicted the trailing
per-scenario assignment, making `NotReachedPartialReplacement` vacuously true (TLC exit 0) and
unusable as an expect-violation witness.

## Running

```sh
TLA2TOOLS_JAR=/path/to/tla2tools.jar TLC_WORKERS=1 \
  scripts/verify-tla.sh specs/tla/assessment_wother01
```

Every config in this directory has a `witnesses.tsv` row declaring its expected TLC exit code
(12) and exact first diagnostic. The model is a standalone accounting abstraction: it does not
model CloudWatch sampling, pricing, currency conversion, or concurrent evaluators, and cannot
establish Rust implementation correctness.