---- MODULE OperationsPanel ----
(***************************************************************************
Model of the Operations panel in crates/cmdb-ui/src/operations.rs.

  OperationsState enum                     operations.rs:404-410
  Command / ResultEvent                    operations.rs:412-424
  worker thread, sync_channel(1) x2        operations.rs:433-470 (start)
  worker.refresh (try_send, Full -> Err)   operations.rs:472-483
  try_result / Drop (Stop)                 operations.rs:485-491, 498-508
  panel fields                             operations.rs:510-536
  set_database                             operations.rs:539-558
  activate                                 operations.rs:560-565
  refresh (coalescing, ids)                operations.rs:570-612
  set_view                                 operations.rs:662-668
  drain_worker                             operations.rs:670-687
  apply_result (stale-id check)            operations.rs:689-709
  status_text / sync                       operations.rs:711-748

Both channels are sync_channel(1) (operations.rs:434-435). The command channel
has one buffer slot, modelled as `buf`. The results channel has one slot,
modelled as the set `results`, which holds at most one element. The worker
blocks on send while that slot is full (WorkerFinish is disabled until the
panel drains it), or drops the result if the panel has been dropped.
***************************************************************************)
EXTENDS Naturals, FiniteSets

CONSTANTS
  MaxReq,   \* request ids are 1..MaxReq; Rust's checked_add saturation is modelled at MaxReq
  MaxUser,  \* bound on user-initiated events (keeps the state space finite)
  Fixed     \* FALSE = the Rust code as written. TRUE = queue-full replaces the buffered command.

ASSUME MaxReq \in Nat /\ MaxReq >= 1 /\ MaxUser \in Nat /\ Fixed \in BOOLEAN

Targets == {"none", "A", "B"}   \* "none" = database_target None; A/B = two configured URLs
Views   == {"V1", "V2"}         \* V1 = default QueueView (FailedOrPartial), V2 = another filter

\* Records only (no mixed string/record variables: TLC cannot fingerprint those).
\* req = 0 is the "none / idle / no report" sentinel.
Cmd == [req : 0..MaxReq, tgt : {"A", "B"}, view : Views]
Res == [req : 1..MaxReq, tgt : {"A", "B"}, view : Views, ok : BOOLEAN]
Rpt == [req : 0..MaxReq, tgt : {"A", "B"}, view : Views]
NoCmd == [req |-> 0, tgt |-> "A", view |-> "V1"]
NoRpt == [req |-> 0, tgt |-> "A", view |-> "V1"]

VARIABLES
  st,           \* OperationsState tag: "Unconfigured" | "Loading" | "Ready" | "Error"
  tgt,          \* database_target ("none" = None)
  active,       \* self.active
  loaded,       \* self.loaded
  loading,      \* self.loading
  nextReq,      \* self.next_request (last id issued)
  inFlight,     \* self.in_flight (0 = None)
  refreshAfter, \* self.refresh_after_current
  qv,           \* self.queue_view
  rpt,          \* self.report (req = 0 means None)
  stopped,      \* Drop ran: Command::Stop sent, results channel dropped
  users,        \* user-initiated events so far (bounded by MaxUser)
  refused,      \* ghost: a refresh was refused with "already queued"
  buf,          \* command channel buffer slot (req = 0 means empty)
  running,      \* command the worker thread is executing (req = 0 means idle)
  results       \* results delivered to the panel and not yet drained

panel == <<st, tgt, active, loaded, loading, nextReq, inFlight, refreshAfter,
           qv, rpt, stopped, users, refused>>
vars  == <<panel, buf, running, results>>

(* refresh() from operations.rs:570-612, parameterised by the values it reads
   (target, view, loading, loaded, in_flight, refresh_after) because callers
   sometimes update those first (apply_result, set_database). It assigns every
   variable it may touch. *)
Refresh(t, v, ld, lo, ifl, ra) ==
  IF t = "none" THEN
    \* 574-576: no target -> Error, loading=false, loaded=true
    /\ st' = "Error" /\ loading' = FALSE /\ loaded' = TRUE
    /\ inFlight' = ifl /\ refreshAfter' = ra
    /\ nextReq' = nextReq /\ buf' = buf /\ refused' = refused
  ELSE IF ld THEN
    \* 578-582: coalesce: discard the running result, reload when it lands
    /\ st' = "Loading" /\ loading' = ld /\ loaded' = lo
    /\ inFlight' = ifl /\ refreshAfter' = TRUE
    /\ nextReq' = nextReq /\ buf' = buf /\ refused' = refused
  ELSE IF nextReq = MaxReq THEN
    \* 584-588: checked_add saturated -> Error
    /\ st' = "Error" /\ loading' = ld /\ loaded' = lo
    /\ inFlight' = ifl /\ refreshAfter' = ra
    /\ nextReq' = nextReq /\ buf' = buf /\ refused' = refused
  ELSE LET r == nextReq + 1
           c == [req |-> r, tgt |-> t, view |-> v]
       IN
       /\ nextReq' = r
       /\ IF buf.req # 0 /\ ~Fixed
          THEN
            \* 606-609: worker.refresh -> TrySendError::Full -> Error, loaded=true
            /\ st' = "Error" /\ loading' = ld /\ loaded' = TRUE
            /\ inFlight' = ifl /\ refreshAfter' = ra
            /\ buf' = buf /\ refused' = TRUE
          ELSE
            \* 597-605: request sent. (Fixed: a queued command is replaced by this one.)
            /\ st' = "Loading" /\ loading' = TRUE /\ loaded' = lo
            /\ inFlight' = r /\ refreshAfter' = ra
            /\ buf' = c
            /\ refused' = refused

(* set_database, operations.rs:539-558 (early return if unchanged: guard t # tgt) *)
SetDatabase(t) ==
  /\ ~stopped /\ users < MaxUser /\ t # tgt
  /\ users' = users + 1
  /\ tgt' = t
  /\ rpt' = NoRpt
  /\ IF active
     THEN Refresh(t, qv, FALSE, FALSE, 0, FALSE)
     ELSE
       /\ st' = IF t = "none" THEN "Error" ELSE "Unconfigured"
       /\ loading' = FALSE /\ loaded' = FALSE
       /\ inFlight' = 0 /\ refreshAfter' = FALSE
       /\ nextReq' = nextReq /\ buf' = buf /\ refused' = refused
  /\ UNCHANGED <<active, qv, stopped, running, results>>

(* activate, operations.rs:560-565 (not a user event; no budget charge) *)
Activate ==
  /\ ~stopped
  /\ active' = TRUE
  /\ IF ~loaded /\ ~loading
     THEN Refresh(tgt, qv, loading, loaded, inFlight, refreshAfter)
     ELSE UNCHANGED <<st, loading, loaded, inFlight, refreshAfter, nextReq, buf, refused>>
  /\ UNCHANGED <<tgt, qv, rpt, stopped, users, running, results>>

(* Refresh button, operations.rs:620-623 *)
ClickRefresh ==
  /\ ~stopped /\ users < MaxUser
  /\ users' = users + 1
  /\ Refresh(tgt, qv, loading, loaded, inFlight, refreshAfter)
  /\ UNCHANGED <<tgt, active, qv, rpt, stopped, running, results>>

(* Outcome/search change, operations.rs:624-646, 662-668 (early return if unchanged) *)
SetView(v) ==
  /\ ~stopped /\ users < MaxUser /\ v # qv
  /\ users' = users + 1
  /\ qv' = v
  /\ Refresh(tgt, v, loading, loaded, inFlight, refreshAfter)
  /\ UNCHANGED <<tgt, active, rpt, stopped, running, results>>

(* Worker thread: take the buffered command (operations.rs:438-446) *)
WorkerTake ==
  /\ running.req = 0 /\ buf.req # 0
  /\ running' = buf
  /\ buf' = NoCmd
  /\ UNCHANGED <<panel, results>>

(* Worker thread: finish a load (operations.rs:447-462). The outcome (Ok or Err)
   is nondeterministic; the result is tagged with the request id it served.
   events.send (operations.rs:459) blocks while the one-slot results channel is
   full; once the panel is stopped the receiver is gone and send fails at once. *)
WorkerFinish ==
  /\ running.req # 0
  /\ results = {} \/ stopped
  /\ \E ok \in BOOLEAN :
       results' = IF stopped THEN results
                  ELSE {[req |-> running.req, tgt |-> running.tgt,
                         view |-> running.view, ok |-> ok]}
  /\ running' = NoCmd
  /\ UNCHANGED <<panel, buf>>

(* apply_result, operations.rs:689-709, drained by drain_worker (670-687).
   The id check at 690-692 is the stale-response guard. *)
Apply(res) ==
  /\ ~stopped
  /\ res \in results
  /\ results' = results \ {res}
  /\ IF res.req # inFlight
     THEN
       \* 690-692: stale id -> ignored entirely
       /\ UNCHANGED <<panel, buf, running>>
     ELSE IF refreshAfter
     THEN
       \* 696-699: superseded while loading -> discard result, start the pending reload
       /\ Refresh(tgt, qv, FALSE, TRUE, 0, FALSE)
       /\ UNCHANGED <<tgt, active, qv, rpt, stopped, users, running>>
     ELSE
       \* 693-708: current result lands
       /\ inFlight' = 0 /\ loading' = FALSE /\ loaded' = TRUE
       /\ st' = IF res.ok THEN "Ready" ELSE "Error"
       /\ rpt' = IF res.ok THEN [req |-> res.req, tgt |-> res.tgt, view |-> res.view]
                 ELSE rpt
       /\ UNCHANGED <<tgt, active, qv, stopped, users, refused, nextReq,
                      refreshAfter, buf, running>>

(* Drop for OperationsWorker, operations.rs:498-508. After this, the panel never
   changes again (every panel action is guarded by ~stopped). *)
Stop ==
  /\ ~stopped
  /\ stopped' = TRUE
  /\ UNCHANGED <<st, tgt, active, loaded, loading, nextReq, inFlight, refreshAfter,
                 qv, rpt, users, refused, buf, running, results>>

Init ==
  /\ st = "Unconfigured" /\ tgt = "none" /\ active = FALSE
  /\ loaded = FALSE /\ loading = FALSE
  /\ nextReq = 0 /\ inFlight = 0 /\ refreshAfter = FALSE
  /\ qv = "V1" /\ rpt = NoRpt
  /\ stopped = FALSE /\ users = 0 /\ refused = FALSE
  /\ buf = NoCmd /\ running = NoCmd /\ results = {}

Next ==
  \/ Activate
  \/ ClickRefresh
  \/ \E t \in Targets : SetDatabase(t)
  \/ \E v \in Views : SetView(v)
  \/ WorkerTake
  \/ WorkerFinish
  \/ \E r \in results : Apply(r)
  \/ Stop

ApplyAny == \E r \in results : Apply(r)

Spec == Init /\ [][Next]_vars
          /\ WF_vars(WorkerTake) /\ WF_vars(WorkerFinish) /\ WF_vars(ApplyAny)

-----------------------------------------------------------------------------
(* Invariants *)

TypeOK ==
  /\ st \in {"Unconfigured", "Loading", "Ready", "Error"}
  /\ tgt \in Targets /\ active \in BOOLEAN /\ loaded \in BOOLEAN /\ loading \in BOOLEAN
  /\ nextReq \in 0..MaxReq /\ inFlight \in 0..MaxReq /\ refreshAfter \in BOOLEAN
  /\ qv \in Views /\ rpt \in Rpt
  /\ stopped \in BOOLEAN /\ users \in 0..MaxUser /\ refused \in BOOLEAN
  /\ buf \in Cmd
  /\ running \in Cmd
  /\ results \subseteq Res

\* "Loading always corresponds to an outstanding request"
LoadingTracksRequest == loading <=> (inFlight # 0)
LoadingState == (st = "Loading") => loading

\* Every in-flight id of a live panel is somewhere in the pipeline (not lost, not
\* orphaned). After Drop the receiver is gone and the result is discarded on purpose.
InFlightTracked ==
  (~stopped /\ inFlight # 0) =>
    ( (running.req # 0 /\ running.req = inFlight)
      \/ (buf.req # 0 /\ buf.req = inFlight)
      \/ (\E r \in results : r.req = inFlight) )

\* A stale response never overwrites a newer request's result:
\* whatever the panel shows as Ready was produced by the newest id issued.
ReadyIsNewest == (st = "Ready") => (rpt.req # 0 /\ rpt.req = nextReq)

\* Whatever is shown matches the current target and queue view
ReadyMatchesCurrent ==
  (st = "Ready") => (rpt.req # 0 /\ rpt.view = qv /\ rpt.tgt = tgt)

\* BUG CHECK. Expected to FAIL with Fixed = FALSE (see README).
NoRefusal == ~refused

\* Action property: after Stop, the panel state never changes
StopFrozen == [][stopped => UNCHANGED panel]_vars

\* Liveness under weak fairness: a Loading panel eventually leaves Loading (or the app stops)
LiveLoading == [](st = "Loading" => <>(st /= "Loading" \/ stopped))

=============================================================================
