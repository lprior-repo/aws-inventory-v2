------------------------------ MODULE FleetLease ------------------------------
EXTENDS Integers

CONSTANTS
    L,
    C,
    G,
    MaxT,
    MaxEpoch,
    SameOwnerReclaim,
    DrainFenced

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
    now,
    dbOwner,
    dbEpoch,
    dbUntil,
    hState,
    he,
    pend,
    pDL,
    hDue,
    dDL,
    retEp

vars == <<now, dbOwner, dbEpoch, dbUntil, hState, he, pend, pDL, hDue, dDL, retEp>>

Live         == dbUntil > now
Match(h)     == dbOwner = h /\ he[h] = dbEpoch
FencedWriter(h) == hState[h] = "Held" /\ Match(h) /\ Live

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

ClaimExisting(h) ==
    /\ SameOwnerReclaim
    /\ hState[h] = "Idle"
    /\ Live
    /\ dbOwner = h
    /\ hState' = [hState EXCEPT ![h] = "Held"]
    /\ he' = [he EXCEPT ![h] = dbEpoch]
    /\ hDue' = [hDue EXCEPT ![h] = now + C]
    /\ UNCHANGED <<now, dbOwner, dbEpoch, dbUntil, pend, pDL, dDL, retEp>>

RenewStart(h) ==
    /\ hState[h] = "Held"
    /\ ~pend[h]
    /\ now = hDue[h]
    /\ pend' = [pend EXCEPT ![h] = TRUE]
    /\ pDL' = [pDL EXCEPT ![h] = now + C]
    /\ UNCHANGED <<now, dbOwner, dbEpoch, dbUntil, hState, he, hDue, dDL, retEp>>

RenewOK(h) ==
    /\ hState[h] = "Held" /\ pend[h] /\ now < pDL[h]
    /\ Match(h) /\ Live
    /\ dbUntil' = Max(dbUntil, now + L)
    /\ pend' = [pend EXCEPT ![h] = FALSE]
    /\ hDue' = [hDue EXCEPT ![h] = pDL[h]]
    /\ UNCHANGED <<now, dbOwner, dbEpoch, hState, he, pDL, dDL, retEp>>

RenewCommitLost(h) ==
    /\ hState[h] = "Held" /\ pend[h] /\ now < pDL[h]
    /\ Match(h) /\ Live
    /\ dbUntil' = Max(dbUntil, now + L)
    /\ UNCHANGED <<now, dbOwner, dbEpoch, hState, he, pend, pDL, hDue, dDL, retEp>>

RenewRejected(h) ==
    /\ hState[h] = "Held" /\ pend[h] /\ now < pDL[h]
    /\ ~(Match(h) /\ Live)
    /\ pend' = [pend EXCEPT ![h] = FALSE]
    /\ hState' = [hState EXCEPT ![h] = "Draining"]
    /\ dDL' = [dDL EXCEPT ![h] = now + G]
    /\ UNCHANGED <<now, dbOwner, dbEpoch, dbUntil, he, pDL, hDue, retEp>>

RenewTimeout(h) ==
    /\ hState[h] = "Held" /\ pend[h] /\ now = pDL[h]
    /\ pend' = [pend EXCEPT ![h] = FALSE]
    /\ hState' = [hState EXCEPT ![h] = "Draining"]
    /\ dDL' = [dDL EXCEPT ![h] = now + G]
    /\ UNCHANGED <<now, dbOwner, dbEpoch, dbUntil, he, pDL, hDue, retEp>>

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

DrainComplete(h) ==
    /\ hState[h] = "Draining" /\ now < dDL[h]
    /\ dbUntil' = IF Match(h) THEN 0 ELSE dbUntil
    /\ hState' = [hState EXCEPT ![h] = "Idle"]
    /\ UNCHANGED <<now, dbOwner, dbEpoch, he, pend, pDL, hDue, dDL, retEp>>

DrainTimeout(h) ==
    /\ hState[h] = "Draining" /\ now = dDL[h]
    /\ hState' = [hState EXCEPT ![h] = "Idle"]
    /\ retEp' = [retEp EXCEPT ![h] = IF Match(h) /\ Live THEN dbEpoch ELSE -1]
    /\ UNCHANGED <<now, dbOwner, dbEpoch, dbUntil, he, pend, pDL, hDue, dDL>>

DrainIncomplete(h) ==
    /\ hState[h] = "Draining" /\ now < dDL[h]
    /\ hState' = [hState EXCEPT ![h] = "Idle"]
    /\ retEp' = [retEp EXCEPT ![h] = IF Match(h) /\ Live THEN dbEpoch ELSE -1]
    /\ UNCHANGED <<now, dbOwner, dbEpoch, dbUntil, he, pend, pDL, hDue, dDL>>

WorkDone(h) ==
    /\ hState[h] = "Held"
    /\ dbUntil' = IF Match(h) THEN 0 ELSE dbUntil
    /\ hState' = [hState EXCEPT ![h] = "Idle"]
    /\ pend' = [pend EXCEPT ![h] = FALSE]
    /\ UNCHANGED <<now, dbOwner, dbEpoch, he, pDL, hDue, dDL, retEp>>

WorkIncomplete(h) ==
    /\ hState[h] = "Held"
    /\ hState' = [hState EXCEPT ![h] = "Idle"]
    /\ pend' = [pend EXCEPT ![h] = FALSE]
    /\ retEp' = [retEp EXCEPT ![h] = IF Match(h) /\ Live THEN dbEpoch ELSE -1]
    /\ UNCHANGED <<now, dbOwner, dbEpoch, dbUntil, he, pDL, hDue, dDL>>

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

SingleFencedWriter ==
    \A a, b \in Hosts: (FencedWriter(a) /\ FencedWriter(b)) => a = b

AtMostOneWriter ==
    \A a, b \in Hosts: (CanWrite(a) /\ CanWrite(b)) => a = b

NoStaleWrite ==
    \A h \in Hosts: CanWrite(h) => he[h] = dbEpoch

RetainedRespected ==
    \A h \in Hosts: ~(hState[h] = "Held" /\ retEp[h] = dbEpoch /\ Live)

EpochMonotonic == [][dbEpoch' >= dbEpoch]_vars

=============================================================================
