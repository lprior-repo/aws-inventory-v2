---- MODULE EstateState ----
(***************************************************************************
Model of the estate map's state (Loading / Failed / Ready) and how the UI
derives it from table data and worker events.

Source (state type and what it shows):
  EstateState enum                             dag/estate/mod.rs:41-46
  set_estate: message per state (Loading/Failed/Ready-empty)   dag/estate/mod.rs:141-149
Source (derivation and driving):
  sync_estate_map: state match                 app/workspace.rs:322-341
      error = inventory_error.or(connections_error)            :335
      Some(error) if nodes empty -> Failed                     :337
      Some(_) -> Ready                                          :338
      None if estate_loaded -> Ready                            :339
      None -> Loading                                           :340
  Data::inventory_error: hidden while loading or more_pending  data/mod.rs:232-238
  Data::estate_error / estate_loaded / set_estate               data/mod.rs:111-124
  table apply_estate (WorkerEvent::Estate)                      table.rs:211-219; app.rs:257-264
  worker: apply_refresh / accept_refresh                        worker/queries.rs:40-72; worker/runner.rs:129-152
  worker: reclassify emits WorkerEvent::Estate                  worker/queries.rs:126-138
  table apply_snapshot_data (set_loading false, error)          table/state.rs:37-55
  refresh start: set_loading(true), set_error(None)             table/state.rs:10-13 (apply_filter_enqueue_result)
  refresh enqueue failure: set_loading(false), set_error        table/state.rs:15-19
  worker start (initial refresh, loading true)                  app/actions.rs:216-219
  paging: apply_more (more_pending, error -> set_error)         data/mod.rs:181-205; begin_more 172-178

Worker event model (from apply_refresh, queries.rs:40-72):
  Err              -> Snapshot{error}; NO estate event          (queries.rs:55-58)
  Ok, Reloaded     -> Snapshot{ok}; NO estate event             (queries.rs:51-54)
  Ok, Reclassified -> Snapshot{ok} + Estate{nodes?, error?}    (queries.rs:46-50; Estate built 126-138)
  Reloaded needs worker-local classification (Deployed::is_stale, estate.rs:57-59),
  not an estate already applied by the UI.
  Only the Snapshot is revision-gated. After the worker accepts a reclassification,
  it emits the Snapshot with the page revision and publishes an unversioned Estate
  on the same database session (runner.rs:139-151, protocol.rs:53-66).
  The two calls are separate: UI may drain the Snapshot first, or a newer refresh
  may supersede only the Snapshot. The model tracks one latest page delivery and
  coalesces pending Estate payloads to one representative (protocol.rs:79-106).
  Non-goals: exact channel capacity/timing, cancellation, and worker/session changes.

Enqueue failure (request_filter -> worker.refresh -> try_reserve error) does not bump
the revision, so an earlier pending delivery stays valid (worker.rs:215-226).
***************************************************************************)
EXTENDS Naturals

CONSTANTS
  MaxLoads   \* bound on user-initiated refreshes (keeps the state space finite)

ASSUME MaxLoads \in Nat

Shows == {"Loading", "Failed", "Ready"}

VARIABLES
  loaded,     \* data.estate_loaded: an Estate event has been applied
  hasNodes,   \* data.estate.nodes non-empty
  estErr,     \* data.estate_error.is_some()
  invErr,     \* table inventory error (data.error)
  loading,    \* data.loading
  users,      \* user refreshes so far
  pending,    \* the latest refresh has been enqueued and its delivery not yet applied
  morePending,\* data.more_pending: a next-page request is outstanding
  hasMore,    \* data.has_more (continuation cursor for the current filter)
  classified, \* worker-local classification accepted, independent of UI application
  snapshotReady, \* the current refresh has an accepted reclassified Snapshot
  estatePending, \* the worker owes an unversioned same-session Estate delivery
  supersededEstate \* ghost: this pending Estate lost its paired Snapshot to a newer filter

vars == <<loaded, hasNodes, estErr, invErr, loading, users, pending, morePending, hasMore, classified, snapshotReady, estatePending, supersededEstate>>

(* inventory_error() hides the stored error while loading or paging (data/mod.rs:232-238) *)
Invisible == invErr /\ ~loading /\ ~morePending

(* the error the derivation sees: inventory first, then estate (workspace.rs:335).
   The estate error is NOT gated by loading. It covers both connection reads and
   catalog-unavailable classification (worker/estate.rs:194-196, 236). *)
AnyErr == Invisible \/ estErr

(* workspace.rs:336-341 *)
Shown ==
  IF AnyErr /\ ~hasNodes THEN "Failed"
  ELSE IF AnyErr THEN "Ready"          \* 338: Ready with a status line about the error
  ELSE IF loaded THEN "Ready"          \* 339
  ELSE "Loading"                       \* 340

Init ==
  /\ loaded = FALSE /\ hasNodes = FALSE /\ estErr = FALSE
  /\ invErr = FALSE /\ loading = TRUE /\ users = 0
  /\ pending = TRUE                   \* worker start: initial_refresh (runner.rs:155-164)
  /\ morePending = FALSE /\ hasMore = FALSE
  /\ classified = FALSE /\ snapshotReady = FALSE /\ estatePending = FALSE /\ supersededEstate = FALSE

(* A user refresh (or filter change) that enqueues successfully.
   apply_filter_enqueue_result Ok: set_filter, set_error(None), set_loading(true)
   (table/state.rs:9-13); the enqueue bumps the page revision, so the earlier
   pending delivery is superseded and the latest one is the only one left. *)
UserLoadOk ==
  /\ users < MaxLoads
  /\ users' = users + 1
  /\ loading' = TRUE /\ invErr' = FALSE /\ pending' = TRUE
  /\ snapshotReady' = FALSE
  /\ supersededEstate' = (supersededEstate \/ (snapshotReady /\ estatePending))
  /\ UNCHANGED <<loaded, hasNodes, estErr, morePending, hasMore, classified, estatePending>>

(* A user refresh whose enqueue fails (try_reserve error): set_loading(false) and
   set_error(Some) (table/state.rs:15-19). No revision bump: a pending delivery
   for an earlier refresh is still accepted. *)
UserLoadFail ==
  /\ users < MaxLoads
  /\ users' = users + 1
  /\ loading' = FALSE /\ invErr' = TRUE
  /\ UNCHANGED <<loaded, hasNodes, estErr, pending, morePending, hasMore, classified, snapshotReady, estatePending, supersededEstate>>

(* begin_more, data/mod.rs:172-178: only when not loading and a cursor exists *)
BeginMore ==
  /\ ~loading /\ hasMore /\ ~morePending
  /\ morePending' = TRUE
  /\ UNCHANGED <<loaded, hasNodes, estErr, invErr, loading, users, pending, hasMore, classified, snapshotReady, estatePending, supersededEstate>>

(* UI reserves a page via begin_more; if the worker is absent or the
   channel rejects load_more, request_more immediately applies an error with
   has_more = false. This is not a worker delivery and can run while an earlier
   refresh still has a valid delivery: app/requests.rs:10-29,
   worker.rs:228-235, data/mod.rs:181-201. *)
BeginMoreRejected ==
  /\ ~loading /\ hasMore /\ ~morePending
  /\ morePending' = FALSE /\ hasMore' = FALSE /\ invErr' = TRUE
  /\ UNCHANGED <<loaded, hasNodes, estErr, loading, users, pending, classified, snapshotReady, estatePending, supersededEstate>>

(* Snapshot{error}, no estate event (queries.rs:55-58; table/state.rs:37-55).
   apply_snapshot_data: set_loading(false), replace_page(.., false) (clears more_pending
   and has_more), set_error(Some). *)
SnapshotErr ==
  /\ pending /\ ~snapshotReady
  /\ pending' = FALSE /\ loading' = FALSE /\ invErr' = TRUE
  /\ morePending' = FALSE /\ hasMore' = FALSE
  /\ UNCHANGED <<loaded, hasNodes, estErr, users, classified, snapshotReady, estatePending, supersededEstate>>

(* Snapshot{ok}, estate unchanged (queries.rs:51-54). Needs a prior classification. *)
SnapshotOkReloaded ==
  /\ pending /\ ~snapshotReady /\ classified
  /\ pending' = FALSE /\ loading' = FALSE /\ invErr' = FALSE
  /\ morePending' = FALSE /\ hasMore' \in BOOLEAN
  /\ UNCHANGED <<loaded, hasNodes, estErr, users, classified, snapshotReady, estatePending, supersededEstate>>

(* Worker accepts the current reclassification (runner.rs:139-145,
   queries.rs:46-50). The ESTATE obligation survives any later filter change. *)
WorkerAcceptReclassified ==
  /\ pending /\ ~snapshotReady
  /\ classified' = TRUE /\ snapshotReady' = TRUE /\ estatePending' = TRUE
  /\ supersededEstate' = FALSE
  /\ UNCHANGED <<loaded, hasNodes, estErr, invErr, loading, users, pending, morePending, hasMore>>

(* The current revision's Snapshot may be drained before Estate is observed. *)
SnapshotOkReclassified ==
  /\ pending /\ snapshotReady
  /\ pending' = FALSE /\ loading' = FALSE /\ invErr' = FALSE
  /\ morePending' = FALSE /\ hasMore' \in BOOLEAN /\ snapshotReady' = FALSE
  /\ UNCHANGED <<loaded, hasNodes, estErr, users, classified, estatePending, supersededEstate>>

(* Estate is not filter-revision scoped. We abstract its send and eventual
   drain. The earlier Snapshot must already have been drained or superseded.
   A prior applied estate can remain visible while this update is pending. *)
EstateDeliver ==
  /\ estatePending /\ ~snapshotReady
  /\ loaded' = TRUE /\ hasNodes' \in BOOLEAN /\ estErr' \in BOOLEAN
  /\ estatePending' = FALSE /\ supersededEstate' = FALSE
  /\ UNCHANGED <<invErr, loading, users, pending, morePending, hasMore, classified, snapshotReady>>

(* The worker's answer to a next-page request is applied only when no newer refresh
   is pending (protocol.rs:53-66 drops stale revisions). apply_more (data/mod.rs:181-205):
   more_pending cleared, has_more replaced, set_error(None) or set_error(Some).
   Abstraction: a PageMore sent after a refresh was enqueued but before it is delivered
   is treated as dropped; that interleaving only changes transient display. *)
PageMoreDeliver ==
  /\ morePending /\ ~pending
  /\ \E ok \in BOOLEAN : \E m \in BOOLEAN :
       /\ invErr' = ~ok
       /\ hasMore' = m
  /\ morePending' = FALSE
  /\ UNCHANGED <<loaded, hasNodes, estErr, loading, users, pending, classified, snapshotReady, estatePending, supersededEstate>>

\* Worker deliveries: the outcome of the latest refresh
WorkerDeliver == SnapshotErr \/ SnapshotOkReloaded \/ SnapshotOkReclassified

Next == UserLoadOk \/ UserLoadFail \/ BeginMore \/ WorkerDeliver \/ PageMoreDeliver
        \/ BeginMoreRejected \/ WorkerAcceptReclassified \/ EstateDeliver

Spec == Init /\ [][Next]_vars
          /\ WF_vars(WorkerDeliver) /\ WF_vars(PageMoreDeliver) /\ WF_vars(EstateDeliver)

-----------------------------------------------------------------------------
(* Invariants *)

TypeOK ==
  /\ loaded \in BOOLEAN /\ hasNodes \in BOOLEAN /\ estErr \in BOOLEAN
  /\ invErr \in BOOLEAN /\ loading \in BOOLEAN /\ users \in 0..MaxLoads
  /\ pending \in BOOLEAN /\ morePending \in BOOLEAN /\ hasMore \in BOOLEAN
  /\ classified \in BOOLEAN /\ snapshotReady \in BOOLEAN /\ estatePending \in BOOLEAN
  /\ supersededEstate \in BOOLEAN
  /\ Shown \in Shows

\* Nodes only come from an applied Estate event, which also sets loaded
NodesImplyLoaded == hasNodes => loaded

\* Once an estate has been applied, the map never goes back to Loading
\* (derivable from the definition of Shown; kept as a regression guard)
LoadedNotLoadingState == loaded => (Shown /= "Loading")

\* The empty-map message ("No deployed resources") only when loaded and no error
\* (follows from the definition of Shown; kept as a regression guard)
EmptyReadyOnlyWhenLoaded ==
  (Shown = "Ready" /\ ~hasNodes) => (loaded /\ ~AnyErr)

\* A visible Failed always has a visible error (definitional; regression guard)
FailedHasError == (Shown = "Failed") => AnyErr

\* A loading flag always has a delivery to wait for (so Loading can resolve)
LoadingImpliesPending == loading => pending

\* A page cursor and the applied estate both need worker-classified data.
HasMoreImpliesClassified == hasMore => classified
LoadedImpliesClassified == loaded => classified
ReclassifiedSnapshotIsCurrent == snapshotReady => pending
PendingEstateWasClassified == (estatePending => classified) /\ (supersededEstate => estatePending)

\* Diagnostic only: the old atomicity assertion excludes an ordinary split drain.
NoCursorBeforeFirstEstate == hasMore => loaded
\* Reachability control: an already prepared Estate can apply for the first time
\* while its companion Snapshot was dropped and the latest refresh is pending.
NoFirstEstateAfterSupersession ==
  [][(EstateDeliver /\ supersededEstate /\ pending) => loaded]_vars

\* Action property: loaded never reverts to false
LoadedMonotone == [][loaded => loaded']_vars

\* Liveness: the map eventually leaves Loading once the worker delivers
LiveLoading == [](Shown = "Loading" => <>(Shown /= "Loading"))

(* Rejection cannot leave the table waiting for a request it never sent. *)
PageEnqueueFailureIsTerminal ==
  [][BeginMoreRejected => (~morePending' /\ ~hasMore' /\ invErr' /\ pending' = pending)]_vars

\* OBSERVATION (not a safety requirement; expected to FAIL, see README):
\* a refresh started while an estate error is stored keeps showing
\* Failed (the estate error is not hidden by `loading`, unlike inventory_error()).
NoFailedWhileLoading == loading => (Shown /= "Failed")

=============================================================================
