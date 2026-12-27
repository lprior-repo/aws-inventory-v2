---- MODULE SweepPageSlots ----
EXTENDS Naturals, FiniteSets

CONSTANTS
  C,
  T,
  NMax,
  ReqMax,
  PageMax,
  SuccessorReserve,
  Workers,
  NONE

ASSUME /\ C \in Nat \ {0}
       /\ SuccessorReserve \in 0..(C - 1)
       /\ T \in Nat
       /\ NMax \in Nat
       /\ ReqMax \in Nat \ {0}
       /\ PageMax \in Nat
       /\ NONE \notin Workers

VARIABLES
  avail,
  rsv,
  req,
  lp,
  xp,
  pb,
  got,
  pc,
  lock,
  work,
  done,
  cancelled,
  adm,
  rc

vars == <<avail, rsv, req, lp, xp, pb, got, pc, lock, work, done, cancelled, adm, rc>>

Phases == {"idle", "acq", "coal", "reserved", "locked", "claimed"}

Min(a, b) == IF a < b THEN a ELSE b

Target(w) == Min(req[w], C - SuccessorReserve)

Held(w) == rsv[w] + lp[w] + xp[w]

RECURSIVE SumOver(_, _)
SumOver(f, S) ==
  IF S = {} THEN 0
  ELSE LET x == CHOOSE y \in S : TRUE
       IN f[x] + SumOver(f, S \ {x})

SumHeld == SumOver([w \in Workers |-> Held(w)], Workers)
SumLp   == SumOver(lp, Workers)
SumGot  == SumOver(got, Workers)

Init ==
  /\ avail = C
  /\ rsv = [w \in Workers |-> 0]
  /\ req = [w \in Workers |-> 1]
  /\ lp = [w \in Workers |-> 0]
  /\ xp = [w \in Workers |-> 0]
  /\ pb = [w \in Workers |-> PageMax]
  /\ got = [w \in Workers |-> 0]
  /\ pc = [w \in Workers |-> "idle"]
  /\ lock = NONE
  /\ work = T
  /\ done = 0
  /\ cancelled = FALSE
  /\ adm = [w \in Workers |-> 0]
  /\ rc = [w \in Workers |-> 0]

StartClaim(w) ==
  /\ pc[w] = "idle"
  /\ ~cancelled
  /\ pc' = [pc EXCEPT ![w] = "acq"]
  /\ UNCHANGED <<avail, rsv, req, lp, xp, pb, got, lock, work, done, cancelled, adm, rc>>

Acquire(w) ==
  /\ pc[w] = "acq"
  /\ ~cancelled
  /\ avail > SuccessorReserve
  /\ \E r \in 1..ReqMax :
       \E e \in 0..Min(avail - 1 - SuccessorReserve, r - 1) :
         LET rr  == 1 + e
             tgt == Min(r, C - SuccessorReserve)
         IN /\ req' = [req EXCEPT ![w] = r]
            /\ avail' = avail - 1 - e
            /\ rsv' = [rsv EXCEPT ![w] = rr]
            /\ pc' = [pc EXCEPT ![w] = IF tgt > rr THEN "coal" ELSE "reserved"]
  /\ UNCHANGED <<lp, xp, pb, got, lock, work, done, cancelled, adm, rc>>

AbortAcq(w) ==
  /\ pc[w] = "acq"
  /\ cancelled
  /\ pc' = [pc EXCEPT ![w] = "idle"]
  /\ UNCHANGED <<avail, rsv, req, lp, xp, pb, got, lock, work, done, cancelled, adm, rc>>

Coalesce(w) ==
  /\ pc[w] = "coal"
  /\ ~cancelled
  /\ avail >= Target(w) - rsv[w] + SuccessorReserve
  /\ avail' = avail - (Target(w) - rsv[w])
  /\ rsv' = [rsv EXCEPT ![w] = Target(w)]
  /\ pc' = [pc EXCEPT ![w] = "reserved"]
  /\ UNCHANGED <<req, lp, xp, pb, got, lock, work, done, cancelled, adm, rc>>

Timeout(w) ==
  /\ pc[w] = "coal"
  /\ pc' = [pc EXCEPT ![w] = "reserved"]
  /\ UNCHANGED <<avail, rsv, req, lp, xp, pb, got, lock, work, done, cancelled, adm, rc>>

AbortCoal(w) ==
  /\ pc[w] = "coal"
  /\ cancelled
  /\ avail' = avail + rsv[w]
  /\ rsv' = [rsv EXCEPT ![w] = 0]
  /\ pc' = [pc EXCEPT ![w] = "idle"]
  /\ UNCHANGED <<req, lp, xp, pb, got, lock, work, done, cancelled, adm, rc>>

Lock(w) ==
  /\ pc[w] = "reserved"
  /\ lock = NONE
  /\ lock' = w
  /\ pc' = [pc EXCEPT ![w] = "locked"]
  /\ UNCHANGED <<avail, rsv, req, lp, xp, pb, got, work, done, cancelled, adm, rc>>

StoreClaim(w) ==
  /\ pc[w] = "locked"
  /\ \E k \in 0..Min(work, NMax) :
       /\ got' = [got EXCEPT ![w] = k]
       /\ work' = work - k
  /\ lock' = NONE
  /\ pc' = [pc EXCEPT ![w] = "claimed"]
  /\ UNCHANGED <<avail, rsv, req, lp, xp, pb, done, cancelled, adm, rc>>

Admit(w) ==
  /\ pc[w] = "claimed"
  /\ got[w] <= rsv[w]
  /\ lp' = [lp EXCEPT ![w] = lp[w] + got[w]]
  /\ avail' = avail + rsv[w] - got[w]
  /\ rsv' = [rsv EXCEPT ![w] = 0]
  /\ adm' = [adm EXCEPT ![w] = got[w]]
  /\ rc' = [rc EXCEPT ![w] = rsv[w]]
  /\ got' = [got EXCEPT ![w] = 0]
  /\ pc' = [pc EXCEPT ![w] = "idle"]
  /\ UNCHANGED <<req, xp, pb, lock, work, done, cancelled>>

OverClaim(w) ==
  /\ pc[w] = "claimed"
  /\ got[w] > rsv[w]
  /\ work' = work + got[w]
  /\ avail' = avail + rsv[w]
  /\ rsv' = [rsv EXCEPT ![w] = 0]
  /\ got' = [got EXCEPT ![w] = 0]
  /\ pc' = [pc EXCEPT ![w] = "idle"]
  /\ UNCHANGED <<req, lp, xp, pb, lock, done, cancelled, adm, rc>>

Advance(w) ==
  /\ lp[w] > 0
  /\ xp[w] = 0
  /\ pb[w] > 0
  /\ avail >= 1
  /\ avail' = avail - 1
  /\ xp' = [xp EXCEPT ![w] = 1]
  /\ pb' = [pb EXCEPT ![w] = pb[w] - 1]
  /\ UNCHANGED <<rsv, req, lp, got, pc, lock, work, done, cancelled, adm, rc>>

Transfer(w) ==
  /\ xp[w] = 1
  /\ avail' = avail + 1
  /\ xp' = [xp EXCEPT ![w] = 0]
  /\ UNCHANGED <<rsv, req, lp, pb, got, pc, lock, work, done, cancelled, adm, rc>>

Finish(w) ==
  /\ lp[w] > 0
  /\ xp[w] = 0
  /\ lp' = [lp EXCEPT ![w] = lp[w] - 1]
  /\ avail' = avail + 1
  /\ done' = done + 1
  /\ UNCHANGED <<rsv, req, xp, pb, got, pc, lock, work, cancelled, adm, rc>>

Cancel ==
  /\ ~cancelled
  /\ cancelled' = TRUE
  /\ UNCHANGED <<avail, rsv, req, lp, xp, pb, got, pc, lock, work, done, adm, rc>>

CancelExtra(w) ==
  /\ cancelled
  /\ xp[w] = 1
  /\ xp' = [xp EXCEPT ![w] = 0]
  /\ avail' = avail + 1
  /\ UNCHANGED <<rsv, req, lp, pb, got, pc, lock, work, done, cancelled, adm, rc>>

CancelRelease(w) ==
  /\ cancelled
  /\ xp[w] = 0
  /\ lp[w] > 0
  /\ lp' = [lp EXCEPT ![w] = lp[w] - 1]
  /\ avail' = avail + 1
  /\ work' = work + 1
  /\ UNCHANGED <<rsv, req, xp, pb, got, pc, lock, done, cancelled, adm, rc>>

Halt ==
  /\ cancelled
  /\ (\A w \in Workers : pc[w] = "idle" /\ lp[w] = 0 /\ xp[w] = 0)
  /\ UNCHANGED vars

Next ==
  \/ Cancel
  \/ Halt
  \/ \E w \in Workers :
       \/ StartClaim(w) \/ AbortAcq(w) \/ Acquire(w) \/ Coalesce(w)
       \/ Timeout(w) \/ AbortCoal(w) \/ Lock(w) \/ StoreClaim(w)
       \/ Admit(w) \/ OverClaim(w) \/ Advance(w) \/ Transfer(w)
       \/ Finish(w) \/ CancelExtra(w) \/ CancelRelease(w)

FairnessCommon(w) ==
    /\ WF_vars(StoreClaim(w))
    /\ WF_vars(Admit(w) \/ OverClaim(w))
    /\ WF_vars(Timeout(w))
    /\ WF_vars(AbortCoal(w))
    /\ WF_vars(AbortAcq(w))
    /\ WF_vars(Transfer(w))
    /\ WF_vars(Finish(w) \/ CancelRelease(w))
    /\ WF_vars(CancelExtra(w))

FairnessWF == \A w \in Workers : WF_vars(Lock(w)) /\ FairnessCommon(w)
FairnessSF == \A w \in Workers : SF_vars(Lock(w)) /\ FairnessCommon(w)

Spec == Init /\ [][Next]_vars /\ FairnessWF
SpecSF == Init /\ [][Next]_vars /\ FairnessSF

TypeOK ==
  /\ avail \in 0..C
  /\ rsv \in [Workers -> 0..(C - SuccessorReserve)]
  /\ req \in [Workers -> 1..ReqMax]
  /\ lp \in [Workers -> 0..T]
  /\ xp \in [Workers -> 0..1]
  /\ pb \in [Workers -> 0..PageMax]
  /\ got \in [Workers -> 0..NMax]
  /\ pc \in [Workers -> Phases]
  /\ lock \in Workers \cup {NONE}
  /\ work \in 0..T
  /\ done \in 0..T
  /\ cancelled \in BOOLEAN
  /\ adm \in [Workers -> 0..NMax]
  /\ rc \in [Workers -> 0..(C - SuccessorReserve)]

PermitConservation == avail + SumHeld = C

WorkConservation == work + done + SumLp + SumGot = T

AdmitWithinReservation == \A w \in Workers : adm[w] <= rc[w]

PrimaryReservationBound ==
  /\ \A w \in Workers : rsv[w] <= C - SuccessorReserve
  /\ \A w \in Workers : rc[w] <= C - SuccessorReserve

ReserveBeforeLock ==
  \A w \in Workers :
    pc[w] \in {"coal", "reserved", "locked", "claimed"} => rsv[w] >= 1

LockOwner == \A w \in Workers : (pc[w] = "locked") <=> (lock = w)

CancelDoneNoPermits ==
  (cancelled /\ \A w \in Workers : pc[w] = "idle" /\ lp[w] = 0 /\ xp[w] = 0)
    => avail = C

PermitsReturned == \A w \in Workers : (Held(w) > 0) ~> (Held(w) = 0)

CancelDrains == cancelled ~> (avail = C)

=============================================================================
