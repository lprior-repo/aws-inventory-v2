---------------------------- MODULE Scheduler ----------------------------
EXTENDS Naturals, Integers, Sequences, FiniteSets, TLC

CONSTANTS
  Profiles,
  Interval,
  MaxNow,
  MaxPasses

ASSUME Interval \in Nat \ {0}
ASSUME Profiles # {} /\ Profiles \subseteq 1..9

VARIABLES
  now,
  phase,
  idleDue,
  nextDue,
  passes,
  order,
  cursor,
  deferred,
  progressed,
  retryProfile,
  last

vars == <<now, phase, idleDue, nextDue, passes, order, cursor, deferred,
          progressed, retryProfile, last>>

Phases == {"Idle", "Pass", "Retry", "Stopped"}

TimeBound == MaxNow + (MaxPasses + 1) * Interval

KeyOf(l, p) == (l[p] + 1) * 10 + p

RECURSIVE SortRec(_, _)
SortRec(S, l) ==
  IF S = {} THEN <<>>
  ELSE LET p == CHOOSE q \in S : \A r \in S : KeyOf(l, q) <= KeyOf(l, r)
       IN <<p>> \o SortRec(S \ {p}, l)

Stalest(l) == SortRec(Profiles, l)

RemoveFirst(s, p) ==
  LET idx == CHOOSE i \in 1..Len(s) : s[i] = p IN
  SubSeq(s, 1, idx - 1) \o SubSeq(s, idx + 1, Len(s))

TypeOK ==
  /\ now \in 0..TimeBound
  /\ phase \in Phases
  /\ idleDue \in 0..TimeBound
  /\ nextDue \in 0..TimeBound
  /\ passes \in 0..(MaxPasses + 1)
  /\ order \in Seq(Profiles)
  /\ cursor \in 1..(Len(order) + 2)
  /\ deferred \in Seq(Profiles)
  /\ progressed \in BOOLEAN
  /\ retryProfile \in Profiles
  /\ last \in [Profiles -> -1..TimeBound]

Init ==
  /\ now = 0
  /\ phase = "Idle"
  /\ idleDue = 0
  /\ nextDue = 0
  /\ passes = 0
  /\ order = <<>>
  /\ cursor = 1
  /\ deferred = <<>>
  /\ progressed = FALSE
  /\ retryProfile = CHOOSE p \in Profiles : TRUE
  /\ last = [p \in Profiles |-> -1]

Tick ==
  /\ now < MaxNow
  /\ now' = now + 1
  /\ UNCHANGED <<phase, idleDue, nextDue, passes, order, cursor, deferred,
                 progressed, retryProfile, last>>

StartPass ==
  /\ phase = "Idle"
  /\ now >= idleDue
  /\ phase' = "Pass"
  /\ passes' = passes + 1
  /\ order' = Stalest(last)
  /\ cursor' = 1
  /\ nextDue' = now + Interval
  /\ deferred' = <<>>
  /\ progressed' = FALSE
  /\ UNCHANGED <<now, idleDue, retryProfile, last>>

SleepUntilDue ==
  /\ phase = "Idle"
  /\ now < idleDue
  /\ now' = idleDue
  /\ UNCHANGED <<phase, idleDue, nextDue, passes, order, cursor, deferred,
                 progressed, retryProfile, last>>

RunGuard == phase = "Pass" /\ cursor <= Len(order)

CompleteRun ==
  /\ RunGuard
  /\ LET p == order[cursor] IN
     /\ cursor' = cursor + 1
     /\ progressed' = TRUE
     /\ last' = [last EXCEPT ![p] = now]
     /\ UNCHANGED <<now, phase, idleDue, nextDue, passes, order, deferred,
                     retryProfile>>

FailRun ==
  /\ RunGuard
  /\ cursor' = cursor + 1
  /\ progressed' = TRUE
  /\ UNCHANGED <<now, phase, idleDue, nextDue, passes, order, deferred,
                 retryProfile, last>>

NotOwnerRun ==
  /\ RunGuard
  /\ LET p == order[cursor] IN
     /\ cursor' = cursor + 1
     /\ deferred' = Append(deferred, p)
     /\ UNCHANGED <<now, phase, idleDue, nextDue, passes, order, progressed,
                     retryProfile, last>>

InterruptRun ==
  /\ RunGuard
  /\ cursor' = cursor + 1
  /\ phase' = "Stopped"
  /\ UNCHANGED <<now, idleDue, nextDue, passes, order, deferred, progressed,
                 retryProfile, last>>

RequeueDeferred ==
  /\ phase = "Pass"
  /\ cursor > Len(order)
  /\ progressed
  /\ deferred # <<>>
  /\ order' = deferred
  /\ cursor' = 1
  /\ progressed' = FALSE
  /\ deferred' = <<>>
  /\ UNCHANGED <<now, phase, idleDue, nextDue, passes, last, retryProfile>>

EndPass ==
  /\ phase = "Pass"
  /\ cursor > Len(order)
  /\ ~(progressed /\ deferred # <<>>)
  /\ phase' = "Idle"
  /\ idleDue' = nextDue
  /\ UNCHANGED <<now, nextDue, passes, order, cursor, deferred, progressed,
                 retryProfile, last>>

RequestStop ==
  /\ phase # "Stopped"
  /\ phase' = "Stopped"
  /\ UNCHANGED <<now, idleDue, nextDue, passes, order, cursor, deferred,
                 progressed, retryProfile, last>>

WakeOwnerWith(p) ==
  /\ phase = "Idle"
  /\ now < idleDue
  /\ Len(deferred) > 0
  /\ p \in {deferred[i] : i \in 1..Len(deferred)}
  /\ phase' = "Retry"
  /\ retryProfile' = p
  /\ deferred' = RemoveFirst(deferred, p)
  /\ UNCHANGED <<now, idleDue, nextDue, passes, order, cursor, progressed, last>>

WakeOwner == \E p \in Profiles : WakeOwnerWith(p)

RetryGuard == phase = "Retry"

RetryComplete ==
  /\ RetryGuard
  /\ phase' = "Idle"
  /\ idleDue' = idleDue
  /\ last' = [last EXCEPT ![retryProfile] = now]
  /\ UNCHANGED <<now, nextDue, passes, order, cursor, deferred, progressed,
                 retryProfile>>

RetryInterrupt ==
  /\ RetryGuard
  /\ phase' = "Stopped"
  /\ UNCHANGED <<now, idleDue, nextDue, passes, order, cursor, deferred,
                 progressed, retryProfile, last>>

RetryFail ==
  /\ RetryGuard
  /\ phase' = "Idle"
  /\ UNCHANGED <<now, idleDue, nextDue, passes, order, cursor, deferred,
                 progressed, retryProfile, last>>

Done ==
  /\ phase = "Stopped"
  /\ UNCHANGED vars

Next ==
  \/ Tick
  \/ StartPass
  \/ SleepUntilDue
  \/ CompleteRun
  \/ FailRun
  \/ NotOwnerRun
  \/ InterruptRun
  \/ RequeueDeferred
  \/ EndPass
  \/ WakeOwner
  \/ RetryComplete
  \/ RetryInterrupt
  \/ RetryFail
  \/ RequestStop
  \/ Done

Spec == Init /\ [][Next]_vars
  /\ WF_vars(StartPass)
  /\ WF_vars(SleepUntilDue)

NoOverlap == [][(passes' > passes) => phase = "Idle"]_vars

PassesMonotonic == [][passes' >= passes]_vars

StoppedAbsorbing == [][phase = "Stopped" => phase' = "Stopped"]_vars

StalestFirstAtStart ==
  [][(passes' = passes + 1) =>
       \A i \in 1..(Len(order') - 1) :
         KeyOf(last', order'[i]) < KeyOf(last', order'[i + 1])]_vars

FreshPassContainsAllProfiles ==
  [][(passes' = passes + 1) =>
       /\ Len(order') = Cardinality(Profiles)
       /\ {order'[i] : i \in 1..Len(order')} = Profiles]_vars

PassOrderDistinct ==
  phase = "Pass" =>
    \A i, j \in 1..Len(order) : i # j => order[i] # order[j]

CursorInRange ==
  phase = "Pass" => cursor \in 1..(Len(order) + 1)

DeferredFromProcessed ==
  phase = "Pass" =>
    \A k \in 1..Len(deferred) :
      \E i \in 1..(cursor - 1) : order[i] = deferred[k]

LivenessPassStarts ==
  [](((phase = "Idle") /\ (passes < MaxPasses)) => <>(phase # "Idle"))

PassBound == passes <= MaxPasses

NextDueNotBeforeCompletion ==
  (phase = "Idle") =>
    \A p \in Profiles : (last[p] >= 0) => (idleDue >= last[p] + Interval)

ProbeStopped == phase # "Stopped"
ProbeRequeued == ~(phase = "Pass" /\ Len(order) < Cardinality(Profiles))
ProbeDeferredPending == ~(phase = "Pass" /\ progressed /\ deferred # <<>>)

=============================================================================
