---------------- MODULE ApplicationTopology ----------------
EXTENDS FiniteSets, Naturals, Sequences

CONSTANTS Resources, Applications, Relations, MaxRows
ASSUME /\ Resources # {}
       /\ Applications # {}
       /\ Relations # {}
       /\ Cardinality(Resources) >= 2
       /\ Cardinality(Applications) >= 1
       /\ Cardinality(Relations) >= 1
       /\ MaxRows > 0

VARIABLES phase, inputs, inputsObserved, inputsCoverage, evidenceObserved,
          catalogCoverage, mappingCoverage, stackCoverage, graphObserved,
          graphCoverage, assigned, rejected, gaps, edges, decision, outsideResource,
          adverseSeen, recovered
vars == <<phase, inputs, inputsObserved, inputsCoverage, evidenceObserved,
          catalogCoverage, mappingCoverage, stackCoverage, graphObserved,
          graphCoverage, assigned, rejected, gaps, edges, decision,
          outsideResource, adverseSeen, recovered>>

Coverage == {"complete", "partial", "failed", "unobserved"}
Phase == {"collect", "published", "rejected"}
Decision == {"none", "grouped", "outside", "indeterminate"}
OutsideTarget == Resources \cup {"none"}
FirstResource == CHOOSE resource \in Resources: TRUE
SecondResource == CHOOSE resource \in Resources \ {FirstResource}: TRUE
OnlyApplication == CHOOSE application \in Applications: TRUE
OnlyRelation == CHOOSE relation \in Relations: TRUE
AssignedResources == {resource \in Resources : \E application \in Applications:
    <<resource, application>> \in assigned}
AssignedApplications == {application \in Applications : \E resource \in Resources:
    <<resource, application>> \in assigned}

Init ==
    /\ phase = "collect"
    /\ inputs = {}
    /\ inputsObserved = FALSE
    /\ inputsCoverage = "unobserved"
    /\ evidenceObserved = FALSE
    /\ catalogCoverage = "unobserved"
    /\ mappingCoverage = "unobserved"
    /\ stackCoverage = "unobserved"
    /\ graphObserved = FALSE
    /\ graphCoverage = "unobserved"
    /\ assigned = {}
    /\ rejected = {}
    /\ gaps = {}
    /\ edges = {}
    /\ decision = "none"
    /\ outsideResource = "none"
    /\ adverseSeen = FALSE
    /\ recovered = FALSE

ObserveGraph(coverage) ==
    /\ phase = "collect"
    /\ ~graphObserved
    /\ coverage \in {"complete", "partial"}
    /\ graphObserved' = TRUE
    /\ graphCoverage' = coverage
    /\ UNCHANGED <<phase, inputs, inputsObserved, inputsCoverage,
                    evidenceObserved, catalogCoverage, mappingCoverage,
                    stackCoverage, assigned, rejected, gaps, edges, decision,
                    outsideResource, adverseSeen, recovered>>

ObserveInputs(resources, coverage) ==
    /\ phase = "collect"
    /\ ~inputsObserved
    /\ assigned = {}
    /\ rejected = {}
    /\ gaps = {}
    /\ resources \subseteq Resources
    /\ Cardinality(resources) <= MaxRows
    /\ coverage \in Coverage
    /\ inputs' = resources
    /\ inputsObserved' = TRUE
    /\ inputsCoverage' = coverage
    /\ UNCHANGED <<phase, evidenceObserved, catalogCoverage, mappingCoverage,
                    stackCoverage, graphObserved, graphCoverage, assigned,
                    rejected, gaps, edges, decision, outsideResource,
                    adverseSeen, recovered>>

ObserveEvidence(catalog, mapping, stack) ==
    /\ phase = "collect"
    /\ ~evidenceObserved
    /\ catalog \in Coverage
    /\ mapping \in Coverage
    /\ stack \in Coverage
    /\ catalogCoverage' = catalog
    /\ mappingCoverage' = mapping
    /\ stackCoverage' = stack
    /\ evidenceObserved' = TRUE
    /\ UNCHANGED <<phase, inputs, inputsObserved, inputsCoverage,
                    graphObserved, graphCoverage, assigned, rejected,
                    gaps, edges, decision, outsideResource, adverseSeen,
                    recovered>>

EvaluateInput(resource, application) ==
    /\ phase = "collect"
    /\ resource \in inputs
    /\ resource \notin AssignedResources
    /\ resource \notin rejected
    /\ resource \notin gaps
    /\ application \in Applications
    /\ Cardinality(assigned) < MaxRows
    /\ assigned' = assigned \cup {<<resource, application>>}
    /\ UNCHANGED <<phase, inputs, inputsObserved, inputsCoverage,
                    evidenceObserved, catalogCoverage, mappingCoverage,
                    stackCoverage, graphObserved, graphCoverage, rejected,
                    gaps, edges, decision, outsideResource, adverseSeen, recovered>>

RejectInput(resource) ==
    /\ phase = "collect"
    /\ resource \in inputs
    /\ rejected' = rejected \cup {resource}
    /\ assigned' = {pair \in assigned : pair[1] # resource}
    /\ adverseSeen' = TRUE
    /\ UNCHANGED <<phase, inputs, inputsObserved, inputsCoverage,
                    evidenceObserved, catalogCoverage, mappingCoverage,
                    stackCoverage, graphObserved, graphCoverage, gaps,
                    edges, decision, outsideResource, recovered>>

MarkGap(resource) ==
    /\ phase = "collect"
    /\ resource \in inputs
    /\ gaps' = gaps \cup {resource}
    /\ assigned' = {pair \in assigned : pair[1] # resource}
    /\ adverseSeen' = TRUE
    /\ UNCHANGED <<phase, inputs, inputsObserved, inputsCoverage,
                    evidenceObserved, catalogCoverage, mappingCoverage,
                    stackCoverage, graphObserved, graphCoverage, rejected,
                    edges, decision, outsideResource, recovered>>

AddVerifiedDependency(from, to, relation) ==
    /\ phase = "collect"
    /\ from \in Resources
    /\ to \in Resources
    /\ relation \in Relations
    /\ edges' = edges \cup {<<from, to, relation>>}
    /\ UNCHANGED <<phase, inputs, inputsObserved, inputsCoverage,
                    evidenceObserved, catalogCoverage, mappingCoverage,
                    stackCoverage, graphObserved, graphCoverage, assigned,
                    rejected, gaps, decision, outsideResource, adverseSeen,
                    recovered>>

InvalidateGraphEdges ==
    /\ phase = "collect"
    /\ graphObserved
    /\ graphCoverage = "complete"
    /\ graphCoverage' = "partial"
    /\ edges' = {}
    /\ UNCHANGED <<phase, inputs, inputsObserved, inputsCoverage,
                    evidenceObserved, catalogCoverage, mappingCoverage,
                    stackCoverage, graphObserved, assigned, rejected, gaps,
                    decision, outsideResource, adverseSeen, recovered>>

PublishGrouped ==
    /\ phase = "collect"
    /\ graphObserved
    /\ inputsObserved
    /\ evidenceObserved
    /\ graphCoverage = "complete"
    /\ inputsCoverage = "complete"
    /\ catalogCoverage = "complete"
    /\ mappingCoverage = "complete"
    /\ stackCoverage = "complete"
    /\ rejected = {}
    /\ gaps = {}
    /\ AssignedResources = inputs
    /\ decision' = "grouped"
    /\ outsideResource' = "none"
    /\ assigned' = assigned
    /\ phase' = "published"
    /\ UNCHANGED <<inputs, inputsObserved, inputsCoverage,
                    evidenceObserved, catalogCoverage, mappingCoverage,
                    stackCoverage, graphObserved, graphCoverage, rejected,
                    gaps, edges, adverseSeen, recovered>>

PublishOutside(resource) ==
    /\ phase = "collect"
    /\ inputsObserved
    /\ evidenceObserved
    /\ graphObserved
    /\ resource \in inputs
    /\ resource \notin AssignedResources
    /\ rejected = {}
    /\ gaps = {}
    /\ graphCoverage = "complete"
    /\ inputsCoverage = "complete"
    /\ catalogCoverage = "complete"
    /\ mappingCoverage = "complete"
    /\ stackCoverage = "complete"
    /\ (~adverseSeen \/ recovered)
    /\ decision' = "outside"
    /\ outsideResource' = resource
    /\ ~\E pair \in assigned: pair[1] = resource
    /\ phase' = "published"
    /\ UNCHANGED <<inputs, inputsObserved, inputsCoverage,
                    evidenceObserved, catalogCoverage, mappingCoverage,
                    stackCoverage, graphObserved, graphCoverage, assigned,
                    rejected, gaps, edges, adverseSeen, recovered>>

RejectIncomplete ==
    /\ phase = "collect"
    /\ \/ graphCoverage # "complete"
       \/ inputsCoverage # "complete"
       \/ catalogCoverage # "complete"
       \/ mappingCoverage # "complete"
       \/ stackCoverage # "complete"
       \/ rejected # {}
       \/ gaps # {}
    /\ decision' = "indeterminate"
    /\ outsideResource' = "none"
    /\ phase' = "rejected"
    /\ UNCHANGED <<inputs, inputsObserved, inputsCoverage,
                    evidenceObserved, catalogCoverage, mappingCoverage,
                    stackCoverage, graphObserved, graphCoverage, assigned,
                    rejected, gaps, edges, adverseSeen, recovered>>

Recover ==
    /\ phase = "rejected"
    /\ phase' = "collect"
    /\ inputs' = {}
    /\ inputsObserved' = FALSE
    /\ inputsCoverage' = "unobserved"
    /\ evidenceObserved' = FALSE
    /\ catalogCoverage' = "unobserved"
    /\ mappingCoverage' = "unobserved"
    /\ stackCoverage' = "unobserved"
    /\ graphObserved' = FALSE
    /\ graphCoverage' = "unobserved"
    /\ assigned' = {}
    /\ rejected' = {}
    /\ gaps' = {}
    /\ edges' = {}
    /\ decision' = "none"
    /\ outsideResource' = "none"
    /\ recovered' = TRUE
    /\ UNCHANGED <<adverseSeen>>

CollectNext ==
    \/ \E coverage \in {"complete", "partial"}: ObserveGraph(coverage)
    \/ \E resources \in SUBSET Resources, coverage \in Coverage:
          ObserveInputs(resources, coverage)
    \/ \E catalog \in Coverage, mapping \in Coverage, stack \in Coverage:
          ObserveEvidence(catalog, mapping, stack)
    \/ \E resource \in Resources, application \in Applications:
          EvaluateInput(resource, application)
    \/ \E resource \in Resources: RejectInput(resource)
    \/ \E resource \in Resources: MarkGap(resource)
    \/ \E from \in Resources, to \in Resources, relation \in Relations:
          AddVerifiedDependency(from, to, relation)
    \/ InvalidateGraphEdges
    \/ PublishGrouped
    \/ \E resource \in Resources: PublishOutside(resource)
    \/ RejectIncomplete

TerminalStutter ==
    /\ phase \in {"published", "rejected"}
    /\ UNCHANGED vars

Next == CollectNext \/ Recover \/ TerminalStutter
Spec == Init /\ [][Next]_vars
SafetySpec == Init /\ [][CollectNext \/ TerminalStutter]_vars

HappyNext ==
    \/ ObserveGraph("complete")
    \/ ObserveInputs(Resources, "complete")
    \/ ObserveEvidence("complete", "complete", "complete")
    \/ AddVerifiedDependency(FirstResource, SecondResource, OnlyRelation)
    \/ \E resource \in Resources, application \in Applications:
          EvaluateInput(resource, application)
    \/ PublishGrouped
HappySpec == Init /\ [][HappyNext \/ TerminalStutter]_vars

AdverseNext ==
    \/ ObserveGraph("complete")
    \/ ObserveInputs(Resources, "complete")
    \/ ObserveEvidence("complete", "complete", "complete")
    \/ \E resource \in Resources, application \in Applications:
          EvaluateInput(resource, application)
    \/ RejectInput(FirstResource)
    \/ RejectIncomplete
    \/ Recover
    \/ ObserveGraph("complete")
    \/ ObserveInputs(Resources, "complete")
    \/ ObserveEvidence("complete", "complete", "complete")
    \/ EvaluateInput(SecondResource, OnlyApplication)
    \/ PublishOutside(FirstResource)
AdverseSpec == Init /\ [][AdverseNext \/ TerminalStutter]_vars

BoundaryNext ==
    \/ ObserveGraph("complete")
    \/ ObserveInputs({}, "complete")
    \/ ObserveEvidence("complete", "complete", "complete")
    \/ PublishGrouped
BoundarySpec == Init /\ [][BoundaryNext \/ TerminalStutter]_vars

RecoveryNext ==
    \/ ObserveGraph("complete")
    \/ ObserveInputs(Resources, "complete")
    \/ ObserveEvidence("complete", "complete", "complete")
    \/ RejectInput(FirstResource)
    \/ MarkGap(SecondResource)
    \/ RejectIncomplete
    \/ Recover
    \/ ObserveGraph("complete")
    \/ ObserveInputs(Resources, "complete")
    \/ ObserveEvidence("complete", "complete", "complete")
    \/ EvaluateInput(FirstResource, OnlyApplication)
    \/ EvaluateInput(SecondResource, OnlyApplication)
    \/ PublishGrouped
RecoverySpec == Init /\ [][RecoveryNext \/ TerminalStutter]_vars

TypeOK ==
    /\ phase \in Phase
    /\ inputs \subseteq Resources
    /\ inputsObserved \in BOOLEAN
    /\ inputsCoverage \in Coverage
    /\ evidenceObserved \in BOOLEAN
    /\ catalogCoverage \in Coverage
    /\ mappingCoverage \in Coverage
    /\ stackCoverage \in Coverage
    /\ graphObserved \in BOOLEAN
    /\ graphCoverage \in Coverage
    /\ assigned \subseteq (Resources \X Applications)
    /\ rejected \subseteq Resources
    /\ gaps \subseteq Resources
    /\ edges \subseteq (Resources \X Resources \X Relations)
    /\ decision \in Decision
    /\ outsideResource \in OutsideTarget
    /\ adverseSeen \in BOOLEAN
    /\ recovered \in BOOLEAN

NoUnverifiedOutside == decision = "outside" =>
    /\ inputsObserved
    /\ evidenceObserved
    /\ graphObserved
    /\ outsideResource \in inputs
    /\ outsideResource \notin AssignedResources
    /\ graphCoverage = "complete"
    /\ inputsCoverage = "complete"
    /\ catalogCoverage = "complete"
    /\ mappingCoverage = "complete"
    /\ stackCoverage = "complete"
    /\ gaps = {}
    /\ rejected = {}

NoStalePublication == phase = "collect" =>
    /\ decision = "none"
    /\ outsideResource = "none"
OutsideTargetCoherent == decision = "outside" =>
    /\ outsideResource \in inputs
    /\ outsideResource \notin AssignedResources
GapsNeverProveOutside == gaps # {} => decision # "outside"
MembershipIdentityPreserved == AssignedResources \subseteq inputs
EdgeDirectionPreserved == edges \subseteq (Resources \X Resources \X Relations)
CompleteEmptyOnlyWhenObserved == decision = "grouped" /\ inputs = {} =>
    /\ inputsObserved
    /\ evidenceObserved
    /\ graphObserved
    /\ inputsCoverage = "complete"
    /\ graphCoverage = "complete"
    /\ catalogCoverage = "complete"
    /\ mappingCoverage = "complete"
    /\ stackCoverage = "complete"

HappyWitness ==
    /\ phase = "published"
    /\ decision = "grouped"
    /\ inputsObserved
    /\ evidenceObserved
    /\ graphObserved
    /\ edges = {<<FirstResource, SecondResource, OnlyRelation>>}
    /\ Cardinality(AssignedResources) = 2
    /\ Cardinality(AssignedApplications) = 1
    /\ Cardinality(inputs) = 2
    /\ AssignedResources = inputs

FailureWitness ==
    /\ phase = "published"
    /\ decision = "outside"
    /\ adverseSeen
    /\ recovered
    /\ inputsObserved
    /\ evidenceObserved
    /\ graphObserved
    /\ rejected = {}
    /\ gaps = {}
    /\ inputsCoverage = "complete"
    /\ graphCoverage = "complete"
    /\ catalogCoverage = "complete"
    /\ mappingCoverage = "complete"
    /\ stackCoverage = "complete"
    /\ outsideResource \in inputs
    /\ outsideResource \notin AssignedResources
    /\ AssignedResources # inputs

BoundaryWitness ==
    /\ phase = "published"
    /\ decision = "grouped"
    /\ inputsObserved
    /\ evidenceObserved
    /\ graphObserved
    /\ inputs = {}
    /\ assigned = {}
    /\ rejected = {}
    /\ gaps = {}
    /\ graphCoverage = "complete"
    /\ inputsCoverage = "complete"
    /\ catalogCoverage = "complete"
    /\ mappingCoverage = "complete"
    /\ stackCoverage = "complete"

RecoveryWitness ==
    /\ phase = "published"
    /\ decision = "grouped"
    /\ adverseSeen
    /\ recovered
    /\ rejected = {}
    /\ gaps = {}
    /\ inputsObserved
    /\ evidenceObserved
    /\ graphObserved
    /\ gaps = {}
    /\ rejected = {}
    /\ Cardinality(AssignedResources) = 2
    /\ Cardinality(AssignedApplications) = 1
    /\ graphCoverage = "complete"
    /\ inputsCoverage = "complete"
    /\ catalogCoverage = "complete"
    /\ mappingCoverage = "complete"
    /\ stackCoverage = "complete"
    /\ AssignedResources = inputs
NotReachedHappy == ~HappyWitness
NotReachedFailure == ~FailureWitness
NotReachedBoundary == ~BoundaryWitness
NotReachedRecovery == ~RecoveryWitness

THEOREM Spec => []TypeOK
THEOREM Spec => []NoUnverifiedOutside
THEOREM Spec => []NoStalePublication
THEOREM Spec => []GapsNeverProveOutside
THEOREM Spec => []MembershipIdentityPreserved
THEOREM Spec => []EdgeDirectionPreserved
THEOREM Spec => []CompleteEmptyOnlyWhenObserved

=============================================================================
