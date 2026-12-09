# Harness inventory seed step publication (backlog #34)

Source pin: `9510bf0874fe4be2d7c1e8935efb0324b6e0b1c1`. This is a
bounded source model, not an invocation of the harness. The sequential and
reporting entry points intentionally handle failure differently.

| TLA+ action | Source and transition boundary |
| --- | --- |
| Preflight; Identify | `crates/harness/src/inventory_seed/runner.rs:45–86,148–171,224–230`; `runner/reporting.rs:15–39`. Preflight, context creation and caller identification precede scenario step dispatch. Context errors are folded into the pre-identification failure. |
| Start; RejectInput | `runner.rs:233–257,287–304`; `runner/materialize.rs:5–33`. Materialization reads previously accepted records and may fail before a call. Model Start means admission of a logical step call after materialization; SDK-owned attempts are outside its count. |
| Skip; Batch | `runner/reporting.rs:77–93,118–137`; `runner/batches.rs:28–68`; `runner/dependencies.rs:3–39`. Same-service/operation ranges admit only dependencies earlier than batch start; an unavailable dependency becomes a skipped outcome, without calling that step. |
| Retry | `runner.rs:265–284`. Retry represents the matching configured rejection only; nonmatching or exhausted rejection goes through FinishCall. Production allows up to 50 logical attempts; this fixture uses 2 and omits elapsed time. |
| FinishCall; Publish | `runner.rs:252–262,307–334`; `runner/reporting.rs:54–74,140–148`. Success or rejection candidates resolve before the buffered batch publishes in order. An otherwise successful response can be rejected during publication because its identity duplicates an accepted identity. No attempt at undoing an external operation is represented by the runner's rejection. |
| Advance; Stop | `runner.rs:165–171`; `runner/reporting.rs:54–74,96–110`. Sequential fold propagates errors and does not dispatch later steps. Report fold continues, including independently runnable steps; `complete` means exhausting the step fold and is not a guarantee of final oracle construction success. |

The fixture has three steps and one dependency (step 3 needs accepted step
2). Reporting mode starts with two independent same-operation steps. The
sequential variant has singleton batches. Each returned output abstracts one
resource identity with possible collision; real records and identity payloads
remain unmodeled. External effect is a conservative observation separate from
local acceptance: the instrumentation/control fixture assumes a successful
mutation call can have applied an effect before duplicate publication rejects
its output. No claim is made about endpoint authorization, exact client retry
or timing, reversibility, particular AWS service behavior, fairness, full
source refinement, or actual AWS/emulator execution.

Official pinned TLC 1.8.0, one worker:

| Config | Intended result | Distinct |
| --- | --- | ---: |
| Report | Positive report path, complete exploration | 2,586 |
| Sequential | Positive fail-fast path, complete exploration | 826 |
| DependencyFault | Missing prerequisite gate caught by AcceptedDependency | 353 |
| DuplicateFault | Missing duplicate guard caught by UniqueAccepted | 293 |
| RetryFault | One extra logical retry caught by Bounds | 25 |
| SequentialFault | Erroneous continuation caught by SequentialStops | 35 |
| EffectReach | Source-aligned duplicate rejection after a modeled applied effect is reachable | 293 |
| PartialReach | A completed report fold can contain accepted, rejected, and dependency-skipped outcomes | 545 |

Diagnostic reach configs intentionally contradict a reachable observation;
they do not represent broken safety checks on the positive source model.
