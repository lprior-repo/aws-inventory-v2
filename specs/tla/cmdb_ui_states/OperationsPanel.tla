---- MODULE OperationsPanel ----
EXTENDS Naturals, FiniteSets

CONSTANTS
  MaxReq,
  MaxUser,
  Fixed,
  RetryDeferred

ASSUME MaxReq \in Nat /\ MaxReq >= 1 /\ MaxUser \in Nat /\ Fixed \in BOOLEAN /\ RetryDeferred \in BOOLEAN

Targets == {"none", "A", "B"}
Views   == {"V1", "V2"}

Cmd == [req : 0..MaxReq, tgt : {"A", "B"}, view : Views]
Res == [req : 1..MaxReq, tgt : {"A", "B"}, view : Views, ok : BOOLEAN]
Rpt == [req : 0..MaxReq, tgt : {"A", "B"}, view : Views]
NoCmd == [req |-> 0, tgt |-> "A", view |-> "V1"]
NoRpt == [req |-> 0, tgt |-> "A", view |-> "V1"]

VARIABLES
  st,
  tgt,
  active,
  loaded,
  loading,
  nextReq,
  inFlight,
  deferred,
  refreshAfter,
  qv,
  rpt,
  stopped,
  users,
  refused,
  buf,
  running,
  results

panel == <<st, tgt, active, loaded, loading, nextReq, inFlight, refreshAfter, deferred,
           qv, rpt, stopped, users, refused>>
vars  == <<panel, buf, running, results>>

Refresh(t, v, ld, lo, ifl, ra) ==
  /\ IF t = "none" THEN
      /\ st' = "Error" /\ loading' = FALSE /\ loaded' = TRUE
      /\ inFlight' = ifl /\ refreshAfter' = ra
      /\ nextReq' = nextReq /\ buf' = buf /\ refused' = refused
    ELSE IF ld THEN
      /\ st' = "Loading" /\ loading' = ld /\ loaded' = lo
      /\ inFlight' = ifl /\ refreshAfter' = TRUE
      /\ nextReq' = nextReq /\ buf' = buf /\ refused' = refused
    ELSE IF nextReq = MaxReq THEN
      /\ st' = "Error" /\ loading' = ld /\ loaded' = lo
      /\ inFlight' = ifl /\ refreshAfter' = ra
      /\ nextReq' = nextReq /\ buf' = buf /\ refused' = refused
    ELSE LET r == nextReq + 1
             c == [req |-> r, tgt |-> t, view |-> v]
         IN
         IF buf.req # 0
            THEN
              /\ st' = IF Fixed THEN "Loading" ELSE "Error"
              /\ loading' = ld /\ loaded' = IF Fixed THEN lo ELSE TRUE
              /\ inFlight' = ifl /\ refreshAfter' = ra
              /\ nextReq' = IF Fixed THEN nextReq ELSE r
              /\ buf' = buf /\ refused' = (refused \/ ~Fixed)
            ELSE
              /\ st' = "Loading" /\ loading' = TRUE /\ loaded' = lo
              /\ inFlight' = r /\ refreshAfter' = ra
              /\ nextReq' = r /\ buf' = c /\ refused' = refused
  /\ deferred' = (Fixed /\ t # "none" /\ ~ld /\ nextReq # MaxReq /\ buf.req # 0)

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
       /\ inFlight' = 0 /\ refreshAfter' = FALSE /\ deferred' = FALSE
       /\ nextReq' = nextReq /\ buf' = buf /\ refused' = refused
  /\ UNCHANGED <<active, qv, stopped, running, results>>

Activate ==
  /\ ~stopped
  /\ active' = TRUE
  /\ IF ~loaded /\ ~loading /\ ~deferred
     THEN Refresh(tgt, qv, loading, loaded, inFlight, refreshAfter)
     ELSE UNCHANGED <<st, loading, loaded, inFlight, refreshAfter, deferred, nextReq, buf, refused>>
  /\ UNCHANGED <<tgt, qv, rpt, stopped, users, running, results>>

ClickRefresh ==
  /\ ~stopped /\ users < MaxUser
  /\ users' = users + 1
  /\ Refresh(tgt, qv, loading, loaded, inFlight, refreshAfter)
  /\ UNCHANGED <<tgt, active, qv, rpt, stopped, running, results>>

SetView(v) ==
  /\ ~stopped /\ users < MaxUser /\ v # qv
  /\ users' = users + 1
  /\ qv' = v
  /\ Refresh(tgt, v, loading, loaded, inFlight, refreshAfter)
  /\ UNCHANGED <<tgt, active, rpt, stopped, running, results>>

WorkerTake ==
  /\ running.req = 0 /\ buf.req # 0
  /\ running' = buf
  /\ buf' = NoCmd
  /\ UNCHANGED <<panel, results>>

WorkerFinish ==
  /\ running.req # 0
  /\ results = {} \/ stopped
  /\ \E ok \in BOOLEAN :
       results' = IF stopped THEN results
                  ELSE {[req |-> running.req, tgt |-> running.tgt,
                         view |-> running.view, ok |-> ok]}
  /\ running' = NoCmd
  /\ UNCHANGED <<panel, buf>>

Apply(res) ==
  /\ ~stopped
  /\ res \in results
  /\ results' = results \ {res}
  /\ IF deferred /\ RetryDeferred
     THEN
       /\ Refresh(tgt, qv, loading, loaded, inFlight, refreshAfter)
       /\ UNCHANGED <<tgt, active, qv, rpt, stopped, users, running>>
     ELSE IF res.req # inFlight
     THEN
       /\ UNCHANGED <<panel, buf, running>>
     ELSE IF refreshAfter
     THEN
       /\ Refresh(tgt, qv, FALSE, TRUE, 0, FALSE)
       /\ UNCHANGED <<tgt, active, qv, rpt, stopped, users, running>>
     ELSE
       /\ inFlight' = 0 /\ loading' = FALSE /\ loaded' = TRUE
       /\ st' = IF res.ok THEN "Ready" ELSE "Error"
       /\ rpt' = IF res.ok THEN [req |-> res.req, tgt |-> res.tgt, view |-> res.view]
                 ELSE rpt
       /\ UNCHANGED <<tgt, active, qv, stopped, users, refused, nextReq,
                      refreshAfter, deferred, buf, running>>

Stop ==
  /\ ~stopped
  /\ stopped' = TRUE
  /\ UNCHANGED <<st, tgt, active, loaded, loading, nextReq, inFlight, refreshAfter, deferred,
                 qv, rpt, users, refused, buf, running, results>>

Init ==
  /\ st = "Unconfigured" /\ tgt = "none" /\ active = FALSE
  /\ loaded = FALSE /\ loading = FALSE
  /\ nextReq = 0 /\ inFlight = 0 /\ refreshAfter = FALSE
  /\ deferred = FALSE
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

TypeOK ==
  /\ st \in {"Unconfigured", "Loading", "Ready", "Error"}
  /\ tgt \in Targets /\ active \in BOOLEAN /\ loaded \in BOOLEAN /\ loading \in BOOLEAN
  /\ nextReq \in 0..MaxReq /\ inFlight \in 0..MaxReq /\ refreshAfter \in BOOLEAN
  /\ deferred \in BOOLEAN
  /\ qv \in Views /\ rpt \in Rpt
  /\ stopped \in BOOLEAN /\ users \in 0..MaxUser /\ refused \in BOOLEAN
  /\ buf \in Cmd
  /\ running \in Cmd
  /\ results \subseteq Res

LoadingTracksRequest == loading <=> (inFlight # 0)
LoadingState == (st = "Loading") <=> (loading \/ deferred)
DeferredHasNoId == deferred => (~loading /\ inFlight = 0)
PreserveQueued == [][buf.req # 0 /\ buf'.req # 0 => buf' = buf]_vars

InFlightTracked ==
  (~stopped /\ inFlight # 0) =>
    ( (running.req # 0 /\ running.req = inFlight)
      \/ (buf.req # 0 /\ buf.req = inFlight)
      \/ (\E r \in results : r.req = inFlight) )

ReadyIsNewest == (st = "Ready") => (rpt.req # 0 /\ rpt.req = nextReq)

ReadyMatchesCurrent ==
  (st = "Ready") => (rpt.req # 0 /\ rpt.view = qv /\ rpt.tgt = tgt)

NoRefusal == ~refused

StopFrozen == [][stopped => UNCHANGED panel]_vars

LiveLoading == [](st = "Loading" => <>(st /= "Loading" \/ stopped))

=============================================================================
