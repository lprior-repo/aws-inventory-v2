------------------------------ MODULE FleetLease ------------------------------
(*
 * Fleet account-coordinator lease: claim, renewal, loss/drain and fencing
 * across two fleet hosts, with one shared database clock.
 *
 * Source (aws-inventory-v2):
 *   engine  crates/engine/src/inventory/postgres/fleet/coordinate.rs  (claim/renew/release, decide)
 *   engine  crates/engine/src/inventory/postgres/fleet/state.rs       (locked read, live check, write)
 *   engine  crates/engine/src/inventory/postgres/fleet/wrapper.rs     (fenced claim/resume/manifest; commit_page, commit_page_keeping,
 *                                                                    finish_scope, renew_lease are NOT coordinator-fenced)
 *   fleet   crates/fleet/src/runner/lease.rs                         (non-scoped maintain/finish)
 *   fleet   crates/fleet/src/runner/lease/renewal.rs                 (independent heartbeat task)
 *   fleet   crates/fleet/src/runner/lease/independent.rs             (scoped supervise)
 *   fleet   crates/fleet/src/runner.rs                               (claim -> maintain; lease_ms, grace)
 *
 * Time is discrete ticks. All lease decisions use the DB clock (`now`), which
 * is the only clock the model has; host timers are modelled as tick deadlines.
 *)
EXTENDS Integers

CONSTANTS
    L,            \* lease duration in ticks (lease_ms)
    C,            \* renewal cadence in ticks; runner/lease.rs:59-65 cadence() = lease_ms / 3
    G,            \* shutdown grace in ticks (runner.rs:350, budget shutdown_grace_seconds)
    MaxT,         \* clock bound (state-space bound; Terminal stutters here)
    MaxEpoch,     \* epoch bound (state-space bound; ClaimFresh disabled at the bound)
    SameOwnerReclaim, \* TRUE: ClaimExisting enabled (one owner UUID per PgRunner, runner.rs:113,
                      \* so a later job in the same process re-claims a retained live lease)
    DrainFenced   \* FALSE (the Rust code): page commits in ANY host phase (Held or Draining) are
                  \*        fenced only by work-item leases (wrapper.rs:85 commit_page ->
                  \*        commit/validation.rs:7), which this model abstracts. Commits take no FleetLease.
                  \* TRUE (hypothetical fix): page commits also require the live coordinator fence.

ASSUME /\ L = 3 * C
       /\ C >= 1
       /\ G >= 1
       /\ MaxEpoch >= 1
       /\ DrainFenced \in BOOLEAN
       /\ SameOwnerReclaim \in BOOLEAN

Hosts  == {1, 2}
NoHost == 0

Max(a, b) == IF a >= b THEN a ELSE b

VARIABLES
    now,       \* DB clock (state.rs:11-15 clock CTE, clock_timestamp)
    dbOwner,   \* inventory.fleet_accounts.owner   (NoHost when never claimed)
    dbEpoch,   \* inventory.fleet_accounts.epoch   (fence token)
    dbUntil,   \* inventory.fleet_accounts.lease_until (0 after release)
    hState,    \* per host: "Idle" | "Held" (lease handle, work running) | "Draining" (renewal lost, grace running)
    he,        \* per host: epoch of the lease handle the host holds (FleetLease.epoch)
    pend,      \* per host: a renewal request is in flight
    pDL,       \* per host: tick at which the in-flight renewal times out (cadence)
    hDue,      \* per host: tick at which the next renewal must start (interval tick)
    dDL,       \* per host: tick at which the shutdown grace expires
    retEp      \* ghost: per host, epoch of a live lease left unreleased by a host that stopped
               \*        (grace expiry DrainTimeout, or an incomplete-cleanup return) (-1 = none)

vars == <<now, dbOwner, dbEpoch, dbUntil, hState, he, pend, pDL, hDue, dDL, retEp>>

\* DB-side predicates (state.rs:89-98 live(): owner+epoch match AND lease_until > now)
Live         == dbUntil > now
Match(h)     == dbOwner = h /\ he[h] = dbEpoch
FencedWriter(h) == hState[h] = "Held" /\ Match(h) /\ Live

\* A host whose page commits are accepted right now. Page commits are not
\* coordinator-fenced in the Rust code, so a Held host and a Draining host (inside
\* grace) both qualify. With DrainFenced = FALSE the live-fence test is skipped.
\* With DrainFenced = TRUE, CanWrite(h) = FencedWriter(h) for Held hosts.
CanWrite(h) ==
    /\ \/ hState[h] = "Held"
       \/ /\ hState[h] = "Draining"
          /\ now < dDL[h]
    /\ (~DrainFenced \/ (Match(h) /\ Live))

TypeOK ==
    /\ now \in 0..MaxT
    /\ dbOwner \in {NoHost} \cup Hosts
    /\ dbEpoch \in 0..MaxEpoch
    /\ dbUntil \in 0..(MaxT + L)
    /\ hState \in [Hosts -> {"Idle", "Held", "Draining"}]
    /\ he \in [Hosts -> 0..MaxEpoch]
    /\ pend \in [Hosts -> BOOLEAN]
    /\ pDL \in [Hosts -> 0..(MaxT + L + G)]
    /\ hDue \in [Hosts -> 0..(MaxT + L + G)]
    /\ dDL \in [Hosts -> 0..(MaxT + L + G)]
    /\ retEp \in [Hosts -> -1..MaxEpoch]

Init ==
    /\ now = 0
    /\ dbOwner = NoHost
    /\ dbEpoch = 0
    /\ dbUntil = 0
    /\ hState = [h \in Hosts |-> "Idle"]
    /\ he = [h \in Hosts |-> 0]
    /\ pend = [h \in Hosts |-> FALSE]
    /\ pDL = [h \in Hosts |-> 0]
    /\ hDue = [h \in Hosts |-> 0]
    /\ dDL = [h \in Hosts |-> 0]
    /\ retEp = [h \in Hosts |-> -1]

(***************************************************************************)
(* Acquisition: coordinate.rs:10-30 claim_fleet -> decide (coordinate.rs:97) *)
(***************************************************************************)

\* decide(): no live lease -> epoch+1, new owner, lease_until = now + lease_ms
\* (coordinate.rs:124-134). Pre-condition: lease not live (coordinate.rs:113-115).
ClaimFresh(h) ==
    /\ hState[h] = "Idle"
    /\ ~Live
    /\ dbEpoch < MaxEpoch
    /\ dbEpoch' = dbEpoch + 1
    /\ dbOwner' = h
    /\ dbUntil' = now + L
    /\ hState' = [hState EXCEPT ![h] = "Held"]
    /\ he' = [he EXCEPT ![h] = dbEpoch + 1]
    /\ hDue' = [hDue EXCEPT ![h] = now + C]
    /\ UNCHANGED <<now, pend, pDL, dDL, retEp>>

\* decide(): live lease held by the SAME owner returns the existing fence with the
\* same epoch and does NOT extend expiry (coordinate.rs:113-123, doc at coordinate.rs:7-9).
\* Owner is one UUID per PgRunner (runner.rs:113), i.e. per process, not per attempt.
ClaimExisting(h) ==
    /\ SameOwnerReclaim
    /\ hState[h] = "Idle"
    /\ Live
    /\ dbOwner = h
    /\ hState' = [hState EXCEPT ![h] = "Held"]
    /\ he' = [he EXCEPT ![h] = dbEpoch]
    /\ hDue' = [hDue EXCEPT ![h] = now + C]
    /\ UNCHANGED <<now, dbOwner, dbEpoch, dbUntil, pend, pDL, dDL, retEp>>

(***************************************************************************)
(* Renewal: lease.rs:33 / renewal.rs:97-127 tick -> renew_fleet              *)
(* coordinate.rs:34-40, 82-95 renew: require() then lease_until = max(...)  *)
(* The request is modelled as a window [start, pDL) in which the DB may     *)
(* commit; at pDL the host gives up (cadence timeout).                      *)
(***************************************************************************)

\* Renewal attempt starts exactly at the interval tick (lease.rs:32-33, renewal.rs:101-110).
RenewStart(h) ==
    /\ hState[h] = "Held"
    /\ ~pend[h]
    /\ now = hDue[h]
    /\ pend' = [pend EXCEPT ![h] = TRUE]
    /\ pDL' = [pDL EXCEPT ![h] = now + C]
    /\ UNCHANGED <<now, dbOwner, dbEpoch, dbUntil, hState, he, hDue, dDL, retEp>>

\* DB commits the renewal and the reply reaches the host (Ok -> renewal continues).
\* coordinate.rs:82-95 + state.rs:75-98 (require/live) + state.rs:100 write.
RenewOK(h) ==
    /\ hState[h] = "Held" /\ pend[h] /\ now < pDL[h]
    /\ Match(h) /\ Live
    /\ dbUntil' = Max(dbUntil, now + L)
    /\ pend' = [pend EXCEPT ![h] = FALSE]
    /\ hDue' = [hDue EXCEPT ![h] = pDL[h]]
    /\ UNCHANGED <<now, dbOwner, dbEpoch, hState, he, pDL, dDL, retEp>>

\* DB commits the renewal but the reply is lost: DB is extended, host learns nothing
\* and will only observe a timeout at pDL (lease.rs:33-40, renewal.rs:115-125).
RenewCommitLost(h) ==
    /\ hState[h] = "Held" /\ pend[h] /\ now < pDL[h]
    /\ Match(h) /\ Live
    /\ dbUntil' = Max(dbUntil, now + L)
    /\ UNCHANGED <<now, dbOwner, dbEpoch, hState, he, pend, pDL, hDue, dDL, retEp>>

\* DB rejects: lease not live or owner/epoch mismatch -> FleetLeaseLost
\* (state.rs:89-98 live(); coordinate.rs:89 require). Host fails immediately.
RenewRejected(h) ==
    /\ hState[h] = "Held" /\ pend[h] /\ now < pDL[h]
    /\ ~(Match(h) /\ Live)
    /\ pend' = [pend EXCEPT ![h] = FALSE]
    /\ hState' = [hState EXCEPT ![h] = "Draining"]
    /\ dDL' = [dDL EXCEPT ![h] = now + G]
    /\ UNCHANGED <<now, dbOwner, dbEpoch, dbUntil, he, pDL, hDue, retEp>>

\* Cadence timeout with no reply: renewal future dropped, failure signalled
\* (lease.rs:33,40-41 timeout(cadence,...) then cancel.cancel(); renewal.rs:115-125).
RenewTimeout(h) ==
    /\ hState[h] = "Held" /\ pend[h] /\ now = pDL[h]
    /\ pend' = [pend EXCEPT ![h] = FALSE]
    /\ hState' = [hState EXCEPT ![h] = "Draining"]
    /\ dDL' = [dDL EXCEPT ![h] = now + G]
    /\ UNCHANGED <<now, dbOwner, dbEpoch, dbUntil, he, pDL, hDue, retEp>>

\* Transport/store error before the cadence timeout (lease.rs:40 `!matches!(renewal,
\* Ok(Ok(_)))` and renewal.rs:119-125 return immediately; no wait for pDL). The DB may
\* or may not have committed the renewal first. Two sub-cases, both immediate failure.
RenewErrorLost(h) ==
    /\ hState[h] = "Held" /\ pend[h] /\ now < pDL[h]
    /\ pend' = [pend EXCEPT ![h] = FALSE]
    /\ hState' = [hState EXCEPT ![h] = "Draining"]
    /\ dDL' = [dDL EXCEPT ![h] = now + G]
    /\ UNCHANGED <<now, dbOwner, dbEpoch, dbUntil, he, pDL, hDue, retEp>>

RenewErrorCommitted(h) ==
    /\ hState[h] = "Held" /\ pend[h] /\ now < pDL[h]
    /\ Match(h) /\ Live
    /\ dbUntil' = Max(dbUntil, now + L)
    /\ pend' = [pend EXCEPT ![h] = FALSE]
    /\ hState' = [hState EXCEPT ![h] = "Draining"]
    /\ dDL' = [dDL EXCEPT ![h] = now + G]
    /\ UNCHANGED <<now, dbOwner, dbEpoch, he, pDL, hDue, retEp>>

(***************************************************************************)
(* Completion / loss: lease.rs:42-52 grace, lease.rs:74-94 finish,           *)
(* independent.rs:25-44 supervise, coordinate.rs:44-57 release_fleet        *)
(***************************************************************************)

\* Work finishes inside the grace window: finish() releases the lease
\* (release_fleet: only when owner+epoch match; lease_until := 0).
DrainComplete(h) ==
    /\ hState[h] = "Draining" /\ now < dDL[h]
    /\ dbUntil' = IF Match(h) THEN 0 ELSE dbUntil
    /\ hState' = [hState EXCEPT ![h] = "Idle"]
    /\ UNCHANGED <<now, dbOwner, dbEpoch, he, pend, pDL, hDue, dDL, retEp>>

\* Grace expires: work is abandoned, lease is NOT released, ownership retained
\* until expiry (lease.rs:42-48 "shutdown_deadline_leases_may_remain";
\* independent.rs:34-36).
DrainTimeout(h) ==
    /\ hState[h] = "Draining" /\ now = dDL[h]
    /\ hState' = [hState EXCEPT ![h] = "Idle"]
    /\ retEp' = [retEp EXCEPT ![h] = IF Match(h) /\ Live THEN dbEpoch ELSE -1]
    /\ UNCHANGED <<now, dbOwner, dbEpoch, dbUntil, he, pend, pDL, hDue, dDL>>

\* Work returns an incomplete-cleanup error (shutdown_deadline_leases_may_remain or
\* lease_lost_drain_deadline) before the grace deadline: returned without release
\* (lease.rs:43 `Ok(Err(e)) if incomplete => return Err(e)`; independent.rs:43 via finish).
DrainIncomplete(h) ==
    /\ hState[h] = "Draining" /\ now < dDL[h]
    /\ hState' = [hState EXCEPT ![h] = "Idle"]
    /\ retEp' = [retEp EXCEPT ![h] = IF Match(h) /\ Live THEN dbEpoch ELSE -1]
    /\ UNCHANGED <<now, dbOwner, dbEpoch, dbUntil, he, pend, pDL, hDue, dDL>>

\* Work completes normally while Held: renewal stopped then release_fleet
\* (lease.rs:89-93; independent.rs:39-41 joins renewal before release).
WorkDone(h) ==
    /\ hState[h] = "Held"
    /\ dbUntil' = IF Match(h) THEN 0 ELSE dbUntil
    /\ hState' = [hState EXCEPT ![h] = "Idle"]
    /\ pend' = [pend EXCEPT ![h] = FALSE]
    /\ UNCHANGED <<now, dbOwner, dbEpoch, he, pDL, hDue, dDL, retEp>>

\* Work returns an incomplete-cleanup error while Held (external cancel, or a writer
\* flush failure: runner.rs:367). finish() returns without release_fleet
\* (lease.rs:43,79-88; independent.rs:43), so the live lease is left unreleased.
WorkIncomplete(h) ==
    /\ hState[h] = "Held"
    /\ hState' = [hState EXCEPT ![h] = "Idle"]
    /\ pend' = [pend EXCEPT ![h] = FALSE]
    /\ retEp' = [retEp EXCEPT ![h] = IF Match(h) /\ Live THEN dbEpoch ELSE -1]
    /\ UNCHANGED <<now, dbOwner, dbEpoch, dbUntil, he, pDL, hDue, dDL>>

(***************************************************************************)
(* Time. Urgent deadlines: a host cannot let time pass its renewal start,   *)
(* renewal timeout, or grace deadline (the Rust code has timers for each).  *)
(***************************************************************************)
Tick ==
    /\ now < MaxT
    /\ \A h \in Hosts:
         /\ (hState[h] = "Held" /\ ~pend[h]) => now < hDue[h]
         /\ (hState[h] = "Held" /\ pend[h])  => now < pDL[h]
         /\ (hState[h] = "Draining")         => now < dDL[h]
    /\ now' = now + 1
    /\ UNCHANGED <<dbOwner, dbEpoch, dbUntil, hState, he, pend, pDL, hDue, dDL, retEp>>

Terminal == now = MaxT /\ UNCHANGED vars

Next ==
    \/ Tick
    \/ Terminal
    \/ \E h \in Hosts:
         \/ ClaimFresh(h)
         \/ ClaimExisting(h)
         \/ RenewStart(h)
         \/ RenewOK(h)
         \/ RenewCommitLost(h)
         \/ RenewRejected(h)
         \/ RenewErrorLost(h)
         \/ RenewErrorCommitted(h)
         \/ RenewTimeout(h)
         \/ DrainComplete(h)
         \/ DrainTimeout(h)
         \/ DrainIncomplete(h)
         \/ WorkDone(h)
         \/ WorkIncomplete(h)

Spec == Init /\ [][Next]_vars

(***************************************************************************)
(* Properties                                                              *)
(***************************************************************************)

\* Coordinator-guarded operations (claim/resume/claim_batch/manifest/seed:
\* wrapper.rs:38-72 and 130-144, state.rs:89-98) can come from at most one host
\* while the fence is live. Page commits are not in this set (see CanWrite).
SingleFencedWriter ==
    \A a, b \in Hosts: (FencedWriter(a) /\ FencedWriter(b)) => a = b

\* Mutual exclusion over everything that may write (page commits): Held hosts plus
\* Draining hosts within grace. Under DrainFenced = FALSE this is NOT coordinator-enforced.
AtMostOneWriter ==
    \A a, b \in Hosts: (CanWrite(a) /\ CanWrite(b)) => a = b

\* No write is accepted under an epoch the DB has already superseded.
NoStaleWrite ==
    \A h \in Hosts: CanWrite(h) => he[h] = dbEpoch

\* Intended semantics (lease.rs:45-48 "Retain ownership until expiry", coordinate.rs:42-43):
\* a live lease left unreleased by a stopped host stays with that attempt until expiry.
\* Violated if the same owner re-claims it while live (ClaimExisting) and runs as a new attempt.
RetainedRespected ==
    \A h \in Hosts: ~(hState[h] = "Held" /\ retEp[h] = dbEpoch /\ Live)

\* Epochs never decrease (action property).
EpochMonotonic == [][dbEpoch' >= dbEpoch]_vars

=============================================================================
