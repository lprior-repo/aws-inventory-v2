------------------------- MODULE SweepScheduler -------------------------
(*
Model of the sweep scheduler refill loop.

Source (line numbers are the code as read):
  crates/sweep/src/execution/scheduler.rs        run, try_claim, drain_ready, record_page
  crates/sweep/src/execution/draining.rs         production caller (claim, page closure)
  crates/sweep/src/execution/scheduler/ready.rs  test-only intent (refill, error drain)
  crates/sweep/src/execution/scheduler/writer_handoff.rs
                                                 test-only intent (page holds writer mutex)

Modelled: one scheduler (one worker). The store queue is abstract: Q leases are
available, Q = Q0 + enq - n. A positive page reservation may be smaller
than want, including while another worker stages a continuation. A successful
claim returns min(grant, Q) leases. Fleet workers use the shared page budget.
Standalone has no semaphore or admission ceiling. It requests a store batch
of up to 256 leases whenever work may remain. MaxPages bounds only the model.
Pages run through run -> (fail | hold -> ok/err). A page holds the writer mutex
from acquire to commit; a claim resolves only while the writer is free.
Pages make progress only while the scheduler is polling them
(pc in {claiming, await, drain}), mirroring FuturesUnordered being polled
inside try_claim's select, run's await and both calls to drain_ready.
A nonempty refill with older pages and no intervening completion gives
the page set a nonblocking poll before the next claim. A drain may end
with every page pending, so this never requires a page to complete.
*)
EXTENDS Naturals, FiniteSets, TLC

CONSTANTS
  Standalone,
  C,      \* concurrency (scheduler.rs:95 `concurrency`); model: 2
  Q0,     \* leases initially available in the store; model: 3
  RejectAfterError, \* reject a returned claim after the first recorded error
  MaxEnq  \* max new work items any page may enqueue in total (bounds the state space); model: 2

ASSUME Standalone \in BOOLEAN /\ C \in Nat \ {0} /\ Q0 \in Nat /\ MaxEnq \in Nat /\ RejectAfterError \in BOOLEAN

MaxPages == Q0 + MaxEnq
Pages    == 1..MaxPages
Phases   == {"none", "run", "hold", "fin_ok", "fin_err", "done"}
PCs      == {"top", "claiming", "after_try", "await", "drain", "done"}

VARIABLES
  phase,          \* [Pages -> Phases]; "none" = not yet admitted, "done" = completion observed
  n,              \* leases admitted so far (ids 1..n)
  enq,            \* new work items enqueued by page commits so far
  writer,         \* writer mutex: 0 = free, else the page id holding it
  pc,             \* scheduler control point (see TryClaim / await / drain below)
  before,         \* in_flight.len() when the claim was issued (scheduler.rs:61)
  want,           \* requested claim size (scheduler.rs:62)
  qEmpty,         \* ScheduleState.queue_empty (scheduler.rs:10)
  errSet,         \* ScheduleState.first_error.is_some() (scheduler.rs:11)
  budgetOK,       \* may_claim() component; monotone (draining.rs:163-176, sticky at :169)
  admitAfterErr   \* GHOST: some lease was admitted (pushed to in_flight) while errSet

vars == <<phase, n, enq, writer, pc, before, want, qEmpty, errSet, budgetOK, admitAfterErr>>

Min(a, b) == IF a < b THEN a ELSE b

Inflight    == {p \in 1..n : phase[p] # "done"}   \* FuturesUnordered contents (scheduler.rs:106)
InflightCnt == Cardinality(Inflight)
Q           == Q0 + enq - n                       \* leases still available in the store
Polled      == pc \in {"claiming", "await", "drain"}
Finished(p) == phase[p] \in {"fin_ok", "fin_err"}

(* ---------------------------------------------------------------- *)
Init ==
  /\ phase = [p \in Pages |-> "none"]
  /\ n = 0
  /\ enq = 0
  /\ writer = 0
  /\ pc = "top"
  /\ before = 0
  /\ want = 0
  /\ qEmpty = FALSE
  /\ errSet = FALSE
  /\ budgetOK = TRUE
  /\ admitAfterErr = FALSE

(* ---------------- scheduler control flow ---------------- *)

\* try_claim loop guard holds: issue a claim (scheduler.rs:56-62, claim future at :67).
TryClaim ==
  /\ pc = "top"
  /\ ~errSet                              \* :56  !state.first_error.is_some()
  /\ ~qEmpty                              \* :57  !state.queue_empty
  /\ (Standalone \/ InflightCnt < C)
  /\ budgetOK                             \* :59  may_claim()
  /\ before' = InflightCnt                \* :61
  /\ want' = IF Standalone THEN 256 ELSE Min(256, C - InflightCnt)
  /\ pc' = "claiming"                     \* :67  claim(want) created and pinned
  /\ UNCHANGED <<phase, n, enq, writer, qEmpty, errSet, budgetOK, admitAfterErr>>

\* try_claim loop guard false: leave try_claim (scheduler.rs:56-60 evaluated false).
TopStop ==
  /\ pc = "top"
  /\ ~(~errSet /\ ~qEmpty /\ (Standalone \/ InflightCnt < C) /\ budgetOK)
  /\ pc' = "after_try"
  /\ UNCHANGED <<phase, n, enq, writer, before, want, qEmpty, errSet, budgetOK, admitAfterErr>>

\* run: in_flight empty -> break (scheduler.rs:121-123).
AfterTryDone ==
  /\ pc = "after_try"
  /\ InflightCnt = 0
  /\ pc' = "done"
  /\ UNCHANGED <<phase, n, enq, writer, before, want, qEmpty, errSet, budgetOK, admitAfterErr>>

\* run: in_flight non-empty -> await one completion (scheduler.rs:125).
AfterTryAwait ==
  /\ pc = "after_try"
  /\ InflightCnt > 0
  /\ pc' = "await"
  /\ UNCHANGED <<phase, n, enq, writer, before, want, qEmpty, errSet, budgetOK, admitAfterErr>>

\* drain_ready finished; loop back to try_claim (scheduler.rs:128 then :109-110).
\* drain_ready probes up to in_flight.len() times (scheduler.rs:35), which covers every
\* ready page, so it can only stop once no finished page is left unobserved.
DrainEnd ==
  /\ pc = "drain"
  /\ ~(\E p \in Pages : Finished(p))
  /\ pc' = "top"
  /\ UNCHANGED <<phase, n, enq, writer, before, want, qEmpty, errSet, budgetOK, admitAfterErr>>

(* ---------------- claim resolution (scheduler.rs:67-90) ---------------- *)

\* shared::reserve can grant any positive prefix before admission::claim_some.
\* The claim resolves only while the writer mutex is free (writer_handoff.rs:26 intent).
ClaimOk ==
  /\ pc = "claiming"
  /\ writer = 0
  /\ ~(RejectAfterError /\ errSet)
  \* A store can return a short batch even for a standalone 256-lease
  \* request. Larger grants than Q produce the same k; retain one for Q=0.
  /\ \E grant \in 1..Min(want, Q + 1) :
       LET k == Min(grant, Q)
           newIds == {p \in Pages : p > n /\ p <= n + k}
       IN
       /\ n' = n + k
       /\ phase' = [p \in Pages |-> IF p \in newIds THEN "run" ELSE phase[p]]
       \* scheduler.rs:86: queue_empty = leases.is_empty() && in_flight.len() == before
       /\ qEmpty' = (k = 0 /\ InflightCnt = before)
       \* scheduler.rs:87-89: push returned leases only in this accepted branch
       /\ admitAfterErr' = (admitAfterErr \/ (k > 0 /\ errSet))
       /\ pc' = IF before > 0 /\ InflightCnt = before /\ k > 0
                THEN "drain" ELSE "top"
       /\ UNCHANGED <<enq, writer, before, want, errSet, budgetOK>>

\* The scheduler drops returned admission permits; production settlement later
\* releases the claimed work from its ownership ledger.
ClaimReleased ==
  /\ pc = "claiming"
  /\ writer = 0
  /\ RejectAfterError
  /\ errSet
  /\ pc' = "after_try"
  /\ UNCHANGED <<phase, n, enq, writer, before, want, qEmpty, errSet, budgetOK, admitAfterErr>>

\* Claim returns Err (scheduler.rs:79-84).
ClaimErr ==
  /\ pc = "claiming"
  /\ writer = 0
  /\ errSet' = TRUE                       \* first_error.get_or_insert (scheduler.rs:81-83)
  /\ pc' = "top"
  /\ UNCHANGED <<phase, n, enq, writer, before, want, qEmpty, budgetOK, admitAfterErr>>

(* ---------------- completion observation (record_page, scheduler.rs:16-23) ---------------- *)

\* record_page: any completion clears queue_empty (:17) and records the first error (:18-22).
Record(p) ==
  /\ qEmpty' = FALSE                                   \* scheduler.rs:17
  /\ errSet' = (errSet \/ (phase[p] = "fin_err"))      \* scheduler.rs:18-22
  /\ phase' = [phase EXCEPT ![p] = "done"]

\* Completion observed inside try_claim's select (scheduler.rs:73-76).
SelectComplete(p) ==
  /\ pc = "claiming"
  /\ Finished(p)
  /\ Record(p)
  /\ UNCHANGED <<n, enq, writer, pc, before, want, budgetOK, admitAfterErr>>

\* Completion observed by run's await (scheduler.rs:125-127).
AwaitComplete(p) ==
  /\ pc = "await"
  /\ Finished(p)
  /\ Record(p)
  /\ pc' = "drain"
  /\ UNCHANGED <<n, enq, writer, before, want, budgetOK, admitAfterErr>>

\* Completion observed by drain_ready's now_or_never probe (scheduler.rs:35-41).
DrainComplete(p) ==
  /\ pc = "drain"
  /\ Finished(p)
  /\ Record(p)
  /\ UNCHANGED <<n, enq, writer, pc, before, want, budgetOK, admitAfterErr>>

(* ---------------- page lifecycle (draining.rs:109-144; commit at :125) ---------------- *)

\* Page fails before taking the writer (stage error).
PageFail(p) ==
  /\ Polled
  /\ phase[p] = "run"
  /\ phase' = [phase EXCEPT ![p] = "fin_err"]
  /\ UNCHANGED <<n, enq, writer, pc, before, want, qEmpty, errSet, budgetOK, admitAfterErr>>

\* Page acquires the writer mutex for its commit (draining.rs:124-125, writer_handoff.rs:36).
PageAcquire(p) ==
  /\ Polled
  /\ phase[p] = "run"
  /\ writer = 0
  /\ phase' = [phase EXCEPT ![p] = "hold"]
  /\ writer' = p
  /\ UNCHANGED <<n, enq, pc, before, want, qEmpty, errSet, budgetOK, admitAfterErr>>

\* Commit succeeds, releases writer, and may enqueue new work (draining.rs:125-133).
PageCommitOk(p) ==
  /\ Polled
  /\ phase[p] = "hold"
  /\ writer = p
  /\ \E add \in {0, 1} :
        /\ enq + add <= MaxEnq
        /\ enq' = enq + add
  /\ phase' = [phase EXCEPT ![p] = "fin_ok"]
  /\ writer' = 0
  /\ UNCHANGED <<n, pc, before, want, qEmpty, errSet, budgetOK, admitAfterErr>>

\* Commit fails, releases writer, enqueues nothing.
PageCommitErr(p) ==
  /\ Polled
  /\ phase[p] = "hold"
  /\ writer = p
  /\ phase' = [phase EXCEPT ![p] = "fin_err"]
  /\ writer' = 0
  /\ UNCHANGED <<n, enq, pc, before, want, qEmpty, errSet, budgetOK, admitAfterErr>>

(* ---------------- budget ---------------- *)

\* may_claim() flips to false when the slice budget is exhausted; never flips back (draining.rs:163-176).
Exhaust ==
  /\ budgetOK
  /\ budgetOK' = FALSE
  /\ UNCHANGED <<phase, n, enq, writer, pc, before, want, qEmpty, errSet, admitAfterErr>>

Stutter ==
  /\ pc = "done"
  /\ UNCHANGED vars

Next ==
  \/ TryClaim
  \/ TopStop
  \/ AfterTryDone
  \/ AfterTryAwait
  \/ DrainEnd
  \/ ClaimOk
  \/ ClaimReleased
  \/ ClaimErr
  \/ \E p \in Pages :
        \/ SelectComplete(p)
        \/ AwaitComplete(p)
        \/ DrainComplete(p)
        \/ PageFail(p)
        \/ PageAcquire(p)
        \/ PageCommitOk(p)
        \/ PageCommitErr(p)
  \/ Exhaust
  \/ Stutter

Spec == Init /\ [][Next]_vars /\ WF_vars(Next)

(* ---------------- invariants ---------------- *)

TypeOK ==
  /\ phase \in [Pages -> Phases]
  /\ n \in 0..MaxPages
  /\ enq \in 0..MaxEnq
  /\ writer \in 0..MaxPages
  /\ pc \in PCs
  /\ before \in 0..(IF Standalone THEN MaxPages ELSE C)
  /\ want \in 0..256
  /\ qEmpty \in BOOLEAN
  /\ errSet \in BOOLEAN
  /\ budgetOK \in BOOLEAN
  /\ admitAfterErr \in BOOLEAN

\* Standalone drains every visible lease without host-based admission.
InflightBound == InflightCnt <= (IF Standalone THEN MaxPages ELSE C)
StandaloneBatch == (Standalone /\ pc = "claiming") => want = 256

\* Every admitted page is observed as complete before the loop returns.
AllAdmittedDoneAtExit == pc = "done" => \A p \in 1..n : phase[p] = "done"

\* The loop returns only on: a recorded error, exhausted budget, or no work left in the store.
NoEarlyExit == pc = "done" => (errSet \/ ~budgetOK \/ Q = 0)

\* If the flag says empty and nothing is in flight, the store really is empty.
\* (A commit enqueues only while its page is in flight; its completion clears the flag.)
NoStaleEmptyFlag == (qEmpty /\ InflightCnt = 0) => Q = 0

\* First error is sticky.
ErrorSticky == [][errSet => errSet']_vars

\* No claim is issued once an error is recorded (scheduler.rs:56).
NoIssueAfterError == [][(pc = "top" /\ pc' = "claiming") => ~errSet]_vars

\* Without a page completion, successive accepted batches must give
\* the poll set a turn. This checks scheduling, not network response time.
ReadyTurn == [][(pc = "claiming" /\ before > 0 /\ InflightCnt = before /\ n' > n)
                => pc' = "drain"]_vars

\* The negative-control config disables rejection of post-error claim results.
NoAdmitAfterError == ~admitAfterErr

(* ---------------- liveness ---------------- *)

\* The loop terminates.
Termination == <>(pc = "done")

\* A pending claim is never stuck waiting on the writer mutex held by a page.
ClaimNotStuck == [](pc = "claiming" => <>(pc # "claiming"))

=============================================================================
