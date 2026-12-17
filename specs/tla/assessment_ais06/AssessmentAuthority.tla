---- MODULE AssessmentAuthority ----
EXTENDS Integers, Sequences, FiniteSets

ResourceIdentity(account, region, kind, id) ==
  [account |-> account, region |-> region, kind |-> kind, id |-> id]
ParentIdentity == ResourceIdentity("a", "us-west-2", "bucket", "parent")
ChildIdentity == ResourceIdentity("a", "us-east-1", "object", "child")
OtherIdentity == ResourceIdentity("a", "us-west-2", "bucket", "second")
RelayIdentity == ResourceIdentity("a", "us-west-2", "bucket", "third")
Scope(name, account, region, parent) ==
  [name |-> name, account |-> account, region |-> region, parent |-> parent]
Scopes == <<Scope("root", "a", "us-west-2", <<>>), Scope("child", "a", "us-east-1", <<ParentIdentity>>),
            Scope("other", "a", "us-west-2", <<>>)>>
Complete == 0
Partial == 1
Failed == 4
Unobserved == 5
NoSweep == ""
WireVersion == 6

Outcome(id, sequence, code, authority, prefix, generation, confirmed) ==
  [id |-> id, sequence |-> sequence, code |-> code, authority |-> authority,
   prefix |-> prefix, generation |-> generation, confirmed |-> confirmed]

Root == <<Outcome("seen", 1, Complete, TRUE, "s3/", 1, 1),
          Outcome("first-miss", 2, Complete, TRUE, "s3/", 2, 2),
          Outcome("failed", 3, Failed, FALSE, "", 3, 2),
          Outcome("not-selected", 4, Complete, FALSE, "", 4, 2),
          Outcome("last-miss", 5, Complete, TRUE, "s3/", 5, 5),
          Outcome("again", 6, Complete, TRUE, "s3/", 6, 6),
          Outcome("later-first", 9, Complete, TRUE, "s3/", 9, 9),
          Outcome("later-drain", 10, Complete, TRUE, "s3/", 10, 10)>>
Child == <<Outcome("seen", 1, Failed, FALSE, "", 1, 0),
           Outcome("first-miss", 2, Failed, FALSE, "", 2, 0),
           Outcome("failed", 3, Failed, FALSE, "", 3, 0),
           Outcome("not-selected", 4, Complete, FALSE, "", 4, 0),
           Outcome("last-miss", 5, Complete, FALSE, "", 5, 5),
           Outcome("again", 6, Complete, TRUE, "ec2/", 6, 6),
           Outcome("child-late", 7, Complete, TRUE, "ec2/", 7, 7)>>
Other == Child

Authorized(o) == o.authority /\ o.code = Complete /\ o.prefix /= "" /\
                 o.generation > 0 /\ o.generation = o.confirmed
Observe(r, id) == [r EXCEPT !.observed = id, !.miss = 0, !.first = NoSweep]
Miss(r, o) ==
  IF Authorized(o) /\ o.id /= r.observed /\ o.id /= r.completed
  THEN [r EXCEPT !.miss = IF @ < 2 THEN @ + 1 ELSE 2,
                   !.first = IF @ = NoSweep THEN o.id ELSE @,
                   !.completed = o.id]
  ELSE r
Row(i) == [scope |-> 0, child |-> 1, member |-> i, observed |-> "seen",
           first |-> NoSweep, completed |-> NoSweep, miss |-> 0,
           last_seen |-> 0, edge |-> <<>>, identity |-> <<>>]
Membership(r, activated) ==
  [scope |-> r.scope, child |-> r.child, member |-> r.member, observed |-> r.observed,
   first |-> r.first, completed |-> r.completed, miss |-> r.miss, activated |-> activated]
First == Miss(Row(0), Root[2])
ParentRetired == Membership(Miss(First, Root[5]), "seen")
Retired == [Miss(First, Root[5]) EXCEPT !.scope = 1, !.member = 1,
                                            !.first = NoSweep]
ReobservedElsewhere == [Observe(Miss(Row(1), Root[2]), "again") EXCEPT !.child = 2, !.last_seen = 1]
ElsewhereMember == Membership(ReobservedElsewhere, "seen")
LiveBeforeDrain == Membership(Observe(Row(1), "first-miss"), "first-miss")
RefreshedMember == Observe(LiveBeforeDrain, "again")
PostDrainMember == [RefreshedMember EXCEPT !.activated = "again"]
LiveAlternativeAtDrain == [LiveBeforeDrain EXCEPT !.observed = "last-miss", !.activated = "last-miss"]
AlternateResourceSource == [Row(0) EXCEPT !.scope = 2, !.observed = "again"]
Links == << <<0, 1>>, <<0, 2>> >>
DurableLinks == Append(Links, <<2, 1>>)
Base == [version |-> WireVersion, resource_count |-> 2, keys |-> Scopes,
         outcomes |-> <<Root, Child, Other>>, members |-> <<ParentRetired, ElsewhereMember>>,
         retired_members |-> <<>>, links |-> Links, resources |-> <<Retired, ReobservedElsewhere>>]
MultipleRetired == [Base EXCEPT !.members[2] = [ParentRetired EXCEPT !.member = 1]]
ReappearedAfterDelete == Observe(Retired, "again")
ReappearedSnapshot == [Base EXCEPT !.members[2] = PostDrainMember,
                       !.resources[1] = ReappearedAfterDelete]
BlockedReset == [ReappearedSnapshot EXCEPT !.members[2] = LiveBeforeDrain]
BlockedRefreshedReset == [ReappearedSnapshot EXCEPT !.members[2] = RefreshedMember]
DurablePostDrain == [Base EXCEPT !.members = <<ElsewhereMember>>,
                     !.retired_members = <<ParentRetired>>,
                     !.links = DurableLinks,
                     !.resources = <<Retired, AlternateResourceSource>>]
MissingWitnessAfterDrain == [DurablePostDrain EXCEPT !.retired_members = <<>>]
StaleLiveAfterDrain == [DurablePostDrain EXCEPT !.resources[1] = [@ EXCEPT !.miss = 0, !.completed = NoSweep]]
ObservedAtDrain == [StaleLiveAfterDrain EXCEPT !.resources[1].observed = "last-miss"]
StaleFirstMissAfterDrain ==
  [StaleLiveAfterDrain EXCEPT !.outcomes[2][2] = Root[2],
    !.resources[1] = [@ EXCEPT !.miss = 1, !.first = "first-miss", !.completed = "first-miss"]]
ReactivatedMember == [PostDrainMember EXCEPT !.member = ParentRetired.member]
DurableReappearedSnapshot ==
  [DurablePostDrain EXCEPT !.members = Append(@, ReactivatedMember),
                          !.resources[1] = ReappearedAfterDelete]
LateArchived == [ParentRetired EXCEPT !.activated = "again", !.observed = "again",
                                      !.first = "later-first", !.completed = "later-drain"]
DisjointArchivedLifetimes ==
  [DurablePostDrain EXCEPT
    !.retired_members = <<LateArchived, ParentRetired>>,
    !.resources = <<AlternateResourceSource>>]
OrderedArchivedLifetimes ==
  [DisjointArchivedLifetimes EXCEPT !.retired_members = <<ParentRetired, LateArchived>>]
StaleLiveAfterLaterDrain ==
  [OrderedArchivedLifetimes EXCEPT !.resources = <<ReappearedAfterDelete, AlternateResourceSource>>]
DistinctArchivedRetirementKeys ==
  [DisjointArchivedLifetimes EXCEPT !.retired_members[1] = [ParentRetired EXCEPT !.member = 1]]
OverlappingArchivedLifetimes ==
  [DisjointArchivedLifetimes EXCEPT !.retired_members[1].activated = "first-miss"]
TouchingArchivedLifetimes ==
  [DisjointArchivedLifetimes EXCEPT !.retired_members[1].activated = ParentRetired.completed]
DuplicateRetirementKey ==
  [DisjointArchivedLifetimes EXCEPT !.retired_members[2].completed = LateArchived.completed]
CurrentBeforeArchive ==
  [DisjointArchivedLifetimes EXCEPT !.members = Append(@, ParentRetired),
                                    !.retired_members = <<LateArchived>>]
CurrentAfterArchive ==
  [CurrentBeforeArchive EXCEPT !.members[2] = LateArchived, !.retired_members = <<ParentRetired>>]
OpenCurrentBeforeArchive ==
  [CurrentBeforeArchive EXCEPT !.members[2] = Membership(Row(0), "seen")]
ClosedCurrentOverlapsArchive ==
  [CurrentBeforeArchive EXCEPT !.retired_members[1].activated = "first-miss"]
ClosedCurrentTouchesArchive ==
  [CurrentBeforeArchive EXCEPT !.retired_members[1].activated = ParentRetired.completed]
CurrentOverlapsArchive ==
  [DurableReappearedSnapshot EXCEPT
    !.members[2].activated = "first-miss", !.resources = <<AlternateResourceSource>>]
CurrentAtArchiveClose ==
  [CurrentOverlapsArchive EXCEPT !.members[2].activated = ParentRetired.completed]
LinkFreeRetirement == [Base EXCEPT !.links = <<>>]
WrongCurrentMembershipLink ==
  [Base EXCEPT !.members = <<ParentRetired>>, !.links = << <<0, 2>> >>, !.resources = <<>>]
WrongArchivedMembershipLink ==
  [Base EXCEPT !.members = <<>>, !.retired_members = <<ParentRetired>>,
              !.links = << <<0, 2>> >>, !.resources = <<>>]
MemberParentDrain == [ParentRetired EXCEPT !.child = 2]
InheritedMember == [ParentRetired EXCEPT !.scope = 2]
InheritedCurrentMember ==
  [Base EXCEPT !.links = DurableLinks, !.members = <<MemberParentDrain, InheritedMember>>,
              !.resources = <<>>]
InheritedArchivedMember ==
  [InheritedCurrentMember EXCEPT !.members = <<MemberParentDrain>>,
                                !.retired_members = <<InheritedMember>>]
OneNativeForTwoMisses == [Base EXCEPT !.resources[1].scope = 0]
NativeAfterCap == Miss(Miss(Miss(Row(0), Root[2]), Root[5]), Root[7])
NativeAfterCapSnapshot == [Base EXCEPT !.resources[1] = NativeAfterCap]
InheritedThenNative == [Retired EXCEPT !.first = "last-miss", !.observed = "seen",
                                      !.completed = "child-late"]
InheritedThenNativeSnapshot ==
  [Base EXCEPT !.outcomes[2][5] = Outcome("last-miss", 5, Failed, FALSE, "", 5, 5),
              !.resources[1] = InheritedThenNative]
CoincidentInheritedThenNativeSnapshot ==
  [InheritedThenNativeSnapshot EXCEPT
    !.outcomes[2][5] = Outcome("last-miss", 5, Complete, TRUE, "ec2/", 5, 5)]
NativeThenInherited == [Retired EXCEPT !.first = "first-miss"]
NativeThenInheritedSnapshot ==
  [Base EXCEPT !.outcomes[2][2] = Outcome("first-miss", 2, Complete, TRUE, "ec2/", 2, 2),
              !.outcomes[2][5] = Outcome("last-miss", 5, Failed, FALSE, "", 5, 5),
              !.resources[1] = NativeThenInherited]
ArchivedLiveAlternative == [ParentRetired EXCEPT !.scope = 2, !.activated = "first-miss",
                            !.observed = "first-miss", !.first = "again", !.completed = "child-late"]
ArchivedAlternativeAtDrainRetirement ==
  [DurablePostDrain EXCEPT !.retired_members = Append(@, ArchivedLiveAlternative)]
BlockedArchivedReset ==
  [ArchivedAlternativeAtDrainRetirement EXCEPT !.resources[1] = ReappearedAfterDelete]
ResourceKeyIndex == <<ChildIdentity, ParentIdentity, OtherIdentity, RelayIdentity>>
VerifiedResourceKey(ordinal) == ResourceKeyIndex[ordinal + 1]
OwnerCensus(parent, resource, child_scope) ==
  [parent_key |-> parent, parent_resource |-> resource, drain |-> "last-miss",
   child_scope |-> child_scope, child_resource |-> 0,
   parent_source_count |-> 1, live_alternate_owners |-> 0, complete |-> TRUE]
EdgeWitness == [parent_scope |-> 0, parent_key |-> ParentIdentity,
                observed |-> "seen", first |-> "first-miss",
                census |-> OwnerCensus(ParentIdentity, 1, 1)]
EdgeDetached == [Retired EXCEPT !.member = 0, !.edge = <<EdgeWitness>>, !.identity = <<ChildIdentity>>]
EdgeParent == [Miss(First, Root[5]) EXCEPT !.member = 1, !.identity = <<ParentIdentity>>]
EdgeSurvivor == [AlternateResourceSource EXCEPT !.observed = "last-miss", !.identity = <<ChildIdentity>>]
EdgeSnapshot == [Base EXCEPT !.resource_count = 3,
                  !.outcomes[2][5] = [@ EXCEPT !.authority = TRUE, !.prefix = "ec2/"],
                  !.links = DurableLinks, !.members = <<>>,
                  !.resources = <<EdgeDetached, EdgeParent, EdgeSurvivor>>]
EdgeAlternateOwner == [LiveAlternativeAtDrain EXCEPT !.scope = 2, !.member = 0, !.observed = "again"]
EdgeWithActiveOwner == [EdgeSnapshot EXCEPT !.members = <<EdgeAlternateOwner>>]
EdgeWithArchivedOwner == [EdgeSnapshot EXCEPT !.retired_members = <<ArchivedLiveAlternative>>]
OtherRoot == Scope("other-root", "a", "us-west-2", <<>>)
OtherRootScope == Len(Scopes)
EdgeAdditionalOwner == [EdgeAlternateOwner EXCEPT !.scope = OtherRootScope]
EdgeWithArchivedAndCurrentOwner ==
  [EdgeWithArchivedOwner EXCEPT !.keys = Append(@, OtherRoot), !.outcomes = Append(@, Other),
    !.links = Append(@, <<OtherRootScope, EdgeAdditionalOwner.child>>),
    !.members = <<EdgeAdditionalOwner>>]
EdgeWithLaterOwner == [EdgeWithActiveOwner EXCEPT !.members[1].activated = "again"]
EdgeWithUnrelatedOwner == [EdgeWithActiveOwner EXCEPT !.members[1].member = 1]
EdgeWithReportedOwner == [EdgeSnapshot EXCEPT !.resources[1].edge[1].census.live_alternate_owners = 1]
EdgeWithIncompleteCensus == [EdgeSnapshot EXCEPT !.resources[1].edge[1].census.complete = FALSE]
EdgeWithWrongCensusCut == [EdgeSnapshot EXCEPT !.resources[1].edge[1].census.drain = "first-miss"]
EdgeWithWrongCensusChild == [EdgeSnapshot EXCEPT !.resources[1].edge[1].census.child_resource = 1]
EdgeWithoutWitness == [EdgeSnapshot EXCEPT !.resources[1].edge = <<>>]
EdgeOneNativeMiss == [EdgeWithoutWitness EXCEPT !.resources[1].miss = 1,
                                               !.resources[1].first = "last-miss"]
EdgeWrongParentIdentity == [EdgeSnapshot EXCEPT !.resources[1].edge[1].parent_key = ChildIdentity]
EdgeWrongRetiredResource ==
  [EdgeSnapshot EXCEPT !.resources[2].member = 0, !.resources[2].identity = <<ChildIdentity>>]
EdgeParentStillLive ==
  [EdgeSnapshot EXCEPT !.resources[1].edge[1].census.parent_source_count = 2,
    !.resources = Append(@, [EdgeSurvivor EXCEPT !.member = 1, !.identity = <<ParentIdentity>>])]
EdgeParentUnderreportedSources ==
  [EdgeParentStillLive EXCEPT !.resources[1].edge[1].census.parent_source_count = 1]
EdgeParentObservedLater == [EdgeParentStillLive EXCEPT !.resources[4].observed = "again"]
EdgeParentObservedLaterNotCounted ==
  [EdgeParentObservedLater EXCEPT !.resources[1].edge[1].census.parent_source_count = 1]
EdgeWithoutLink == [EdgeSnapshot EXCEPT !.links = << <<2, 1>> >>]
EdgeWithoutChildAuthority == [EdgeSnapshot EXCEPT !.outcomes[2][5] = Child[5]]
EdgeWithoutSurvivor == [EdgeSnapshot EXCEPT !.resources = <<EdgeDetached, EdgeParent>>]
OtherParent == [EdgeParent EXCEPT !.member = 2, !.identity = <<OtherIdentity>>]
EdgeWithoutAlternateOutcome ==
  [EdgeSnapshot EXCEPT !.keys[3].parent = <<OtherIdentity>>,
    !.outcomes[3] = <<Other[2], Other[6]>>,
    !.resources = Append([@ EXCEPT ![3].observed = "first-miss"], OtherParent)]
EdgeAlternateOutcome(outcome) == [EdgeWithoutAlternateOutcome EXCEPT !.outcomes[3] = Append(@, outcome)]
EdgeWithUnobservedAlternate == EdgeAlternateOutcome([Other[5] EXCEPT !.code = Unobserved])
EdgeWithPartialAlternate == EdgeAlternateOutcome([Other[5] EXCEPT !.code = Partial, !.prefix = "ec2/"])
EdgeWithCompleteAlternate == EdgeAlternateOutcome(EdgeSnapshot.outcomes[2][5])
EdgeWithFirstMissAtDrain ==
  [EdgeWithCompleteAlternate EXCEPT !.resources[3] = Miss(@, EdgeSnapshot.outcomes[2][5])]
EdgeRootFirstMissAtDrain == [EdgeWithFirstMissAtDrain EXCEPT !.keys[3].parent = <<>>]
RelaySource == [EdgeWithFirstMissAtDrain.resources[3] EXCEPT !.scope = OtherRootScope,
                 !.member = 2, !.identity = <<OtherIdentity>>]
RelaySeed == [Row(3) EXCEPT !.observed = "last-miss", !.identity = <<RelayIdentity>>]
EdgeTransitiveSurvivor ==
  [EdgeWithFirstMissAtDrain EXCEPT !.resource_count = 4,
    !.keys = Append(@, [OtherRoot EXCEPT !.parent = <<RelayIdentity>>]),
    !.outcomes = Append(@, EdgeWithFirstMissAtDrain.outcomes[3]),
    !.resources = Append([@ EXCEPT ![4] = RelaySource], RelaySeed)]
EdgeSurvivorCycle == [EdgeTransitiveSurvivor EXCEPT !.keys[4].parent = <<ChildIdentity>>]
EdgeRelayRetired ==
  [EdgeTransitiveSurvivor EXCEPT !.resources[5] = [EdgeParent EXCEPT !.member = 3,
                                                               !.identity = <<RelayIdentity>>]]
MixedParentSource == [EdgeParent EXCEPT !.scope = OtherRootScope, !.first = NoSweep]
MixedParentMembership == [ParentRetired EXCEPT !.child = OtherRootScope, !.member = 1]
EdgeMixedParentDrain ==
  [EdgeSnapshot EXCEPT !.keys = Append(@, [OtherRoot EXCEPT !.parent = <<OtherIdentity>>]),
    !.outcomes = Append(@, Other), !.links = Append(@, <<0, OtherRootScope>>),
    !.retired_members = <<MixedParentMembership>>,
    !.resources = Append([@ EXCEPT ![1].edge[1].census.parent_source_count = 2], MixedParentSource)]
EdgeLateInheritedDrain ==
  [EdgeMixedParentDrain EXCEPT !.retired_members[1].completed = "later-drain",
    !.resources[4].completed = "later-drain"]
EdgeMixedThenNative ==
  [EdgeMixedParentDrain EXCEPT !.resources[4].first = "last-miss",
    !.resources[4].completed = "child-late"]
EdgeNamedInherited ==
  [EdgeMixedParentDrain EXCEPT !.links = Append(@, <<OtherRootScope, 1>>),
    !.resources = <<[EdgeDetached EXCEPT !.edge[1].parent_scope = OtherRootScope,
                                        !.edge[1].first = NoSweep], EdgeSurvivor, MixedParentSource>>]
EdgeNamedInheritedThenNative ==
  [EdgeNamedInherited EXCEPT !.resources[3] = EdgeMixedThenNative.resources[4]]
EdgeNamedInheritedWrongFirst == [EdgeNamedInherited EXCEPT !.resources[1].edge[1].first = "first-miss"]
EdgeLaterNativeRetirement ==
  LET later == Miss(Miss(EdgeSurvivor, Other[6]), Other[7])
      present == [EdgeSurvivor EXCEPT !.scope = OtherRootScope, !.observed = "child-late"]
  IN [EdgeSnapshot EXCEPT !.keys = Append(@, OtherRoot),
        !.outcomes = Append([@ EXCEPT ![3][2] = Root[2], ![3][5] = EdgeSnapshot.outcomes[2][5]], <<Other[7]>>),
        !.resources = Append([@ EXCEPT ![3] = later], present)]
EdgeNativeRetiredAtCut ==
  [EdgeLaterNativeRetirement EXCEPT !.resources[3].observed = "seen",
    !.resources[3].first = "first-miss", !.resources[3].completed = "last-miss"]
EdgeLaterInheritedRetirement ==
  [EdgeLaterNativeRetirement EXCEPT !.retired_members = <<[LateArchived EXCEPT !.child = 2]>>,
    !.resources[3] = [EdgeSurvivor EXCEPT !.miss = 2, !.completed = "later-drain"]]
EdgeInheritedRetiredAtCut ==
  [EdgeLaterInheritedRetirement EXCEPT !.retired_members = <<[ParentRetired EXCEPT !.child = 2]>>,
    !.resources[3].observed = "seen", !.resources[3].completed = "last-miss"]
EdgeInterveningDrainAfterCut ==
  [EdgeLaterNativeRetirement EXCEPT
    !.outcomes[3][5] = Other[5],
    !.outcomes[3][6] = [@ EXCEPT !.authority = FALSE, !.prefix = ""],
    !.outcomes[4] = <<Root[1], Root[2], Root[4], Root[6], Other[7]>>,
    !.links = Append(@, <<OtherRootScope, 2>>),
    !.retired_members = <<[ParentRetired EXCEPT !.scope = OtherRootScope, !.child = 2, !.completed = "again"]>>,
    !.resources[3] = [EdgeSurvivor EXCEPT !.observed = "seen", !.miss = 2,
                        !.first = "first-miss", !.completed = "child-late"]]
EdgeInterveningDrainBeforeCut ==
  [EdgeInterveningDrainAfterCut EXCEPT
    !.outcomes[4][3] = Outcome("not-selected", 4, Complete, TRUE, "s3/", 4, 4),
    !.retired_members[1].completed = "not-selected"]
SecondEdge == [EdgeWitness EXCEPT !.parent_scope = OtherRootScope, !.parent_key = OtherIdentity,
                                    !.census = OwnerCensus(OtherIdentity, 2, 2)]
EdgeTwoBindings ==
  [EdgeSnapshot EXCEPT
    !.keys = [Append(@, OtherRoot) EXCEPT ![3].parent = <<OtherIdentity>>],
    !.outcomes = [Append(@, Root) EXCEPT ![3] = <<Child[1], Child[2], EdgeSnapshot.outcomes[2][5]>>],
    !.links = << <<EdgeWitness.parent_scope, EdgeWitness.census.child_scope>>,
                 <<SecondEdge.parent_scope, SecondEdge.census.child_scope>> >>,
    !.resources = <<EdgeDetached, EdgeParent, [EdgeSurvivor EXCEPT !.scope = 0],
                    [OtherParent EXCEPT !.scope = SecondEdge.parent_scope],
                    [EdgeDetached EXCEPT !.scope = SecondEdge.census.child_scope, !.edge = <<SecondEdge>>]>>]
EdgeAliasedParent == [EdgeTwoBindings EXCEPT !.resources[1].edge[1].census.parent_resource = 2]
EdgeSingleCensusOrdinalAlias ==
  [EdgeSnapshot EXCEPT !.resources[1].edge[1].census.parent_resource = 2, !.resources[2].member = 2]
EdgeRefreshedNative == [EdgeSnapshot EXCEPT !.resources[3].last_seen = 1]
EarlyEdgeCut == Outcome("early-edge", 3, Complete, TRUE, "s3/", 3, 3)
EarlyEdgeChild == [EarlyEdgeCut EXCEPT !.prefix = "ec2/"]
StaggeredEdgeSnapshot ==
  [EdgeTwoBindings EXCEPT
    !.outcomes = << <<Root[1], Root[2], EarlyEdgeCut, Root[4]>>,
                    <<Child[1], EarlyEdgeChild, Child[6]>>,
                    <<EarlyEdgeChild, EdgeSnapshot.outcomes[2][5], Child[6]>>,
                    <<Root[1], Root[2], Root[5]>> >>,
    !.resources[1].completed = Child[6].id,
    !.resources[1].edge[1].census.drain = EarlyEdgeCut.id,
    !.resources[2].completed = EarlyEdgeCut.id,
    !.resources[3].observed = Root[4].id,
    !.resources[5].observed = EarlyEdgeCut.id,
    !.resources[5].completed = Child[6].id]
StaggeredEdgesReversed ==
  [StaggeredEdgeSnapshot EXCEPT !.resources = <<@[5], @[4], @[3], @[2], @[1]>>]
StaggeredEdgeWithoutLaterProof ==
  [StaggeredEdgeSnapshot EXCEPT !.resources[5].edge[1].census.complete = FALSE]
StaggeredEdgeWithoutLatestAuthority ==
  [StaggeredEdgeSnapshot EXCEPT !.outcomes[2][3] = [@ EXCEPT !.authority = FALSE, !.prefix = ""]]
StaggeredEdgeWithoutLateSurvivor ==
  [StaggeredEdgeSnapshot EXCEPT !.outcomes[1] = Append(@, Root[6]), !.resources[3].observed = Root[6].id]
EdgeNamedNativeAfterCap == [EdgeSnapshot EXCEPT !.resources[2] = Miss(@, Root[6])]
NativeCapSecond == Outcome(Root[3].id, 3, Complete, TRUE, "ec2/", 3, 3)
EdgeNativeCapBeforeCut ==
  LET cut == Outcome(Root[4].id, 4, Complete, TRUE, "s3/", 4, 4)
  IN [EdgeNativeRetiredAtCut EXCEPT
        !.outcomes[1][4] = cut,
        !.outcomes[2][4] = [cut EXCEPT !.prefix = "ec2/"],
        !.outcomes[3] = <<EdgeSnapshot.outcomes[2][5], Other[1], Root[2], NativeCapSecond, Other[4]>>,
        !.resources[1].completed = cut.id,
        !.resources[1].edge[1].census.drain = cut.id,
        !.resources[2].completed = cut.id]
EdgeNativeCapAfterCut == [EdgeNativeCapBeforeCut EXCEPT !.outcomes[3][4] = Other[3]]
EdgeForgedFirstNativeMiss == [EdgeNativeCapBeforeCut EXCEPT !.resources[3].first = NativeCapSecond.id]
EdgeSourceCensus == {<<0, Scopes[2]>>, <<0, Scopes[3]>>, <<1, Scopes[1]>>}
WrongEdgeSourceCensus == (EdgeSourceCensus \ {<<1, Scopes[1]>>}) \cup {<<1, Scopes[3]>>}
InterveningDrainSourceCensus == EdgeSourceCensus \cup {<<0, OtherRoot>>}
StaggeredSourceCensus == {<<0, Scopes[1]>>, <<0, StaggeredEdgeSnapshot.keys[2]>>,
                          <<0, StaggeredEdgeSnapshot.keys[3]>>, <<1, Scopes[1]>>, <<2, OtherRoot>>}
Empty(o) == [version |-> WireVersion, resource_count |-> 0, keys |-> <<Scopes[1]>>,
             outcomes |-> << <<o>> >>, members |-> <<>>, retired_members |-> <<>>,
             links |-> <<>>, resources |-> <<>>]
FailedEmpty == Empty(Outcome("empty", 1, Failed, FALSE, "", 1, 1))
CompleteEmpty == Empty(Outcome("empty", 1, Complete, TRUE, "s3/", 1, 1))
InvalidEmptyOutcome == [FailedEmpty EXCEPT !.outcomes[1][1].code = 6]
LegacyWire == [Base EXCEPT !.version = 5]
BadChild == [DurableReappearedSnapshot EXCEPT !.links[1][2] = Len(Scopes)]
BadParent == [DurableReappearedSnapshot EXCEPT !.links[1][1] = Len(Scopes)]
BadMember == [Base EXCEPT !.members[1].child = Len(Scopes)]
ForeignChild(s) == [s EXCEPT !.keys[2].account = "b", !.links = <<>>]
ForeignCurrentMember == ForeignChild(Base)
ForeignArchivedMember == ForeignChild(DurablePostDrain)
ForeignParentLink == [Base EXCEPT !.keys[2].account = "b", !.members = <<ElsewhereMember>>,
                      !.resources = <<ReobservedElsewhere>>]
BadResource == [Base EXCEPT !.resources[1].member = 2]
NegativeNativeLastSeen == [Base EXCEPT !.resources[2].last_seen = -1]
NegativeInheritedLastSeen == [DurablePostDrain EXCEPT !.resources[1].last_seen = -1]
WrongScope == [Base EXCEPT !.members[1].scope = 1]
SameSweepRetirement == [Base EXCEPT !.resources[1].observed = "last-miss"]
LaterObservedRetirement == [Base EXCEPT !.resources[1].observed = "again"]
LiveAlternativeRetirement == [Base EXCEPT !.members[2] = PostDrainMember]
LiveAlternativeAtDrainRetirement == [Base EXCEPT !.members[2] = LiveAlternativeAtDrain]
RefreshedAlternativeRetirement == [Base EXCEPT !.members[2] = RefreshedMember]
UnlinkedLiveAlternativeRetirement ==
  [Base EXCEPT !.members[2] = [LiveAlternativeAtDrain EXCEPT !.scope = 2]]
ForgedFailed == [Base EXCEPT !.members[1].completed = "failed"]
ForgedUnselected == [Base EXCEPT !.resources[1].completed = "not-selected"]
ForgedGeneration == [Base EXCEPT !.outcomes[1][2].confirmed = 1]
BadActivation == [ReappearedSnapshot EXCEPT !.members[2].observed = "first-miss"]
ActivationFixture == [DurableReappearedSnapshot EXCEPT !.resources = <<>>]
CompletionBeforeActivation ==
  [ActivationFixture EXCEPT
    !.members[2] = [PostDrainMember EXCEPT !.activated = "last-miss", !.completed = "first-miss"]]
CompletionAtActivation ==
  [ActivationFixture EXCEPT
    !.members[2] = [PostDrainMember EXCEPT !.activated = "last-miss", !.completed = "last-miss"]]
CompletionAtActivationWithoutLaterObservation ==
  [ActivationFixture EXCEPT
    !.members[2] = [PostDrainMember EXCEPT !.activated = "last-miss", !.completed = "last-miss",
                                               !.observed = "last-miss"]]
CompletionAfterActivation ==
  [ActivationFixture EXCEPT
    !.members[2] = [PostDrainMember EXCEPT !.activated = "first-miss", !.completed = "last-miss"]]
DuplicateResource ==
  [Base EXCEPT !.resources = Append(@, [Retired EXCEPT !.child = 2])]
TwoMissObservationAfterFirst == [Base EXCEPT !.members[1].observed = "last-miss"]
UnobservedHistory == [Base EXCEPT !.outcomes[1][3].code = Unobserved]
FailedActivation ==
  [Base EXCEPT !.members[2] = [ElsewhereMember EXCEPT !.activated = "failed", !.completed = "last-miss"]]
UnobservedActivation == [FailedActivation EXCEPT !.outcomes[1][3].code = Unobserved]
FailedResourceObservation == [Base EXCEPT !.resources[2].observed = "failed"]
UnobservedResourceObservation == [FailedResourceObservation EXCEPT !.outcomes[1][3].code = Unobserved]
UnobservedInheritedObservation == [DurablePostDrain EXCEPT !.outcomes[2][1].code = Unobserved]
FailedInheritedReobservation ==
  [DurableReappearedSnapshot EXCEPT !.outcomes[2][6] = Outcome("again", 6, Failed, FALSE, "", 6, 5)]
UnobservedInheritedReobservation == [FailedInheritedReobservation EXCEPT !.outcomes[2][6].code = Unobserved]
SparseChronology == [Base EXCEPT !.outcomes[3] = <<[Other[6] EXCEPT !.id = "other-again", !.sequence = 8]>>]
ConflictingSequence == [SparseChronology EXCEPT !.outcomes[3][1].sequence = 6]
ConflictingId == [Base EXCEPT !.outcomes[3][6].sequence = 7]
PermutedHistory == [Base EXCEPT !.outcomes[1][2] = Root[5], !.outcomes[1][5] = Root[2]]
DuplicateOutcome == [Base EXCEPT !.outcomes[1] = Append(@, Root[2])]
BadLinks == {BadChild, BadParent}
Bad == BadLinks \cup {BadMember, BadResource, WrongScope,
                       OneNativeForTwoMisses, LinkFreeRetirement,
                       WrongCurrentMembershipLink, WrongArchivedMembershipLink,
                       InheritedCurrentMember, InheritedArchivedMember,
                       SameSweepRetirement, LaterObservedRetirement, LiveAlternativeAtDrainRetirement,
                       RefreshedAlternativeRetirement, ArchivedAlternativeAtDrainRetirement,
                       UnlinkedLiveAlternativeRetirement, BlockedReset, BlockedRefreshedReset, BlockedArchivedReset,
                       BadActivation, CompletionBeforeActivation, CompletionAtActivationWithoutLaterObservation,
                       DuplicateResource, TwoMissObservationAfterFirst, MissingWitnessAfterDrain,
                       StaleLiveAfterDrain, StaleFirstMissAfterDrain, StaleLiveAfterLaterDrain,
                       UnobservedActivation, UnobservedResourceObservation,
                       UnobservedInheritedObservation, UnobservedInheritedReobservation,
                       ForgedFailed, ForgedUnselected, ForgedGeneration,
                       ConflictingSequence, ConflictingId, DuplicateOutcome,
                       ForeignCurrentMember, ForeignArchivedMember, ForeignParentLink,
                       OverlappingArchivedLifetimes, TouchingArchivedLifetimes, DuplicateRetirementKey,
                       OpenCurrentBeforeArchive, ClosedCurrentOverlapsArchive, ClosedCurrentTouchesArchive,
                       CurrentOverlapsArchive, CurrentAtArchiveClose,
                       EdgeWithActiveOwner, EdgeWithArchivedOwner, EdgeWithArchivedAndCurrentOwner,
                       EdgeWithReportedOwner, EdgeWithIncompleteCensus,
                       EdgeWithWrongCensusCut, EdgeWithWrongCensusChild, EdgeWithoutWitness, EdgeWrongParentIdentity,
                       EdgeWrongRetiredResource, EdgeParentStillLive, EdgeParentUnderreportedSources,
                       EdgeParentObservedLater, EdgeParentObservedLaterNotCounted,
                       EdgeWithoutLink, EdgeWithoutChildAuthority,
                       EdgeWithoutSurvivor, EdgeWithCompleteAlternate, EdgeWithFirstMissAtDrain,
                       EdgeSurvivorCycle, EdgeRelayRetired, EdgeLateInheritedDrain, EdgeNativeRetiredAtCut,
                       EdgeNamedInheritedWrongFirst, EdgeInheritedRetiredAtCut, EdgeInterveningDrainBeforeCut,
                       EdgeAliasedParent, EdgeSingleCensusOrdinalAlias,
                       StaggeredEdgeWithoutLaterProof, StaggeredEdgeWithoutLatestAuthority,
                       StaggeredEdgeWithoutLateSurvivor, EdgeNativeCapBeforeCut, EdgeForgedFirstNativeMiss,
                       NegativeNativeLastSeen, NegativeInheritedLastSeen, LegacyWire, InvalidEmptyOutcome}
Good == {Base, FailedEmpty, CompleteEmpty, ReappearedSnapshot, MultipleRetired,
         NativeThenInheritedSnapshot, InheritedThenNativeSnapshot,
         LiveAlternativeRetirement, DurablePostDrain, DurableReappearedSnapshot,
         DisjointArchivedLifetimes, OrderedArchivedLifetimes, DistinctArchivedRetirementKeys,
         NativeAfterCapSnapshot, CoincidentInheritedThenNativeSnapshot,
         SparseChronology, PermutedHistory, UnobservedHistory, FailedActivation,
         CompletionAtActivation, CompletionAfterActivation, FailedResourceObservation, FailedInheritedReobservation,
         CurrentBeforeArchive, CurrentAfterArchive, EdgeSnapshot, EdgeOneNativeMiss, EdgeTwoBindings,
         EdgeWithoutAlternateOutcome, EdgeWithUnobservedAlternate, EdgeWithPartialAlternate,
         EdgeWithLaterOwner, EdgeWithUnrelatedOwner, EdgeRootFirstMissAtDrain, EdgeTransitiveSurvivor,
         EdgeMixedParentDrain, EdgeMixedThenNative, EdgeLaterNativeRetirement,
         EdgeNamedInherited, EdgeNamedInheritedThenNative, EdgeLaterInheritedRetirement,
         ObservedAtDrain, EdgeRefreshedNative, EdgeInterveningDrainAfterCut,
         StaggeredEdgeSnapshot, StaggeredEdgesReversed, EdgeNativeCapAfterCut, EdgeNamedNativeAfterCap}
Inputs == Good \cup Bad
InterveningDrainInputs == {EdgeInterveningDrainAfterCut, EdgeInterveningDrainBeforeCut}
NativeCapInputs == {EdgeNativeCapBeforeCut, EdgeNativeCapAfterCut, EdgeForgedFirstNativeMiss}
StaggeredEdgeInputs == {StaggeredEdgeSnapshot, StaggeredEdgesReversed, StaggeredEdgeWithoutLaterProof,
                        StaggeredEdgeWithoutLatestAuthority, StaggeredEdgeWithoutLateSurvivor}
ScenarioInputs == Inputs \ (InterveningDrainInputs \cup NativeCapInputs \cup StaggeredEdgeInputs \cup {EdgeNamedNativeAfterCap})

ParentLink(s, parent, child) ==
  \E i \in DOMAIN s.links :
    s.links[i][1] = parent /\ s.links[i][2] = child
ScopeIndices(s) == {i - 1 : i \in DOMAIN s.keys}
SameAccount(s, source, child) ==
  IF source \in ScopeIndices(s) /\ child \in ScopeIndices(s)
  THEN s.keys[source + 1].account = s.keys[child + 1].account
  ELSE FALSE
SequencePairs(s) ==
  UNION {{<<s.outcomes[i][j].id, s.outcomes[i][j].sequence>> : j \in DOMAIN s.outcomes[i]} :
          i \in DOMAIN s.outcomes}
Ids(pairs) == {pair[1] : pair \in pairs}
GlobalSequenceOK(pairs) ==
  /\ Cardinality(pairs) = Cardinality(Ids(pairs))
  /\ Cardinality(pairs) = Cardinality({pair[2] : pair \in pairs})
Timeline(pairs) ==
  [id \in Ids(pairs) |-> LET entry == CHOOSE pair \in pairs : pair[1] = id IN entry[2]]
SweepBefore(timeline, first, second) ==
  /\ first \in DOMAIN timeline /\ second \in DOMAIN timeline
  /\ timeline[first] < timeline[second]
SweepAtOrBefore(timeline, first, second) ==
  first = second \/ SweepBefore(timeline, first, second)
CompletionAtOrAfterActivation(timeline, m, id) ==
  \/ id = NoSweep
  \/ /\ SweepAtOrBefore(timeline, m.activated, id)
     /\ (m.activated # id \/ SweepBefore(timeline, id, m.observed))
ActivationCompletionCut(timeline, m) ==
  /\ CompletionAtOrAfterActivation(timeline, m, m.first)
  /\ CompletionAtOrAfterActivation(timeline, m, m.completed)
ObservationMatches(outcome, id) == outcome.id = id /\ outcome.code \in 0..(Unobserved - 1)
ParentRetirementWitness(s, timeline, m, r, id) ==
  /\ m.scope \in ScopeIndices(s) /\ m.child = r.scope
  /\ ParentLink(s, m.scope, m.child)
  /\ m.completed = id /\ m.miss = 2
  /\ m.first # NoSweep /\ m.first # m.completed
  /\ LET history == s.outcomes[m.scope + 1]
     IN \E seen \in DOMAIN history :
          /\ ObservationMatches(history[seen], m.observed)
          /\ \E first \in DOMAIN history :
               /\ history[first].id = m.first
               /\ Authorized(history[first])
               /\ SweepBefore(timeline, m.observed, m.first)
               /\ \E last \in DOMAIN history :
                    /\ history[last].id = m.completed
                    /\ Authorized(history[last])
                    /\ SweepBefore(timeline, m.first, m.completed)
CompletedParentMembership(s, timeline, r, id) ==
  \/ \E i \in DOMAIN s.members : ParentRetirementWitness(s, timeline, s.members[i], r, id)
  \/ \E i \in DOMAIN s.retired_members : ParentRetirementWitness(s, timeline, s.retired_members[i], r, id)
ParentRetirementHistory(s, timeline, r, first, last) ==
  \/ \E i \in DOMAIN s.members :
       LET m == s.members[i]
           history == s.outcomes[m.scope + 1]
       IN           /\ m.child = r.scope /\ m.first = first /\ m.completed = last /\ m.miss = 2
          /\ ParentLink(s, m.scope, m.child)
          /\ \E a \in DOMAIN history : history[a].id = first /\ Authorized(history[a])
          /\ \E b \in DOMAIN history : history[b].id = last /\ Authorized(history[b])
          /\ SweepBefore(timeline, m.observed, first)
          /\ SweepBefore(timeline, first, last)
  \/ \E i \in DOMAIN s.retired_members :
       LET m == s.retired_members[i]
           history == s.outcomes[m.scope + 1]
       IN           /\ m.child = r.scope /\ m.first = first /\ m.completed = last /\ m.miss = 2
          /\ ParentLink(s, m.scope, m.child)
          /\ \E a \in DOMAIN history : history[a].id = first /\ Authorized(history[a])
          /\ \E b \in DOMAIN history : history[b].id = last /\ Authorized(history[b])
          /\ SweepBefore(timeline, m.observed, first)
          /\ SweepBefore(timeline, first, last)
MembershipEnd(m) == IF m.miss = 2 THEN m.completed ELSE NoSweep
MembershipLiveAt(timeline, m, child, cut) ==
  /\ m.child = child
  /\ SweepAtOrBefore(timeline, m.activated, cut)
  /\ (MembershipEnd(m) = NoSweep \/ SweepBefore(timeline, cut, MembershipEnd(m)))
NoLiveAlternativesAtDrain(s, timeline, r, drain) ==
  \A rows \in {s.members, s.retired_members} :
    \A i \in DOMAIN rows : ~MembershipLiveAt(timeline, rows[i], r.scope, drain)
NoChildAuthority(s, r, id) ==
  LET history == s.outcomes[r.scope + 1] IN
    ~\E i \in DOMAIN history : history[i].id = id /\ Authorized(history[i])
ChildCompletionAt(s, scope, id) ==
  LET history == s.outcomes[scope + 1] IN
    \E i \in DOMAIN history : history[i].id = id /\ Authorized(history[i])
NativeThenInheritedWitness(s) ==
  LET r == s.resources[1]
      timeline == Timeline(SequencePairs(s))
  IN /\ r.first = "first-miss" /\ r.completed = "last-miss"
     /\ ChildCompletionAt(s, r.scope, r.first)
     /\ NoChildAuthority(s, r, r.completed)
     /\ SweepBefore(timeline, r.observed, r.first)
     /\ SweepBefore(timeline, r.first, r.completed)
     /\ ParentRetirementHistory(s, timeline, r, r.first, r.completed)
InheritedThenNativeWitness(s) ==
  LET r == s.resources[1]
      timeline == Timeline(SequencePairs(s))
  IN /\ r.first = "last-miss" /\ r.completed = "child-late"
     /\ CompletedParentMembership(s, timeline, r, r.first)
     /\ NoChildAuthority(s, r, r.first)
     /\ ChildCompletionAt(s, r.scope, r.completed)
     /\ SweepBefore(timeline, r.observed, r.first)
     /\ SweepBefore(timeline, r.first, r.completed)
ValidNativeRow(s, timeline, r) ==
  LET history == s.outcomes[r.scope + 1]
  IN IF r.completed = NoSweep
        THEN r.miss = 0 /\ r.first = NoSweep
        ELSE IF r.miss = 0
               THEN /\ r.first = NoSweep
                    /\ \E last \in DOMAIN history :
                          history[last].id = r.completed
                          /\ Authorized(history[last])
                          /\ SweepBefore(timeline, r.completed, r.observed)
               ELSE IF r.miss = 1
                      THEN /\ r.first = r.completed
                           /\ \E last \in DOMAIN history :
                                 history[last].id = r.completed
                                 /\ Authorized(history[last])
                                 /\ SweepBefore(timeline, r.observed, r.completed)
                      ELSE /\ r.miss = 2
                           /\ r.first # NoSweep /\ r.first # r.completed
                           /\ ChildCompletionAt(s, r.scope, r.first)
                           /\ ChildCompletionAt(s, r.scope, r.completed)
                           /\ SweepBefore(timeline, r.observed, r.first)
                           /\ SweepBefore(timeline, r.first, r.completed)
ProvenMembershipDrain(s, timeline, r, cut) ==
  /\ CompletedParentMembership(s, timeline, r, cut)
  /\ NoLiveAlternativesAtDrain(s, timeline, r, cut)
DrainedAfter(s, timeline, r) ==
  \E rows \in {s.members, s.retired_members} :
    \E i \in DOMAIN rows :
      LET m == rows[i] IN
        /\ m.child = r.scope /\ m.miss = 2
        /\ SweepBefore(timeline, r.observed, m.completed)
        /\ NoLiveAlternativesAtDrain(s, timeline, r, m.completed)
InheritedClosures(s, timeline, r) ==
  {cut \in {r.first, r.completed} :
    /\ r.miss = 2 /\ SweepBefore(timeline, r.observed, cut)
    /\ ProvenMembershipDrain(s, timeline, r, cut)
    /\ IF r.first = NoSweep
       THEN cut = r.completed
       ELSE /\ SweepBefore(timeline, r.observed, r.first)
            /\ SweepBefore(timeline, r.first, r.completed)
            /\ IF cut = r.first
               THEN ChildCompletionAt(s, r.scope, r.completed)
               ELSE ChildCompletionAt(s, r.scope, r.first) \/
                    ParentRetirementHistory(s, timeline, r, r.first, r.completed)}
ValidInheritedRow(s, timeline, r) ==
  \/ InheritedClosures(s, timeline, r) # {}
  \/ /\ r.miss = 0 /\ r.first = NoSweep
     /\ SweepBefore(timeline, r.completed, r.observed)
     /\ ProvenMembershipDrain(s, timeline, r, r.completed)
ValidRowObservation(s, r) ==
  /\ r.miss \in 0..2
  /\ LET history == s.outcomes[r.scope + 1]
     IN \E seen \in DOMAIN history : ObservationMatches(history[seen], r.observed)
ValidUnwitnessedRow(s, timeline, r) ==
  /\ r.scope \in ScopeIndices(s) /\ r.child \in ScopeIndices(s)
  /\ ValidRowObservation(s, r)
  /\ (r.miss = 2 \/ ~DrainedAfter(s, timeline, r))
  /\ (ValidNativeRow(s, timeline, r) \/ ValidInheritedRow(s, timeline, r))
PriorMembershipClosures(s, timeline, source, recorded) ==
  UNION {{rows[i].completed : i \in {j \in DOMAIN rows :
            LET m == rows[j] IN
              /\ SweepBefore(timeline, source.observed, m.completed)
              /\ SweepBefore(timeline, m.completed, recorded)
              /\ ParentRetirementWitness(s, timeline, m, source, m.completed)
              /\ NoLiveAlternativesAtDrain(s, timeline, source, m.completed)}} :
         rows \in {s.members, s.retired_members}}
EarliestSweep(timeline, ids) ==
  IF ids = {} THEN NoSweep
  ELSE CHOOSE id \in ids : \A other \in ids : SweepAtOrBefore(timeline, id, other)
NativeMissesAfterObservation(s, timeline, source) ==
  LET history == s.outcomes[source.scope + 1] IN
    {history[i].id : i \in {j \in DOMAIN history :
      /\ Authorized(history[j]) /\ SweepBefore(timeline, source.observed, history[j].id)}}
NativeFirstMissMatches(s, timeline, source) ==
  IF source.miss = 2 /\ ChildCompletionAt(s, source.scope, source.first)
     /\ source.first \notin InheritedClosures(s, timeline, source)
  THEN source.first = EarliestSweep(timeline, NativeMissesAfterObservation(s, timeline, source))
  ELSE TRUE
NativeSecondMiss(s, timeline, source) ==
  LET misses == NativeMissesAfterObservation(s, timeline, source)
  IN EarliestSweep(timeline, misses \ {EarliestSweep(timeline, misses)})
SourceRetirement(s, timeline, source) ==
  IF source.miss < 2 THEN NoSweep
  ELSE LET recorded == IF source.first # NoSweep /\ source.first \in InheritedClosures(s, timeline, source)
                       THEN source.first ELSE source.completed
           second == NativeSecondMiss(s, timeline, source)
           cuts == {recorded} \cup PriorMembershipClosures(s, timeline, source, recorded)
                              \cup ({second} \ {NoSweep})
       IN EarliestSweep(timeline, cuts)
EdgeDrain(r) == r.edge[1].census.drain
EdgeRowCut(s, timeline, r) ==
  /\ Len(r.edge) = 1 /\ r.scope \in ScopeIndices(s) /\ r.child \in ScopeIndices(s)
  /\ r.miss = 2 /\ r.first = NoSweep /\ ValidRowObservation(s, r)
  /\ SweepBefore(timeline, r.observed, EdgeDrain(r)) /\ ChildCompletionAt(s, r.scope, EdgeDrain(r))
  /\ SweepAtOrBefore(timeline, EdgeDrain(r), r.completed) /\ ChildCompletionAt(s, r.scope, r.completed)
LiveResourceSourceAt(s, timeline, source, cut) ==
  /\ SweepAtOrBefore(timeline, source.observed, cut)
  /\ IF source.edge = <<>>
     THEN /\ ValidUnwitnessedRow(s, timeline, source)
          /\ (source.miss < 2 \/ SweepBefore(timeline, cut, SourceRetirement(s, timeline, source)))
     ELSE EdgeRowCut(s, timeline, source) /\ SweepBefore(timeline, cut, EdgeDrain(source))
SurvivalSeed(s, source, cut) ==
  \/ source.observed = cut
  \/ ~ChildCompletionAt(s, source.scope, cut)
  \/ source.first = cut /\ s.keys[source.scope + 1].parent = <<>>
RECURSIVE SurvivesThrough(_, _, _, _, _)
SurvivesThrough(s, timeline, identity, cut, visited) ==
  \E i \in DOMAIN s.resources :
    LET source == s.resources[i] IN
      IF source.identity = identity /\ LiveResourceSourceAt(s, timeline, source, cut)
      THEN LET scope == s.keys[source.scope + 1] IN
             /\ scope.account = identity[1].account
             /\ IF SurvivalSeed(s, source, cut)
                THEN TRUE
                ELSE /\ source.first = cut /\ source.scope \notin visited
                     /\ scope.parent # <<>>
                     /\ SurvivesThrough(s, timeline, scope.parent, cut, visited \cup {source.scope})
      ELSE FALSE
AlternateSurvivorAt(s, timeline, r) ==
  r.identity # <<>> /\ SurvivesThrough(s, timeline, r.identity, EdgeDrain(r), {})
EdgeCensusMatches(s, r, edge) ==
  LET c == edge.census IN
    /\ s.keys[r.scope + 1].parent = <<c.parent_key>>
    /\ c.parent_key = edge.parent_key /\ c.parent_key.account = s.keys[r.scope + 1].account
    /\ c.child_scope = r.scope /\ c.child_resource = r.member
    /\ c.parent_resource \in 0..(s.resource_count - 1)
    /\ c.parent_resource # r.member /\ c.parent_source_count > 0
NamedParentAt(s, timeline, edge, parent) ==
  LET cut == edge.census.drain IN
    /\ parent.scope = edge.parent_scope /\ parent.observed = edge.observed
    /\ SourceRetirement(s, timeline, parent) = cut
    /\ cut \in {parent.first, parent.completed, NativeSecondMiss(s, timeline, parent)}
    /\ edge.first = (IF parent.first = cut THEN NoSweep ELSE parent.first)
UnwitnessedRetiredBy(s, timeline, source, cut) ==
  /\ source.edge = <<>> /\ source.miss = 2 /\ ValidUnwitnessedRow(s, timeline, source)
  /\ SweepAtOrBefore(timeline, SourceRetirement(s, timeline, source), cut)
ParentSourceIndices(s, resource) ==
  {i \in DOMAIN s.resources : s.resources[i].member = resource}
RetiredEdgeParentAt(s, timeline, r, edge, verified) ==
  LET c == edge.census
      sources == ParentSourceIndices(s, c.parent_resource)
  IN /\ Cardinality(sources) = c.parent_source_count
     /\ \A i \in sources :
          LET parent == s.resources[i] IN
            /\ SameAccount(s, parent.scope, r.scope)
            /\ parent.identity = <<c.parent_key>>
            /\ IF parent.edge = <<>>
               THEN UnwitnessedRetiredBy(s, timeline, parent, c.drain)
               ELSE i \in verified /\ SweepBefore(timeline, EdgeDrain(parent), c.drain)
     /\ \E i \in sources :
          /\ s.resources[i].edge = <<>>
          /\ NamedParentAt(s, timeline, edge, s.resources[i])
NoOtherEdgeOwnerAt(s, timeline, r, edge) ==
  /\ edge.census.complete /\ edge.census.live_alternate_owners = 0
  /\ \A rows \in {s.members, s.retired_members} :
       \A i \in DOMAIN rows :
         LET m == rows[i] IN
           m.member = r.member => ~MembershipLiveAt(timeline, m, r.scope, edge.census.drain)
EdgeRetirementEvidence(s, timeline, r, edge, verified) ==
  /\ EdgeRowCut(s, timeline, r)
  /\ SameAccount(s, edge.parent_scope, r.scope) /\ ParentLink(s, edge.parent_scope, r.scope)
  /\ EdgeCensusMatches(s, r, edge)
  /\ RetiredEdgeParentAt(s, timeline, r, edge, verified)
  /\ AlternateSurvivorAt(s, timeline, r)
ValidEdgeRow(s, timeline, r, verified) ==
  /\ EdgeRetirementEvidence(s, timeline, r, r.edge[1], verified)
  /\ NoOtherEdgeOwnerAt(s, timeline, r, r.edge[1])
RECURSIVE VerifyEdgeCuts(_, _, _, _)
VerifyEdgeCuts(s, timeline, pending, verified) ==
  IF pending = {} THEN TRUE
  ELSE LET first == CHOOSE i \in pending :
              \A j \in pending : SweepAtOrBefore(timeline, EdgeDrain(s.resources[i]), EdgeDrain(s.resources[j]))
           atCut == {i \in pending : EdgeDrain(s.resources[i]) = EdgeDrain(s.resources[first])}
       IN IF \A i \in atCut : ValidEdgeRow(s, timeline, s.resources[i], verified)
          THEN VerifyEdgeCuts(s, timeline, pending \ atCut, verified \cup atCut)
          ELSE FALSE
ValidMembership(s, timeline, m) ==
  /\ SameAccount(s, m.scope, m.child)
  /\ ParentLink(s, m.scope, m.child)
  /\ m.member \in 0..1 /\ ValidRowObservation(s, m)
  /\ ValidNativeRow(s, timeline, m)
  /\ \E i \in DOMAIN s.outcomes[m.scope + 1] : ObservationMatches(s.outcomes[m.scope + 1][i], m.activated)
  /\ SweepAtOrBefore(timeline, m.activated, m.observed)
  /\ ActivationCompletionCut(timeline, m)
ValidHistory(history) ==
  /\ Len(history) > 0
  /\ Cardinality({history[i].id : i \in DOMAIN history}) = Len(history)
  /\ \A i \in DOMAIN history :
       LET o == history[i] IN o.code \in 0..Unobserved /\ (o.authority => Authorized(o))
RowKey(r) == <<r.scope, r.child, r.member>>
RetirementKey(m) == <<m.scope, m.child, m.member, m.completed>>
UniqueRows(rows) ==
  Cardinality({RowKey(rows[i]) : i \in DOMAIN rows}) = Len(rows)
UniqueRetirements(rows) ==
  Cardinality({RetirementKey(rows[i]) : i \in DOMAIN rows}) = Len(rows)
ResourceKey(r) == <<r.scope, r.member>>
UniqueResources(rows) ==
  Cardinality({ResourceKey(rows[i]) : i \in DOMAIN rows}) = Len(rows)
MembershipsDisjoint(timeline, first, second) ==
  \/ SweepBefore(timeline, MembershipEnd(first), second.activated)
  \/ SweepBefore(timeline, MembershipEnd(second), first.activated)
DisjointMembershipLifetimes(s, timeline) ==
  \A i \in DOMAIN s.retired_members :
    LET archived == s.retired_members[i]
        key == RowKey(archived)
    IN /\ \A j \in DOMAIN s.retired_members :
             (i < j /\ key = RowKey(s.retired_members[j])) =>
               MembershipsDisjoint(timeline, archived, s.retired_members[j])
       /\ \A j \in DOMAIN s.members :
             key = RowKey(s.members[j]) => MembershipsDisjoint(timeline, archived, s.members[j])
ValidMembershipRows(s, timeline) ==
  /\ \A i \in DOMAIN s.members : ValidMembership(s, timeline, s.members[i])
  /\ \A i \in DOMAIN s.retired_members :
       s.retired_members[i].miss = 2 /\ ValidMembership(s, timeline, s.retired_members[i])
ValidMemberships(s, timeline) ==
  IF ValidMembershipRows(s, timeline)
  THEN /\ UniqueRows(s.members) /\ UniqueRetirements(s.retired_members)
       /\ DisjointMembershipLifetimes(s, timeline)
  ELSE FALSE
EdgeBindingsAgree(s) ==
  LET edged == {i \in DOMAIN s.resources : s.resources[i].edge # <<>>}
  IN \A i, j \in edged :
       LET a == s.resources[i].edge[1].census
           b == s.resources[j].edge[1].census
       IN (a.parent_key = b.parent_key) <=> (a.parent_resource = b.parent_resource)
NamedResourcesAgree(s) ==
  LET named == {i \in DOMAIN s.resources : s.resources[i].identity # <<>>}
  IN \A i, j \in named :
       LET a == s.resources[i]
           b == s.resources[j]
       IN (a.identity = b.identity) <=> (a.member = b.member)
NativeKeysMatch(s) ==
  \A i \in DOMAIN s.resources :
    LET row == s.resources[i]
        key == VerifiedResourceKey(row.member)
    IN /\ key.account = s.keys[row.scope + 1].account
       /\ (row.identity = <<>> \/ row.identity = <<key>>)
ValidResources(s, timeline) ==
  LET rows == DOMAIN s.resources
      edged == {i \in rows : s.resources[i].edge # <<>>}
  IN /\ \A i \in rows :
          LET row == s.resources[i] IN row.last_seen >= 0 /\ row.member \in 0..(s.resource_count - 1)
     /\ UniqueResources(s.resources) /\ NamedResourcesAgree(s)
     /\ \A i \in rows \ edged :
          LET source == s.resources[i] IN
            /\ ValidUnwitnessedRow(s, timeline, source)
            /\ (edged # {} /\ source.identity # <<>> => NativeFirstMissMatches(s, timeline, source))
     /\ IF \A i \in edged : EdgeRowCut(s, timeline, s.resources[i])
        THEN EdgeBindingsAgree(s) /\ VerifyEdgeCuts(s, timeline, edged, {})
        ELSE FALSE
ValidEnvelope(s) ==
  /\ s.version = WireVersion /\ s.resource_count \in 0..Len(ResourceKeyIndex)
  /\ Len(s.keys) = Len(s.outcomes)
  /\ \A i \in DOMAIN s.links : SameAccount(s, s.links[i][1], s.links[i][2])
  /\ \A i \in DOMAIN s.outcomes : ValidHistory(s.outcomes[i])
ValidImage(s) ==
  IF ValidEnvelope(s)
  THEN LET pairs == SequencePairs(s) IN
         IF GlobalSequenceOK(pairs)
         THEN LET timeline == Timeline(pairs) IN
                IF ValidMemberships(s, timeline)
                THEN ValidResources(s, timeline)
                ELSE FALSE
         ELSE FALSE
  ELSE FALSE
Valid(s) == IF ValidImage(s) THEN NativeKeysMatch(s) ELSE FALSE
NativeSourcesMatch(s, sources) ==
  /\ Cardinality(sources) = Len(s.resources)
  /\ \A i \in DOMAIN s.resources :
       LET r == s.resources[i] IN <<r.member, s.keys[r.scope + 1]>> \in sources

Pack(s) == <<s.version, s.resource_count, <<s.keys, s.outcomes, s.members, s.retired_members>>,
             s.links, s.resources>>
Unpack(w) == [version |-> w[1], resource_count |-> w[2], keys |-> w[3][1],
              outcomes |-> w[3][2], members |-> w[3][3], retired_members |-> w[3][4],
              links |-> w[4], resources |-> w[5]]
PackSize == Len(Pack(Base))
None == <<>>
BufferValues == {None} \cup {SubSeq(Pack(s), 1, i) : s \in Inputs, i \in 1..PackSize}
EmptyRequest == [version |-> WireVersion, resource_count |-> 0, keys |-> <<>>,
                 outcomes |-> <<>>, members |-> <<>>, retired_members |-> <<>>,
                 links |-> <<>>, resources |-> <<>>]
TraceEntry == [input : Inputs,
               result : {"accepted", "rejected", "recovered"}, visible : Good]
RecoveryEntry == [cut : {"precommit", "committed"}, selected : Good]
InitialAttempt == 1
DrainAttempt == 2
ReplayAttempt == 3
ReappearanceAttempt == 4
ScenarioAttempt == 5
MemberEdgeAttempt == 6
ParentAliasAttempt == 7
ActiveOwnerAttempt == 8
ArchivedOwnerAttempt == 9
ArchivedAndCurrentOwnerAttempt == 10
NativePublishAttempt == ArchivedAndCurrentOwnerAttempt + 1
SourceRefusalAttempt == NativePublishAttempt + 1
NativeRetryAttempt == SourceRefusalAttempt + 1
InterveningDrainCases == <<[input |-> EdgeInterveningDrainAfterCut, result |-> "accepted"],
                           [input |-> EdgeInterveningDrainBeforeCut, result |-> "rejected"],
                           [input |-> EdgeInterveningDrainAfterCut, result |-> "accepted"]>>
CutCases == InterveningDrainCases \o
            <<[input |-> EdgeWithoutAlternateOutcome, result |-> "accepted"],
              [input |-> EdgeTransitiveSurvivor, result |-> "accepted"],
              [input |-> EdgeSurvivorCycle, result |-> "rejected"],
              [input |-> EdgeMixedParentDrain, result |-> "accepted"],
              [input |-> EdgeMixedThenNative, result |-> "accepted"],
              [input |-> EdgeLateInheritedDrain, result |-> "rejected"],
              [input |-> EdgeLaterNativeRetirement, result |-> "accepted"],
              [input |-> EdgeNativeRetiredAtCut, result |-> "rejected"],
              [input |-> EdgeLaterInheritedRetirement, result |-> "accepted"],
              [input |-> EdgeInheritedRetiredAtCut, result |-> "rejected"],
              [input |-> ObservedAtDrain, result |-> "accepted"],
              [input |-> StaleLiveAfterDrain, result |-> "rejected"],
              [input |-> StaleLiveAfterLaterDrain, result |-> "rejected"],
              [input |-> EdgeNativeCapAfterCut, result |-> "accepted"],
              [input |-> EdgeNativeCapBeforeCut, result |-> "rejected"],
              [input |-> EdgeForgedFirstNativeMiss, result |-> "rejected"],
              [input |-> EdgeNamedNativeAfterCap, result |-> "accepted"],
              [input |-> StaggeredEdgeSnapshot, result |-> "accepted"],
              [input |-> StaggeredEdgeWithoutLaterProof, result |-> "rejected"],
              [input |-> StaggeredEdgeWithoutLatestAuthority, result |-> "rejected"],
              [input |-> StaggeredEdgeWithoutLateSurvivor, result |-> "rejected"],
              [input |-> StaggeredEdgesReversed, result |-> "accepted"]>>
CutCaseIndex(i) == NativeRetryAttempt + i
InterveningDrainReplayAttempt == CutCaseIndex(Len(InterveningDrainCases))
Accepts(s, index) ==
  IF Valid(s)
  THEN CASE index = SourceRefusalAttempt -> NativeSourcesMatch(s, WrongEdgeSourceCensus)
         [] index \in {MemberEdgeAttempt, ParentAliasAttempt, NativePublishAttempt, NativeRetryAttempt} \/
            s = EdgeNamedNativeAfterCap -> NativeSourcesMatch(s, EdgeSourceCensus)
         [] index \in CutCaseIndex(1)..InterveningDrainReplayAttempt \/ s \in NativeCapInputs ->
              NativeSourcesMatch(s, InterveningDrainSourceCensus)
         [] s \in StaggeredEdgeInputs -> NativeSourcesMatch(s, StaggeredSourceCensus)
         [] OTHER -> TRUE
  ELSE FALSE
FailedEmptyAttempt == CutCaseIndex(Len(CutCases)) + 1
CompleteEmptyAttempt == FailedEmptyAttempt + 1
VARIABLES phase, attempt, request, buffer, published, durable, before, result, readback, replay, trace,
          crash_cut, crash_mode, precommit_done, recovery_trace, structural
nativeVars == <<phase, attempt, request, buffer, published, durable, before, result, readback, replay, trace,
                crash_cut, crash_mode, precommit_done, recovery_trace>>
vars == Append(nativeVars, structural)
Init ==
  /\ phase = "idle" /\ attempt = 0 /\ request = Base /\ buffer = None
  /\ published = None /\ durable = None /\ before = None /\ result = "none" /\ readback = None
  /\ replay = None /\ trace = <<>> /\ crash_cut = "none" /\ crash_mode = "idle"
  /\ precommit_done = FALSE /\ recovery_trace = <<>> /\ structural = None
Choices == LET next == attempt + 1 IN
  CASE next = InitialAttempt -> {Base}
    [] next = DrainAttempt -> {DurablePostDrain}
    [] next = ReplayAttempt -> IF replay = None THEN {} ELSE {Unpack(replay)}
    [] next = ReappearanceAttempt -> {DurableReappearedSnapshot}
    [] next = ScenarioAttempt -> ScenarioInputs
    [] next = MemberEdgeAttempt -> {EdgeSnapshot}
    [] next = ParentAliasAttempt -> {EdgeSingleCensusOrdinalAlias}
    [] next = ActiveOwnerAttempt -> {EdgeWithActiveOwner}
    [] next = ArchivedOwnerAttempt -> {EdgeWithArchivedOwner}
    [] next = ArchivedAndCurrentOwnerAttempt -> {EdgeWithArchivedAndCurrentOwner}
    [] next \in {NativePublishAttempt, SourceRefusalAttempt, NativeRetryAttempt} -> {EdgeRefreshedNative}
    [] next \in CutCaseIndex(1)..CutCaseIndex(Len(CutCases)) ->
         IF next = InterveningDrainReplayAttempt
         THEN {Unpack(durable)}
         ELSE {CutCases[next - NativeRetryAttempt].input}
    [] next = FailedEmptyAttempt -> {FailedEmpty}
    [] next = CompleteEmptyAttempt -> {CompleteEmpty}
    [] OTHER -> {}
Begin(input) ==
  /\ phase = "idle" /\ crash_mode = "idle" /\ input \in Choices
  /\ request' = input /\ phase' = "write" /\ attempt' = attempt + 1
  /\ before' = published /\ result' = "none" /\ buffer' = None /\ readback' = None
  /\ crash_cut' = "none"
  /\ UNCHANGED <<published, durable, replay, trace, crash_mode, precommit_done,
                 recovery_trace>>
CrashBeforeCommit ==
  /\ phase = "write" /\ attempt = DrainAttempt /\ ~precommit_done /\ Len(buffer) = 1
  /\ request = DurablePostDrain /\ published = Pack(Base) /\ durable = Pack(Base)
  /\ phase' = "crashed" /\ crash_mode' = "crashed" /\ crash_cut' = "precommit"
  /\ published' = None /\ buffer' = None /\ request' = EmptyRequest /\ before' = None
  /\ result' = "none" /\ readback' = None
  /\ UNCHANGED <<attempt, durable, replay, trace, precommit_done, recovery_trace>>
RestartPrecommit ==
  /\ phase = "crashed" /\ crash_mode = "crashed" /\ crash_cut = "precommit"
  /\ phase' = "recover" /\ crash_mode' = "recovering"
  /\ UNCHANGED <<attempt, request, buffer, published, durable, before, result, readback, replay, trace,
                 crash_cut, precommit_done, recovery_trace>>
RecoverPrecommit ==
  /\ phase = "recover" /\ crash_mode = "recovering" /\ crash_cut = "precommit" /\ durable = Pack(Base)
  /\ Valid(Unpack(durable))
  /\ recovery_trace' = Append(recovery_trace, [cut |-> "precommit", selected |-> Base])
  /\ phase' = "write" /\ crash_mode' = "idle" /\ published' = Pack(Unpack(durable))
  /\ precommit_done' = TRUE /\ request' = DurablePostDrain /\ buffer' = None
  /\ before' = Pack(Unpack(durable)) /\ result' = "none" /\ readback' = None
  /\ UNCHANGED <<attempt, durable, replay, trace, crash_cut>>
Write ==
  /\ phase = "write" /\ Len(buffer) < PackSize /\ crash_mode = "idle"
  /\ (attempt # DrainAttempt \/ precommit_done \/ Len(buffer) = 0)
  /\ buffer' = Append(buffer, Pack(request)[Len(buffer)+1])
  /\ UNCHANGED <<phase, attempt, request, published, durable, before, result, readback, replay,
                 trace, crash_cut, crash_mode, precommit_done, recovery_trace>>
Decide ==
  /\ phase = "write" /\ Len(buffer) = PackSize /\ crash_mode = "idle"
  /\ LET accepted == Accepts(Unpack(buffer), attempt) IN
       /\ published' = IF accepted THEN buffer ELSE published
       /\ durable' = IF accepted THEN buffer ELSE durable
       /\ result' = IF accepted THEN "accepted" ELSE "rejected"
  /\ phase' = "decided" /\ buffer' = None
  /\ UNCHANGED <<attempt, request, before, readback, replay, trace, crash_cut, crash_mode,
                 precommit_done, recovery_trace>>
CrashCommittedUnacknowledged ==
  /\ phase = "decided" /\ attempt = DrainAttempt /\ precommit_done /\ Len(trace) = 1
  /\ result = "accepted"
  /\ published = Pack(DurablePostDrain) /\ durable = published
  /\ phase' = "crashed" /\ crash_mode' = "crashed" /\ crash_cut' = "committed"
  /\ published' = None /\ buffer' = None /\ request' = EmptyRequest
  /\ before' = None /\ result' = "none" /\ readback' = None
  /\ UNCHANGED <<attempt, durable, replay, trace, precommit_done, recovery_trace>>
RestartCommitted ==
  /\ phase = "crashed" /\ crash_mode = "crashed" /\ crash_cut = "committed"
  /\ phase' = "recover" /\ crash_mode' = "recovering" /\ published' = None
  /\ UNCHANGED <<attempt, request, buffer, durable, before, result, readback, replay, trace,
                 crash_cut, precommit_done, recovery_trace>>
RecoverCommitted ==
  /\ phase = "recover" /\ crash_mode = "recovering" /\ crash_cut = "committed"
  /\ durable = Pack(DurablePostDrain) /\ precommit_done /\ Valid(Unpack(durable))
  /\ recovery_trace' = Append(recovery_trace, [cut |-> "committed", selected |-> DurablePostDrain])
  /\ phase' = "recovered" /\ crash_mode' = "idle" /\ published' = None
  /\ replay' = durable /\ request' = EmptyRequest /\ buffer' = None
  /\ before' = None /\ result' = "none" /\ readback' = None
  /\ UNCHANGED <<attempt, durable, trace, crash_cut, precommit_done>>
ReplayCommitted ==
  /\ phase = "recovered" /\ crash_mode = "idle" /\ replay = durable
  /\ Valid(Unpack(replay)) /\ Pack(Unpack(replay)) = replay
  /\ phase' = "replayed" /\ published' = Pack(Unpack(replay))
  /\ request' = Unpack(replay) /\ before' = Pack(Unpack(replay))
  /\ result' = "recovered" /\ buffer' = None /\ readback' = None
  /\ UNCHANGED <<attempt, durable, replay, trace, crash_cut, crash_mode,
                 precommit_done, recovery_trace>>
Read ==
  /\ (phase = "replayed" \/ (phase = "decided" /\ attempt # DrainAttempt))
  /\ phase' = "read"
  /\ readback' = IF result = "rejected" THEN None ELSE published
  /\ trace' = Append(trace, [input |-> request, result |-> result, visible |-> Unpack(published)])
  /\ UNCHANGED <<attempt, request, buffer, published, durable, before, result, replay, crash_cut,
                 crash_mode, precommit_done, recovery_trace>>
StructuralAttempt == attempt \in {ParentAliasAttempt, SourceRefusalAttempt}
StoreStructural ==
  /\ phase = "read" /\ StructuralAttempt /\ result = "rejected"
  /\ structural # Pack(request) /\ ValidImage(request)
  /\ structural' = Pack(request)
  /\ UNCHANGED nativeVars
Finish ==
  /\ phase = "read" /\ phase' = "idle"
  /\ (~StructuralAttempt \/ structural = Pack(request))
  /\ readback' = None /\ result' = "none" /\ before' = published
  /\ UNCHANGED <<attempt, request, buffer, published, durable, replay, trace, crash_cut,
                 crash_mode, precommit_done, recovery_trace>>
Stop == phase = "idle" /\ attempt = CompleteEmptyAttempt /\ UNCHANGED nativeVars
NativeNext == (\E input \in Choices : Begin(input)) \/ CrashBeforeCommit \/ RestartPrecommit \/
              RecoverPrecommit \/ Write \/ Decide \/ CrashCommittedUnacknowledged \/
              RestartCommitted \/ RecoverCommitted \/ ReplayCommitted \/ Read \/ Finish \/ Stop
Next == (NativeNext /\ UNCHANGED structural) \/ StoreStructural
Spec == Init /\ [][Next]_vars /\ WF_vars(Next)

TypeOK ==
  /\ phase \in {"idle", "write", "decided", "crashed", "recover", "recovered", "replayed", "read"}
  /\ attempt \in 0..CompleteEmptyAttempt
  /\ request \in Inputs \cup {EmptyRequest} /\ buffer \in BufferValues
  /\ Len(trace) <= attempt
  /\ Len(recovery_trace) \in 0..2
  /\ \A i \in DOMAIN recovery_trace : recovery_trace[i] \in RecoveryEntry
  /\ \A i \in DOMAIN trace : trace[i] \in TraceEntry
  /\ result \in {"none", "accepted", "rejected", "recovered"}
  /\ published \in {None} \cup {Pack(s) : s \in Good}
  /\ durable \in {None} \cup {Pack(s) : s \in Good}
  /\ before \in {None} \cup {Pack(s) : s \in Good}
  /\ readback \in {None} \cup {Pack(s) : s \in Good}
  /\ replay \in {None} \cup {Pack(s) : s \in Good}
  /\ structural \in {None, Pack(EdgeSingleCensusOrdinalAlias), Pack(EdgeRefreshedNative)}
  /\ crash_cut \in {"none", "precommit", "committed"}
  /\ crash_mode \in {"idle", "crashed", "recovering"}
  /\ precommit_done \in BOOLEAN
StagingPrivate == phase = "write" =>
  published = before /\ durable = before /\ buffer = SubSeq(Pack(request), 1, Len(buffer))
CrashSelection == crash_mode = "crashed" =>
  /\ phase = "crashed" /\ published = None /\ buffer = None
  /\ (IF crash_cut = "precommit"
        THEN durable = Pack(Base)
        ELSE crash_cut = "committed" /\ durable = Pack(DurablePostDrain))
CrashRecoveryTrace ==
  /\ (Len(recovery_trace) = 0 \/ Len(recovery_trace) = 1 \/ Len(recovery_trace) = 2)
  /\ (Len(recovery_trace) = 1 => recovery_trace[1] =
       [cut |-> "precommit", selected |-> Base])
  /\ (Len(recovery_trace) = 2 => recovery_trace =
       <<[cut |-> "precommit", selected |-> Base],
         [cut |-> "committed", selected |-> DurablePostDrain]>>)
  /\ (crash_mode = "recovering" /\ crash_cut = "precommit" => durable = Pack(Base))
  /\ (crash_mode = "recovering" /\ crash_cut = "committed" => durable = Pack(DurablePostDrain))
WholePublication == published /= None =>
  /\ Valid(Unpack(published))
  /\ Pack(Unpack(published)) = published
DurablePublication == durable /= None =>
  /\ Valid(Unpack(durable))
  /\ Pack(Unpack(durable)) = durable
ExactRead == phase = "read" =>
  /\ published /= None /\ trace[Len(trace)].visible = Unpack(published)
  /\ readback = (IF result = "rejected" THEN None ELSE published)
AcceptedRead == result = "accepted" => request \in Good /\ published = Pack(request) /\ durable = published
RejectedRead == result = "rejected" =>
  /\ (request \in Bad \/ (attempt = SourceRefusalAttempt /\ request = EdgeRefreshedNative))
  /\ published = before /\ durable = before /\ readback = None
  /\ (IF attempt = SourceRefusalAttempt THEN published = Pack(request) ELSE published /= Pack(request))
Admission == \A s \in Inputs : Valid(s) <=> s \in Good
ScenarioChoicesEnabled == phase = "idle" /\ attempt = ReappearanceAttempt =>
  \A input \in ScenarioInputs : ENABLED (Next /\ phase' = "write" /\ request' = input)
ScenarioRead == phase = "read" /\ attempt = ScenarioAttempt =>
  LET entry == trace[Len(trace)]
      prior == trace[ReappearanceAttempt].visible
  IN /\ entry.input = request
     /\ IF request \in Good
           THEN entry.result = "accepted" /\ entry.visible = request
           ELSE entry.result = "rejected" /\ entry.visible = prior /\ durable = Pack(prior)
Authority ==
  /\ First.miss = 1 /\ First.completed = "first-miss"
  /\ Miss(First, Root[2]) = First /\ Miss(First, Root[3]) = First /\ Miss(First, Root[4]) = First
  /\ Retired.miss = 2 /\ Retired.observed = "seen" /\ Retired.completed = "last-miss"
  /\ Retired.first = NoSweep /\ ~Authorized(Child[5])
  /\ ParentRetired.miss = 2 /\ ParentRetired.completed = "last-miss"
  /\ ParentRetired.first = "first-miss"
  /\ ElsewhereMember.miss = 0 /\ ElsewhereMember.observed = "again" /\ ElsewhereMember.completed = "first-miss"
  /\ (published = Pack(Base) => Unpack(published).members = <<ParentRetired, ElsewhereMember>> /\
        Unpack(published).resources = <<Retired, ReobservedElsewhere>>)
InheritanceAuthority ==
  /\ Valid(Base) /\ ~Valid(DuplicateResource)
  /\ Valid(CompletionAtActivation) /\ ~Valid(CompletionBeforeActivation)
  /\ Valid(CompletionAfterActivation) /\ ~Valid(CompletionAtActivationWithoutLaterObservation)
  /\ ~ActivationCompletionCut(Timeline(SequencePairs(CompletionBeforeActivation)),
                              CompletionBeforeActivation.members[2])
  /\ ~ActivationCompletionCut(Timeline(SequencePairs(CompletionAtActivationWithoutLaterObservation)),
                              CompletionAtActivationWithoutLaterObservation.members[2])
  /\ ~Valid(TwoMissObservationAfterFirst)
  /\ ~Valid(SameSweepRetirement) /\ ~Valid(LaterObservedRetirement)
  /\ Valid(LiveAlternativeRetirement) /\ ~Valid(LiveAlternativeAtDrainRetirement)
  /\ ~Valid(RefreshedAlternativeRetirement) /\ ~Valid(ArchivedAlternativeAtDrainRetirement)
  /\ ~Valid(UnlinkedLiveAlternativeRetirement)
  /\ ~Valid(BlockedReset) /\ ~Valid(BlockedRefreshedReset) /\ ~Valid(BlockedArchivedReset)
  /\ ValidMembershipRows(ArchivedAlternativeAtDrainRetirement, Timeline(SequencePairs(ArchivedAlternativeAtDrainRetirement)))
  /\ ~Valid(LinkFreeRetirement)
  /\ ValidUnwitnessedRow(WrongCurrentMembershipLink, Timeline(SequencePairs(WrongCurrentMembershipLink)), ParentRetired)
  /\ SameAccount(WrongCurrentMembershipLink, ParentRetired.scope, ParentRetired.child)
  /\ ~ParentLink(WrongCurrentMembershipLink, ParentRetired.scope, ParentRetired.child)
  /\ ~Valid(WrongCurrentMembershipLink)
  /\ ValidUnwitnessedRow(WrongArchivedMembershipLink, Timeline(SequencePairs(WrongArchivedMembershipLink)), ParentRetired)
  /\ SameAccount(WrongArchivedMembershipLink, ParentRetired.scope, ParentRetired.child)
  /\ ~ParentLink(WrongArchivedMembershipLink, ParentRetired.scope, ParentRetired.child)
  /\ ~Valid(WrongArchivedMembershipLink)
  /\ \A s \in {InheritedCurrentMember, InheritedArchivedMember} :
       LET timeline == Timeline(SequencePairs(s))
       IN /\ ValidUnwitnessedRow(s, timeline, InheritedMember)
          /\ ~ValidMembership(s, timeline, InheritedMember)
  /\ ~Valid(OneNativeForTwoMisses)
  /\ Valid(NativeThenInheritedSnapshot)
  /\ NativeThenInheritedWitness(NativeThenInheritedSnapshot)
  /\ Valid(InheritedThenNativeSnapshot)
  /\ InheritedThenNativeWitness(InheritedThenNativeSnapshot)
  /\ Valid(CoincidentInheritedThenNativeSnapshot)
  /\ Valid(NativeAfterCapSnapshot)
  /\ NativeAfterCap.miss = 2
  /\ NativeAfterCap.first = "first-miss"
  /\ NativeAfterCap.completed = "later-first"
  /\ SourceRetirement(NativeAfterCapSnapshot, Timeline(SequencePairs(NativeAfterCapSnapshot)), NativeAfterCap) = "last-miss"
  /\ ~Valid(LinkFreeRetirement)
  /\ SameAccount(Base, 0, 1) /\ Base.keys[1].region /= Base.keys[2].region
  /\ ~Valid(MissingWitnessAfterDrain)
  /\ Valid(ReappearedSnapshot) /\ Valid(MultipleRetired)
  /\ ValidUnwitnessedRow(DuplicateResource, Timeline(SequencePairs(DuplicateResource)), DuplicateResource.resources[3])
  /\ ValidNativeRow(CompletionBeforeActivation, Timeline(SequencePairs(CompletionBeforeActivation)),
                   CompletionBeforeActivation.members[2])
  /\ ValidNativeRow(CompletionAtActivation, Timeline(SequencePairs(CompletionAtActivation)),
                   CompletionAtActivation.members[2])
  /\ ValidNativeRow(CompletionAfterActivation, Timeline(SequencePairs(CompletionAfterActivation)),
                   CompletionAfterActivation.members[2])
  /\ Valid(CompletionAtActivation) /\ Valid(CompletionAfterActivation)
  /\ ~Valid(CompletionBeforeActivation)
  /\ ~SweepBefore(Timeline(SequencePairs(CompletionAtActivation)),
                  CompletionAtActivation.members[2].activated,
                  CompletionAtActivation.members[2].completed)
  /\ Valid(DurablePostDrain) /\ Valid(DurableReappearedSnapshot)
  /\ Valid(ObservedAtDrain)
  /\ \A s \in {StaleLiveAfterDrain, StaleFirstMissAfterDrain, StaleLiveAfterLaterDrain} :
       LET timeline == Timeline(SequencePairs(s))
           r == s.resources[1]
       IN /\ (IF s = StaleLiveAfterLaterDrain
              THEN ValidInheritedRow(s, timeline, r)
              ELSE ValidNativeRow(s, timeline, r))
          /\ DrainedAfter(s, timeline, r) /\ ~Valid(s)
  /\ DurablePostDrain.version = WireVersion
  /\ DurablePostDrain.members = <<ElsewhereMember>>
  /\ DurablePostDrain.retired_members = <<ParentRetired>>
  /\ DurablePostDrain.resources = <<Retired, AlternateResourceSource>>
  /\ ReappearedSnapshot.resources[1].miss = 0
  /\ ReappearedSnapshot.resources[1].observed = "again"
  /\ ReappearedSnapshot.resources[1].completed = "last-miss"
  /\ ReappearedSnapshot.members[1].miss = 2
  /\ ReappearedSnapshot.members[1].completed = "last-miss"
  /\ ReappearedSnapshot.members[2].miss = 0
  /\ ReactivatedMember.scope = ParentRetired.scope /\ ReactivatedMember.child = ParentRetired.child
  /\ ReactivatedMember.member = ParentRetired.member /\ ReactivatedMember.activated = "again"
  /\ LET timeline == Timeline(SequencePairs(Base)) IN
       /\ MembershipLiveAt(timeline, RefreshedMember, Retired.scope, Retired.completed)
       /\ ~MembershipLiveAt(timeline, PostDrainMember, Retired.scope, Retired.completed)
  /\ ParentLink(DurablePostDrain, 2, 1)
  /\ ~\E i \in DOMAIN DurablePostDrain.members : DurablePostDrain.members[i].child = 1
  /\ DurableReappearedSnapshot.resources[1].completed = Retired.completed
LifetimeAuthority ==
  /\ \A s \in {DisjointArchivedLifetimes, OrderedArchivedLifetimes, CurrentBeforeArchive, CurrentAfterArchive} :
       /\ DisjointMembershipLifetimes(s, Timeline(SequencePairs(s))) /\ Valid(s)
  /\ \A s \in {OverlappingArchivedLifetimes, TouchingArchivedLifetimes, OpenCurrentBeforeArchive,
              ClosedCurrentOverlapsArchive, ClosedCurrentTouchesArchive, CurrentOverlapsArchive, CurrentAtArchiveClose} :
       LET timeline == Timeline(SequencePairs(s)) IN
         /\ ValidMembershipRows(s, timeline) /\ UniqueRows(s.members) /\ UniqueRetirements(s.retired_members)
         /\ ~DisjointMembershipLifetimes(s, timeline) /\ ~Valid(s)
EdgeRetirementAuthority ==
  /\ \A s \in {EdgeSnapshot, EdgeWithLaterOwner, EdgeWithUnrelatedOwner} : Valid(s)
  /\ LET s == EdgeWithArchivedAndCurrentOwner
         timeline == Timeline(SequencePairs(s))
         r == s.resources[1]
     IN /\ MembershipLiveAt(timeline, s.retired_members[1], r.scope, EdgeDrain(r))
        /\ MembershipLiveAt(timeline, s.members[1], r.scope, EdgeDrain(r))
  /\ \A s \in {EdgeWithActiveOwner, EdgeWithArchivedOwner, EdgeWithArchivedAndCurrentOwner,
              EdgeWithReportedOwner, EdgeWithIncompleteCensus} :
       LET timeline == Timeline(SequencePairs(s))
           r == s.resources[1]
           edge == r.edge[1]
       IN /\ ValidMemberships(s, timeline)
          /\ EdgeRetirementEvidence(s, timeline, r, edge, {})
          /\ ~NoOtherEdgeOwnerAt(s, timeline, r, edge)
          /\ ~Valid(s)
  /\ \A s \in {EdgeWithoutAlternateOutcome, EdgeWithUnobservedAlternate, EdgeWithPartialAlternate,
              EdgeWithCompleteAlternate, EdgeWithFirstMissAtDrain, EdgeRootFirstMissAtDrain} :
       LET timeline == Timeline(SequencePairs(s))
           r == s.resources[1]
           survivorExpected == s \notin {EdgeWithCompleteAlternate, EdgeWithFirstMissAtDrain}
       IN /\ LiveResourceSourceAt(s, timeline, s.resources[3], EdgeDrain(r))
          /\ (AlternateSurvivorAt(s, timeline, r) <=> survivorExpected)
          /\ (Valid(s) <=> survivorExpected)
  /\ ~\E i \in DOMAIN EdgeWithoutAlternateOutcome.outcomes[3] :
       EdgeWithoutAlternateOutcome.outcomes[3][i].id = EdgeDrain(EdgeDetached)
  /\ \A s \in {EdgeTransitiveSurvivor, EdgeSurvivorCycle, EdgeRelayRetired} :
       LET timeline == Timeline(SequencePairs(s))
           r == s.resources[1]
           expected == s = EdgeTransitiveSurvivor
       IN /\ \A i \in {3, 4} :
               /\ LiveResourceSourceAt(s, timeline, s.resources[i], EdgeDrain(r))
               /\ ~SurvivalSeed(s, s.resources[i], EdgeDrain(r))
          /\ (AlternateSurvivorAt(s, timeline, r) <=> expected)
          /\ (Valid(s) <=> expected)
  /\ \A s \in {EdgeMixedParentDrain, EdgeLateInheritedDrain, EdgeMixedThenNative} :
       LET timeline == Timeline(SequencePairs(s))
           r == s.resources[1]
           parent == s.resources[4]
           expected == s # EdgeLateInheritedDrain
       IN /\ ValidUnwitnessedRow(s, timeline, parent)
          /\ ~ValidNativeRow(s, timeline, parent)
          /\ InheritedClosures(s, timeline, parent) = {IF expected THEN EdgeDrain(r) ELSE "later-drain"}
          /\ (RetiredEdgeParentAt(s, timeline, r, r.edge[1], {}) <=> expected)
          /\ (Valid(s) <=> expected)
  /\ \A s \in {EdgeLaterNativeRetirement, EdgeNativeRetiredAtCut} :
       LET timeline == Timeline(SequencePairs(s))
           r == s.resources[1]
           source == s.resources[3]
           expected == s = EdgeLaterNativeRetirement
       IN /\ source.miss = 2 /\ ValidNativeRow(s, timeline, source)
          /\ (IF expected
              THEN source.observed = EdgeDrain(r) /\ SweepBefore(timeline, EdgeDrain(r), source.first)
              ELSE source.completed = EdgeDrain(r))
          /\ (LiveResourceSourceAt(s, timeline, source, EdgeDrain(r)) <=> expected)
          /\ ~LiveResourceSourceAt(s, timeline, s.resources[4], EdgeDrain(r))
          /\ (AlternateSurvivorAt(s, timeline, r) <=> expected)
          /\ (Valid(s) <=> expected)
  /\ \A s \in {EdgeNamedInherited, EdgeNamedInheritedThenNative, EdgeNamedInheritedWrongFirst} :
       LET timeline == Timeline(SequencePairs(s))
           r == s.resources[1]
           parent == s.resources[3]
       IN /\ ValidUnwitnessedRow(s, timeline, parent) /\ ~ValidNativeRow(s, timeline, parent)
          /\ SourceRetirement(s, timeline, parent) = EdgeDrain(r)
          /\ (Valid(s) <=> s # EdgeNamedInheritedWrongFirst)
  /\ \A s \in {EdgeLaterInheritedRetirement, EdgeInheritedRetiredAtCut} :
       LET timeline == Timeline(SequencePairs(s))
           r == s.resources[1]
           source == s.resources[3]
           expected == s = EdgeLaterInheritedRetirement
       IN /\ ValidInheritedRow(s, timeline, source) /\ ~ValidNativeRow(s, timeline, source)
          /\ (LiveResourceSourceAt(s, timeline, source, EdgeDrain(r)) <=> expected)
          /\ ~LiveResourceSourceAt(s, timeline, s.resources[4], EdgeDrain(r))
          /\ (AlternateSurvivorAt(s, timeline, r) <=> expected)
          /\ (Valid(s) <=> expected)
  /\ Valid(EdgeTwoBindings) /\ ~EdgeBindingsAgree(EdgeAliasedParent) /\ ~Valid(EdgeAliasedParent)
  /\ \A s \in {EdgeParentStillLive, EdgeParentUnderreportedSources,
              EdgeParentObservedLater, EdgeParentObservedLaterNotCounted} :
       LET timeline == Timeline(SequencePairs(s))
           r == s.resources[1]
       IN /\ EdgeCensusMatches(s, r, r.edge[1])
          /\ ~RetiredEdgeParentAt(s, timeline, r, r.edge[1], {}) /\ ~Valid(s)
  /\ LET s == EdgeSingleCensusOrdinalAlias
         timeline == Timeline(SequencePairs(s))
         r == s.resources[1]
         edge == r.edge[1]
         c == edge.census
     IN /\ EdgeCensusMatches(s, r, edge) /\ RetiredEdgeParentAt(s, timeline, r, edge, {})
        /\ ValidImage(s)
        /\ VerifiedResourceKey(c.parent_resource) = OtherIdentity
        /\ s.resources[2].identity = <<ParentIdentity>>
        /\ ~NativeKeysMatch(s) /\ ~Valid(s)
InterveningDrainAuthority ==
  \A s \in InterveningDrainInputs :
    LET timeline == Timeline(SequencePairs(s))
        r == s.resources[1]
        source == s.resources[3]
        drain == s.retired_members[1].completed
        survives == s = EdgeInterveningDrainAfterCut
    IN /\ ValidMemberships(s, timeline) /\ NativeSourcesMatch(s, InterveningDrainSourceCensus)
       /\ ValidNativeRow(s, timeline, source) /\ InheritedClosures(s, timeline, source) = {}
       /\ SweepBefore(timeline, source.first, drain) /\ SweepBefore(timeline, drain, source.completed)
       /\ NoChildAuthority(s, source, drain) /\ ProvenMembershipDrain(s, timeline, source, drain)
       /\ (IF survives THEN SweepBefore(timeline, EdgeDrain(r), drain)
                       ELSE SweepBefore(timeline, drain, EdgeDrain(r)))
       /\ SourceRetirement(s, timeline, source) = drain
       /\ RetiredEdgeParentAt(s, timeline, r, r.edge[1], {}) /\ NoOtherEdgeOwnerAt(s, timeline, r, r.edge[1])
       /\ ~LiveResourceSourceAt(s, timeline, s.resources[4], EdgeDrain(r))
       /\ (AlternateSurvivorAt(s, timeline, r) <=> survives)
       /\ (Valid(s) <=> survives)
NativeSecondCompletionAuthority ==
  /\ \A s \in NativeCapInputs :
       LET timeline == Timeline(SequencePairs(s))
           r == s.resources[1]
           source == s.resources[3]
           cut == EdgeDrain(r)
           survives == s = EdgeNativeCapAfterCut
           forged == s = EdgeForgedFirstNativeMiss
           second == IF survives THEN "last-miss" ELSE NativeCapSecond.id
       IN /\ ValidNativeRow(s, timeline, source) /\ NoChildAuthority(s, source, cut)
          /\ timeline[source.observed] = 1 /\ timeline[source.first] = (IF forged THEN 3 ELSE 2)
          /\ timeline[cut] = 4 /\ timeline[source.completed] = 5
          /\ (NativeFirstMissMatches(s, timeline, source) <=> ~forged)
          /\ NativeSecondMiss(s, timeline, source) = second
          /\ SourceRetirement(s, timeline, source) = second
          /\ (IF survives THEN SweepBefore(timeline, cut, second)
                          ELSE SweepBefore(timeline, second, cut))
          /\ ~LiveResourceSourceAt(s, timeline, s.resources[4], cut)
          /\ NativeSourcesMatch(s, InterveningDrainSourceCensus)
          /\ (AlternateSurvivorAt(s, timeline, r) <=> survives)
          /\ (Valid(s) <=> survives)
  /\ LET s == EdgeNamedNativeAfterCap
         timeline == Timeline(SequencePairs(s))
         r == s.resources[1]
         parent == s.resources[2]
     IN /\ SweepBefore(timeline, EdgeDrain(r), parent.completed)
        /\ SourceRetirement(s, timeline, parent) = EdgeDrain(r)
        /\ NamedParentAt(s, timeline, r.edge[1], parent) /\ Valid(s)
StaggeredEdgeAuthority ==
  \A s \in StaggeredEdgeInputs :
    LET timeline == Timeline(SequencePairs(s))
        reversed == s = StaggeredEdgesReversed
        a == s.resources[IF reversed THEN 5 ELSE 1]
        b == s.resources[IF reversed THEN 1 ELSE 5]
        c == s.resources[3]
        earlyCut == EdgeDrain(a)
        lateCut == EdgeDrain(b)
        lateSurvivor == s # StaggeredEdgeWithoutLateSurvivor
        latestAuthorized == s # StaggeredEdgeWithoutLatestAuthority
        lateValid == lateSurvivor /\ s # StaggeredEdgeWithoutLaterProof
    IN /\ earlyCut = b.observed /\ SweepBefore(timeline, earlyCut, c.observed)
       /\ SweepBefore(timeline, earlyCut, lateCut)
       /\ a.completed = b.completed /\ SweepBefore(timeline, lateCut, a.completed)
       /\ (IF lateSurvivor THEN SweepBefore(timeline, c.observed, lateCut)
                           ELSE SweepBefore(timeline, lateCut, c.observed))
       /\ LiveResourceSourceAt(s, timeline, b, earlyCut) /\ SurvivalSeed(s, b, earlyCut)
       /\ ~LiveResourceSourceAt(s, timeline, c, earlyCut)
       /\ ~LiveResourceSourceAt(s, timeline, a, lateCut)
       /\ ~LiveResourceSourceAt(s, timeline, b, lateCut)
       /\ (AlternateSurvivorAt(s, timeline, b) <=> lateSurvivor)
       /\ ChildCompletionAt(s, a.scope, earlyCut)
       /\ (ChildCompletionAt(s, a.scope, a.completed) <=> latestAuthorized)
       /\ (ValidEdgeRow(s, timeline, a, {}) <=> latestAuthorized)
       /\ (ValidEdgeRow(s, timeline, b, {}) <=> lateValid)
       /\ NativeSourcesMatch(s, StaggeredSourceCensus)
       /\ (Valid(s) <=> (latestAuthorized /\ lateValid))
AcceptedEntry(entry, input) == [input |-> input, result |-> "accepted", visible |-> input] = entry
ReplayExact ==
  /\ (Len(trace) >= InitialAttempt => AcceptedEntry(trace[InitialAttempt], Base))
  /\ (Len(trace) >= DrainAttempt =>
        /\ replay = Pack(DurablePostDrain)
        /\ recovery_trace = <<[cut |-> "precommit", selected |-> Base],
                               [cut |-> "committed", selected |-> DurablePostDrain]>>
        /\ trace[DrainAttempt].input = DurablePostDrain
        /\ trace[DrainAttempt].result = "recovered"
        /\ trace[DrainAttempt].visible = DurablePostDrain)
  /\ (Len(trace) >= ReplayAttempt =>
        LET entry == trace[ReplayAttempt] IN
          /\ replay = Pack(trace[DrainAttempt].visible)
          /\ entry.input = Unpack(replay)
          /\ entry.visible = Unpack(replay)
          /\ AcceptedEntry(entry, DurablePostDrain)
          /\ ParentLink(entry.visible, 0, 1) /\ ParentLink(entry.visible, 0, 2)
          /\ ParentLink(entry.visible, 2, 1)
          /\ LET membership == entry.visible.retired_members[1]
                 resource == entry.visible.resources[1]
             IN /\ membership.child = resource.scope /\ membership.completed = resource.completed
                /\ membership.member /= resource.member)
ReappearanceRead == Len(trace) >= ReappearanceAttempt =>
  AcceptedEntry(trace[ReappearanceAttempt], DurableReappearedSnapshot)
RejectedEdgeRead(index, input, visible) ==
  /\ (Len(trace) >= index =>
        trace[index] = [input |-> input, result |-> "rejected", visible |-> visible])
  /\ (phase = "read" /\ attempt = index =>
        readback = None /\ published = Pack(visible) /\ durable = published)
MemberEdgeRead ==
  /\ (Len(trace) >= MemberEdgeAttempt => AcceptedEntry(trace[MemberEdgeAttempt], EdgeSnapshot))
  /\ (phase = "read" /\ attempt = MemberEdgeAttempt =>
        /\ readback = durable /\ durable = Pack(EdgeSnapshot)
        /\ Unpack(durable).resources[1].edge = <<EdgeWitness>>)
  /\ RejectedEdgeRead(ParentAliasAttempt, EdgeSingleCensusOrdinalAlias, EdgeSnapshot)
  /\ RejectedEdgeRead(ActiveOwnerAttempt, EdgeWithActiveOwner, EdgeSnapshot)
  /\ RejectedEdgeRead(ArchivedOwnerAttempt, EdgeWithArchivedOwner, EdgeSnapshot)
  /\ RejectedEdgeRead(ArchivedAndCurrentOwnerAttempt, EdgeWithArchivedAndCurrentOwner, EdgeSnapshot)
NativeRestoreIsolation ==
  /\ Cardinality(WrongEdgeSourceCensus) = Cardinality(EdgeSourceCensus)
  /\ Valid(EdgeRefreshedNative) /\ NativeSourcesMatch(EdgeRefreshedNative, EdgeSourceCensus)
  /\ ~NativeSourcesMatch(EdgeRefreshedNative, WrongEdgeSourceCensus)
  /\ (Len(trace) >= NativePublishAttempt => AcceptedEntry(trace[NativePublishAttempt], EdgeRefreshedNative))
  /\ (attempt \in SourceRefusalAttempt..NativeRetryAttempt =>
        Pack(request) = published /\ published = before /\ durable = published)
  /\ RejectedEdgeRead(SourceRefusalAttempt, EdgeRefreshedNative, EdgeRefreshedNative)
  /\ (structural = Pack(EdgeSingleCensusOrdinalAlias) =>
        /\ Len(trace) >= ParentAliasAttempt /\ ValidImage(Unpack(structural))
        /\ ~Valid(Unpack(structural)))
  /\ (ParentAliasAttempt < attempt /\ attempt < SourceRefusalAttempt =>
        structural = Pack(EdgeSingleCensusOrdinalAlias))
  /\ (structural = Pack(EdgeRefreshedNative) =>
        /\ Len(trace) >= SourceRefusalAttempt /\ ValidImage(Unpack(structural)))
  /\ (attempt > SourceRefusalAttempt => structural = Pack(EdgeRefreshedNative))
  /\ (Len(trace) >= NativeRetryAttempt => AcceptedEntry(trace[NativeRetryAttempt], EdgeRefreshedNative))
  /\ (phase = "read" /\ attempt = NativeRetryAttempt =>
        readback = Pack(EdgeRefreshedNative) /\ published = readback /\ durable = readback)
CutCaseRead ==
  \A i \in DOMAIN CutCases :
    LET index == CutCaseIndex(i)
        expected == CutCases[i]
    IN Len(trace) >= index =>
         LET entry == trace[index]
             accepted == expected.result = "accepted"
             visible == IF accepted THEN expected.input ELSE trace[index - 1].visible
         IN /\ entry = [input |-> expected.input, result |-> expected.result, visible |-> visible]
            /\ (phase = "read" /\ attempt = index =>
                  /\ readback = (IF accepted THEN Pack(visible) ELSE None)
                  /\ published = Pack(visible) /\ durable = published)
InterveningDrainReplayExact ==
  /\ (attempt = InterveningDrainReplayAttempt =>
       LET pinned == Pack(trace[CutCaseIndex(1)].visible) IN
         /\ Pack(request) = pinned /\ before = pinned /\ durable = pinned)
  /\ (Len(trace) >= InterveningDrainReplayAttempt =>
       AcceptedEntry(trace[InterveningDrainReplayAttempt], trace[CutCaseIndex(1)].visible))
EmptyRead(entry, input, code) ==
  /\ AcceptedEntry(entry, input)
  /\ LET s == entry.visible IN
       /\ s.resource_count = 0 /\ Len(s.keys) = 1 /\ Len(s.outcomes) = 1 /\ Len(s.outcomes[1]) = 1
       /\ s.members = <<>> /\ s.retired_members = <<>> /\ s.links = <<>> /\ s.resources = <<>>
       /\ LET o == s.outcomes[1][1] IN o.code = code /\ (Authorized(o) <=> code = Complete)
EmptyBoundaryRead ==
  /\ (Len(trace) >= FailedEmptyAttempt => EmptyRead(trace[FailedEmptyAttempt], FailedEmpty, Failed))
  /\ (Len(trace) >= CompleteEmptyAttempt => EmptyRead(trace[CompleteEmptyAttempt], CompleteEmpty, Complete))
EventuallyReappeared == <> (Len(trace) >= ReappearanceAttempt /\ ReappearanceRead)
CommittedRestartBoundary ==
  phase = "replayed" =>
    /\ durable /= None
    /\ result = "recovered" /\ replay = durable
    /\ LET committed == Unpack(durable) IN
         /\ published = Pack(committed) /\ request = committed
    /\ before = published
OnlyDecidePublishes == [][published' /= published =>
  (phase = "write" /\ buffer = Pack(request) /\ Accepts(request, attempt) /\ published' = buffer) \/
  (phase = "write" /\ attempt = DrainAttempt /\ ~precommit_done /\ Len(buffer) = 1 /\
     crash_mode' = "crashed" /\ phase' = "crashed" /\ published' = None /\ durable' = durable) \/
  (phase = "decided" /\ attempt = DrainAttempt /\ result = "accepted" /\
     crash_mode' = "crashed" /\ published' = None /\ durable' = published) \/
  (crash_mode = "recovering" /\ published' = durable /\ durable' = durable) \/
  (phase = "recovered" /\ replay = durable /\ Valid(Unpack(replay)) /\
     published' = Pack(Unpack(replay)) /\ durable' = durable)]_vars
OnlyDecidePersists == [][durable' /= durable =>
  phase = "write" /\ buffer = Pack(request) /\ Accepts(request, attempt) /\ durable' = buffer]_vars
CrashPrecommitKeepsOldCommit ==
  [][CrashBeforeCommit => durable' = Pack(Base) /\ published' = None]_vars
CrashCommitSurvivesRestart ==
  [][CrashCommittedUnacknowledged => durable' = Pack(DurablePostDrain) /\ published' = None]_vars
RecoverFromDurable ==
  /\ [][RecoverPrecommit =>
       published' = Pack(Unpack(durable)) /\ Pack(Unpack(durable)) = durable /\ durable' = durable]_vars
  /\ [][RecoverCommitted => published' = None /\ replay' = durable /\ durable' = durable]_vars
  /\ [][ReplayCommitted =>
       published' = Pack(Unpack(replay)) /\ Pack(Unpack(replay)) = replay /\ durable' = durable]_vars
RestartPreservesDurable ==
  [][RestartPrecommit \/ RestartCommitted => published' = None /\ durable' = durable]_vars
CrashRecoveryReached == <> (Len(recovery_trace) = 2 /\ ReplayExact)
AttemptsDrain == <>(Len(trace) = CompleteEmptyAttempt /\ phase = "idle")
ReachedMemberEdge(index) == Len(trace) >= index /\ MemberEdgeRead
AttemptsArchivedOwner == <>ReachedMemberEdge(ArchivedOwnerAttempt)
AttemptsArchivedAndCurrentOwner == <>ReachedMemberEdge(ArchivedAndCurrentOwnerAttempt)
AttemptsParentAlias == <>ReachedMemberEdge(ParentAliasAttempt)
NotReachedHappy == ~(Len(trace) >= ReplayAttempt /\ ReplayExact)
RejectedIndexTrace ==
  /\ Len(trace) >= ScenarioAttempt /\ ~NotReachedHappy /\ ReappearanceRead
  /\ LET entry == trace[ScenarioAttempt] IN
       /\ entry.input \in BadLinks /\ entry.result = "rejected"
       /\ entry.visible = trace[ReappearanceAttempt].visible
NotReachedFailure == ~(phase = "read" /\ attempt = ScenarioAttempt /\ RejectedIndexTrace /\
  readback = None /\ published = Pack(trace[ReappearanceAttempt].visible) /\ durable = published)
NotReachedEdge == ~(Len(trace) = CompleteEmptyAttempt /\ RejectedIndexTrace /\
  ReachedMemberEdge(ArchivedAndCurrentOwnerAttempt) /\ NativeRestoreIsolation /\
  CutCaseRead /\ InterveningDrainReplayExact /\ NativeSecondCompletionAuthority /\
  StaggeredEdgeAuthority /\ EmptyBoundaryRead)
====
