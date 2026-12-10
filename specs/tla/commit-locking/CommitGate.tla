---- MODULE CommitGate ----
\* Concurrent commit transactions contending for the lease-table gate (lock 14,
\* shared for commits, exclusive for settle/excl gates) and per-group advisory
\* locks, followed by a settle step that decides whether the sweep drained.
\* Source: crates/engine/src/inventory/postgres/commit/locking.rs (Plan::acquire,
\* covers), commit/locking/group.rs (sorted per-hash xact locks),
\* commit/lifecycle.rs (Deferred::settle: lease::settle then drained(tx)),
\* lease.rs:219/226/233 (lock14 excl, lock_shared14, settle lock14 excl).
\*
\* Relationship with specs/tla/commit_lifecycle: that module models the same
\* gate/latch/lease subsystem at lifecycle granularity (LockExclusion,
\* NoDoubleLease, FencedWrite), and already models the settle recheck: its
\* SettleOK re-reads DRAINS with a fresh snapshot before committing. What it
\* does not model is group-lock acquisition order (UNSORTED) or the PostgreSQL
\* deadlock detector aborting a cycle member (DETECTOR). SETTLE_RECHECK here
\* is an alternate-behavior axis, not new coverage: TRUE matches SettleOK,
\* FALSE freezes the verdict at transaction start and exists only as the
\* negative control for that bug. A change to commit/locking*.rs re-runs both.
EXTENDS Naturals, Sequences, FiniteSets, TLC

CONSTANTS Txns,          \* committers, e.g. {"p1","p2","p3"}
          UNSORTED,      \* TRUE: p2 acquires groups in reverse order (bug model)
          DETECTOR,      \* TRUE: PostgreSQL deadlock detector aborts a waiting cycle member
          SETTLE_RECHECK \* TRUE: settle re-reads drained state after its own commit (code)

ASSUME UNSORTED \in BOOLEAN /\ DETECTOR \in BOOLEAN /\ SETTLE_RECHECK \in BOOLEAN

NONE == "none"
Groups == {"g1", "g2"}

\* Lock-acquisition order of each committer's group advisory locks.
SortedOrder == [p \in Txns |-> <<"g1", "g2">>]
UnsortedOrder == [p \in Txns |-> IF p = "p2" THEN <<"g2", "g1">> ELSE <<"g1", "g2">>]
Order == IF UNSORTED THEN UnsortedOrder ELSE SortedOrder

\* Shared committers take lock14 shared; the excl committer takes it exclusive.
Mode == [p \in Txns |-> IF p = "p3" THEN "excl" ELSE "shared"]

VARIABLES
    pc,        \* "idle" | "groups" | "work" | "committed" | "settled" | "failed"
    got,       \* number of group locks held by each committer
    owner,     \* group -> committer holding its advisory lock, or NONE
    S14,       \* set of committers holding lock14 shared
    X14,       \* committer holding lock14 exclusive, or NONE
    decided,   \* drain verdict frozen at transaction start (used only when !SETTLE_RECHECK)
    triggered  \* drain has been triggered for the sweep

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

\* Shared commit: lock14 shared, held until its commit transaction ends.
StartShared(p) ==
    /\ pc[p] = "idle" /\ Mode[p] = "shared" /\ X14 = NONE
    /\ pc' = [pc EXCEPT ![p] = "groups"]
    /\ S14' = S14 \cup {p}
    /\ decided' = [decided EXCEPT ![p] = DrainedNow]
    /\ UNCHANGED <<got, owner, X14, triggered>>

\* Excl commit: lock14 exclusive, which waits for every shared holder.
StartExcl(p) ==
    /\ pc[p] = "idle" /\ Mode[p] = "excl" /\ X14 = NONE /\ S14 = {}
    /\ pc' = [pc EXCEPT ![p] = "groups"]
    /\ X14' = p
    /\ decided' = [decided EXCEPT ![p] = DrainedNow]
    /\ UNCHANGED <<got, owner, S14, triggered>>

\* One advisory lock per atomic step; blocks (disabled) while owned by another.
AcquireGroup(p) ==
    /\ pc[p] = "groups"
    /\ owner[NextGroup(p)] = NONE
    /\ owner' = [owner EXCEPT ![NextGroup(p)] = p]
    /\ got' = [got EXCEPT ![p] = got[p] + 1]
    /\ pc' = IF got[p] + 1 = Len(Order[p]) THEN [pc EXCEPT ![p] = "work"]
                                          ELSE pc
    /\ UNCHANGED <<S14, X14, decided, triggered>>

\* Writes and COMMIT are one atomic step: all locks are released at commit.
Commit(p) ==
    /\ pc[p] = "work"
    /\ pc' = [pc EXCEPT ![p] = "committed"]
    /\ owner' = [g \in Groups |-> IF owner[g] = p THEN NONE ELSE owner[g]]
    /\ S14' = S14 \ {p}
    /\ X14' = IF X14 = p THEN NONE ELSE X14
    /\ UNCHANGED <<got, decided, triggered>>

\* Settle: lease::settle takes lock14 exclusive, so it waits for shared holders.
Settle(p) ==
    /\ pc[p] = "committed" /\ X14 = NONE /\ S14 = {}
    /\ pc' = [pc EXCEPT ![p] = "settled"]
    /\ triggered' = (triggered \/ (IF SETTLE_RECHECK THEN DrainedNow ELSE decided[p]))
    /\ UNCHANGED <<got, owner, S14, X14, decided>>

\* p waits for a group held by another committer.
Blocked(p) == pc[p] = "groups" /\ owner[NextGroup(p)] \notin {NONE, p}

\* PostgreSQL aborts one cycle member with 40P01; its transaction rolls back.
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

\* Reachability probe (witness only, not a safety property): violated iff the
\* deadlock detector aborts some committer, which proves Abort is reachable.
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

\* Mutual exclusion: a group is owned only by the committer that acquired it,
\* and the exclusive lock14 holder excludes every shared holder.
MutualExclusion ==
    /\ \A p \in Txns : pc[p] \in {"groups", "work"} =>
            \A i \in 1..got[p] : owner[Order[p][i]] = p
    /\ X14 # NONE => S14 = {}

\* No lost drain: once every committer has settled, the sweep was drained.
NoLostDrain == (\A p \in Txns : pc[p] = "settled") => triggered

\* Liveness: without failures every committer eventually settles.
LiveSettled == <>(\A p \in Txns : pc[p] = "settled")

====
