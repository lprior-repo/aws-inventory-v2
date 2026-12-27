---- MODULE Panel ----

EXTENDS Naturals, Sequences, TLC

CONSTANTS
    MaxGen,
    MaxPanic,
    BUG_NO_DISCONNECT,
    BUG_NO_GEN_FILTER

ASSUME MaxGen \in Nat \ {0} /\ MaxPanic \in Nat
ASSUME BUG_NO_DISCONNECT \in BOOLEAN /\ BUG_NO_GEN_FILTER \in BOOLEAN

NONE == 0

VARIABLES
    pgen,
    state,
    rExists,
    rAlive,
    slot,
    cur,
    queue,
    panics,
    stale

vars == <<pgen, state, rExists, rAlive, slot, cur, queue, panics, stale>>

Accepts(g) == BUG_NO_GEN_FILTER \/ g = pgen

Init ==
    /\ pgen = 0 /\ state = "Empty"
    /\ rExists = FALSE /\ rAlive = FALSE
    /\ slot = NONE /\ cur = NONE /\ queue = <<>>
    /\ panics = 0 /\ stale = FALSE

PReload ==
    /\ pgen < MaxGen
    /\ pgen' = pgen + 1
    /\ state' = "Loading"
    /\ rExists' = TRUE
    /\ rAlive' = (IF rExists THEN rAlive ELSE TRUE)
    /\ slot' = pgen + 1
    /\ UNCHANGED <<cur, queue, panics, stale>>

RTake ==
    /\ rAlive /\ slot /= NONE
    /\ cur' = slot
    /\ slot' = NONE
    /\ UNCHANGED <<pgen, state, rExists, rAlive, queue, panics, stale>>

RFinish ==
    /\ rAlive /\ cur /= NONE
    /\ queue' = Append(queue, cur)
    /\ cur' = NONE
    /\ UNCHANGED <<pgen, state, rExists, rAlive, slot, panics, stale>>

RPanic ==
    /\ rAlive /\ panics < MaxPanic
    /\ rAlive' = FALSE
    /\ cur' = NONE
    /\ panics' = panics + 1
    /\ UNCHANGED <<pgen, state, rExists, slot, queue, stale>>

PApply ==
    /\ queue /= <<>>
    /\ queue' = Tail(queue)
    /\ state' = IF Accepts(Head(queue)) /\ state = "Loading" THEN "Ready" ELSE state
    /\ stale' = (stale \/ (~(Head(queue) = pgen) /\ Accepts(Head(queue)) /\ state = "Loading"))
    /\ UNCHANGED <<pgen, rExists, rAlive, slot, cur, panics>>

PDisconnect ==
    /\ ~BUG_NO_DISCONNECT
    /\ rExists /\ ~rAlive /\ queue = <<>>
    /\ rExists' = FALSE
    /\ state' = IF state = "Loading" THEN "Failed" ELSE state
    /\ slot' = NONE
    /\ UNCHANGED <<pgen, rAlive, cur, queue, panics, stale>>

Halt ==
    /\ pgen = MaxGen /\ slot = NONE /\ cur = NONE /\ queue = <<>>
    /\ ~(rExists /\ ~rAlive)
    /\ UNCHANGED vars

Next ==
    \/ PReload \/ RTake \/ RFinish \/ RPanic \/ PApply \/ PDisconnect \/ Halt

Spec == Init /\ [][Next]_vars
    /\ WF_vars(RTake) /\ WF_vars(RFinish) /\ WF_vars(PApply) /\ WF_vars(PDisconnect)

TypeOK ==
    /\ pgen \in 0..MaxGen
    /\ state \in {"Empty", "Loading", "Ready", "Failed"}
    /\ rExists \in BOOLEAN /\ rAlive \in BOOLEAN
    /\ slot \in 0..MaxGen /\ cur \in 0..MaxGen
    /\ queue \in Seq(0..MaxGen)
    /\ panics \in 0..MaxPanic
    /\ stale \in BOOLEAN

NoStaleApply == ~stale

ReaderAttached == rAlive => rExists

NoStuckLoading == [](state = "Loading" => <>(state /= "Loading"))

====
