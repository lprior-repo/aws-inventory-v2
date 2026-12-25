---- MODULE ChildSupervision ----
(*
Model of cmdb-bench child worker supervision: one worker process per case.

Sources (aws-inventory-v2):
  crates/cmdb-bench/src/suite/process.rs:194-255  execute(): create scratch, spawn, wait, cleanup, child_result,
                                                   validate_worker_result, timing
  process.rs:222-237                              DB cleanup only when outcome is Ok; deferred if outcome is Err
  process.rs:242-248                              cleanup Err turns any result into Failed
  process.rs:249-251                              validate_worker_result mismatch turns result into Failed
  process.rs:201-220                              pre-spawn errors (scratch dir, request write, spawn, PID): execute()
                                                   returns Err and execute_all records Failed (SpawnErr)
  process.rs:257-280                              spawn(): kill_on_drop(true), stdin null, log files
  process.rs:282-286                              enum ChildOutcome {Exited, TimedOut, Cancelled}
  process.rs:288-303                              wait(): select{child exit | deadline | cancel}; then start_kill()?
                                                   and wait with 15s bound (Err => "did not exit after kill")
                                                   child.wait() Err at :294 (ExitErr) and :299-301 (KillTimeout)
  process.rs:305-336                              child_result(): TimedOut / Cancelled ignore response;
                                                   Exited + response: status override Passed->Failed when exit
                                                   not success; Exited without response -> Failed; Err -> Failed
  process.rs:401-436                              worker(): writes response then exits SUCCESS iff Passed

Modelling notes:
  - "child" tracks whether the supervisor has reaped the process. kill_on_drop is not modelled as reaping.
  - "killSent" records that start_kill() returned Ok. A start_kill() error (process.rs:298) is the
    Unconfirmed branch with no kill sent.
  - Worker-internal status (workerPassed) and exit status (exitSuccess) are independent booleans, so the
    override at process.rs:323-326 is checked rather than assumed.
  - Cleanup failure and validation mismatch are nondeterministic.
*)
EXTENDS Naturals

Phases == {"idle", "waiting", "killing", "classify", "cleanup", "validate", "done"}
Results == {"none", "Passed", "Failed", "TimedOut", "Cancelled"}
Outcomes == {"none", "Exited", "TimedOut", "Cancelled", "Unconfirmed"}

VARIABLES
    phase,
    child,          \* "none" | "alive" (not reaped) | "reaped"
    pending,        \* deadline or cancellation trigger awaiting kill
    killSent,       \* start_kill() succeeded
    outcome,        \* ChildOutcome or Unconfirmed (wait() Err)
    exitSuccess,    \* process exit status success
    response,       \* response.json present: "absent" | "ok"
    workerPassed,   \* CaseResult status written by the worker
    result,         \* CaseResult status after child_result and cleanup
    cleanup         \* "notrun" | "ok" | "failed" | "deferred"

vars == <<phase, child, pending, killSent, outcome, exitSuccess, response, workerPassed, result, cleanup>>

Init ==
    /\ phase = "idle"
    /\ child = "none"
    /\ pending = "none"
    /\ killSent = FALSE
    /\ outcome = "none"
    /\ exitSuccess = FALSE
    /\ response = "absent"
    /\ workerPassed = FALSE
    /\ result = "none"
    /\ cleanup = "notrun"

\* Model choice: whether the entry needs the database capability (types gate at process.rs:222).
\* Kept as a state variable so TLC explores both.
VARIABLE dbWorkload
vars2 == <<vars, dbWorkload>>

Spawn ==
    /\ phase = "idle"
    /\ phase' = "waiting"
    /\ child' = "alive"
    /\ UNCHANGED <<pending, killSent, outcome, exitSuccess, response, workerPassed, result, cleanup, dbWorkload>>

\* Pre-spawn error (process.rs:201-220 `?`): no child exists, execute() returns Err, and
\* execute_all records Failed. No database cleanup runs because none was registered by the supervisor.
SpawnErr ==
    /\ phase = "idle"
    /\ phase' = "done"
    /\ result' = "Failed"
    /\ UNCHANGED <<child, pending, killSent, outcome, exitSuccess, response, workerPassed, cleanup, dbWorkload>>

\* wait(): child.wait() arm (process.rs:294). The child exits on its own; wait() reaps it.
ExitOwn ==
    /\ phase = "waiting"
    /\ child = "alive"
    /\ \E s \in BOOLEAN, wp \in BOOLEAN, resp \in {"absent", "ok"} :
        /\ child' = "reaped"
        /\ outcome' = "Exited"
        /\ exitSuccess' = s
        /\ workerPassed' = wp
        /\ response' = resp
        /\ phase' = "classify"
    /\ UNCHANGED <<pending, killSent, result, cleanup, dbWorkload>>

\* process.rs:294: child.wait() returns Err (`status?`). wait() returns Err with no kill sent;
\* the child is not reaped by this path.
ExitErr ==
    /\ phase = "waiting"
    /\ child = "alive"
    /\ outcome' = "Unconfirmed"
    /\ phase' = "classify"
    /\ UNCHANGED <<child, pending, killSent, exitSuccess, response, workerPassed, result, cleanup, dbWorkload>>

\* wait(): deadline arm (process.rs:295) or cancel arm (process.rs:296).
Trigger ==
    /\ phase = "waiting"
    /\ child = "alive"
    /\ \E r \in {"TimedOut", "Cancelled"} :
        /\ pending' = r
        /\ phase' = "killing"
    /\ UNCHANGED <<child, killSent, outcome, exitSuccess, response, workerPassed, result, cleanup, dbWorkload>>

\* process.rs:298: child.start_kill()? fails, returns Err with no kill delivered.
KillSignalErr ==
    /\ phase = "killing"
    /\ ~killSent
    /\ outcome' = "Unconfirmed"
    /\ phase' = "classify"
    /\ UNCHANGED <<child, pending, killSent, exitSuccess, response, workerPassed, result, cleanup, dbWorkload>>

\* process.rs:298: start_kill() returns Ok.
KillSignalled ==
    /\ phase = "killing"
    /\ ~killSent
    /\ killSent' = TRUE
    /\ UNCHANGED <<phase, child, pending, outcome, exitSuccess, response, workerPassed, result, cleanup, dbWorkload>>

\* process.rs:299-301: child.wait() completes within 15s. The outcome is the trigger (TimedOut or Cancelled),
\* even if the child exited on its own during the kill window.
KillReaped ==
    /\ phase = "killing"
    /\ killSent
    /\ child = "alive"
    /\ child' = "reaped"
    /\ outcome' = pending
    /\ phase' = "classify"
    /\ UNCHANGED <<pending, killSent, exitSuccess, response, workerPassed, result, cleanup, dbWorkload>>

\* process.rs:299-301: 15s bound elapses (map_err) or child.wait() itself returns Err (`??`); either way
\* wait() returns Err and the child is not reaped.
KillTimeout ==
    /\ phase = "killing"
    /\ killSent
    /\ child = "alive"
    /\ outcome' = "Unconfirmed"
    /\ phase' = "classify"
    /\ UNCHANGED <<child, pending, killSent, exitSuccess, response, workerPassed, result, cleanup, dbWorkload>>

\* child_result (process.rs:305-336).
ClassifyResult ==
    IF outcome \in {"TimedOut", "Cancelled"} THEN outcome
    ELSE IF outcome = "Exited" /\ response = "ok" /\ exitSuccess /\ workerPassed THEN "Passed"
    ELSE "Failed"

Classify ==
    /\ phase = "classify"
    /\ result' = ClassifyResult
    /\ phase' = "cleanup"
    /\ UNCHANGED <<child, pending, killSent, outcome, exitSuccess, response, workerPassed, cleanup, dbWorkload>>

\* process.rs:222-237: DB cleanup runs only if the outcome is Ok; otherwise it is deferred and the case fails.
\* process.rs:242-248: a cleanup Err makes the result Failed.
Cleanup ==
    /\ phase = "cleanup"
    /\ IF ~dbWorkload
       THEN /\ cleanup' = "ok"
            /\ result' = result
       ELSE IF outcome = "Unconfirmed"
            THEN /\ cleanup' = "deferred"
                 /\ result' = "Failed"
            ELSE \E c \in {"ok", "failed"} :
                  /\ cleanup' = c
                  /\ result' = IF c = "failed" THEN "Failed" ELSE result
    /\ phase' = "validate"
    /\ UNCHANGED <<child, pending, killSent, outcome, exitSuccess, response, workerPassed, dbWorkload>>

\* process.rs:249-251: validate_worker_result may turn a Passed into Failed.
Validate ==
    /\ phase = "validate"
    /\ \E r \in {result, "Failed"} :
        /\ result = "Passed" \/ r = result
        /\ result' = r
    /\ phase' = "done"
    /\ UNCHANGED <<child, pending, killSent, outcome, exitSuccess, response, workerPassed, cleanup, dbWorkload>>

Terminated == phase = "done" /\ UNCHANGED vars2

Next ==
    \/ Spawn \/ SpawnErr \/ ExitOwn \/ ExitErr \/ Trigger
    \/ KillSignalErr \/ KillSignalled \/ KillReaped \/ KillTimeout
    \/ Classify \/ Cleanup \/ Validate
    \/ Terminated

\* dbWorkload is chosen once in Init (both values explored).
Init2 == Init /\ dbWorkload \in BOOLEAN

Spec == Init2 /\ [][Next]_vars2 /\ WF_vars2(Next)

\* ---------------------------------------------------------------- type

TypeOK ==
    /\ phase \in Phases
    /\ child \in {"none", "alive", "reaped"}
    /\ pending \in {"none", "TimedOut", "Cancelled"}
    /\ killSent \in BOOLEAN
    /\ outcome \in Outcomes
    /\ exitSuccess \in BOOLEAN
    /\ response \in {"absent", "ok"}
    /\ workerPassed \in BOOLEAN
    /\ result \in Results
    /\ cleanup \in {"notrun", "ok", "failed", "deferred"}
    /\ dbWorkload \in BOOLEAN

\* ---------------------------------------------------------------- safety

\* A timeout or cancellation result implies the child was killed and reaped
\* (process.rs:288-303: these outcomes are only produced after the bounded wait succeeds).
KilledAndReapedOnTimeout ==
    outcome \in {"TimedOut", "Cancelled"} => (killSent /\ child = "reaped")

\* After a successful kill-and-reap, the outcome is the trigger (process.rs:299-302 returns `outcome`).
KillReapedReportsTrigger ==
    (killSent /\ child = "reaped") => outcome = pending

\* Every outcome other than Unconfirmed means the child was reaped.
ReapedUnlessUnconfirmed ==
    (outcome # "none" /\ outcome # "Unconfirmed") => child = "reaped"

\* DB cleanup only runs after the child was reaped (process.rs:222-237).
CleanupOnlyAfterReap ==
    (dbWorkload /\ cleanup \in {"ok", "failed"}) => child = "reaped"

\* Deferred cleanup only for an unconfirmed exit on a DB workload.
DeferredOnlyWhenUnconfirmed ==
    cleanup = "deferred" => (dbWorkload /\ outcome = "Unconfirmed")

\* Passed requires a successful exit, a worker-written Passed, and a response file (process.rs:321-328).
PassedIsWitnessed ==
    result = "Passed" =>
        (outcome = "Exited" /\ exitSuccess /\ workerPassed /\ response = "ok")

\* A final Passed result has succeeded cleanup for DB workloads (process.rs:242-248).
PassedNeedsCleanup ==
    (phase = "done" /\ result = "Passed" /\ dbWorkload) => cleanup = "ok"

\* A result is recorded only after the outcome is classified, and it exists once done.
ResultAfterClassify == (result # "none") => (phase \in {"cleanup", "validate", "done"})
ResultIffDone == (phase = "done") => (result # "none")

\* ---------------------------------------------------------------- liveness

EventuallyDone == <>(phase = "done")
KillEventuallyResolves == (phase = "killing") ~> (phase = "classify")

=============================================================================
