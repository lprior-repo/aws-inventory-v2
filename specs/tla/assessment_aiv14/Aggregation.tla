---- MODULE Aggregation ----
EXTENDS Integers, FiniteSets, Sequences
CONSTANTS MaxNodes, Threshold, ScopeA, ScopeB, ScopeC, PartialCoverage,
          EdgeOrder, EdgeSources, EdgeTargets, VerifiedEdges,
          MaxOutputItems, RejectOutputItems
VARIABLES members, groups, groupSummaries, published, publishedSummaries,
          publishedRoutes, cursor, phase, failed, rejected
vars == <<members, groups, groupSummaries, published, publishedSummaries,
          publishedRoutes, cursor, phase, failed, rejected>>

Identity == 1..MaxNodes
ModelEdgeOrder == <<"incoming", "verified", "compound", "ambiguous">>
ModelEdgeSources == [incoming |-> 6, verified |-> 1, compound |-> 1, ambiguous |-> 1]
ModelEdgeTargets == [incoming |-> {4, 5}, verified |-> {2}, compound |-> {4}, ambiguous |-> {4, 5}]
ModelVerifiedEdges == {"verified"}
EdgeIds == {EdgeOrder[i] : i \in 1..Len(EdgeOrder)}
UnresolvedEdgeIds == EdgeIds \ VerifiedEdges
NegativeOne == 0 - 1
Scope(i) == IF i <= ScopeA THEN 1
           ELSE IF i <= ScopeA + ScopeB THEN 2
           ELSE 3
ScopeMembers(i) == {j \in members : Scope(j) = Scope(i)}
ScopeEnd(i) == IF Scope(i) = 1 THEN ScopeA
               ELSE IF Scope(i) = 2 THEN ScopeA + ScopeB
               ELSE MaxNodes
MemberSequence(selected) ==
    [i \in 1..Cardinality(selected) |->
        CHOOSE member \in Identity : member \in selected
            /\ Cardinality({prior \in Identity : prior < member /\ prior \in selected}) = i - 1]
RangeSet(sequence) == {sequence[i] : i \in 1..Len(sequence)}
Covered(output) == UNION {RangeSet(output[i]) : i \in 1..Len(output)}
Disjoint(output) ==
    \A i, j \in 1..Len(output) : i # j => RangeSet(output[i]) \cap RangeSet(output[j]) = {}
Sorted(output) ==
    \A i \in 1..Len(output) :
        \A j \in 1..(Len(output[i]) - 1) : output[i][j] < output[i][j + 1]
StableOutput(output) ==
    \A i, j \in 1..Len(output) : i < j => output[i][Len(output[i])] < output[j][1]
SingleScope(output) ==
    \A i \in 1..Len(output) :
        \A j \in 1..Len(output[i]) : Scope(output[i][j]) = Scope(output[i][1])
ExactGrouping(output) ==
    \A i \in 1..Len(output) :
        IF Cardinality(ScopeMembers(output[i][1])) >= Threshold
        THEN RangeSet(output[i]) = ScopeMembers(output[i][1])
        ELSE Len(output[i]) = 1
UnresolvedFor(selected) == Cardinality(
    {edge \in EdgeIds : edge \notin VerifiedEdges
        /\ EdgeSources[edge] \in selected})
SpeculativeTargets(selected) == Cardinality(
    {edge \in EdgeIds : edge \notin VerifiedEdges
        /\ EdgeSources[edge] \notin selected
        /\ EdgeTargets[edge] \cap selected # {}})
SummaryCorrect(output, rows) ==
    /\ Len(output) = Len(rows)
    /\ \A i \in 1..Len(output) :
        /\ rows[i].incomplete = PartialCoverage
        /\ rows[i].unresolved = IF Len(output[i]) >= Threshold
                                  THEN UnresolvedFor(RangeSet(output[i]))
                                  ELSE 0
OutputIndex(output, member) ==
    CHOOSE i \in 0..(Len(output) - 1) : member \in RangeSet(output[i + 1])
RouteFor(edge, output) ==
    <<edge,
      OutputIndex(output, EdgeSources[edge]),
      IF edge \in VerifiedEdges
      THEN OutputIndex(output, CHOOSE member \in EdgeTargets[edge] : TRUE)
      ELSE NegativeOne>>
RoutesFor(output) == [i \in 1..Len(EdgeOrder) |-> RouteFor(EdgeOrder[i], output)]
RouteCorrect(output, routes) ==
    /\ Len(routes) = Len(EdgeOrder)
    /\ \A i \in 1..Len(EdgeOrder) : routes[i] = RouteFor(EdgeOrder[i], output)
    /\ {routes[i][1] : i \in 1..Len(routes)} = EdgeIds
    /\ Cardinality({routes[i][1] : i \in 1..Len(routes)}) = Len(routes)
InputOK ==
    /\ ScopeA > 0 /\ ScopeB > 0 /\ ScopeC > 0
    /\ ScopeA = 3 /\ ScopeB = 2 /\ ScopeC = 1
    /\ ScopeA + ScopeB + ScopeC = MaxNodes
    /\ Threshold > 0 /\ PartialCoverage \in BOOLEAN
    /\ Len(EdgeOrder) = Cardinality(EdgeIds)
    /\ EdgeSources \in [EdgeIds -> Identity]
    /\ EdgeTargets \in [EdgeIds -> SUBSET Identity]
    /\ VerifiedEdges \subseteq EdgeIds
    /\ \A edge \in VerifiedEdges : Cardinality(EdgeTargets[edge]) = 1
    /\ EdgeOrder = ModelEdgeOrder
    /\ EdgeSources = ModelEdgeSources
    /\ EdgeTargets = ModelEdgeTargets
    /\ VerifiedEdges = ModelVerifiedEdges
    /\ MaxOutputItems > 0
    /\ RejectOutputItems \in 1..MaxOutputItems

Init ==
    /\ members = Identity
    /\ groups = <<>>
    /\ groupSummaries = <<>>
    /\ published = <<>>
    /\ publishedSummaries = <<>>
    /\ publishedRoutes = <<>>
    /\ cursor = 1
    /\ phase = "build"
    /\ failed = FALSE
    /\ rejected = FALSE

GroupStep ==
    /\ phase \in {"build", "reject-build", "recovery-build"}
    /\ cursor \in members
    /\ Len(groups) < MaxOutputItems
    /\ LET scopeMembers == ScopeMembers(cursor)
           aggregate == Cardinality(scopeMembers) >= Threshold
           selected == IF aggregate THEN scopeMembers ELSE {cursor}
           sequence == IF aggregate THEN MemberSequence(selected) ELSE <<cursor>>
       IN /\ groups' = Append(groups, sequence)
          /\ groupSummaries' = Append(groupSummaries,
              [incomplete |-> PartialCoverage,
               unresolved |-> IF aggregate THEN UnresolvedFor(selected) ELSE 0])
          /\ cursor' = IF aggregate THEN ScopeEnd(cursor) + 1 ELSE cursor + 1
    /\ UNCHANGED <<members, published, publishedSummaries, publishedRoutes,
                   phase, failed, rejected>>

FinishInitial ==
    /\ phase = "build"
    /\ cursor > MaxNodes
    /\ published' = groups
    /\ publishedSummaries' = groupSummaries
    /\ publishedRoutes' = RoutesFor(groups)
    /\ phase' = "published"
    /\ UNCHANGED <<members, groups, groupSummaries, cursor, failed, rejected>>

StartRejectedReplacement ==
    /\ phase = "published"
    /\ published # <<>>
    /\ groups' = <<>>
    /\ groupSummaries' = <<>>
    /\ published' = <<>>
    /\ publishedSummaries' = <<>>
    /\ publishedRoutes' = <<>>
    /\ cursor' = 1
    /\ phase' = "reject-build"
    /\ UNCHANGED <<members, failed, rejected>>

RejectReplacement ==
    /\ phase = "reject-build"
    /\ Len(groups) >= RejectOutputItems
    /\ published' = <<>>
    /\ publishedSummaries' = <<>>
    /\ publishedRoutes' = <<>>
    /\ groups' = <<>>
    /\ groupSummaries' = <<>>
    /\ cursor' = 1
    /\ phase' = "recovery-build"
    /\ failed' = TRUE
    /\ rejected' = TRUE
    /\ UNCHANGED members

FinishRecovery ==
    /\ phase = "recovery-build"
    /\ cursor > MaxNodes
    /\ published' = groups
    /\ publishedSummaries' = groupSummaries
    /\ publishedRoutes' = RoutesFor(groups)
    /\ phase' = "done"
    /\ failed' = FALSE
    /\ UNCHANGED <<members, groups, groupSummaries, cursor, rejected>>

TerminalStutter ==
    /\ phase = "done"
    /\ UNCHANGED vars

Next == GroupStep \/ FinishInitial \/ StartRejectedReplacement
        \/ RejectReplacement \/ FinishRecovery \/ TerminalStutter
Spec == Init /\ [][Next]_vars
       /\ WF_vars(GroupStep)
       /\ WF_vars(FinishInitial \/ StartRejectedReplacement
                    \/ RejectReplacement \/ FinishRecovery)

TypeOK ==
    /\ InputOK
    /\ members = Identity
    /\ groups \in Seq(Seq(Identity))
    /\ groupSummaries \in Seq([incomplete: BOOLEAN, unresolved: 0..Cardinality(EdgeIds)])
    /\ published \in Seq(Seq(Identity))
    /\ publishedSummaries \in Seq([incomplete: BOOLEAN, unresolved: 0..Cardinality(EdgeIds)])
    /\ publishedRoutes \in Seq(EdgeIds \X (0..MaxOutputItems - 1) \X (NegativeOne..(MaxOutputItems - 1)))
    /\ cursor \in 1..(MaxNodes + 1)
    /\ phase \in {"build", "published", "reject-build", "recovery-build", "done"}
    /\ failed \in BOOLEAN
    /\ rejected \in BOOLEAN
InitialPartitionProgress ==
    phase \in {"build", "published", "reject-build"}
        => Covered(groups) = {member \in Identity : member < cursor}
RecoveryPartitionProgress ==
    phase = "recovery-build"
        => Covered(groups) = {member \in Identity : member < cursor}
MembershipConserved ==
    IF phase = "done" THEN Covered(published) = members
    ELSE Covered(groups) \subseteq members
GroupsDisjoint == Disjoint(groups) /\ (phase = "done" => Disjoint(published))
StableSortedGroups == Sorted(groups) /\ (phase = "done" => Sorted(published))
StableSetsRemainOrdered == StableOutput(groups) /\ (phase = "done" => StableOutput(published))
GroupsStayInOneScope == SingleScope(groups) /\ (phase = "done" => SingleScope(published))
ThresholdGroupingIsExact == ExactGrouping(groups) /\ (phase = "done" => ExactGrouping(published))
SummaryNeverLosesUnknowns == SummaryCorrect(groups, groupSummaries)
    /\ (phase = "done" => SummaryCorrect(published, publishedSummaries))
OutputBound == Len(groups) <= MaxOutputItems
PreviousSnapshotClearsAtReplacementStart ==
    phase = "reject-build" =>
        published = <<>> /\ publishedSummaries = <<>> /\ publishedRoutes = <<>>
NoStaleOutputOnFailure == failed =>
    published = <<>> /\ publishedSummaries = <<>> /\ publishedRoutes = <<>>
RejectedOutputCleared == rejected /\ phase = "recovery-build" =>
    published = <<>> /\ publishedSummaries = <<>> /\ publishedRoutes = <<>>
SuccessfulPublicationMatchesBuilt == phase = "done" =>
    /\ published = groups
    /\ publishedSummaries = groupSummaries
    /\ publishedRoutes = RoutesFor(published)
    /\ RouteCorrect(published, publishedRoutes)
EdgeIdentityCountPreserved == phase = "done" =>
    /\ Cardinality(EdgeIds) = Len(EdgeOrder)
    /\ Len(publishedRoutes) = Cardinality(EdgeIds)
    /\ Cardinality({publishedRoutes[i][1] : i \in 1..Len(publishedRoutes)}) = Cardinality(EdgeIds)
ExpectedConcreteEdgeAccounting == phase = "done" =>
    /\ publishedSummaries[1].unresolved = 2
    /\ publishedSummaries[2].unresolved = 0
    /\ publishedSummaries[3].unresolved = 0
    /\ SpeculativeTargets({4, 5}) = 3
    /\ publishedRoutes =
        <<<<"incoming", 2, NegativeOne>>, <<"verified", 0, 0>>,
          <<"compound", 0, NegativeOne>>, <<"ambiguous", 0, NegativeOne>> >>
GlobalUnresolvedCount == phase = "done" =>
    Cardinality({i \in 1..Len(publishedRoutes) :
        publishedRoutes[i][1] \in UnresolvedEdgeIds}) = 3
NoPublicationForUnbuiltOutput ==
    (phase \in {"build", "recovery-build"} => published = <<>>)
ReachedHappy == phase = "done" /\ rejected /\ ~failed
ReachedFailure == rejected /\ failed
ReachedEdge == phase = "done" /\ ExpectedConcreteEdgeAccounting
NotReachedHappy == ~ReachedHappy
NotReachedFailure == ~ReachedFailure
NotReachedEdge == ~ReachedEdge
EventuallyRecovered == <> ReachedHappy
====
