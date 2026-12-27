---- MODULE InvestigationPanel ----
EXTENDS Naturals

CONSTANTS
  MaxGen,
  DeathMode

ASSUME MaxGen \in Nat /\ MaxGen >= 1 /\ DeathMode \in {"healthy", "gen0", "silent", "startup"}

Nodes == {"none", "n1", "n2"}
URLs  == {"none", "u1", "u2"}
Kinds == {"Cleared", "LoadedV", "LoadedO", "Missing", "Failed", "Stopped"}

Job == [live : BOOLEAN, gen : 0..MaxGen, url : URLs, node : Nodes]
NoJob == [live |-> FALSE, gen |-> 0, url |-> "none", node |-> "none"]
Ev == [kind : Kinds, gen : 0..MaxGen, node : Nodes]

VARIABLES
  state,
  node,
  url,
  gen,
  hasRec,
  recNode,
  recValue,
  pending,
  working,
  reader,
  events

vars == <<state, node, url, gen, hasRec, recNode, recValue, pending, working, reader, events>>

KindsFor(j) ==
  IF j.node = "none" THEN {"Cleared"}
  ELSE IF j.url = "none" THEN {"Failed"}
  ELSE {"LoadedV", "LoadedO", "Missing", "Failed"}

ReaderStart(r) ==
  IF r # "none" THEN r
  ELSE IF DeathMode = "gen0" THEN "failing"
  ELSE IF DeathMode = "silent" THEN "dead"
  ELSE "alive"

ReloadWith(n, u) ==
  /\ gen < MaxGen
  /\ gen' = gen + 1
  /\ node' = n /\ url' = u
  /\ hasRec' = FALSE
  /\ \E r \in IF DeathMode = "startup" /\ reader = "none"
                 THEN {"alive", "failing", "spawn-error"}
                 ELSE {ReaderStart(reader)} :
       /\ state' = IF n = "none" THEN "Empty"
                    ELSE IF r = "spawn-error" THEN "Failed" ELSE "Loading"
       /\ pending' = IF r = "spawn-error" THEN NoJob
                      ELSE [live |-> TRUE, gen |-> gen + 1, url |-> u, node |-> n]
       /\ reader' = IF r = "spawn-error" THEN "none" ELSE r
  /\ UNCHANGED <<recNode, recValue, working, events>>

SetUrl(u) == /\ u # url /\ ReloadWith(node, u)

SetResource(n) == /\ n # node /\ ReloadWith(n, url)

TakeLatest ==
  /\ reader = "alive" /\ pending.live
  /\ working' = pending
  /\ pending' = NoJob
  /\ UNCHANGED <<state, node, url, gen, hasRec, recNode, recValue, reader, events>>

Complete ==
  /\ reader = "alive" /\ working.live
  /\ \E k \in KindsFor(working) :
       events' = events \cup {[kind |-> k, gen |-> working.gen, node |-> working.node]}
  /\ working' = NoJob
  /\ UNCHANGED <<state, node, url, gen, hasRec, recNode, recValue, pending, reader>>

RuntimeFail ==
  /\ reader = "failing"
  /\ reader' = "dead"
  /\ events' = events \cup {[kind |-> IF DeathMode = "startup" THEN "Stopped" ELSE "Failed",
                         gen |-> 0, node |-> "none"]}
  /\ UNCHANGED <<state, node, url, gen, hasRec, recNode, recValue, pending, working>>

PollStop(e) ==
  /\ e \in events /\ e.kind = "Stopped"
  /\ reader = "dead"
  /\ events' = {}
  /\ reader' = "none" /\ pending' = NoJob /\ working' = NoJob
  /\ state' = IF node = "none" THEN "Empty" ELSE "Failed"
  /\ hasRec' = FALSE
  /\ UNCHANGED <<node, url, gen, recNode, recValue>>

Poll(e) ==
  /\ e \in events /\ e.kind # "Stopped"
  /\ events' = events \ {e}
   /\ IF e.gen # gen
     THEN UNCHANGED <<state, hasRec, recNode, recValue>>
     ELSE IF e.kind = "Cleared" THEN
       /\ state' = "Empty" /\ hasRec' = FALSE
       /\ UNCHANGED <<recNode, recValue>>
     ELSE IF e.kind = "LoadedV" THEN
       /\ state' = "Ready" /\ hasRec' = TRUE
       /\ recNode' = e.node /\ recValue' = TRUE
     ELSE IF e.kind = "LoadedO" THEN
       /\ state' = "Oversized" /\ hasRec' = TRUE
       /\ recNode' = e.node /\ recValue' = FALSE
     ELSE IF e.kind = "Missing" THEN
       /\ state' = "Missing" /\ hasRec' = FALSE
       /\ UNCHANGED <<recNode, recValue>>
     ELSE
       /\ state' = "Failed" /\ hasRec' = FALSE
       /\ UNCHANGED <<recNode, recValue>>
  /\ UNCHANGED <<node, url, gen, pending, working, reader>>

Init ==
  /\ state = "Empty" /\ node = "none" /\ url = "none" /\ gen = 0
  /\ hasRec = FALSE /\ recNode = "none" /\ recValue = FALSE
  /\ pending = NoJob /\ working = NoJob
  /\ reader = "none" /\ events = {}

Next ==
  \/ \E u \in URLs : SetUrl(u)
  \/ \E n \in Nodes : SetResource(n)
  \/ TakeLatest
  \/ Complete
  \/ RuntimeFail
  \/ \E e \in events : Poll(e) \/ PollStop(e)

Spec == Init /\ [][Next]_vars
          /\ WF_vars(TakeLatest) /\ WF_vars(Complete) /\ WF_vars(\E e \in events : Poll(e) \/ PollStop(e))
          /\ (DeathMode = "startup" => WF_vars(RuntimeFail))

-----------------------------------------------------------------------------

TypeOK ==
  /\ state \in {"Empty", "Loading", "Ready", "Missing", "Oversized", "Failed"}
  /\ node \in Nodes /\ url \in URLs /\ gen \in 0..MaxGen
  /\ hasRec \in BOOLEAN /\ recNode \in Nodes /\ recValue \in BOOLEAN
  /\ pending \in Job /\ working \in Job
  /\ reader \in {"none", "failing", "alive", "dead"}
  /\ events \subseteq Ev

RecordMatchesSelection == hasRec => recNode = node

RecordIffShown == hasRec <=> (state \in {"Ready", "Oversized"})

ReadyHasValue == (state = "Ready") => (hasRec /\ recValue)
OversizedHasNoValue == (state = "Oversized") => (hasRec /\ ~recValue)

EmptyOnlyWithoutNode == (state = "Empty") => (node = "none")
NodeWhenNonEmpty == (state \in {"Loading", "Missing", "Failed", "Ready", "Oversized"}) => (node # "none")

CurrentEventsMatchNode == \A e \in events : (e.gen = gen) => (e.node = node)

StoppedIsCurrentReader ==
  \A e \in events : e.kind = "Stopped" =>
    (reader = "dead" /\ ~working.live /\ events = {e})

LiveLoading == [](state = "Loading" => <>(state /= "Loading"))

=============================================================================
