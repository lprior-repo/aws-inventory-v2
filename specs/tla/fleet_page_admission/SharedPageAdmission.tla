---- MODULE SharedPageAdmission ----
EXTENDS Naturals, FiniteSets, TLC

CONSTANTS Accounts, Capacity, Target, FaultSharedAdmission,
          FaultCancelIsolation

ASSUME /\ Accounts # {}
       /\ Target \in Accounts
       /\ Capacity \in Nat \ {0}

VARIABLES available, held, cancelled, drained
vars == <<available, held, cancelled, drained>>

Init ==
  /\ available = Capacity
  /\ held = {}
  /\ cancelled = [a \in Accounts |-> FALSE]
  /\ drained = {}

StartPage(a) ==
  /\ a \in Accounts
  /\ a \notin held
  /\ ~cancelled[a]
  /\ a \notin drained
  /\ (FaultSharedAdmission \/ Cardinality(held) < Capacity)
  /\ available' = IF available > 0 THEN available - 1 ELSE available
  /\ held' = held \cup {a}
  /\ UNCHANGED <<cancelled, drained>>

FinishPage(a) ==
  /\ a \in held
  /\ available' = available + 1
  /\ held' = held \ {a}
  /\ UNCHANGED <<cancelled, drained>>

DrainAccount(a) ==
  /\ a \in Accounts
  /\ cancelled[a]
  /\ a \notin drained
  /\ available' = available + IF a \in held THEN 1 ELSE 0
  /\ held' = held \ {a}
  /\ drained' = drained \cup {a}
  /\ UNCHANGED cancelled

CancelTarget ==
  /\ ~cancelled[Target]
  /\ IF FaultCancelIsolation
        THEN cancelled' = [a \in Accounts |-> TRUE]
        ELSE cancelled' = [cancelled EXCEPT ![Target] = TRUE]
  /\ UNCHANGED <<available, held, drained>>

Next ==
  \/ CancelTarget
  \/ \E a \in Accounts : StartPage(a) \/ FinishPage(a) \/ DrainAccount(a)

Spec == Init /\ [][Next]_vars

TypeOK ==
  /\ held \subseteq Accounts
  /\ cancelled \in [Accounts -> BOOLEAN]
  /\ available \in 0..Capacity
  /\ drained \subseteq Accounts

SharedCapacityBound == available + Cardinality(held) = Capacity

CancellationIsAccountLocal ==
  \A a \in Accounts : a # Target => ~cancelled[a]

DrainedAccountHasNoPermit == drained \cap held = {}

DrainRequiresCancellation == \A a \in drained : cancelled[a]

=============================================================================
