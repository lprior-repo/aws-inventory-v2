---- MODULE SharedPageAdmission ----
EXTENDS Naturals, FiniteSets, TLC

CONSTANTS Accounts, Capacity, Target, FaultSharedAdmission,
          FaultCancelIsolation

ASSUME /\ Accounts # {}
       /\ Target \in Accounts
       /\ Capacity \in Nat \ {0}

VARIABLES available, held, cancelled, drained
vars == <<available, held, cancelled, drained>>

(* A permit token identifies one in-flight page by the account holding it and
   a slot index. One account may hold several distinct tokens at once, mirroring
   reserve_batch merging up to CLAIM_BATCH permits and Reservation::split. *)
Permits == [account: Accounts, slot: 1..Capacity]

Init ==
  /\ available = Capacity
  /\ held = {}
  /\ cancelled = [a \in Accounts |-> FALSE]
  /\ drained = {}

StartPage(a, s) ==
  /\ a \in Accounts
  /\ s \in 1..Capacity
  /\ ~cancelled[a]
  /\ a \notin drained
  /\ [account |-> a, slot |-> s] \notin held
  /\ (FaultSharedAdmission \/ available > 0)
  /\ available' = IF available > 0 THEN available - 1 ELSE available
  /\ held' = held \cup { [account |-> a, slot |-> s] }
  /\ UNCHANGED <<cancelled, drained>>

FinishPage(a, s) ==
  /\ [account |-> a, slot |-> s] \in held
  /\ available' = available + 1
  /\ held' = held \ { [account |-> a, slot |-> s] }
  /\ UNCHANGED <<cancelled, drained>>

DrainAccount(a) ==
  /\ a \in Accounts
  /\ cancelled[a]
  /\ a \notin drained
  /\ available' = available + Cardinality({ p \in held : p.account = a })
  /\ held' = { p \in held : p.account # a }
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
  \/ \E a \in Accounts : \E s \in 1..Capacity :
       StartPage(a, s) \/ FinishPage(a, s) \/ DrainAccount(a)

Spec == Init /\ [][Next]_vars

TypeOK ==
  /\ held \subseteq Permits
  /\ cancelled \in [Accounts -> BOOLEAN]
  /\ available \in 0..Capacity
  /\ drained \subseteq Accounts

(* Total held permits, summed over every account, plus available equals the
   shared capacity. Cardinality counts tokens, so an account holding several
   pages contributes several permits. *)
SharedCapacityBound == available + Cardinality(held) = Capacity

CancellationIsAccountLocal ==
  \A a \in Accounts : a # Target => ~cancelled[a]

DrainedAccountHasNoPermit ==
  { p \in held : p.account \in drained } = {}

DrainRequiresCancellation == \A a \in drained : cancelled[a]

=============================================================================