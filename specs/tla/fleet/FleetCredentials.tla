---- MODULE FleetCredentials ----
EXTENDS Naturals, FiniteSets, TLC

CONSTANTS
    Workers, CredentialKeys, TargetKey, Roles, NoOwner,
    NoCell, EmptyCell, LoadingCell, ReadyCell,
    TargetEmpty, TargetLoading, TargetReady,
    NotStarted, Waiting, Initializing, LoadingRole, Ready, Failed, Cancelled,
    MaximumEntries, BrokenCacheEviction

ASSUME
    /\ Workers # {}
    /\ CredentialKeys # {}
    /\ TargetKey \in [Workers -> CredentialKeys]
    /\ Roles \subseteq Workers
    /\ NoOwner \notin Workers
    /\ MaximumEntries \in 1..Cardinality(CredentialKeys)

Cells == {NoCell, EmptyCell, LoadingCell, ReadyCell}
TargetCells == {TargetEmpty, TargetLoading, TargetReady}
RequestStates == {NotStarted, Waiting, Initializing, LoadingRole, Ready, Failed, Cancelled}

VARIABLES sourceCell, sourceLoader, targetCell, request

vars == <<sourceCell, sourceLoader, targetCell, request>>

Init ==
    /\ sourceCell = [k \in CredentialKeys |-> NoCell]
    /\ sourceLoader = [k \in CredentialKeys |-> NoOwner]
    /\ targetCell = [w \in Workers |-> TargetEmpty]
    /\ request = [w \in Workers |-> [k \in CredentialKeys |-> NotStarted]]

EntryCount == Cardinality({k \in CredentialKeys : sourceCell[k] # NoCell})

CellAvailableForEviction(k) ==
    /\ sourceCell[k] \in {EmptyCell, ReadyCell}
    /\ sourceLoader[k] = NoOwner
    /\ \A w \in Workers : request[w][k] \notin {Waiting, Initializing}

BeginTarget(w) ==
    /\ w \in Workers
    /\ targetCell[w] = TargetEmpty
    /\ request[w][TargetKey[w]] = NotStarted
    /\ targetCell' = [targetCell EXCEPT ![w] = TargetLoading]
    /\ UNCHANGED <<sourceCell, sourceLoader, request>>

LookupExisting(w) ==
    /\ w \in Workers
    /\ targetCell[w] = TargetLoading
    /\ request[w][TargetKey[w]] = NotStarted
    /\ sourceCell[TargetKey[w]] # NoCell
    /\ request' = [request EXCEPT ![w][TargetKey[w]] =
          IF sourceCell[TargetKey[w]] = ReadyCell
          THEN IF w \in Roles THEN LoadingRole ELSE Ready
          ELSE Waiting]
    /\ targetCell' = IF sourceCell[TargetKey[w]] = ReadyCell /\ w \notin Roles
                         THEN [targetCell EXCEPT ![w] = TargetReady]
                         ELSE targetCell
    /\ UNCHANGED <<sourceCell, sourceLoader>>

LookupInsert(w) ==
    /\ w \in Workers
    /\ targetCell[w] = TargetLoading
    /\ request[w][TargetKey[w]] = NotStarted
    /\ sourceCell[TargetKey[w]] = NoCell
    /\ EntryCount < MaximumEntries
    /\ sourceCell' = [sourceCell EXCEPT ![TargetKey[w]] = EmptyCell]
    /\ request' = [request EXCEPT ![w][TargetKey[w]] = Waiting]
    /\ UNCHANGED <<sourceLoader, targetCell>>

LookupEvictAndInsert(w, old) ==
    /\ w \in Workers
    /\ old \in CredentialKeys
    /\ old # TargetKey[w]
    /\ targetCell[w] = TargetLoading
    /\ request[w][TargetKey[w]] = NotStarted
    /\ sourceCell[TargetKey[w]] = NoCell
    /\ EntryCount >= MaximumEntries
    /\ (CellAvailableForEviction(old)
        \/ (BrokenCacheEviction /\ sourceCell[old] # NoCell))
    /\ sourceCell' = [sourceCell EXCEPT
          ![old] = NoCell, ![TargetKey[w]] = EmptyCell]
    /\ request' = [request EXCEPT ![w][TargetKey[w]] = Waiting]
    /\ UNCHANGED <<sourceLoader, targetCell>>

LookupCapacityFailure(w) ==
    /\ w \in Workers
    /\ targetCell[w] = TargetLoading
    /\ request[w][TargetKey[w]] = NotStarted
    /\ sourceCell[TargetKey[w]] = NoCell
    /\ EntryCount >= MaximumEntries
    /\ \A old \in CredentialKeys :
          old # TargetKey[w] => ~CellAvailableForEviction(old)
    /\ targetCell' = [targetCell EXCEPT ![w] = TargetEmpty]
    /\ request' = [request EXCEPT ![w][TargetKey[w]] = Failed]
    /\ UNCHANGED <<sourceCell, sourceLoader>>

BeginSourceLoad(w) ==
    /\ w \in Workers
    /\ targetCell[w] = TargetLoading
    /\ request[w][TargetKey[w]] = Waiting
    /\ sourceCell[TargetKey[w]] = EmptyCell
    /\ sourceLoader[TargetKey[w]] = NoOwner
    /\ sourceCell' = [sourceCell EXCEPT ![TargetKey[w]] = LoadingCell]
    /\ sourceLoader' = [sourceLoader EXCEPT ![TargetKey[w]] = w]
    /\ request' = [request EXCEPT ![w][TargetKey[w]] = Initializing]
    /\ UNCHANGED targetCell

SourceSucceeded(w) ==
    /\ w \in Workers
    /\ sourceCell[TargetKey[w]] = LoadingCell
    /\ sourceLoader[TargetKey[w]] = w
    /\ sourceCell' = [sourceCell EXCEPT ![TargetKey[w]] = ReadyCell]
    /\ sourceLoader' = [sourceLoader EXCEPT ![TargetKey[w]] = NoOwner]
    /\ request' = [u \in Workers |->
          [k \in CredentialKeys |->
            IF k = TargetKey[w] /\ request[u][k] \in {Waiting, Initializing}
            THEN IF u \in Roles THEN LoadingRole ELSE Ready
            ELSE request[u][k]]]
    /\ targetCell' = [u \in Workers |->
          IF TargetKey[u] = TargetKey[w] /\ u \notin Roles
             /\ request[u][TargetKey[w]] \in {Waiting, Initializing}
          THEN TargetReady ELSE targetCell[u]]

SourceFailed(w) ==
    /\ w \in Workers
    /\ sourceCell[TargetKey[w]] = LoadingCell
    /\ sourceLoader[TargetKey[w]] = w
    /\ sourceCell' = [sourceCell EXCEPT ![TargetKey[w]] = EmptyCell]
    /\ sourceLoader' = [sourceLoader EXCEPT ![TargetKey[w]] = NoOwner]
    /\ request' = [request EXCEPT ![w][TargetKey[w]] = Failed]
    /\ targetCell' = [targetCell EXCEPT ![w] = TargetEmpty]

RoleSucceeded(w) ==
    /\ w \in Workers
    /\ w \in Roles
    /\ request[w][TargetKey[w]] = LoadingRole
    /\ request' = [request EXCEPT ![w][TargetKey[w]] = Ready]
    /\ targetCell' = [targetCell EXCEPT ![w] = TargetReady]
    /\ UNCHANGED <<sourceCell, sourceLoader>>

RoleFailed(w) ==
    /\ w \in Workers
    /\ w \in Roles
    /\ request[w][TargetKey[w]] = LoadingRole
    /\ request' = [request EXCEPT ![w][TargetKey[w]] = Failed]
    /\ targetCell' = [targetCell EXCEPT ![w] = TargetEmpty]
    /\ UNCHANGED <<sourceCell, sourceLoader>>

CancelBeforeSource(w) ==
    /\ w \in Workers
    /\ targetCell[w] = TargetLoading
    /\ request[w][TargetKey[w]] = NotStarted
    /\ request' = [request EXCEPT ![w][TargetKey[w]] = Cancelled]
    /\ targetCell' = [targetCell EXCEPT ![w] = TargetEmpty]
    /\ UNCHANGED <<sourceCell, sourceLoader>>

CancelWaiting(w) ==
    /\ w \in Workers
    /\ request[w][TargetKey[w]] = Waiting
    /\ request' = [request EXCEPT ![w][TargetKey[w]] = Cancelled]
    /\ targetCell' = [targetCell EXCEPT ![w] = TargetEmpty]
    /\ UNCHANGED <<sourceCell, sourceLoader>>

CancelInitializer(w) ==
    /\ w \in Workers
    /\ request[w][TargetKey[w]] = Initializing
    /\ sourceLoader[TargetKey[w]] = w
    /\ sourceCell' = [sourceCell EXCEPT ![TargetKey[w]] = EmptyCell]
    /\ sourceLoader' = [sourceLoader EXCEPT ![TargetKey[w]] = NoOwner]
    /\ request' = [request EXCEPT ![w][TargetKey[w]] = Cancelled]
    /\ targetCell' = [targetCell EXCEPT ![w] = TargetEmpty]

CancelRoleLoad(w) ==
    /\ w \in Workers
    /\ request[w][TargetKey[w]] = LoadingRole
    /\ request' = [request EXCEPT ![w][TargetKey[w]] = Cancelled]
    /\ targetCell' = [targetCell EXCEPT ![w] = TargetEmpty]
    /\ UNCHANGED <<sourceCell, sourceLoader>>

Next ==
    \/ \E w \in Workers : BeginTarget(w)
    \/ \E w \in Workers : LookupExisting(w)
    \/ \E w \in Workers : LookupInsert(w)
    \/ \E w \in Workers : \E old \in CredentialKeys : LookupEvictAndInsert(w, old)
    \/ \E w \in Workers : LookupCapacityFailure(w)
    \/ \E w \in Workers : BeginSourceLoad(w)
    \/ \E w \in Workers : SourceSucceeded(w)
    \/ \E w \in Workers : SourceFailed(w)
    \/ \E w \in Workers : RoleSucceeded(w)
    \/ \E w \in Workers : RoleFailed(w)
    \/ \E w \in Workers : CancelBeforeSource(w)
    \/ \E w \in Workers : CancelWaiting(w)
    \/ \E w \in Workers : CancelInitializer(w)
    \/ \E w \in Workers : CancelRoleLoad(w)
    \/ UNCHANGED vars

TypeOK ==
    /\ sourceCell \in [CredentialKeys -> Cells]
    /\ sourceLoader \in [CredentialKeys -> Workers \cup {NoOwner}]
    /\ targetCell \in [Workers -> TargetCells]
    /\ request \in [Workers -> [CredentialKeys -> RequestStates]]

SourceLoaderMatchesCell ==
    \A k \in CredentialKeys :
      (sourceCell[k] = LoadingCell) <=> (sourceLoader[k] \in Workers)

TargetRequestConsistent ==
    \A w \in Workers :
      LET k == TargetKey[w] IN
        /\ (request[w][k] \in {Waiting, Initializing, LoadingRole}
            => targetCell[w] = TargetLoading)
        /\ (request[w][k] = Ready => targetCell[w] = TargetReady)
        /\ (request[w][k] \in {Failed, Cancelled}
            => targetCell[w] = TargetEmpty)

NoLostWaiter ==
    \A w \in Workers :
      request[w][TargetKey[w]] \in {Waiting, Initializing}
        => targetCell[w] = TargetLoading

CacheBound == EntryCount <= MaximumEntries

Safety ==
    /\ TypeOK
    /\ SourceLoaderMatchesCell
    /\ TargetRequestConsistent
    /\ NoLostWaiter
    /\ CacheBound

FairSpec ==
    Init /\ [][Next]_vars
    /\ \A w \in Workers :
        WF_vars(BeginTarget(w))
        /\ WF_vars(LookupExisting(w))
        /\ WF_vars(LookupInsert(w))
        \* The implementation decides evict-or-fail synchronously inside one
        \* lookup; without this, a started target can stutter forever while
        \* an evictable cell waits for an action fairness never demands.
        /\ WF_vars(\E old \in CredentialKeys : LookupEvictAndInsert(w, old))
        /\ WF_vars(LookupCapacityFailure(w))
        /\ WF_vars(BeginSourceLoad(w))
        /\ WF_vars(SourceSucceeded(w))
        /\ WF_vars(SourceFailed(w))
        /\ WF_vars(RoleSucceeded(w))
        /\ WF_vars(RoleFailed(w))

EveryStartedTargetSettles ==
    \A w \in Workers :
      (targetCell[w] = TargetLoading) ~>
        (request[w][TargetKey[w]] \in {Ready, Failed, Cancelled})

====
