---- MODULE EstateState ----
(***************************************************************************
Model of the estate map's state (Loading / Failed / Ready) and how the UI
derives it from table data and worker events.

Source (state type and what it shows):
  EstateState enum                             dag/estate/mod.rs:40-46
  set_estate: message per state (Loading/Failed/Ready-empty)   dag/estate/mod.rs:141-149
Source (derivation and driving):
  sync_estate_map: state match                 app/workspace.rs:322-341
      error = inventory_error.or(connections_error)            :335
      Some(error) if nodes empty -> Failed                     :337
      Some(_) -> Ready                                          :338
      None if estate_loaded -> Ready                            :339
      None -> Loading                                           :340
  Data::inventory_error: hidden while loading                   data/mod.rs:232-238
  Data::estate_error / estate_loaded / set_estate               data/mod.rs:111-124
  table apply_estate (WorkerEvent::Estate)                      table.rs:211-219; app.rs:258-262
  worker: apply_refresh / accept_refresh                        worker/queries.rs:40-70; worker/runner.rs:129-141
  worker: reclassify emits WorkerEvent::Estate                  worker/queries.rs:126-140
  table apply_snapshot (set_loading false, error)               table/state.rs:40-46
  refresh start (set_loading true)                              app/actions.rs:217; table/state.rs:12

Worker event model (from apply_refresh):
  Err           -> Snapshot{error}; NO estate event                 (queries.rs:43-46, 62-69 pattern)
  Ok, Reloaded  -> Snapshot{ok}; NO estate event (estate unchanged) (queries.rs:48-50)
  Ok, Reclassified -> Snapshot{ok} + Estate{nodes?, error?} in one batch (queries.rs:47-49, 62-70)
  Reloaded is only possible after a classification (Deployed::is_stale is true when
  revision is None, estate.rs:57-59), so the model guards it with `loaded`.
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
  invErr,     \* table inventory error (data.error), not yet hidden by loading
  loading,    \* data.loading
  users       \* user refreshes so far

vars == <<loaded, hasNodes, estErr, invErr, loading, users>>

(* inventory_error() hides the stored error while loading (data/mod.rs:232-238) *)
Invisible == invErr /\ ~loading

(* the error the derivation sees: inventory first, then connections (workspace.rs:335).
   connections error is NOT gated by loading. *)
AnyErr == Invisible \/ estErr

(* workspace.rs:336-341 *)
Shown ==
  IF AnyErr /\ ~hasNodes THEN "Failed"
  ELSE IF AnyErr THEN "Ready"          \* 338: Ready with a status line about the error
  ELSE IF loaded THEN "Ready"          \* 339
  ELSE "Loading"                       \* 340

Init ==
  /\ loaded = FALSE /\ hasNodes = FALSE /\ estErr = FALSE
  /\ invErr = FALSE /\ loading = TRUE /\ users = 0   \* worker start sets loading (actions.rs:217)

(* refresh start: actions.rs:217 *)
BeginLoad ==
  /\ users < MaxLoads
  /\ users' = users + 1
  /\ loading' = TRUE
  /\ UNCHANGED <<loaded, hasNodes, estErr, invErr>>

(* Snapshot{error}, no estate event (queries.rs:43-46; table/state.rs:40-46) *)
SnapshotErr ==
  /\ loading
  /\ loading' = FALSE /\ invErr' = TRUE
  /\ UNCHANGED <<loaded, hasNodes, estErr, users>>

(* Snapshot{ok}, estate unchanged (queries.rs:48-50). Needs a prior classification. *)
SnapshotOkReloaded ==
  /\ loading /\ loaded
  /\ loading' = FALSE /\ invErr' = FALSE
  /\ UNCHANGED <<loaded, hasNodes, estErr, users>>

(* Snapshot{ok} + Estate{nodes, error} in one batch (queries.rs:47-49, 62-70).
   Which estate (empty or not, with or without a connections error) is free. *)
SnapshotOkReclassified ==
  /\ loading
  /\ \E n \in BOOLEAN : \E e \in BOOLEAN :
       /\ loaded' = TRUE
       /\ hasNodes' = n
       /\ estErr' = e
  /\ loading' = FALSE /\ invErr' = FALSE
  /\ UNCHANGED users

\* Worker deliveries: the outcome of a started refresh
WorkerDeliver == SnapshotErr \/ SnapshotOkReloaded \/ SnapshotOkReclassified

Next == BeginLoad \/ WorkerDeliver

Spec == Init /\ [][Next]_vars /\ WF_vars(WorkerDeliver)

-----------------------------------------------------------------------------
(* Invariants *)

TypeOK ==
  /\ loaded \in BOOLEAN /\ hasNodes \in BOOLEAN /\ estErr \in BOOLEAN
  /\ invErr \in BOOLEAN /\ loading \in BOOLEAN /\ users \in 0..MaxLoads
  /\ Shown \in Shows

\* Nodes only come from an applied Estate event, which also sets loaded
NodesImplyLoaded == hasNodes => loaded

\* Once an estate has been applied, the map never goes back to Loading
LoadedNotLoadingState == loaded => (Shown /= "Loading")

\* The empty-map message ("No deployed resources") only when loaded and no error
EmptyReadyOnlyWhenLoaded ==
  (Shown = "Ready" /\ ~hasNodes) => (loaded /\ ~AnyErr)

\* A visible Failed always has a visible error
FailedHasError == (Shown = "Failed") => AnyErr

\* Action property: loaded never reverts to false
LoadedMonotone == [][loaded => loaded']_vars

\* Liveness: the map eventually leaves Loading once the worker delivers
LiveLoading == [](Shown = "Loading" => <>(Shown /= "Loading"))

\* OBSERVATION (not a safety requirement; expected to FAIL, see README):
\* a refresh started while an estate connections error is stored keeps showing
\* Failed (the error is not hidden by `loading`, unlike inventory_error()).
NoFailedWhileLoading == loading => (Shown /= "Failed")

=============================================================================
