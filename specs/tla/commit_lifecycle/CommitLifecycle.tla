------------------------- MODULE CommitLifecycle -------------------------
EXTENDS Naturals, FiniteSets, TLC

CONSTANT MaxGen
CONSTANT Topo

Items      == {"i1", "i2"}
Committers == IF Topo = 1 THEN {"c1", "c2", "c3"} ELSE {"c1", "c2"}
Digests    == {"d1", "d2"}
Holders    == Committers \cup {"none"}
Intents    == {"D", "C1", "K1", "C2"}
Phases     == {"Unclaimed", "Idle", "Gate", "Pre", "LifeWait", "LifeDecide",
               "Validate", "Persist", "Settle", "Commit", "Finished", "Stale"}

WantOf(c) ==
    IF c = "c1" THEN (IF Topo = 1 THEN {"i1"} ELSE Items)
    ELSE IF c = "c2" THEN {"i2"}
    ELSE {"i1"}
Want == [c \in Committers |-> WantOf(c)]

Dig(x)     == IF x \in {"C1", "K1"} THEN "d1" ELSE "d2"
IsDone(x)  == x \in {"D", "F"}
IsCont(x)  == x \in {"C1", "C2", "K1", "K2"}
IsKeep(x)  == x \in {"K1", "K2"}

Rep(x, w)   == IsCont(x) /\ Dig(x) \in w
Term(x, w)  == IsDone(x) \/ Rep(x, w)
NewSt(x, w) == IF Term(x, w) THEN 2 ELSE IF IsKeep(x) THEN 1 ELSE 0
NewTok(x, w, old) ==
    IF x = "F" THEN old ELSE IF Term(x, w) THEN "none" ELSE Dig(x)
NewLive(x, w) == IsKeep(x) /\ ~Rep(x, w)
NewWtok(x, w) == IF IsCont(x) /\ ~Rep(x, w) THEN w \cup {Dig(x)} ELSE w

VARIABLES
    qst, qgen, qlive, qtok, wtok, termCnt, swDone, zombie,
    gateSh, gateEx, lifeSh, lifeEx, latch, rowLk,
    ph, held, lgen, ltok, intent, mode, decided, drainNow, tflag

qv == <<qst, qgen, qlive, qtok, wtok, termCnt, swDone, zombie>>
lv == <<gateSh, gateEx, lifeSh, lifeEx, latch, rowLk>>
cv == <<ph, held, lgen, ltok, intent, mode, decided, drainNow, tflag>>
vars == <<qv, lv, cv>>

Flagged(c) == {i \in held[c] : Term(intent[c][i], wtok[i])}
NeedLock(c) == Flagged(c) # {}

Drained(c, T) ==
    /\ T # {}
    /\ \A i \in Items : (i \in T) \/ (i \notin held[c] /\ qst[i] = 2)

Valid(c) ==
    \A i \in held[c] :
        /\ qst[i] \in {1, 2}
        /\ qgen[i] = lgen[c][i]
        /\ qlive[i]
        /\ qtok[i] = ltok[c][i]
Locked(c) == \A i \in held[c] : rowLk[i] \in {"none", c}

Rel(c) ==
    /\ gateSh' = gateSh \ {c}
    /\ gateEx' = IF gateEx = c THEN "none" ELSE gateEx
    /\ lifeSh' = lifeSh \ {c}
    /\ lifeEx' = IF lifeEx = c THEN "none" ELSE lifeEx
    /\ latch' = IF latch = c THEN "none" ELSE latch
    /\ rowLk' = [i \in Items |-> IF rowLk[i] = c THEN "none" ELSE rowLk[i]]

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

PreLock(c) ==
    /\ ph[c] = "Pre" /\ NeedLock(c)
    /\ ph' = [ph EXCEPT ![c] = "LifeWait"]
    /\ UNCHANGED <<qv, lv, held, lgen, ltok, intent, mode, decided, drainNow, tflag>>

PreNone(c) ==
    /\ ph[c] = "Pre" /\ ~NeedLock(c)
    /\ ph' = [ph EXCEPT ![c] = "Validate"]
    /\ decided' = [decided EXCEPT ![c] = "Decided"]
    /\ drainNow' = [drainNow EXCEPT ![c] = FALSE]
    /\ UNCHANGED <<qv, lv, held, lgen, ltok, intent, mode, tflag>>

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

LifeDecideExcl(c) ==
    /\ ph[c] = "LifeDecide" /\ mode[c] = "Excl"
    /\ tflag' = [tflag EXCEPT ![c] = Flagged(c)]
    /\ decided' = [decided EXCEPT ![c] = "Decided"]
    /\ drainNow' = [drainNow EXCEPT ![c] = Drained(c, Flagged(c))]
    /\ ph' = [ph EXCEPT ![c] = "Validate"]
    /\ UNCHANGED <<qv, lv, held, lgen, ltok, intent, mode>>

LifeContended(c) ==
    /\ ph[c] = "LifeDecide" /\ mode[c] = "Shared"
    /\ Drained(c, Flagged(c))
    /\ Rollback(c)

LifeDeferred(c) ==
    /\ ph[c] = "LifeDecide" /\ mode[c] = "Shared"
    /\ ~Drained(c, Flagged(c))
    /\ tflag' = [tflag EXCEPT ![c] = Flagged(c)]
    /\ decided' = [decided EXCEPT ![c] = "Deferred"]
    /\ drainNow' = [drainNow EXCEPT ![c] = FALSE]
    /\ ph' = [ph EXCEPT ![c] = "Validate"]
    /\ UNCHANGED <<qv, lv, held, lgen, ltok, intent, mode>>

ValidatePass(c) ==
    /\ ph[c] = "Validate" /\ Locked(c) /\ Valid(c)
    /\ rowLk' = [i \in Items |-> IF i \in held[c] THEN c ELSE rowLk[i]]
    /\ ph' = [ph EXCEPT ![c] = "Persist"]
    /\ zombie' = (zombie \/ ~(\A i \in held[c] : qlive[i]))
    /\ UNCHANGED <<gateSh, gateEx, lifeSh, lifeEx, latch>>
    /\ UNCHANGED <<qst, qgen, qlive, qtok, wtok, termCnt, swDone, held, lgen, ltok, intent, mode, decided, drainNow, tflag>>

ValidateFail(c) ==
    /\ ph[c] = "Validate" /\ Locked(c) /\ ~Valid(c)
    /\ Rel(c)
    /\ ph' = [ph EXCEPT ![c] = "Stale"]
    /\ UNCHANGED qv
    /\ UNCHANGED <<held, lgen, ltok, intent, mode, decided, drainNow, tflag>>

PersistDeferred(c) ==
    /\ ph[c] = "Persist" /\ decided[c] = "Deferred"
    /\ ph' = [ph EXCEPT ![c] = "Settle"]
    /\ UNCHANGED <<qv, lv, held, lgen, ltok, intent, mode, decided, drainNow, tflag>>

PersistDirect(c) ==
    /\ ph[c] = "Persist" /\ decided[c] # "Deferred"
    /\ ph' = [ph EXCEPT ![c] = "Commit"]
    /\ UNCHANGED <<qv, lv, held, lgen, ltok, intent, mode, decided, drainNow, tflag>>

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

Stutter ==
    /\ \A c \in Committers : ph[c] \in {"Finished", "Stale", "Unclaimed"}
    /\ UNCHANGED vars

Next == (\E c \in Committers : Step(c)) \/ (\E i \in Items : Expire(i)) \/ Stutter

Fairness == \A c \in Committers : WF_vars(Step(c))

Spec == Init /\ [][Next]_vars /\ Fairness

-------------------------------------------------------------------------------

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

NoPrematureDrain == swDone => \A i \in Items : qst[i] = 2

TermOnce == \A i \in Items : termCnt[i] <= 1

NoDeadLeaseWrite == ~zombie

TerminalDead == \A i \in Items : qst[i] = 2 => ~qlive[i]

NoDoubleLease ==
    \A i \in Items :
        Cardinality({c \in Committers :
                        /\ i \in held[c]
                        /\ ph[c] \notin {"Finished", "Stale"}
                        /\ lgen[c][i] = qgen[i]
                        /\ qst[i] = 1
                        /\ qlive[i]}) <= 1

FencedWrite ==
    \A c \in Committers :
        ph[c] \in {"Persist", "Settle", "Commit"} =>
            \A i \in held[c] :
                /\ rowLk[i] = c
                /\ qst[i] = 1
                /\ qgen[i] = lgen[c][i]
                /\ qtok[i] = ltok[c][i]

LockExclusion ==
    /\ (gateEx # "none" => gateSh = {})
    /\ (lifeEx # "none" => lifeSh = {})
    /\ (latch # "none" => latch \in Committers)

-------------------------------------------------------------------------------

AllTerminal == \A i \in Items : qst[i] = 2

EventuallyDrained == [](AllTerminal => <>swDone)

Busy(p) == p \in {"Gate", "Pre", "LifeWait", "LifeDecide", "Validate", "Persist", "Settle", "Commit"}

NoLivelock == \A c \in Committers : [](Busy(ph[c]) => <>(~Busy(ph[c])))

=============================================================================
