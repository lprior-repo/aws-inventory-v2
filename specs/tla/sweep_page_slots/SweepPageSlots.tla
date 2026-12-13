---- MODULE SweepPageSlots ----
(***************************************************************************
Model of sweep page-slot reservation, successor reserve and claim coalescing.

Source (all paths under crates/sweep/src/execution/):
  shared.rs:290-333    PageSlots: fleet's single semaphore, or standalone's
                       primary pool plus reserved successor pool
  shared.rs:308-309    CLAIM_BATCH = 16, CLAIM_COALESCE = 10ms
  shared.rs:313-369    reserve(): cancel-biased acquire, try_acquire_many,
                       coalesce wait, Reservation{permit, count}
  shared.rs:371-380    Reservation::split(1)
  draining.rs:163-176  may_claim(): cancel gate before a claim starts
  draining.rs:178-224  claim(): reserve -> store claim -> over-claim check
                       -> split one permit per admitted lease
  draining/admission.rs:182-190  advance_page(): non-blocking successor acquire,
                                  idle-primary borrow, sequential fallback
  draining/admission.rs:254,269  transfer_permit(): ownership transfer
  draining/admission.rs:80-131   settle(): lease permit lives until settle ends
  draining/settlement.rs:4-41    settle_batch / drain: cancel drops futures and
                                  releases owned leases
  scheduler.rs:44-93   try_claim(): claim awaited while in-flight pages poll

Permits are indistinguishable, so each worker's holdings are counts. Workers
are the two claim loops of one account (one executor, hence one global cancel
flag); the rest of the fleet is abstracted as the shared capacity `avail`.
***************************************************************************)
EXTENDS Naturals, FiniteSets

CONSTANTS
  C,        \* page-slot capacity (semaphore permits)
  T,        \* total work leases known to the store
  NMax,     \* max leases one store claim may return (store may over-return)
  ReqMax,   \* max requested count of one claim (scheduler limit, <= 256 in code)
  PageMax,  \* page-advance budget per worker (bounds the page chain)
  SuccessorReserve, \* minimum capacity held out of new primary reservations
  Workers,  \* the two claim loops
  NONE      \* model value: no holder of the store lease lock

ASSUME /\ C \in Nat \ {0}
       /\ SuccessorReserve \in 0..(C - 1)
       /\ T \in Nat
       /\ NMax \in Nat
       /\ ReqMax \in Nat \ {0}
       /\ PageMax \in Nat
       /\ NONE \notin Workers

VARIABLES
  avail,      \* free permits in the semaphore
  rsv,        \* [w] permits in w's current reservation, not yet split
  req,        \* [w] requested count of w's current claim
  lp,         \* [w] admitted, unfinished leases of w (one permit each)
  xp,         \* [w] extra permit held while a next page is acquired (0 or 1)
  pb,         \* [w] remaining page-advance budget
  got,        \* [w] leases the store returned for w's pending claim
  pc,         \* [w] claim phase
  lock,       \* holder of the store's global lease lock, or NONE
  work,       \* leases currently unclaimed in the store
  done,       \* leases finished
  cancelled,  \* account executor cancelled (global for the account)
  adm,        \* ghost: leases admitted by w's last admission
  rc          \* ghost: reservation count w held at its last admission

vars == <<avail, rsv, req, lp, xp, pb, got, pc, lock, work, done, cancelled, adm, rc>>

Phases == {"idle", "acq", "coal", "reserved", "locked", "claimed"}

Min(a, b) == IF a < b THEN a ELSE b

\* shared.rs:329  target = min(requested, CLAIM_BATCH).min(capacity).
\* CLAIM_BATCH = 16 >= ReqMax-relevant capacities, so the cap is omitted.
Target(w) == Min(req[w], C - SuccessorReserve)

\* Permits a worker owns right now, in any form.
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

(* ---------------- claim start and reservation ---------------- *)

\* draining.rs:163-176 may_claim (not cancelled) -> draining.rs:178-187 claim()
StartClaim(w) ==
  /\ pc[w] = "idle"
  /\ ~cancelled
  /\ pc' = [pc EXCEPT ![w] = "acq"]
  /\ UNCHANGED <<avail, rsv, req, lp, xp, pb, got, lock, work, done, cancelled, adm, rc>>

\* shared.rs:331-335 biased select: cancel wins, so acquire only when not cancelled.
\* shared.rs:336-345 extra = min(available, requested-1) via try_acquire_many.
\* The try may take fewer than available if permits go elsewhere concurrently,
\* so the extra count is nondeterministic in 0..min.
\* shared.rs:349-362 coalesce only if target not yet reached.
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

\* shared.rs:355-362 biased select: cancel wins over the coalesce wait.
AbortAcq(w) ==   \* shared.rs:333 returns ApiError::Cancelled; nothing held
  /\ pc[w] = "acq"
  /\ cancelled
  /\ pc' = [pc EXCEPT ![w] = "idle"]
  /\ UNCHANGED <<avail, rsv, req, lp, xp, pb, got, lock, work, done, cancelled, adm, rc>>

\* shared.rs:356 acquire_many_owned(missing) completes within the window.
Coalesce(w) ==
  /\ pc[w] = "coal"
  /\ ~cancelled
  /\ avail >= Target(w) - rsv[w] + SuccessorReserve
  /\ avail' = avail - (Target(w) - rsv[w])
  /\ rsv' = [rsv EXCEPT ![w] = Target(w)]
  /\ pc' = [pc EXCEPT ![w] = "reserved"]
  /\ UNCHANGED <<req, lp, xp, pb, got, lock, work, done, cancelled, adm, rc>>

\* shared.rs:356 CLAIM_COALESCE (10ms) elapses; the partial reservation is kept.
\* Modelled as always possible, since the wall clock is abstracted. It fires
\* regardless of cancel because the timeout arm may already have completed.
Timeout(w) ==
  /\ pc[w] = "coal"
  /\ pc' = [pc EXCEPT ![w] = "reserved"]
  /\ UNCHANGED <<avail, rsv, req, lp, xp, pb, got, lock, work, done, cancelled, adm, rc>>

\* shared.rs:355 cancel while coalescing: the reservation permits are dropped.
AbortCoal(w) ==
  /\ pc[w] = "coal"
  /\ cancelled
  /\ avail' = avail + rsv[w]
  /\ rsv' = [rsv EXCEPT ![w] = 0]
  /\ pc' = [pc EXCEPT ![w] = "idle"]
  /\ UNCHANGED <<req, lp, xp, pb, got, lock, work, done, cancelled, adm, rc>>

(* ---------------- store claim (lock ordering) ---------------- *)

\* shared.rs:365-368 Reservation returned; draining.rs:186-187 reserve() succeeded.
\* Lock is taken only after the reservation is complete.
Lock(w) ==
  /\ pc[w] = "reserved"
  /\ lock = NONE
  /\ lock' = w
  /\ pc' = [pc EXCEPT ![w] = "locked"]
  /\ UNCHANGED <<avail, rsv, req, lp, xp, pb, got, work, done, cancelled, adm, rc>>

\* draining.rs:191-198 claim_some(reservation.count) -> store.claim_batch under the
\* store's global lease lock (shared.rs:346-348). The store may return 0..NMax
\* leases even above the requested limit, which exercises the over-claim guard.
StoreClaim(w) ==
  /\ pc[w] = "locked"
  /\ \E k \in 0..Min(work, NMax) :
       /\ got' = [got EXCEPT ![w] = k]
       /\ work' = work - k
  /\ lock' = NONE
  /\ pc' = [pc EXCEPT ![w] = "claimed"]
  /\ UNCHANGED <<avail, rsv, req, lp, xp, pb, done, cancelled, adm, rc>>

(* ---------------- admission after the store returns ---------------- *)

\* draining.rs:210 leases <= reservation.count, then draining.rs:216-222:
\* one split(1) per lease. The unused remainder is dropped with the reservation.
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

\* draining.rs:210-215 over-claim: settle_owned releases every returned lease
\* (settlement.rs:43-63 -> release_lease, back to the store) and the claim errors.
\* No lease is admitted; the reservation is dropped.
OverClaim(w) ==
  /\ pc[w] = "claimed"
  /\ got[w] > rsv[w]
  /\ work' = work + got[w]
  /\ avail' = avail + rsv[w]
  /\ rsv' = [rsv EXCEPT ![w] = 0]
  /\ got' = [got EXCEPT ![w] = 0]
  /\ pc' = [pc EXCEPT ![w] = "idle"]
  /\ UNCHANGED <<req, lp, xp, pb, lock, done, cancelled, adm, rc>>

(* ---------------- page processing of admitted leases ---------------- *)

\* admission.rs:182-190 try_acquire_owned for the next page; non-blocking.
\* On failure the code falls back to the sequential path (no extra permit).
Advance(w) ==
  /\ lp[w] > 0
  /\ xp[w] = 0
  /\ pb[w] > 0
  /\ avail >= 1
  /\ avail' = avail - 1
  /\ xp' = [xp EXCEPT ![w] = 1]
  /\ pb' = [pb EXCEPT ![w] = pb[w] - 1]
  /\ UNCHANGED <<rsv, req, lp, got, pc, lock, work, done, cancelled, adm, rc>>

\* admission.rs:254,269 next_permit.or(state.permit): the superseded permit drops.
Transfer(w) ==
  /\ xp[w] = 1
  /\ avail' = avail + 1
  /\ xp' = [xp EXCEPT ![w] = 0]
  /\ UNCHANGED <<rsv, req, lp, pb, got, pc, lock, work, done, cancelled, adm, rc>>

\* admission.rs:80-131 settle() completes; PageState.permit is dropped.
Finish(w) ==
  /\ lp[w] > 0
  /\ xp[w] = 0
  /\ lp' = [lp EXCEPT ![w] = lp[w] - 1]
  /\ avail' = avail + 1
  /\ done' = done + 1
  /\ UNCHANGED <<rsv, req, xp, pb, got, pc, lock, work, cancelled, adm, rc>>

(* ---------------- cancellation ---------------- *)

\* shared.rs:173 control.cancel / draining.rs:154-156 executor.cancel().
Cancel ==
  /\ ~cancelled
  /\ cancelled' = TRUE
  /\ UNCHANGED <<avail, rsv, req, lp, xp, pb, got, pc, lock, work, done, adm, rc>>

\* settlement.rs:34-40 drain: on grace expiry the pending work future is dropped,
\* which drops the next-page permit (admission.rs:254).
CancelExtra(w) ==
  /\ cancelled
  /\ xp[w] = 1
  /\ xp' = [xp EXCEPT ![w] = 0]
  /\ avail' = avail + 1
  /\ UNCHANGED <<rsv, req, lp, pb, got, pc, lock, work, done, cancelled, adm, rc>>

\* settlement.rs:15-19 settle_owned after drain: unfinished leases go back to the
\* store (release_lease); their permit is dropped with the future.
CancelRelease(w) ==
  /\ cancelled
  /\ xp[w] = 0
  /\ lp[w] > 0
  /\ lp' = [lp EXCEPT ![w] = lp[w] - 1]
  /\ avail' = avail + 1
  /\ work' = work + 1
  /\ UNCHANGED <<rsv, req, xp, pb, got, pc, lock, done, cancelled, adm, rc>>

(* ---------------- stuttering at a quiescent cancelled state ---------------- *)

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

\* Fairness on progress actions: a claim that has begun, and each admitted lease,
\* cannot be stalled forever by the scheduler. Acquire/StartClaim/Advance carry
\* no fairness because they may legitimately block or be preempted.
\*
\* Spec (weak fairness on the store lock): makes no assumption about how the
\* store's global lease lock is granted to waiters. Under this spec a waiter
\* that is blocked by a competing claim while holding a reservation can starve.
\* Spec_SF (strong fairness on the store lock) assumes a fair lock queue.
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

(***************************************************************************
Invariants
***************************************************************************)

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

\* Permit conservation: available + held = capacity.
PermitConservation == avail + SumHeld = C

\* Lease conservation: no lease is created or destroyed; over-claimed leases
\* return to the store.
WorkConservation == work + done + SumLp + SumGot = T

\* Claimed leases never exceed the reservation that paid for them.
AdmitWithinReservation == \A w \in Workers : adm[w] <= rc[w]

\* A primary reservation never holds back the configured successor capacity.
PrimaryReservationBound ==
  /\ \A w \in Workers : rsv[w] <= C - SuccessorReserve
  /\ \A w \in Workers : rc[w] <= C - SuccessorReserve

\* A worker reaches the store lock only with a completed reservation.
ReserveBeforeLock ==
  \A w \in Workers :
    pc[w] \in {"coal", "reserved", "locked", "claimed"} => rsv[w] >= 1

\* The store lock is held exactly by the worker in phase "locked".
LockOwner == \A w \in Workers : (pc[w] = "locked") <=> (lock = w)

\* Once cancelled and all workers are quiescent with no leases, every permit is back.
CancelDoneNoPermits ==
  (cancelled /\ \A w \in Workers : pc[w] = "idle" /\ lp[w] = 0 /\ xp[w] = 0)
    => avail = C

(***************************************************************************
Liveness
***************************************************************************)

\* Any permit a worker holds is eventually returned.
PermitsReturned == \A w \in Workers : (Held(w) > 0) ~> (Held(w) = 0)

\* After cancellation, all permits are eventually returned.
CancelDrains == cancelled ~> (avail = C)

=============================================================================
