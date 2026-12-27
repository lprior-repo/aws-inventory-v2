------------------------- MODULE SweepScheduler -------------------------
EXTENDS Naturals, FiniteSets, TLC

CONSTANTS
  Standalone,
  C,
  Q0,
  RejectAfterError,
  MaxEnq

ASSUME Standalone \in BOOLEAN /\ C \in Nat \ {0} /\ Q0 \in Nat /\ MaxEnq \in Nat /\ RejectAfterError \in BOOLEAN

MaxPages == Q0 + MaxEnq
Pages    == 1..MaxPages
Phases   == {"none", "run", "hold", "fin_ok", "fin_err", "done"}
PCs      == {"top", "claiming", "after_try", "await", "drain", "done"}

VARIABLES
  phase,
  n,
  enq,
  writer,
  pc,
  before,
  want,
  qEmpty,
  errSet,
  budgetOK,
  admitAfterErr

vars == <<phase, n, enq, writer, pc, before, want, qEmpty, errSet, budgetOK, admitAfterErr>>

Min(a, b) == IF a < b THEN a ELSE b

Inflight    == {p \in 1..n : phase[p] # "done"}
InflightCnt == Cardinality(Inflight)
Q           == Q0 + enq - n
Polled      == pc \in {"claiming", "await", "drain"}
Finished(p) == phase[p] \in {"fin_ok", "fin_err"}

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

TryClaim ==
  /\ pc = "top"
  /\ ~errSet
  /\ ~qEmpty
  /\ (Standalone \/ InflightCnt < C)
  /\ budgetOK
  /\ before' = InflightCnt
  /\ want' = IF Standalone THEN 256 ELSE Min(256, C - InflightCnt)
  /\ pc' = "claiming"
  /\ UNCHANGED <<phase, n, enq, writer, qEmpty, errSet, budgetOK, admitAfterErr>>

TopStop ==
  /\ pc = "top"
  /\ ~(~errSet /\ ~qEmpty /\ (Standalone \/ InflightCnt < C) /\ budgetOK)
  /\ pc' = "after_try"
  /\ UNCHANGED <<phase, n, enq, writer, before, want, qEmpty, errSet, budgetOK, admitAfterErr>>

AfterTryDone ==
  /\ pc = "after_try"
  /\ InflightCnt = 0
  /\ pc' = "done"
  /\ UNCHANGED <<phase, n, enq, writer, before, want, qEmpty, errSet, budgetOK, admitAfterErr>>

AfterTryAwait ==
  /\ pc = "after_try"
  /\ InflightCnt > 0
  /\ pc' = "await"
  /\ UNCHANGED <<phase, n, enq, writer, before, want, qEmpty, errSet, budgetOK, admitAfterErr>>

DrainEnd ==
  /\ pc = "drain"
  /\ ~(\E p \in Pages : Finished(p))
  /\ pc' = "top"
  /\ UNCHANGED <<phase, n, enq, writer, before, want, qEmpty, errSet, budgetOK, admitAfterErr>>

ClaimOk ==
  /\ pc = "claiming"
  /\ writer = 0
  /\ ~(RejectAfterError /\ errSet)
  /\ \E grant \in 1..Min(want, Q + 1) :
       LET k == Min(grant, Q)
           newIds == {p \in Pages : p > n /\ p <= n + k}
       IN
       /\ n' = n + k
       /\ phase' = [p \in Pages |-> IF p \in newIds THEN "run" ELSE phase[p]]
       /\ qEmpty' = (k = 0 /\ InflightCnt = before)
       /\ admitAfterErr' = (admitAfterErr \/ (k > 0 /\ errSet))
       /\ pc' = IF before > 0 /\ InflightCnt = before /\ k > 0
                THEN "drain" ELSE "top"
       /\ UNCHANGED <<enq, writer, before, want, errSet, budgetOK>>

ClaimReleased ==
  /\ pc = "claiming"
  /\ writer = 0
  /\ RejectAfterError
  /\ errSet
  /\ pc' = "after_try"
  /\ UNCHANGED <<phase, n, enq, writer, before, want, qEmpty, errSet, budgetOK, admitAfterErr>>

ClaimErr ==
  /\ pc = "claiming"
  /\ writer = 0
  /\ errSet' = TRUE
  /\ pc' = "top"
  /\ UNCHANGED <<phase, n, enq, writer, before, want, qEmpty, budgetOK, admitAfterErr>>

Record(p) ==
  /\ qEmpty' = FALSE
  /\ errSet' = (errSet \/ (phase[p] = "fin_err"))
  /\ phase' = [phase EXCEPT ![p] = "done"]

SelectComplete(p) ==
  /\ pc = "claiming"
  /\ Finished(p)
  /\ Record(p)
  /\ UNCHANGED <<n, enq, writer, pc, before, want, budgetOK, admitAfterErr>>

AwaitComplete(p) ==
  /\ pc = "await"
  /\ Finished(p)
  /\ Record(p)
  /\ pc' = "drain"
  /\ UNCHANGED <<n, enq, writer, before, want, budgetOK, admitAfterErr>>

DrainComplete(p) ==
  /\ pc = "drain"
  /\ Finished(p)
  /\ Record(p)
  /\ UNCHANGED <<n, enq, writer, pc, before, want, budgetOK, admitAfterErr>>

PageFail(p) ==
  /\ Polled
  /\ phase[p] = "run"
  /\ phase' = [phase EXCEPT ![p] = "fin_err"]
  /\ UNCHANGED <<n, enq, writer, pc, before, want, qEmpty, errSet, budgetOK, admitAfterErr>>

PageAcquire(p) ==
  /\ Polled
  /\ phase[p] = "run"
  /\ writer = 0
  /\ phase' = [phase EXCEPT ![p] = "hold"]
  /\ writer' = p
  /\ UNCHANGED <<n, enq, pc, before, want, qEmpty, errSet, budgetOK, admitAfterErr>>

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

PageCommitErr(p) ==
  /\ Polled
  /\ phase[p] = "hold"
  /\ writer = p
  /\ phase' = [phase EXCEPT ![p] = "fin_err"]
  /\ writer' = 0
  /\ UNCHANGED <<n, enq, pc, before, want, qEmpty, errSet, budgetOK, admitAfterErr>>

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

InflightBound == InflightCnt <= (IF Standalone THEN MaxPages ELSE C)
StandaloneBatch == (Standalone /\ pc = "claiming") => want = 256

AllAdmittedDoneAtExit == pc = "done" => \A p \in 1..n : phase[p] = "done"

NoEarlyExit == pc = "done" => (errSet \/ ~budgetOK \/ Q = 0)

NoStaleEmptyFlag == (qEmpty /\ InflightCnt = 0) => Q = 0

ErrorSticky == [][errSet => errSet']_vars

NoIssueAfterError == [][(pc = "top" /\ pc' = "claiming") => ~errSet]_vars

ReadyTurn == [][(pc = "claiming" /\ before > 0 /\ InflightCnt = before /\ n' > n)
                => pc' = "drain"]_vars

NoAdmitAfterError == ~admitAfterErr

Termination == <>(pc = "done")

ClaimNotStuck == [](pc = "claiming" => <>(pc # "claiming"))

=============================================================================
