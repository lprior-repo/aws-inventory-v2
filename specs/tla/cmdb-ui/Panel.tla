---- MODULE Panel ----
\* Investigation panel (InvestigationPanel) <-> InvestigationReader thread.
\*
\* Rust (aws-inventory-v2 @ rev 6):
\*   investigate.rs:330    PanelState {Empty, Loading, Ready, Missing, Oversized, Failed}
\*   investigate.rs:409    reload(): generation += 1, state := Loading, request_read
\*   investigate.rs:530    ensure_reader(): start reader only if reader is None
\*   investigate.rs:536    request_read(): watch send_replace(latest request)
\*   investigate.rs:432    poll(): drain events, apply only if event.generation == generation
\*   investigate/worker.rs watch::channel = latest-only slot (superseded requests coalesce)
\*                         run(): changed().await, borrow_and_update, select! supersede
\*                         events: mpsc::Sender in thread, Receiver in panel
\*
\* Abstractions: the detail read is one step (RFinish); the watch slot is `slot`;
\* `cur` is the request the reader is serving. A reader panic (RPanic) drops the
\* event Sender without publishing; the panel only learns it via Disconnected.
\*
\* Fix modeled (default, BUG_NO_DISCONNECT = FALSE): poll detects a dead reader
\* once its queue is drained, moves a Loading panel to Failed and discards the
\* reader so the next reload starts a fresh one.

EXTENDS Naturals, Sequences, TLC

CONSTANTS
    MaxGen,            \* bound on reloads
    MaxPanic,          \* bound on reader panics
    BUG_NO_DISCONNECT, \* TRUE: poll never notices a dead reader
    BUG_NO_GEN_FILTER  \* TRUE: poll applies events whose generation is stale

ASSUME MaxGen \in Nat \ {0} /\ MaxPanic \in Nat
ASSUME BUG_NO_DISCONNECT \in BOOLEAN /\ BUG_NO_GEN_FILTER \in BOOLEAN

NONE == 0

VARIABLES
    pgen,     \* panel generation
    state,    \* "Empty" | "Loading" | "Ready" | "Failed"
    rExists,  \* panel holds a reader handle
    rAlive,   \* reader thread running
    slot,     \* watch slot: pending request generation or NONE
    cur,      \* request generation being served or NONE
    queue,    \* event channel: sequence of generations (terminal events)
    panics,   \* reader panics so far
    stale     \* history: an event for a superseded generation was applied

vars == <<pgen, state, rExists, rAlive, slot, cur, queue, panics, stale>>

\* Event filter: a poll applies an event only if it belongs to the current generation.
\* BUG_NO_GEN_FILTER models a panel that applies every event it receives.
Accepts(g) == BUG_NO_GEN_FILTER \/ g = pgen

Init ==
    /\ pgen = 0 /\ state = "Empty"
    /\ rExists = FALSE /\ rAlive = FALSE
    /\ slot = NONE /\ cur = NONE /\ queue = <<>>
    /\ panics = 0 /\ stale = FALSE

\* reload(): new generation, Loading, reader started on first use (ensure_reader),
\* watch slot replaced by the latest request.
PReload ==
    /\ pgen < MaxGen
    /\ pgen' = pgen + 1
    /\ state' = "Loading"
    /\ rExists' = TRUE
    /\ rAlive' = (IF rExists THEN rAlive ELSE TRUE)
    /\ slot' = pgen + 1
    /\ UNCHANGED <<cur, queue, panics, stale>>

\* Reader takes the latest request. If it was serving an older one, that one is
\* superseded without any event (select! changed branch -> continue 'request).
RTake ==
    /\ rAlive /\ slot /= NONE
    /\ cur' = slot
    /\ slot' = NONE
    /\ UNCHANGED <<pgen, state, rExists, rAlive, queue, panics, stale>>

\* Detail read completes: exactly one terminal event for the served request.
RFinish ==
    /\ rAlive /\ cur /= NONE
    /\ queue' = Append(queue, cur)
    /\ cur' = NONE
    /\ UNCHANGED <<pgen, state, rExists, rAlive, slot, panics, stale>>

\* Reader thread panics: the sender drops, nothing is published, the slot and
\* the in-flight request are lost with the thread.
RPanic ==
    /\ rAlive /\ panics < MaxPanic
    /\ rAlive' = FALSE
    /\ cur' = NONE
    /\ panics' = panics + 1
    /\ UNCHANGED <<pgen, state, rExists, slot, queue, stale>>

\* poll(): one event from the channel. Generation filter: only the current
\* generation may change state. BUG_NO_GEN_FILTER applies any event.
PApply ==
    /\ queue /= <<>>
    /\ queue' = Tail(queue)
    /\ state' = IF Accepts(Head(queue)) /\ state = "Loading" THEN "Ready" ELSE state
    /\ stale' = (stale \/ (~(Head(queue) = pgen) /\ Accepts(Head(queue)) /\ state = "Loading"))
    /\ UNCHANGED <<pgen, rExists, rAlive, slot, cur, panics>>

\* poll(): the event channel is empty and its sender is gone. The panel drops the
\* dead reader; a Loading panel reports Failed so the user sees the error.
PDisconnect ==
    /\ ~BUG_NO_DISCONNECT
    /\ rExists /\ ~rAlive /\ queue = <<>>
    /\ rExists' = FALSE
    /\ state' = IF state = "Loading" THEN "Failed" ELSE state
    /\ slot' = NONE
    /\ UNCHANGED <<pgen, rAlive, cur, queue, panics, stale>>

\* Terminal stutter: every generation is answered and nothing is in flight.
Halt ==
    /\ pgen = MaxGen /\ slot = NONE /\ cur = NONE /\ queue = <<>>
    /\ ~(rExists /\ ~rAlive)
    /\ UNCHANGED vars

Next ==
    \/ PReload \/ RTake \/ RFinish \/ RPanic \/ PApply \/ PDisconnect \/ Halt

\* Fairness: the reader keeps serving and the panel keeps polling while alive.
\* RPanic and PReload are environment/user actions and are not fair.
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

\* An event for a superseded generation never changes the panel.
NoStaleApply == ~stale

\* A live reader is always attached to the panel.
ReaderAttached == rAlive => rExists

\* A Loading panel with a dead reader and no queued events is never left alone.
NoStuckLoading == [](state = "Loading" => <>(state /= "Loading"))

====
