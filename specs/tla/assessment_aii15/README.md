# AssessmentAii15 — IaC adoption classification

Bounded model of the adoption classifier for bead aws-inventory-v2-aii15.
One scenario per configuration; each run resolves a resource's source coverage
and declaration match through two bounded attempts, classifies the result, and
publishes it.

## States and transitions

| Element | Model | Production source |
|---|---|---|
| `Classify(cov, matchState)` | complete+exact+verified relationship => adopted; complete+none => unmanaged; otherwise unknown | `crates/assessment/src/iac/adoption.rs:86` (`classify_source`) and `adoption.rs:232` (matched-result reduction) |
| `PublishedFor` | only adopted results publish; stale scenario keeps the attempt-1 publication alive after coverage fails | downstream publication boundary (aii16/aii18) |
| coverage scenarios | complete / partial / failed / unobserved | `adoption.rs:125` (`from_cloudformation`), `adoption.rs:134` (`from_terraform`) |
| match scenarios | exact / ambiguous / unverified / none | `adoption.rs:144` (`from_cloudformation_decision`) |
| `Resolve` | attempt-bounded reclassification; coverage and match update together with adoption and publication | `adoption.rs:156` (`classify_resource_from_declarations`) |
| `Stop` | terminal absorption, no further change | `adoption.rs:100` (`classify_resource` aggregation contract) |

## Invariants

- `TypeOK`: all fields within their declared domains.
- `AdoptedImpliesExactComplete`: adopted requires complete coverage and an exact declaration match.
- `UnmanagedImpliesComplete`: unmanaged requires complete coverage; partial, failed and unobserved coverage block it.
- `PublishedReflectsCurrent`: a published result matches the current classification; the stale scenario violates this at the terminal attempt, modelling a stale adopted publication surviving a coverage failure.
- `AdoptedIsPublished`: every adopted result is published.
- `AdoptedImpliesVerifiedRelationship`: adoption requires the relationship evidence to be verified.
- `NotReached*`: per-scenario reachability probes; each expect-violation configuration violates its probe because the scenario outcome is reached at attempt 1 (stale violates `PublishedReflectsCurrent` instead, proving the stale publication is observable). `NotReachedUnverifiedBlocked` proves unverified relationship evidence blocks an otherwise exact match under complete coverage.

## TLC configuration matrix

The eight configurations comprise one positive run and seven expected invariant
violations. The unverified-blocks case uses an exact identity with unverified
relationship evidence and checks both that adoption remains unknown and that
adoption never occurs with an unverified relationship. TLC was not run on this
worktree; `witnesses.tsv` records the expected diagnostics for verification.
