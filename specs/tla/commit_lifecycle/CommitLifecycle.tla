------------------------- MODULE CommitLifecycle -------------------------
(*
Group-commit writer lifecycle of the Postgres inventory engine.

Source (crates/engine/src/inventory/postgres/):
  commit.rs                     execute_prepared / persist_batch / persist_and_drain
  commit/lifecycle.rs           Lifecycle {Decided, Deferred, Contended}, DRAINS, settle
  commit/locking.rs             Plan: Shared/Exclusive mode, gate, fallback, validate
  commit/queue.rs               advance (state 0/1/2, token, generation fence)
  commit/queue/terminal.rs      advance_mixed / advance_empty
  commit/queue/terminal/pages.rs page-only terminal advance
  commit/batching.rs            Prepared, empty_terminal, validate_leases
  commit/batching/leases.rs     FOR UPDATE batch lease validation
  commit/validation.rs          single-lease LEASE query (FOR UPDATE)
  commit/memory_replay/claims.rs  claim window / continuity (feature-gated, NOT modelled)

One sweep, two work items, three committers. Each committer claims its leases
(Want) and then repeatedly commits batches of the leases it holds, each commit
being one database transaction, until it holds nothing (Finished) or a lease
validation fails (Stale). A transaction is a sequence of atomic steps whose
lock acquisitions are real guards (advisory locks and FOR UPDATE row locks).
Queue effects are buffered and applied at COMMIT; READ COMMITTED reads see the
committed state plus the transaction's own buffered effects.
*)
EXTENDS Naturals, FiniteSets, TLC

CONSTANT MaxGen            \* bound on lease generations per item (claim budget; NOT in the code,
                           \* a finiteness abstraction: once a row has MaxGen generations it is
                           \* never claimed again, so liveness results are conditional on it)
\* Topo = 1: race + reclaim. c1 and c2 each commit one item (the Deferred/settle race);
\*          c3 also wants i1, so it can reclaim c1's lease after expiry (generation fencing).
\* Topo = 2: batch. c1 holds a batch lease over both items and commits them in one transaction.
CONSTANT Topo

Items      == {"i1", "i2"}
Committers == IF Topo = 1 THEN {"c1", "c2", "c3"} ELSE {"c1", "c2"}
Digests    == {"d1", "d2"}
Holders    == Committers \cup {"none"}
\* D = done page. C1/K1 = continuation with digest d1 released to pending / lease kept
\* (batching lease). C2 = continuation with digest d2 released to pending. The continuation
\* digest is SHA-256(next_token) (page_admission.rs requires digest and next_token to be
\* present together), so each distinct token has its own digest. A continuation is
\* "repeated" only when it reuses a recorded digest; C1/K1 (d1) and C2 (d2) reach both the
\* fresh and the repeated path. K2 (keep with d2) is omitted for state-space size: keep and
\* release differ only in the lease, which K1 already exercises on a fresh digest
\* (measured: adding K2 raised the batch config from 114K to 1.46M states).
\* Abstracted away: ScopeFinish (F), which has the same state and lease effect as D
\* (state 2, lease_until 0) but keeps the token (work.rs:76, terminal.rs:20).
Intents    == {"D", "C1", "K1", "C2"}
Phases     == {"Unclaimed", "Idle", "Gate", "Pre", "LifeWait", "LifeDecide",
               "Validate", "Persist", "Settle", "Commit", "Finished", "Stale"}

\* Leases each committer claims (lease.rs claim / claim_batch). Fixed workloads: the SQL
\* takes any eligible subset up to LIMIT (FOR UPDATE SKIP LOCKED); the model enumerates
\* the workloads in Topo instead.
WantOf(c) ==
    IF c = "c1" THEN (IF Topo = 1 THEN {"i1"} ELSE Items)
    ELSE IF c = "c2" THEN {"i2"}
    ELSE {"i1"}
Want == [c \in Committers |-> WantOf(c)]

Dig(x)     == IF x \in {"C1", "K1"} THEN "d1" ELSE "d2"
IsDone(x)  == x \in {"D", "F"}
IsCont(x)  == x \in {"C1", "C2", "K1", "K2"}
IsKeep(x)  == x \in {"K1", "K2"}

\* ADVANCE: repeated continuation digest (work_tokens hit) is a terminal partial.
Rep(x, w)   == IsCont(x) /\ Dig(x) \in w
\* TERMINAL / DRAINS flag for one input: done OR repeated digest (lifecycle.rs TERMINAL).
Term(x, w)  == IsDone(x) \/ Rep(x, w)
NewSt(x, w) == IF Term(x, w) THEN 2 ELSE IF IsKeep(x) THEN 1 ELSE 0
NewTok(x, w, old) ==
    IF x = "F" THEN old ELSE IF Term(x, w) THEN "none" ELSE Dig(x)
NewLive(x, w) == IsKeep(x) /\ ~Rep(x, w)
NewWtok(x, w) == IF IsCont(x) /\ ~Rep(x, w) THEN w \cup {Dig(x)} ELSE w

VARIABLES
    qst, qgen, qlive, qtok, wtok, termCnt, swDone, zombie, \* committed database state (qv)
    gateSh, gateEx, lifeSh, lifeEx, latch, rowLk,          \* lock state (lv)
    ph, held, lgen, ltok, intent, mode, decided, drainNow, tflag   \* committer state (cv)

\* zombie: ghost flag, set if a commit ever passed validation with a dead lease (must stay FALSE).
qv == <<qst, qgen, qlive, qtok, wtok, termCnt, swDone, zombie>>
lv == <<gateSh, gateEx, lifeSh, lifeEx, latch, rowLk>>
cv == <<ph, held, lgen, ltok, intent, mode, decided, drainNow, tflag>>
vars == <<qv, lv, cv>>

\* Items this committer currently holds that are terminal (or repeated) per the fresh snapshot.
Flagged(c) == {i \in held[c] : Term(intent[c][i], wtok[i])}
NeedLock(c) == Flagged(c) # {}

\* DRAINS: the sweep drains iff some terminal flag is set and every other queue row is terminal
\* in committed state (batch rows count as terminal iff flagged). lifecycle.rs DRAINS / has_pending_work.
Drained(c, T) ==
    /\ T # {}
    /\ \A i \in Items : (i \in T) \/ (i \notin held[c] /\ qst[i] = 2)

\* validate_leases / LEASE: state IN(1,2), generation, token, live deadline.
Valid(c) ==
    \A i \in held[c] :
        /\ qst[i] \in {1, 2}
        /\ qgen[i] = lgen[c][i]
        /\ qlive[i]
        /\ qtok[i] = ltok[c][i]
Locked(c) == \A i \in held[c] : rowLk[i] \in {"none", c}

\* Release every lock of committer c (transaction end: COMMIT or ROLLBACK).
Rel(c) ==
    /\ gateSh' = gateSh \ {c}
    /\ gateEx' = IF gateEx = c THEN "none" ELSE gateEx
    /\ lifeSh' = lifeSh \ {c}
    /\ lifeEx' = IF lifeEx = c THEN "none" ELSE lifeEx
    /\ latch' = IF latch = c THEN "none" ELSE latch
    /\ rowLk' = [i \in Items |-> IF rowLk[i] = c THEN "none" ELSE rowLk[i]]

\* ROLLBACK + retry. Every retry trigger in commit.rs falls back to Exclusive
\* (Plan::fallback), so a commit has at most two attempts.
Rollback(c) ==
    /\ Rel(c)
    /\ ph' = [ph EXCEPT ![c] = "Gate"]
    /\ mode' = [mode EXCEPT ![c] = "Excl"]
    /\ decided' = [decided EXCEPT ![c] = "None"]
    /\ drainNow' = [drainNow EXCEPT ![c] = FALSE]
    /\ tflag' = [tflag EXCEPT ![c] = {}]
    /\ UNCHANGED <<qv, held, lgen, ltok, intent>>

Init ==
    /\ qst = [i \in Items |-> 0]
    /\ qgen = [i \in Items |-> 0]
    /\ qlive = [i \in Items |-> FALSE]
    /\ qtok = [i \in Items |-> "none"]
    /\ wtok = [i \in Items |-> {}]
    /\ termCnt = [i \in Items |-> 0]
    /\ swDone = FALSE
    /\ zombie = FALSE
    /\ gateSh = {}
    /\ gateEx = "none"
    /\ lifeSh = {}
    /\ lifeEx = "none"
    /\ latch = "none"
    /\ rowLk = [i \in Items |-> "none"]
    /\ ph = [c \in Committers |-> "Unclaimed"]
    /\ held = [c \in Committers |-> {}]
    /\ lgen = [c \in Committers |-> [i \in Items |-> 0]]
    /\ ltok = [c \in Committers |-> [i \in Items |-> "none"]]
    /\ intent = [c \in Committers |-> [i \in Items |-> "-"]]
    /\ mode = [c \in Committers |-> "Shared"]
    /\ decided = [c \in Committers |-> "None"]
    /\ drainNow = [c \in Committers |-> FALSE]
    /\ tflag = [c \in Committers |-> {}]

\* lease.rs claim: from pending (0) or an expired lease (1, not live). Generation bumps on
\* every claim. Modelled as enabled only when every wanted row is unlocked (the real query
\* skips locked rows instead of waiting; see the comment on Want above).
Claim(c) ==
    /\ ph[c] = "Unclaimed"
    /\ \A i \in Want[c] :
          /\ rowLk[i] = "none"
          /\ (qst[i] = 0 \/ (qst[i] = 1 /\ ~qlive[i]))
          /\ qgen[i] < MaxGen
    /\ qst' = [i \in Items |-> IF i \in Want[c] THEN 1 ELSE qst[i]]
    /\ qgen' = [i \in Items |-> IF i \in Want[c] THEN qgen[i] + 1 ELSE qgen[i]]
    /\ qlive' = [i \in Items |-> IF i \in Want[c] THEN TRUE ELSE qlive[i]]
    /\ UNCHANGED <<qtok, wtok, termCnt, swDone, zombie>>
    /\ ph' = [ph EXCEPT ![c] = "Idle"]
    /\ held' = [held EXCEPT ![c] = Want[c]]
    /\ lgen' = [lgen EXCEPT ![c] = [i \in Items |-> IF i \in Want[c] THEN qgen[i] + 1 ELSE lgen[c][i]]]
    /\ ltok' = [ltok EXCEPT ![c] = [i \in Items |-> IF i \in Want[c] THEN qtok[i] ELSE ltok[c][i]]]
    /\ UNCHANGED <<intent, mode, decided, drainNow, tflag>>
    /\ UNCHANGED lv

\* Start of one commit: the committer chooses, per held lease, a page outcome.
Start(c) ==
    /\ ph[c] = "Idle"
    /\ held[c] # {}
    /\ \E f \in [Items -> Intents \cup {"-"}] :
          /\ \A i \in Items : (i \in held[c]) <=> (f[i] # "-")
          /\ intent' = [intent EXCEPT ![c] = f]
    /\ mode' = [mode EXCEPT ![c] = "Shared"]
    /\ decided' = [decided EXCEPT ![c] = "None"]
    /\ drainNow' = [drainNow EXCEPT ![c] = FALSE]
    /\ tflag' = [tflag EXCEPT ![c] = {}]
    /\ ph' = [ph EXCEPT ![c] = "Gate"]
    /\ UNCHANGED <<held, lgen, ltok>>
    /\ UNCHANGED qv
    /\ UNCHANGED lv

\* Plan::gate. Shared: pg_advisory_xact_lock_shared(14,2). Exclusive: lease::references(true).
GateShared(c) ==
    /\ ph[c] = "Gate" /\ mode[c] = "Shared"
    /\ gateEx = "none"
    /\ gateSh' = gateSh \cup {c}
    /\ ph' = [ph EXCEPT ![c] = "Pre"]
    /\ UNCHANGED <<gateEx, lifeSh, lifeEx, latch, rowLk>>
    /\ UNCHANGED <<qv, held, lgen, ltok, intent, mode, decided, drainNow, tflag>>

GateExcl(c) ==
    /\ ph[c] = "Gate" /\ mode[c] = "Excl"
    /\ gateEx = "none" /\ gateSh = {}
    /\ gateEx' = c
    /\ ph' = [ph EXCEPT ![c] = "Pre"]
    /\ UNCHANGED <<gateSh, lifeSh, lifeEx, latch, rowLk>>
    /\ UNCHANGED <<qv, held, lgen, ltok, intent, mode, decided, drainNow, tflag>>

\* lifecycle::acquire pre-check (no lock). Only a batch with a terminal flag takes lifecycle locks.
PreLock(c) ==
    /\ ph[c] = "Pre" /\ NeedLock(c)
    /\ ph' = [ph EXCEPT ![c] = "LifeWait"]
    /\ UNCHANGED <<qv, lv, held, lgen, ltok, intent, mode, decided, drainNow, tflag>>

PreNone(c) ==
    /\ ph[c] = "Pre" /\ ~NeedLock(c)
    /\ ph' = [ph EXCEPT ![c] = "Validate"]
    /\ decided' = [decided EXCEPT ![c] = "Decided"]     \* Decided(Vec::new())
    /\ drainNow' = [drainNow EXCEPT ![c] = FALSE]
    /\ UNCHANGED <<qv, lv, held, lgen, ltok, intent, mode, tflag>>

\* lease::lock_shared(14) / lease::lock(14).
LifeWaitShared(c) ==
    /\ ph[c] = "LifeWait" /\ mode[c] = "Shared"
    /\ lifeEx = "none"
    /\ lifeSh' = lifeSh \cup {c}
    /\ ph' = [ph EXCEPT ![c] = "LifeDecide"]
    /\ UNCHANGED <<gateSh, gateEx, lifeEx, latch, rowLk>>
    /\ UNCHANGED <<qv, held, lgen, ltok, intent, mode, decided, drainNow, tflag>>

LifeWaitExcl(c) ==
    /\ ph[c] = "LifeWait" /\ mode[c] = "Excl"
    /\ lifeEx = "none" /\ lifeSh = {}
    /\ lifeEx' = c
    /\ ph' = [ph EXCEPT ![c] = "LifeDecide"]
    /\ UNCHANGED <<gateSh, gateEx, lifeSh, latch, rowLk>>
    /\ UNCHANGED <<qv, held, lgen, ltok, intent, mode, decided, drainNow, tflag>>

\* Fresh terminal flags + DRAINS under the lock (lifecycle.rs acquire, fenced branch).
LifeDecideExcl(c) ==
    /\ ph[c] = "LifeDecide" /\ mode[c] = "Excl"
    /\ tflag' = [tflag EXCEPT ![c] = Flagged(c)]
    /\ decided' = [decided EXCEPT ![c] = "Decided"]
    /\ drainNow' = [drainNow EXCEPT ![c] = Drained(c, Flagged(c))]
    /\ ph' = [ph EXCEPT ![c] = "Validate"]
    /\ UNCHANGED <<qv, lv, held, lgen, ltok, intent, mode>>

\* Shared branch: drains predicted -> Contended (fallback + rollback and retry Exclusive).
LifeContended(c) ==
    /\ ph[c] = "LifeDecide" /\ mode[c] = "Shared"
    /\ Drained(c, Flagged(c))
    /\ Rollback(c)

\* Shared branch: not drainable -> Deferred (settle later under the latch).
LifeDeferred(c) ==
    /\ ph[c] = "LifeDecide" /\ mode[c] = "Shared"
    /\ ~Drained(c, Flagged(c))
    /\ tflag' = [tflag EXCEPT ![c] = Flagged(c)]
    /\ decided' = [decided EXCEPT ![c] = "Deferred"]
    /\ drainNow' = [drainNow EXCEPT ![c] = FALSE]
    /\ ph' = [ph EXCEPT ![c] = "Validate"]
    /\ UNCHANGED <<qv, lv, held, lgen, ltok, intent, mode>>

\* validate_leases: FOR UPDATE on each lease row (waits while another tx holds the row).
ValidatePass(c) ==
    /\ ph[c] = "Validate" /\ Locked(c) /\ Valid(c)
    /\ rowLk' = [i \in Items |-> IF i \in held[c] THEN c ELSE rowLk[i]]
    /\ ph' = [ph EXCEPT ![c] = "Persist"]
    /\ zombie' = (zombie \/ ~(\A i \in held[c] : qlive[i]))
    /\ UNCHANGED <<gateSh, gateEx, lifeSh, lifeEx, latch>>
    /\ UNCHANGED <<qst, qgen, qlive, qtok, wtok, termCnt, swDone, held, lgen, ltok, intent, mode, decided, drainNow, tflag>>

\* StaleLease: error, transaction rolls back, committer abandons its leases.
ValidateFail(c) ==
    /\ ph[c] = "Validate" /\ Locked(c) /\ ~Valid(c)
    /\ Rel(c)
    /\ ph' = [ph EXCEPT ![c] = "Stale"]
    /\ UNCHANGED qv
    /\ UNCHANGED <<held, lgen, ltok, intent, mode, decided, drainNow, tflag>>

\* persist_batch: page/resource effects (not modelled) and queue advance, buffered until COMMIT.
PersistDeferred(c) ==
    /\ ph[c] = "Persist" /\ decided[c] = "Deferred"
    /\ ph' = [ph EXCEPT ![c] = "Settle"]
    /\ UNCHANGED <<qv, lv, held, lgen, ltok, intent, mode, decided, drainNow, tflag>>

PersistDirect(c) ==
    /\ ph[c] = "Persist" /\ decided[c] # "Deferred"
    /\ ph' = [ph EXCEPT ![c] = "Commit"]
    /\ UNCHANGED <<qv, lv, held, lgen, ltok, intent, mode, decided, drainNow, tflag>>

\* Deferred.settle: lease::settle = pg_advisory_xact_lock(14,4); recheck DRAINS with a fresh snapshot.
SettleOK(c) ==
    /\ ph[c] = "Settle" /\ latch = "none"
    /\ ~Drained(c, tflag[c])
    /\ latch' = c
    /\ ph' = [ph EXCEPT ![c] = "Commit"]
    /\ UNCHANGED <<gateSh, gateEx, lifeSh, lifeEx, rowLk>>
    /\ UNCHANGED <<qv, held, lgen, ltok, intent, mode, decided, drainNow, tflag>>

SettleFail(c) ==
    /\ ph[c] = "Settle" /\ latch = "none"
    /\ Drained(c, tflag[c])
    /\ Rollback(c)

\* COMMIT: apply buffered queue effects. A fenced commit runs completion::drain
\* (drainNow) and marks the sweep complete. Kept leases (K) stay with the committer.
Commit(c) ==
    /\ ph[c] = "Commit"
    /\ LET H    == held[c]
           nst  == [i \in Items |-> IF i \in H THEN NewSt(intent[c][i], wtok[i]) ELSE qst[i]]
           ntok == [i \in Items |-> IF i \in H THEN NewTok(intent[c][i], wtok[i], qtok[i]) ELSE qtok[i]]
           keep == {i \in H : nst[i] = 1}
       IN
       /\ qst' = nst
       /\ qtok' = ntok
       /\ qgen' = qgen
       /\ qlive' = [i \in Items |-> IF i \in H THEN NewLive(intent[c][i], wtok[i]) ELSE qlive[i]]
       /\ wtok' = [i \in Items |-> IF i \in H THEN NewWtok(intent[c][i], wtok[i]) ELSE wtok[i]]
       /\ termCnt' = [i \in Items |-> IF i \in H /\ nst[i] = 2 /\ qst[i] # 2
                                       THEN termCnt[i] + 1 ELSE termCnt[i]]
       /\ swDone' = (swDone \/ (decided[c] = "Decided" /\ drainNow[c]))
       /\ zombie' = zombie
       /\ held' = [held EXCEPT ![c] = keep]
       /\ ltok' = [ltok EXCEPT ![c] = [i \in Items |-> IF i \in keep THEN ntok[i] ELSE ltok[c][i]]]
       /\ ph' = [ph EXCEPT ![c] = IF keep = {} THEN "Finished" ELSE "Idle"]
       /\ Rel(c)
       /\ UNCHANGED <<lgen, intent, mode, decided, drainNow, tflag>>

\* Environment: lease expiry (clock passes lease_until). Not fair.
Expire(i) ==
    /\ qst[i] = 1 /\ qlive[i]
    /\ qlive' = [qlive EXCEPT ![i] = FALSE]
    /\ UNCHANGED <<qst, qgen, qtok, wtok, termCnt, swDone, zombie>>
    /\ UNCHANGED lv
    /\ UNCHANGED cv

Step(c) ==
    \/ Claim(c) \/ Start(c)
    \/ GateShared(c) \/ GateExcl(c)
    \/ PreLock(c) \/ PreNone(c)
    \/ LifeWaitShared(c) \/ LifeWaitExcl(c)
    \/ LifeDecideExcl(c) \/ LifeContended(c) \/ LifeDeferred(c)
    \/ ValidatePass(c) \/ ValidateFail(c)
    \/ PersistDeferred(c) \/ PersistDirect(c)
    \/ SettleOK(c) \/ SettleFail(c)
    \/ Commit(c)

\* Terminal stuttering once no committer can act (keeps liveness well-formed).
Stutter ==
    /\ \A c \in Committers : ph[c] \in {"Finished", "Stale", "Unclaimed"}
    /\ UNCHANGED vars

Next == (\E c \in Committers : Step(c)) \/ (\E i \in Items : Expire(i)) \/ Stutter

Fairness == \A c \in Committers : WF_vars(Step(c))

Spec == Init /\ [][Next]_vars /\ Fairness

-------------------------------------------------------------------------------
\* Invariants

TypeOK ==
    /\ qst \in [Items -> 0..2]
    /\ qgen \in [Items -> 0..MaxGen]
    /\ qlive \in [Items -> BOOLEAN]
    /\ qtok \in [Items -> {"none"} \cup Digests]
    /\ wtok \in [Items -> SUBSET Digests]
    /\ termCnt \in [Items -> 0..2]
    /\ swDone \in BOOLEAN
    /\ zombie \in BOOLEAN
    /\ gateSh \in SUBSET Committers
    /\ gateEx \in Holders
    /\ lifeSh \in SUBSET Committers
    /\ lifeEx \in Holders
    /\ latch \in Holders
    /\ rowLk \in [Items -> Holders]
    /\ ph \in [Committers -> Phases]
    /\ held \in [Committers -> SUBSET Items]
    /\ lgen \in [Committers -> [Items -> 0..MaxGen]]
    /\ ltok \in [Committers -> [Items -> {"none"} \cup Digests]]
    /\ intent \in [Committers -> [Items -> Intents \cup {"-"}]]
    /\ mode \in [Committers -> {"Shared", "Excl"}]
    /\ decided \in [Committers -> {"None", "Decided", "Deferred"}]
    /\ drainNow \in [Committers -> BOOLEAN]
    /\ tflag \in [Committers -> SUBSET Items]

\* A sweep is marked complete only when every queue row is committed terminal.
NoPrematureDrain == swDone => \A i \in Items : qst[i] = 2

\* An item is committed terminal at most once.
TermOnce == \A i \in Items : termCnt[i] <= 1

\* No commit passed validation with a lease that is not live on the model clock. This is
\* stricter than the code, which accepts lease_until > observed_at (a commit can pass after
\* wall-clock expiry if the row is not yet reclaimed; generation and token still fence).
NoDeadLeaseWrite == ~zombie

\* Terminal rows are never live (no lease can be validated against them again).
TerminalDead == \A i \in Items : qst[i] = 2 => ~qlive[i]

\* Fencing: at most one non-abandoned committer holds a live lease on an item.
NoDoubleLease ==
    \A i \in Items :
        Cardinality({c \in Committers :
                        /\ i \in held[c]
                        /\ ph[c] \notin {"Finished", "Stale"}
                        /\ lgen[c][i] = qgen[i]
                        /\ qst[i] = 1
                        /\ qlive[i]}) <= 1

\* A committer past validation writes only under its own row lock and a still-current lease.
FencedWrite ==
    \A c \in Committers :
        ph[c] \in {"Persist", "Settle", "Commit"} =>
            \A i \in held[c] :
                /\ rowLk[i] = c
                /\ qst[i] = 1
                /\ qgen[i] = lgen[c][i]
                /\ qtok[i] = ltok[c][i]

\* Lock compatibility: exclusive holders exclude every other holder.
LockExclusion ==
    /\ (gateEx # "none" => gateSh = {})
    /\ (lifeEx # "none" => lifeSh = {})
    /\ (latch # "none" => latch \in Committers)

-------------------------------------------------------------------------------
\* Liveness

AllTerminal == \A i \in Items : qst[i] = 2

\* Once every queue row is terminal, the sweep is eventually drained (a Deferred last
\* commit must be retried Exclusive by settle, which then drains).
EventuallyDrained == [](AllTerminal => <>swDone)

Busy(p) == p \in {"Gate", "Pre", "LifeWait", "LifeDecide", "Validate", "Persist", "Settle", "Commit"}

\* No committer is stuck in the commit protocol (lock waits and retries terminate).
NoLivelock == \A c \in Committers : [](Busy(ph[c]) => <>(~Busy(ph[c])))

=============================================================================
