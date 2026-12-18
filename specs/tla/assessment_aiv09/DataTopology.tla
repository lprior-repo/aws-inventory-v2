---- MODULE DataTopology ----
EXTENDS Naturals, FiniteSets, Sequences
CONSTANTS Stores, NonStores, Targets, Relations, Scenarios, MaxCalls, Scenario
ASSUME /\ Stores = {"store-a", "store-b"}
       /\ NonStores = {"replication-config"}
       /\ Targets = Stores \cup {"missing"}
       /\ Relations = {"ACCESSES", "REPLICATES_FROM", "USES_VOLUME"}
       /\ Scenarios = {"happy", "access", "adverse", "ambiguous", "boundary", "partial", "failure", "recovery", "unverified", "verified-no-edge", "unsupported"}
       /\ MaxCalls = 4
       /\ Scenario \in Scenarios \cup {"all"}
VARIABLES phase, scenario, coverage, inputStores, inputEdges, publishedStores,
    publishedLinks, publishedEdges, topology, calls, successful, evidenceSuccessful
vars == <<phase, scenario, coverage, inputStores, inputEdges, publishedStores,
    publishedLinks, publishedEdges, topology, calls, successful, evidenceSuccessful>>

NoTopology == "NoTopology"
UnknownTopology == "Unknown"
IsolatedTopology == "Isolated"
ConnectedTopology == "Connected"

Resolved(edge) == edge.status = "standalone"
StoreReplication(edge) == edge.relation = "REPLICATES_FROM"
    /\ edge.source \in Stores /\ edge.target \in Stores
TypedEdge(edge) == Resolved(edge)
    /\ ((edge.relation = "ACCESSES" /\ (edge.source \in Stores \/ edge.target \in Stores))
        \/ StoreReplication(edge))
DataLink(edge) == edge.source \in Stores \/ edge.target \in Stores
PossibleEndpoint(edge, store) == edge.source = store \/ edge.target = store
    \/ (edge.status = "ambiguous" /\ store \in edge.candidates)
ExpectedEdges(edges) == {edge \in edges : DataLink(edge)}
DataStores(nodes) == nodes \cap Stores
TypedEdges(edges) == {edge \in edges : TypedEdge(edge)}
TopologyFor(store, links, edges, complete) ==
    IF \E edge \in edges : TypedEdge(edge) /\ PossibleEndpoint(edge, store)
    THEN ConnectedTopology
    ELSE IF ~complete \/ \E edge \in links : PossibleEndpoint(edge, store)
    THEN UnknownTopology
    ELSE IsolatedTopology

ExpectedInputStores ==
    CASE scenario = "happy" -> Stores
      [] scenario = "access" -> Stores
      [] scenario = "adverse" -> Stores
      [] scenario = "boundary" -> {"store-a"}
      [] scenario = "partial" -> Stores
      [] scenario = "recovery" -> Stores
      [] scenario = "failure" -> Stores
      [] scenario = "unsupported" -> Stores
      [] OTHER -> Stores
HappyEdge == [source |-> "store-a", relation |-> "REPLICATES_FROM",
    target |-> "store-b", candidates |-> {}, status |-> "standalone"]
AccessEdge == [source |-> "store-a", relation |-> "ACCESSES",
    target |-> "store-b", candidates |-> {}, status |-> "standalone"]
UnresolvedAccess == [source |-> "store-a", relation |-> "ACCESSES",
    target |-> "store-b", candidates |-> {}, status |-> "unresolved"]
UnverifiedReplication == [source |-> "store-a", relation |-> "REPLICATES_FROM",
    target |-> "store-b", candidates |-> {}, status |-> "claim"]
AmbiguousReplication == [source |-> "store-a", relation |-> "REPLICATES_FROM",
    target |-> "missing", candidates |-> {"store-a", "store-b"}, status |-> "ambiguous"]
VerifiedWithoutEdge == [source |-> "store-a", relation |-> "REPLICATES_FROM",
    target |-> "store-b", candidates |-> {}, status |-> "verified"]
NonDataEdge == [source |-> "replication-config", relation |-> "REPLICATES_FROM",
    target |-> "store-a", candidates |-> {}, status |-> "standalone"]
ExpectedInputEdges ==
    CASE scenario = "happy" -> {HappyEdge}
      [] scenario = "access" -> {AccessEdge}
      [] scenario = "adverse" -> {UnresolvedAccess}
      [] scenario = "ambiguous" -> {AmbiguousReplication}
      [] scenario = "boundary" -> {}
      [] scenario = "partial" -> {}
      [] scenario = "recovery" -> {HappyEdge}
      [] scenario = "failure" -> {}
      [] scenario = "unverified" -> {UnverifiedReplication}
      [] scenario = "verified-no-edge" -> {VerifiedWithoutEdge}
      [] scenario = "unsupported" -> {NonDataEdge}
      [] OTHER -> {}
ExpectedCoverage == IF scenario = "partial" THEN "Partial" ELSE "Complete"
AllowedScenarios == IF Scenario = "all" THEN Scenarios ELSE {Scenario}

Init == /\ phase = "ready"
    /\ scenario \in AllowedScenarios
    /\ coverage = ExpectedCoverage
    /\ inputStores = ExpectedInputStores
    /\ inputEdges = ExpectedInputEdges
    /\ publishedStores = {}
    /\ publishedLinks = {}
    /\ publishedEdges = {}
    /\ topology = [store \in Stores |-> NoTopology]
    /\ calls = 0
    /\ successful = FALSE
    /\ evidenceSuccessful = FALSE

Project ==
    /\ phase = "ready" /\ calls < MaxCalls
    /\ scenario # "failure"
    /\ publishedStores' = DataStores(inputStores)
    /\ publishedLinks' = ExpectedEdges(inputEdges)
    /\ publishedEdges' = {edge \in ExpectedEdges(inputEdges) : TypedEdge(edge)}
    /\ topology' = [store \in Stores |->
        IF store \notin DataStores(inputStores) THEN NoTopology
        ELSE TopologyFor(store, ExpectedEdges(inputEdges),
            {edge \in ExpectedEdges(inputEdges) : TypedEdge(edge)}, coverage = "Complete")]
    /\ phase' = "published"
    /\ calls' = calls + 1
    /\ successful' = TRUE
    /\ evidenceSuccessful' = (ExpectedEdges(inputEdges) # {} /\
        \A edge \in ExpectedEdges(inputEdges) : TypedEdge(edge) /\
            (edge.relation = "ACCESSES" \/ StoreReplication(edge)))
    /\ UNCHANGED <<scenario, coverage, inputStores, inputEdges>>

Reject ==
    /\ phase = "ready" /\ calls < MaxCalls
    /\ scenario = "failure"
    /\ phase' = "rejected"
    /\ publishedStores' = {}
    /\ publishedLinks' = {}
    /\ publishedEdges' = {}
    /\ topology' = [store \in Stores |-> NoTopology]
    /\ calls' = calls + 1
    /\ successful' = FALSE
    /\ evidenceSuccessful' = FALSE
    /\ UNCHANGED <<scenario, coverage, inputStores, inputEdges>>

RejectedAfterValid ==
    /\ phase = "published"     /\ scenario = "recovery" /\ calls = 1
    /\ inputEdges = {HappyEdge}
    /\ publishedStores = Stores
    /\ publishedLinks = {HappyEdge}
    /\ publishedEdges = {HappyEdge}
    /\ phase' = "rejected"
    /\ coverage' = coverage
    /\ inputEdges' = {UnresolvedAccess}
    /\ publishedStores' = {}
    /\ publishedLinks' = {}
    /\ publishedEdges' = {}
    /\ topology' = [store \in Stores |-> NoTopology]
    /\ calls' = calls + 1
    /\ successful' = FALSE
    /\ evidenceSuccessful' = FALSE
    /\ UNCHANGED <<scenario, coverage, inputStores>>

Recover ==
    /\ phase = "rejected"
    /\ evidenceSuccessful' = FALSE
    /\ scenario = "recovery" /\ calls = 2
    /\ phase' = "ready"
    /\ coverage' = "Complete"
    /\ inputStores' = Stores
    /\ inputEdges' = {HappyEdge}
    /\ publishedStores' = {}
    /\ publishedLinks' = {}
    /\ publishedEdges' = {}
    /\ topology' = [store \in Stores |-> NoTopology]
    /\ calls' = calls + 1
    /\ successful' = FALSE
    /\ evidenceSuccessful' = FALSE
    /\ UNCHANGED scenario

Step == Project \/ Reject \/ RejectedAfterValid \/ Recover

Next == Step \/ (calls = MaxCalls /\ UNCHANGED vars)
    \/ (phase = "published" /\ scenario # "recovery" /\ UNCHANGED vars)
    \/ (phase = "rejected" /\ scenario # "recovery" /\ UNCHANGED vars)
Spec == Init /\ [][Next]_vars

TypeOK == /\ phase \in {"ready", "published", "rejected"}
    /\ scenario \in Scenarios
    /\ coverage \in {"Complete", "Partial"}
    /\ inputStores \subseteq Stores \cup NonStores
    /\ inputEdges \subseteq [source : Stores \cup NonStores,
        relation : Relations, target : Targets, candidates : SUBSET Stores,
        status : {"standalone", "verified", "unresolved", "claim", "ambiguous"}]
    /\ (\A edge \in inputEdges : edge.status = "ambiguous" => edge.target = "missing")
    /\ publishedStores \subseteq Stores
    /\ publishedLinks \subseteq inputEdges
    /\ publishedEdges \subseteq publishedLinks
    /\ topology \in [Stores -> {NoTopology, UnknownTopology, IsolatedTopology, ConnectedTopology}]
    /\ calls \in 0..MaxCalls
    /\ successful \in BOOLEAN
    /\ evidenceSuccessful \in BOOLEAN

InputWellFormed ==
    /\ (scenario = "happy" => inputEdges = {HappyEdge})
    /\ (scenario = "recovery" /\ phase \in {"ready", "published"} => inputEdges = {HappyEdge})
    /\ (scenario = "recovery" /\ phase = "rejected" => inputEdges = {UnresolvedAccess})
    /\ (scenario = "adverse" => inputEdges = {UnresolvedAccess})
    /\ (scenario = "ambiguous" => inputEdges = {AmbiguousReplication})
    /\ (scenario = "boundary" => inputStores = {"store-a"} /\ inputEdges = {})
    /\ (scenario = "partial" => coverage = "Partial" /\ inputEdges = {})
    /\ (scenario = "failure" => phase \in {"ready", "rejected"})

NoFabricatedOrReciprocal ==
    /\ publishedLinks \subseteq inputEdges
    /\ publishedEdges \subseteq publishedLinks
    /\ (\A edge \in publishedLinks : DataLink(edge))
    /\ (\A edge \in publishedEdges : Resolved(edge))
    /\ (\A edge \in publishedEdges : edge.relation = "REPLICATES_FROM" => StoreReplication(edge))
    /\ (\A store \in Stores : topology[store] = ConnectedTopology
        => \E edge \in publishedEdges :
            (edge.source = store \/ edge.target = store))

CoverageSound ==
    /\ (coverage = "Partial" => \A store \in publishedStores : topology[store] # IsolatedTopology)
    /\ (\A store \in publishedStores : topology[store] = IsolatedTopology
        => coverage = "Complete" /\ ~\E edge \in publishedLinks :
            PossibleEndpoint(edge, store))
    /\ (phase = "rejected" => publishedStores = {} /\ publishedLinks = {} /\ publishedEdges = {})
    /\ (evidenceSuccessful => successful /\ publishedEdges # {}
        /\ \A edge \in publishedEdges : TypedEdge(edge))
    /\ (successful /\ publishedEdges = {} => ~evidenceSuccessful)

HappyWitness == scenario = "happy" /\ phase = "published"
    /\ publishedStores = Stores /\ publishedLinks = {HappyEdge} /\ HappyEdge \in publishedEdges
    /\ evidenceSuccessful
    /\ topology["store-a"] = ConnectedTopology
    /\ topology["store-b"] = ConnectedTopology
AdverseWitness == scenario = "adverse" /\ phase = "published"
    /\ publishedStores = Stores /\ publishedLinks = {UnresolvedAccess}
    /\ publishedEdges = {} /\ successful /\ ~evidenceSuccessful
    /\ topology["store-a"] = UnknownTopology /\ topology["store-b"] = UnknownTopology
BoundaryWitness == scenario = "boundary" /\ phase = "published"
    /\ publishedStores = {"store-a"} /\ publishedLinks = {} /\ publishedEdges = {}
    /\ successful /\ ~evidenceSuccessful
    /\ topology["store-a"] = IsolatedTopology
PartialWitness == scenario = "partial" /\ phase = "published"
    /\ publishedStores = Stores /\ publishedLinks = {} /\ publishedEdges = {}
    /\ successful /\ ~evidenceSuccessful
    /\ topology["store-a"] = UnknownTopology
    /\ topology["store-b"] = UnknownTopology
RecoveryWitness == scenario = "recovery" /\ calls = 4
    /\ phase = "published" /\ publishedStores = Stores
    /\ publishedLinks = {HappyEdge} /\ publishedEdges = {HappyEdge} /\ successful /\ evidenceSuccessful
AmbiguousWitness == scenario = "ambiguous" /\ phase = "published"
    /\ publishedLinks = {AmbiguousReplication} /\ publishedEdges = {}
    /\ AmbiguousReplication.candidates = Stores
    /\ successful /\ ~evidenceSuccessful
    /\ topology["store-a"] = UnknownTopology
    /\ topology["store-b"] = UnknownTopology
UnverifiedWitness == scenario = "unverified" /\ phase = "published"
    /\ publishedLinks = {UnverifiedReplication} /\ publishedEdges = {}
    /\ successful /\ ~evidenceSuccessful
    /\ topology["store-a"] = UnknownTopology
VerifiedNoEdgeWitness == scenario = "verified-no-edge" /\ phase = "published"
    /\ publishedLinks = {VerifiedWithoutEdge} /\ publishedEdges = {}
    /\ successful /\ ~evidenceSuccessful
    /\ topology["store-a"] = UnknownTopology
UnsupportedWitness == scenario = "unsupported" /\ phase = "published"
    /\ publishedLinks = {NonDataEdge} /\ publishedEdges = {}
    /\ successful /\ ~evidenceSuccessful
    /\ topology["store-a"] = UnknownTopology
RecoverySequenceWitness == scenario = "recovery" /\ phase = "published" /\ calls = 4
    /\ successful /\ evidenceSuccessful /\ publishedEdges = {HappyEdge}
    /\ publishedStores = Stores /\ publishedLinks = {HappyEdge}
    /\ inputEdges = {HappyEdge} /\ coverage = "Complete"
    /\ topology["store-a"] = ConnectedTopology
    /\ topology["store-b"] = ConnectedTopology
RejectedAfterValidWitness == scenario = "recovery" /\ phase = "rejected"
    /\ calls = 2 /\ inputEdges = {UnresolvedAccess} /\ ~successful /\ ~evidenceSuccessful
    /\ publishedStores = {} /\ publishedLinks = {} /\ publishedEdges = {}
AccessWitness == scenario = "access" /\ phase = "published"
    /\ publishedLinks = {AccessEdge} /\ publishedEdges = {AccessEdge}
    /\ evidenceSuccessful
    /\ topology["store-a"] = ConnectedTopology
    /\ topology["store-b"] = ConnectedTopology
FailureWitness == scenario = "failure" /\ phase = "rejected"
    /\ publishedStores = {} /\ publishedLinks = {} /\ publishedEdges = {}
    /\ ~successful /\ ~evidenceSuccessful
NoPublicationNoOutput == ((phase = "published") = successful)
PublicationAndEvidenceDistinct == (evidenceSuccessful => successful
    /\ publishedEdges # {}
    /\ \A edge \in publishedEdges : TypedEdge(edge))
DirectionalReplication ==
    /\ (HappyEdge \in publishedEdges => HappyEdge.source = "store-a" /\ HappyEdge.target = "store-b")
    /\ (AccessEdge \in publishedEdges => AccessEdge.source = "store-a" /\ AccessEdge.target = "store-b")
Safety == NoFabricatedOrReciprocal /\ CoverageSound /\ PublicationAndEvidenceDistinct
    /\ DirectionalReplication

WitnessSpec == Spec
    /\ CASE scenario = "happy" -> <>HappyWitness
      [] scenario = "adverse" -> <>AdverseWitness
      [] scenario = "boundary" -> <>BoundaryWitness
      [] scenario = "partial" -> <>PartialWitness
      [] scenario = "recovery" -> <>RecoveryWitness
      [] scenario = "access" -> <>AccessWitness
      [] scenario = "ambiguous" -> <>AmbiguousWitness
      [] scenario = "verified-no-edge" -> <>VerifiedNoEdgeWitness
      [] scenario = "unsupported" -> <>UnsupportedWitness
      [] scenario = "failure" -> <>FailureWitness
      [] scenario = "unverified" -> <>UnverifiedWitness
      [] OTHER -> <>UnverifiedWitness
RejectedAfterValidSpec == Spec /\ <>RejectedAfterValidWitness
RecoverySequenceSpec == Spec /\ <>RecoverySequenceWitness

NotReachedHappy == ~HappyWitness
NotReachedAdverse == ~AdverseWitness
NotReachedBoundary == ~BoundaryWitness
NotReachedPartial == ~PartialWitness
NotReachedRecovery == ~RecoveryWitness
NotReachedRecoverySequence == ~RecoverySequenceWitness
NotReachedUnverified == ~UnverifiedWitness
NotReachedFailure == ~FailureWitness
NotReachedAccess == ~AccessWitness
NotReachedAmbiguous == ~AmbiguousWitness
NotReachedVerifiedNoEdge == ~VerifiedNoEdgeWitness
NotReachedUnsupported == ~UnsupportedWitness
NotReachedRejectedAfterValid == ~RejectedAfterValidWitness
====
