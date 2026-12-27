---- MODULE CommitGate ----
EXTENDS Naturals, Sequences, FiniteSets, TLC

CONSTANTS Txns,
          UNSORTED,
          DETECTOR,
          SETTLE_RECHECK

ASSUME UNSORTED \in BOOLEAN /\ DETECTOR \in BOOLEAN /\ SETTLE_RECHECK \in BOOLEAN

NONE == "none"
Groups == {"g1", "g2"}

SortedOrder == [p \in Txns |-> <<"g1", "g2">>]
UnsortedOrder == [p \in Txns |-> IF p = "p2" THEN <<"g2", "g1">> ELSE <<"g1", "g2">>]
Order == IF UNSORTED THEN UnsortedOrder ELSE SortedOrder

Mode == [p \in Txns |-> IF p = "p3" THEN "excl" ELSE "shared"]

VARIABLES
    pc,
    got,
    owner,
    S14,
    X14,
    decided,
    triggered

vars == <<pc, got, owner, S14, X14, decided, triggered>>

Committed == {"committed", "settled"}
DrainedNow == \A q \in Txns : pc[q] \in Committed

Init ==
    /\ pc = [p \in Txns |-> "idle"]
    /\ got = [p \in Txns |-> 0]
    /\ owner = [g \in Groups |-> NONE]
    /\ S14 = {}
    /\ X14 = NONE
    /\ decided = [p \in Txns |-> FALSE]
    /\ triggered = FALSE

NextGroup(p) == Order[p][got[p] + 1]

StartShared(p) ==
    /\ pc[p] = "idle" /\ Mode[p] = "shared" /\ X14 = NONE
    /\ pc' = [pc EXCEPT ![p] = "groups"]
    /\ S14' = S14 \cup {p}
    /\ decided' = [decided EXCEPT ![p] = DrainedNow]
    /\ UNCHANGED <<got, owner, X14, triggered>>

StartExcl(p) ==
    /\ pc[p] = "idle" /\ Mode[p] = "excl" /\ X14 = NONE /\ S14 = {}
    /\ pc' = [pc EXCEPT ![p] = "groups"]
    /\ X14' = p
    /\ decided' = [decided EXCEPT ![p] = DrainedNow]
    /\ UNCHANGED <<got, owner, S14, triggered>>

AcquireGroup(p) ==
    /\ pc[p] = "groups"
    /\ owner[NextGroup(p)] = NONE
    /\ owner' = [owner EXCEPT ![NextGroup(p)] = p]
    /\ got' = [got EXCEPT ![p] = got[p] + 1]
    /\ pc' = IF got[p] + 1 = Len(Order[p]) THEN [pc EXCEPT ![p] = "work"]
                                          ELSE pc
    /\ UNCHANGED <<S14, X14, decided, triggered>>

Commit(p) ==
    /\ pc[p] = "work"
    /\ pc' = [pc EXCEPT ![p] = "committed"]
    /\ owner' = [g \in Groups |-> IF owner[g] = p THEN NONE ELSE owner[g]]
    /\ S14' = S14 \ {p}
    /\ X14' = IF X14 = p THEN NONE ELSE X14
    /\ UNCHANGED <<got, decided, triggered>>

Settle(p) ==
    /\ pc[p] = "committed" /\ X14 = NONE /\ S14 = {}
    /\ pc' = [pc EXCEPT ![p] = "settled"]
    /\ triggered' = (triggered \/ (IF SETTLE_RECHECK THEN DrainedNow ELSE decided[p]))
    /\ UNCHANGED <<got, owner, S14, X14, decided>>

Blocked(p) == pc[p] = "groups" /\ owner[NextGroup(p)] \notin {NONE, p}

Abort(p) ==
    /\ DETECTOR /\ Blocked(p)
    /\ LET q == owner[NextGroup(p)] IN
         /\ Blocked(q)
         /\ owner[NextGroup(q)] = p
    /\ owner' = [g \in Groups |-> IF owner[g] = p THEN NONE ELSE owner[g]]
    /\ S14' = S14 \ {p}
    /\ X14' = IF X14 = p THEN NONE ELSE X14
    /\ pc' = [pc EXCEPT ![p] = "failed"]
    /\ got' = [got EXCEPT ![p] = 0]
    /\ UNCHANGED <<decided, triggered>>

Step(p) ==
    \/ StartShared(p) \/ StartExcl(p) \/ AcquireGroup(p)
    \/ Commit(p) \/ Settle(p) \/ Abort(p)

Next == \E p \in Txns : Step(p)

NoAbortReached == \A p \in Txns : pc[p] # "failed"

Terminated == \A p \in Txns : pc[p] \in {"settled", "failed"}
TermStutter == Terminated /\ UNCHANGED vars

Spec == Init /\ [][Next \/ TermStutter]_vars /\ \A p \in Txns : WF_vars(Step(p))

TypeOK ==
    /\ pc \in [Txns -> {"idle", "groups", "work", "committed", "settled", "failed"}]
    /\ got \in [Txns -> 0..2]
    /\ owner \in [Groups -> Txns \cup {NONE}]
    /\ S14 \subseteq Txns
    /\ X14 \in Txns \cup {NONE}
    /\ decided \in [Txns -> BOOLEAN]
    /\ triggered \in BOOLEAN

MutualExclusion ==
    /\ \A p \in Txns : pc[p] \in {"groups", "work"} =>
            \A i \in 1..got[p] : owner[Order[p][i]] = p
    /\ X14 # NONE => S14 = {}

NoLostDrain == (\A p \in Txns : pc[p] = "settled") => triggered

LiveSettled == <>(\A p \in Txns : pc[p] = "settled")

====
