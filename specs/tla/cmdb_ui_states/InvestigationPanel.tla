---- MODULE InvestigationPanel ----
(***************************************************************************
Model of the investigation record panel.

Current source: crates/cmdb-ui/src/investigate.rs (state transitions) and investigate/ui.rs (DSL)
  PanelState enum                              investigate.rs
  InvestigationPanel fields                    investigate.rs
  set_database_url (reload on change)          investigate.rs
  set_resource (reload on change)              investigate.rs
  reload (generation bump, state, request)     investigate.rs
  poll (generation-gated event handling)       investigate.rs
      Cleared, Loaded, Missing, Failed, and stale-generation branches in poll
  request_read (ensure_reader, Loading)        investigate.rs
Reader source: crates/cmdb-ui/src/investigate/worker.rs (worker protocol)
  ReaderEvent enum                             worker.rs:21-
  InvestigationReader::start (spawn Result)    worker.rs:45-57
  request (watch::send_replace: latest wins)   worker.rs:59-68
  drain                                        worker.rs:70-72
  run(): runtime build failure -> Stopped; select! on receiver.changed()
                                               worker.rs:150-303
  publish                                      worker.rs:305-309

DeathMode "startup" models the current failure paths: reader creation can
fail synchronously, or a started reader can publish an unversioned Stop
before accepting requests. Poll consumes Stop from the current reader,
clears that reader, and reports failure only if a node is selected. A later
reload can try again. An unexpected thread panic/disconnect is handled by
the code but is not represented as a separate transition here.

Historical DeathMode values preserve two pre-fix failure traces; they are not
reachable through the current startup API:
  "gen0"   : tokio runtime build fails inside the thread; it publishes
             Failed{generation: 0} and exits (worker.rs run(), first branch).
  "silent" : thread spawn fails (spawn(...).ok() -> join = None); nothing ever
             runs and nothing is published.
  "healthy": no reader failure. Historical line citations above.
***************************************************************************)
EXTENDS Naturals

CONSTANTS
  MaxGen,     \* bound on reloads (generation values are 0..MaxGen; wrapping_add not modelled)
  DeathMode   \* "healthy" | "gen0" | "silent" | "startup"

ASSUME MaxGen \in Nat /\ MaxGen >= 1 /\ DeathMode \in {"healthy", "gen0", "silent", "startup"}

Nodes == {"none", "n1", "n2"}          \* node: None or two GraphNodes
URLs  == {"none", "u1", "u2"}          \* database_url: None or two URLs
Kinds == {"Cleared", "LoadedV", "LoadedO", "Missing", "Failed", "Stopped"}
  \* LoadedV = Loaded with value Some (Ready); LoadedO = value None (Oversized)

Job == [live : BOOLEAN, gen : 0..MaxGen, url : URLs, node : Nodes]
NoJob == [live |-> FALSE, gen |-> 0, url |-> "none", node |-> "none"]
Ev == [kind : Kinds, gen : 0..MaxGen, node : Nodes]

VARIABLES
  state,      \* PanelState tag: Empty | Loading | Ready | Missing | Oversized | Failed
  node,       \* self.node (Option<GraphNode>)
  url,        \* self.database_url
  gen,        \* self.generation
  hasRec,     \* self.record.is_some()
  recNode,    \* record.node (valid when hasRec)
  recValue,   \* record.value.is_some() (valid when hasRec)
  pending,    \* watch channel: the latest Request (live = FALSE when none was ever sent)
  working,    \* worker job being processed (live = FALSE when idle)
  reader,     \* "none" (not started) | "failing" (runtime will fail) | "alive" | "dead"
  events      \* ReaderEvent values published, not yet drained by poll()

vars == <<state, node, url, gen, hasRec, recNode, recValue, pending, working, reader, events>>

(* Which events a worker job can publish (worker.rs run()):
   node None -> Cleared; url None -> Failed("not configured");
   otherwise the open/detail/field pipeline ends in Loaded (value or too large),
   Missing, or Failed. *)
KindsFor(j) ==
  IF j.node = "none" THEN {"Cleared"}
  ELSE IF j.url = "none" THEN {"Failed"}
  ELSE {"LoadedV", "LoadedO", "Missing", "Failed"}

ReaderStart(r) ==
  IF r # "none" THEN r
  ELSE IF DeathMode = "gen0" THEN "failing"
  ELSE IF DeathMode = "silent" THEN "dead"
  ELSE "alive"

(* reload(): investigate.rs, with request_read (536-551) *)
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

(* set_database_url, investigate.rs: reload only on change *)
SetUrl(u) == /\ u # url /\ ReloadWith(node, u)

(* set_resource, investigate.rs: reload only on change *)
SetResource(n) == /\ n # node /\ ReloadWith(n, url)

(* worker run(): picks up the newest request; a newer one replaces (cancels) the
   running one (select! on receiver.changed()). worker.rs:150-300 *)
TakeLatest ==
  /\ reader = "alive" /\ pending.live
  /\ working' = pending
  /\ pending' = NoJob
  /\ UNCHANGED <<state, node, url, gen, hasRec, recNode, recValue, reader, events>>

(* A job publishes its result. Also possible after a newer request arrived,
   because tokio::select! may pick the completed branch (worker.rs ~180-300). *)
Complete ==
  /\ reader = "alive" /\ working.live
  /\ \E k \in KindsFor(working) :
       events' = events \cup {[kind |-> k, gen |-> working.gen, node |-> working.node]}
  /\ working' = NoJob
  /\ UNCHANGED <<state, node, url, gen, hasRec, recNode, recValue, pending, reader>>

(* DeathMode "gen0": runtime build fails; publish(Failed{generation: 0}); thread exits.
   worker.rs run() first branch. The UI never accepts generation 0 (see poll). *)
RuntimeFail ==
  /\ reader = "failing"
  /\ reader' = "dead"
  /\ events' = events \cup {[kind |-> IF DeathMode = "startup" THEN "Stopped" ELSE "Failed",
                         gen |-> 0, node |-> "none"]}
  /\ UNCHANGED <<state, node, url, gen, hasRec, recNode, recValue, pending, working>>

(* poll(): investigate.rs. Events whose generation is not current are ignored. *)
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
     THEN UNCHANGED <<state, hasRec, recNode, recValue>>           \* 481: stale, ignored
     ELSE IF e.kind = "Cleared" THEN                               \* 440-443
       /\ state' = "Empty" /\ hasRec' = FALSE
       /\ UNCHANGED <<recNode, recValue>>
     ELSE IF e.kind = "LoadedV" THEN                               \* 444-463, value Some
       /\ state' = "Ready" /\ hasRec' = TRUE
       /\ recNode' = e.node /\ recValue' = TRUE
     ELSE IF e.kind = "LoadedO" THEN                               \* 444-463, value None
       /\ state' = "Oversized" /\ hasRec' = TRUE
       /\ recNode' = e.node /\ recValue' = FALSE
     ELSE IF e.kind = "Missing" THEN                               \* 464-471
       /\ state' = "Missing" /\ hasRec' = FALSE
       /\ UNCHANGED <<recNode, recValue>>
     ELSE                                                          \* 472-480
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
(* Invariants *)

TypeOK ==
  /\ state \in {"Empty", "Loading", "Ready", "Missing", "Oversized", "Failed"}
  /\ node \in Nodes /\ url \in URLs /\ gen \in 0..MaxGen
  /\ hasRec \in BOOLEAN /\ recNode \in Nodes /\ recValue \in BOOLEAN
  /\ pending \in Job /\ working \in Job
  /\ reader \in {"none", "failing", "alive", "dead"}
  /\ events \subseteq Ev

\* A record is shown only for the current selection (a stale record never shows)
RecordMatchesSelection == hasRec => recNode = node

\* A record is held exactly in the two states that show one
RecordIffShown == hasRec <=> (state \in {"Ready", "Oversized"})

ReadyHasValue == (state = "Ready") => (hasRec /\ recValue)
OversizedHasNoValue == (state = "Oversized") => (hasRec /\ ~recValue)

\* Empty <=> no node selected; every other state other than Empty has a node
EmptyOnlyWithoutNode == (state = "Empty") => (node = "none")
NodeWhenNonEmpty == (state \in {"Loading", "Missing", "Failed", "Ready", "Oversized"}) => (node # "none")

\* Events of the current generation always describe the current node
CurrentEventsMatchNode == \A e \in events : (e.gen = gen) => (e.node = node)

\* Liveness under weak fairness: Loading always eventually resolves.
\* Expected to FAIL when DeathMode # "healthy" (reader is dead, nothing answers).
StoppedIsCurrentReader ==
  \A e \in events : e.kind = "Stopped" =>
    (reader = "dead" /\ ~working.live /\ events = {e})

LiveLoading == [](state = "Loading" => <>(state /= "Loading"))

=============================================================================
