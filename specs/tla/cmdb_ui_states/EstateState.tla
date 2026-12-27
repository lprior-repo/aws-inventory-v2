---- MODULE EstateState ----
EXTENDS Naturals

CONSTANTS
  MaxLoads

ASSUME MaxLoads \in Nat

Shows == {"Loading", "Failed", "Ready"}

VARIABLES
  loaded,
  hasNodes,
  estErr,
  invErr,
  loading,
  users,
  pending,
  morePending,
  hasMore,
  classified,
  snapshotReady,
  estatePending,
  supersededEstate

vars == <<loaded, hasNodes, estErr, invErr, loading, users, pending, morePending, hasMore, classified, snapshotReady, estatePending, supersededEstate>>

Invisible == invErr /\ ~loading /\ ~morePending

AnyErr == Invisible \/ estErr

Shown ==
  IF AnyErr /\ ~hasNodes THEN "Failed"
  ELSE IF AnyErr THEN "Ready"
  ELSE IF loaded THEN "Ready"
  ELSE "Loading"

Init ==
  /\ loaded = FALSE /\ hasNodes = FALSE /\ estErr = FALSE
  /\ invErr = FALSE /\ loading = TRUE /\ users = 0
  /\ pending = TRUE
  /\ morePending = FALSE /\ hasMore = FALSE
  /\ classified = FALSE /\ snapshotReady = FALSE /\ estatePending = FALSE /\ supersededEstate = FALSE

UserLoadOk ==
  /\ users < MaxLoads
  /\ users' = users + 1
  /\ loading' = TRUE /\ invErr' = FALSE /\ pending' = TRUE
  /\ snapshotReady' = FALSE
  /\ supersededEstate' = (supersededEstate \/ (snapshotReady /\ estatePending))
  /\ UNCHANGED <<loaded, hasNodes, estErr, morePending, hasMore, classified, estatePending>>

UserLoadFail ==
  /\ users < MaxLoads
  /\ users' = users + 1
  /\ loading' = FALSE /\ invErr' = TRUE
  /\ UNCHANGED <<loaded, hasNodes, estErr, pending, morePending, hasMore, classified, snapshotReady, estatePending, supersededEstate>>

BeginMore ==
  /\ ~loading /\ hasMore /\ ~morePending
  /\ morePending' = TRUE
  /\ UNCHANGED <<loaded, hasNodes, estErr, invErr, loading, users, pending, hasMore, classified, snapshotReady, estatePending, supersededEstate>>

BeginMoreRejected ==
  /\ ~loading /\ hasMore /\ ~morePending
  /\ morePending' = FALSE /\ hasMore' = FALSE /\ invErr' = TRUE
  /\ UNCHANGED <<loaded, hasNodes, estErr, loading, users, pending, classified, snapshotReady, estatePending, supersededEstate>>

SnapshotErr ==
  /\ pending /\ ~snapshotReady
  /\ pending' = FALSE /\ loading' = FALSE /\ invErr' = TRUE
  /\ morePending' = FALSE /\ hasMore' = FALSE
  /\ UNCHANGED <<loaded, hasNodes, estErr, users, classified, snapshotReady, estatePending, supersededEstate>>

SnapshotOkReloaded ==
  /\ pending /\ ~snapshotReady /\ classified
  /\ pending' = FALSE /\ loading' = FALSE /\ invErr' = FALSE
  /\ morePending' = FALSE /\ hasMore' \in BOOLEAN
  /\ UNCHANGED <<loaded, hasNodes, estErr, users, classified, snapshotReady, estatePending, supersededEstate>>

WorkerAcceptReclassified ==
  /\ pending /\ ~snapshotReady
  /\ classified' = TRUE /\ snapshotReady' = TRUE /\ estatePending' = TRUE
  /\ supersededEstate' = FALSE
  /\ UNCHANGED <<loaded, hasNodes, estErr, invErr, loading, users, pending, morePending, hasMore>>

SnapshotOkReclassified ==
  /\ pending /\ snapshotReady
  /\ pending' = FALSE /\ loading' = FALSE /\ invErr' = FALSE
  /\ morePending' = FALSE /\ hasMore' \in BOOLEAN /\ snapshotReady' = FALSE
  /\ UNCHANGED <<loaded, hasNodes, estErr, users, classified, estatePending, supersededEstate>>

EstateDeliver ==
  /\ estatePending /\ ~snapshotReady
  /\ loaded' = TRUE /\ hasNodes' \in BOOLEAN /\ estErr' \in BOOLEAN
  /\ estatePending' = FALSE /\ supersededEstate' = FALSE
  /\ UNCHANGED <<invErr, loading, users, pending, morePending, hasMore, classified, snapshotReady>>

PageMoreDeliver ==
  /\ morePending /\ ~pending
  /\ \E ok \in BOOLEAN : \E m \in BOOLEAN :
       /\ invErr' = ~ok
       /\ hasMore' = m
  /\ morePending' = FALSE
  /\ UNCHANGED <<loaded, hasNodes, estErr, loading, users, pending, classified, snapshotReady, estatePending, supersededEstate>>

WorkerDeliver == SnapshotErr \/ SnapshotOkReloaded \/ SnapshotOkReclassified

Next == UserLoadOk \/ UserLoadFail \/ BeginMore \/ WorkerDeliver \/ PageMoreDeliver
        \/ BeginMoreRejected \/ WorkerAcceptReclassified \/ EstateDeliver

Spec == Init /\ [][Next]_vars
          /\ WF_vars(WorkerDeliver) /\ WF_vars(PageMoreDeliver) /\ WF_vars(EstateDeliver)

-----------------------------------------------------------------------------

TypeOK ==
  /\ loaded \in BOOLEAN /\ hasNodes \in BOOLEAN /\ estErr \in BOOLEAN
  /\ invErr \in BOOLEAN /\ loading \in BOOLEAN /\ users \in 0..MaxLoads
  /\ pending \in BOOLEAN /\ morePending \in BOOLEAN /\ hasMore \in BOOLEAN
  /\ classified \in BOOLEAN /\ snapshotReady \in BOOLEAN /\ estatePending \in BOOLEAN
  /\ supersededEstate \in BOOLEAN
  /\ Shown \in Shows

NodesImplyLoaded == hasNodes => loaded

LoadedNotLoadingState == loaded => (Shown /= "Loading")

EmptyReadyOnlyWhenLoaded ==
  (Shown = "Ready" /\ ~hasNodes) => (loaded /\ ~AnyErr)

FailedHasError == (Shown = "Failed") => AnyErr

LoadingImpliesPending == loading => pending

HasMoreImpliesClassified == hasMore => classified
LoadedImpliesClassified == loaded => classified
ReclassifiedSnapshotIsCurrent == snapshotReady => pending
PendingEstateWasClassified == (estatePending => classified) /\ (supersededEstate => estatePending)

NoCursorBeforeFirstEstate == hasMore => loaded
NoFirstEstateAfterSupersession ==
  [][(EstateDeliver /\ supersededEstate /\ pending) => loaded]_vars

LoadedMonotone == [][loaded => loaded']_vars

LiveLoading == [](Shown = "Loading" => <>(Shown /= "Loading"))

PageEnqueueFailureIsTerminal ==
  [][BeginMoreRejected => (~morePending' /\ ~hasMore' /\ invErr' /\ pending' = pending)]_vars

NoFailedWhileLoading == loading => (Shown /= "Failed")

=============================================================================
