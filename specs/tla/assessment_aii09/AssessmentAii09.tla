------------------------- MODULE AssessmentAii09 -------------------------
EXTENDS Naturals, Sequences, FiniteSets

CONSTANT Scenario

VARIABLES stage, attempt, inputExport, parsedStack, declarations, history, rejected, complete
vars == <<stage, attempt, inputExport, parsedStack, declarations, history, rejected, complete>>

Scenarios == {"all", "happy", "failure", "edge"}
Stages == {"input", "terminal"}

NoStack == [kind |-> "none", project |-> "NoProject", name |-> "NoStack"]
NoId == "NoId"
NoParent == "NoParent"
NoError == "NoError"
InvalidExportError == "InvalidExport"
InvalidProviderError == "InvalidProvider"
IncompleteExportError == "IncompleteExport"
ExportErrors == {NoError, InvalidExportError, InvalidProviderError, IncompleteExportError}
StackIdentity == [kind |-> "identity", project |-> "proj", name |-> "dev"]
ProviderId == "default_6_0_0"
ProviderId2 == "id"
NoProvider == "NoProvider"

GroupType == "Group"
ProviderParentType == "app::Component"
OtherType == "Other"
TopicType == "aws:sns/topic:Topic"
BucketType == "aws:s3/bucket:Bucket"
LogicalRootType == "app"
ProviderType == "pulumi:providers:aws"
StackType == "pulumi:pulumi:Stack"
LocalAliasType == "Group:sub:part:Alias"
ComponentTypes == {GroupType, ProviderParentType, OtherType, LogicalRootType, LocalAliasType}
InferredDependencyUrn == "urn:pulumi:dev::proj::aws:sns/topic:Topic::unlisted"
MalformedDependencyUrn == "urn:pulumi:dev::proj::aws:sns/topic:Topic::"
StackUrn == "urn:pulumi:dev::proj::pulumi:pulumi:Stack::proj-dev"
ProviderUrn == "urn:pulumi:dev::proj::pulumi:providers:aws::default_6_0_0"
ProviderUrnNested == "urn:pulumi:dev::proj::app::Component$pulumi:providers:aws:::west"
ProviderReferenceOf(urn, id) == urn \o "::" \o id
ProviderRef == ProviderReferenceOf(ProviderUrn, ProviderId)
ProviderRef2 == ProviderReferenceOf(ProviderUrnNested, ProviderId2)
ProviderBindingRootUrn == "urn:pulumi:dev::proj::pulumi:providers:aws::binding-root"
ProviderBindingChildUrn == "urn:pulumi:dev::proj::pulumi:providers:aws::binding-child"
ProviderBindingRootId == "binding-root-id"
ProviderBindingChildId == "binding-child-id"
ProviderBindingRef == ProviderReferenceOf(ProviderBindingRootUrn, ProviderBindingRootId)
ProviderCycleUrnA == "urn:pulumi:dev::proj::pulumi:providers:aws::cycle-a"
ProviderCycleUrnB == "urn:pulumi:dev::proj::pulumi:providers:aws::cycle-b"
ProviderCycleIdA == "cycle-id-a"
ProviderCycleIdB == "cycle-id-b"
ProviderCycleRefA == ProviderReferenceOf(ProviderCycleUrnB, ProviderCycleIdB)
ProviderCycleRefB == ProviderReferenceOf(ProviderCycleUrnA, ProviderCycleIdA)
WrongId == "wrong-id"
WrongProviderRef == ProviderReferenceOf(ProviderUrnNested, WrongId)
WrongRootProviderRef == ProviderReferenceOf(ProviderUrn, WrongId)
MismatchedHistoricalRef == ProviderReferenceOf(ProviderUrn, ProviderBindingRootId)

ProviderReferenceBase(reference) ==
    CASE reference \in {ProviderRef, WrongRootProviderRef, MismatchedHistoricalRef} -> ProviderUrn
      [] reference \in {ProviderRef2, WrongProviderRef} -> ProviderUrnNested
      [] reference = ProviderBindingRef -> ProviderBindingRootUrn
      [] reference = ProviderCycleRefA -> ProviderCycleUrnB
      [] reference = ProviderCycleRefB -> ProviderCycleUrnA
      [] OTHER -> ""

InferredProviderUrns == {ProviderUrn}

Row(urn, leaf, qualified, provider, id, parent, parentType) ==
    [urn |-> urn,
     type |-> leaf,
     qualifiedType |-> qualified,
     provider |-> provider,
     id |-> id,
     parent |-> parent,
     parentTypeEvidence |-> parentType,
     custom |-> TRUE,
     dependencies |-> {},
     propertyDependencies |-> {},
     replaceWith |-> {},
     initErrors |-> <<>>,
     deleting |-> FALSE]

ComponentRow(urn, leaf, qualified, provider, id, parent, parentType) ==
    [Row(urn, leaf, qualified, provider, id, parent, parentType) EXCEPT !.custom = FALSE]

ResourceA == ComponentRow("urn:pulumi:dev::proj::Group::logs::p", GroupType, GroupType,
                          ProviderRef, "bucket-logs", NoParent, NoParent)
ResourceB == Row("urn:pulumi:dev::proj::Group$aws:sns/topic:Topic::alerts",
                 TopicType, GroupType \o "$" \o TopicType, ProviderRef2,
                 "topic-alerts", ResourceA.urn, GroupType)
ResourceC == ComponentRow("urn:pulumi:dev::proj::Group::backups", GroupType, GroupType,
                          ProviderRef2, "backup-store", NoParent, NoParent)
MissingQualifierChild ==
    Row("urn:pulumi:dev::proj::aws:sns/topic:Topic::missing-qualifier",
        TopicType, TopicType, ProviderRef2, NoId, ResourceA.urn, GroupType)
StackRootResource == ComponentRow(StackUrn, StackType, StackType, NoProvider, NoId,
                                 NoParent, NoParent)
StackChildResource ==
    ComponentRow("urn:pulumi:dev::proj::Group::stack-child", GroupType, GroupType,
                 ProviderRef, NoId, StackUrn, StackType)
ParentlessStackQualifiedChild ==
    ComponentRow("urn:pulumi:dev::proj::pulumi:pulumi:Stack$Group::child",
                 GroupType, StackType \o "$" \o GroupType, NoProvider, NoId, NoParent, NoParent)
NestedStackResource ==
    ComponentRow("urn:pulumi:dev::proj::pulumi:pulumi:Stack::nested",
                 StackType, StackType, NoProvider, NoId, StackUrn, StackType)
NestedStackChild ==
    [ParentlessStackQualifiedChild EXCEPT !.parent = NestedStackResource.urn,
                                          !.parentTypeEvidence = StackType]
UnqualifiedNestedStackChild ==
    [NestedStackChild EXCEPT !.urn = StackChildResource.urn, !.qualifiedType = GroupType]
StackQualifiedChild ==
    Row("urn:pulumi:dev::proj::Other$aws:sns/topic:Topic::stack-spoof",
        TopicType, OtherType \o "$" \o TopicType, ProviderRef, NoId,
        StackUrn, StackType)
BadUrnResource == [ResourceA EXCEPT !.urn = ""]
SpoofChild ==
    Row("urn:pulumi:dev::proj::Group::logs$aws:sns/topic:Topic::spoofed-alerts",
        TopicType, GroupType \o "$" \o TopicType, ProviderRef, NoId,
        ResourceA.urn, GroupType \o "::logs")
BareProviderResource == [ResourceA EXCEPT !.provider = ProviderUrn]
WrongProviderIdResource == [ResourceB EXCEPT !.provider = WrongProviderRef]
StaleProviderConsumer == [ResourceA EXCEPT !.provider = WrongRootProviderRef]
ConflictChild ==
    Row("urn:pulumi:dev::proj::Other$aws:sns/topic:Topic::conflict",
        TopicType, OtherType \o "$" \o TopicType, ProviderRef, NoId,
        ResourceA.urn, GroupType)
ProviderRoot == Row(ProviderUrn, ProviderType, ProviderType, NoProvider,
                    ProviderId, NoParent, NoParent)
ProviderParent ==
    ComponentRow("urn:pulumi:dev::proj::app::Component::provider-parent", ProviderParentType,
                 ProviderParentType, NoProvider, NoId, NoParent, NoParent)
ProviderNested ==
    Row(ProviderUrnNested, ProviderType, ProviderParentType \o "$" \o ProviderType,
        NoProvider, ProviderId2, ProviderParent.urn, ProviderParentType)
ProviderParentConsumer ==
    Row("urn:pulumi:dev::proj::app::Component$aws:sns/topic:Topic::provider-consumer",
        TopicType, ProviderParentType \o "$" \o TopicType, ProviderRef2,
        NoId, ProviderParent.urn, ProviderParentType)
LocalAlias ==
    ComponentRow("urn:pulumi:dev::proj::Group:sub:part:Alias::x", LocalAliasType, LocalAliasType,
                 NoProvider, NoId, NoParent, NoParent)
MixedDagConsumer ==
    [ProviderParentConsumer EXCEPT !.dependencies = {LocalAlias.urn, InferredDependencyUrn},
                                   !.propertyDependencies = {LocalAlias.urn, InferredDependencyUrn}]
ProviderBindingRoot ==
    Row(ProviderBindingRootUrn, ProviderType, ProviderType, NoProvider,
        ProviderBindingRootId, NoParent, NoParent)
ProviderBindingChild ==
    Row(ProviderBindingChildUrn, ProviderType, ProviderType, ProviderBindingRef,
        ProviderBindingChildId, NoParent, NoParent)
ProviderCycleA ==
    Row(ProviderCycleUrnA, ProviderType, ProviderType, ProviderCycleRefA,
        ProviderCycleIdA, NoParent, NoParent)
ProviderCycleB ==
    Row(ProviderCycleUrnB, ProviderType, ProviderType, ProviderCycleRefB,
        ProviderCycleIdB, NoParent, NoParent)
DependencyBucketA ==
    Row("urn:pulumi:dev::proj::aws:s3/bucket:Bucket::dep-a", BucketType, BucketType,
        NoProvider, "dep-a-id", NoParent, NoParent)
DependencyBucketB ==
    Row("urn:pulumi:dev::proj::aws:s3/bucket:Bucket::dep-b", BucketType, BucketType,
        NoProvider, "dep-b-id", NoParent, NoParent)
LogicalRootResource ==
    ComponentRow("urn:pulumi:dev::proj::app::Parent$aws:m:T::b",
                 LogicalRootType, LogicalRootType, NoProvider, NoId, NoParent, NoParent)
LogicalChildResource ==
    Row("urn:pulumi:dev::proj::app$aws:sns/topic:Topic::child",
        TopicType, LogicalRootType \o "$" \o TopicType, NoProvider,
        NoId, LogicalRootResource.urn, LogicalRootType)
LogicalGrandchildResource ==
    Row("urn:pulumi:dev::proj::app$aws:sns/topic:Topic$aws:s3/bucket:Bucket::Parent$aws:m:T::b",
        BucketType, LogicalRootType \o "$" \o TopicType \o "$" \o BucketType,
        NoProvider, NoId, LogicalChildResource.urn,
        LogicalRootType \o "$" \o TopicType)
DeletedProviderRoot == [ProviderRoot EXCEPT !.id = WrongId, !.deleting = TRUE]

ParsedUrnTypeCandidates(urn) ==
    CASE urn = ResourceA.urn -> {GroupType}
      [] urn = ResourceB.urn -> {GroupType \o "$" \o TopicType}
      [] urn = ResourceC.urn -> {GroupType}
      [] urn = MissingQualifierChild.urn -> {TopicType}
      [] urn \in {StackRootResource.urn, NestedStackResource.urn} -> {StackType}
      [] urn = StackChildResource.urn -> {GroupType}
      [] urn = ParentlessStackQualifiedChild.urn -> {StackType \o "$" \o GroupType}
      [] urn = StackQualifiedChild.urn -> {OtherType \o "$" \o TopicType}
      [] urn = SpoofChild.urn ->
            {GroupType \o "$" \o TopicType,
             GroupType \o "::logs$" \o TopicType}
      [] urn = ConflictChild.urn -> {OtherType \o "$" \o TopicType}
      [] urn = ProviderRoot.urn -> {ProviderType}
      [] urn = ProviderParent.urn -> {ProviderParentType}
      [] urn = ProviderNested.urn -> {ProviderParentType \o "$" \o ProviderType}
      [] urn = ProviderParentConsumer.urn -> {ProviderParentType \o "$" \o TopicType}
      [] urn = LocalAlias.urn -> {LocalAliasType}
      [] urn = ProviderBindingRoot.urn -> {ProviderType}
      [] urn = ProviderBindingChild.urn -> {ProviderType}
      [] urn = ProviderCycleA.urn -> {ProviderType}
      [] urn = ProviderCycleB.urn -> {ProviderType}
      [] urn \in {DependencyBucketA.urn, DependencyBucketB.urn} -> {BucketType}
      [] urn = LogicalRootResource.urn -> {LogicalRootType}
      [] urn = LogicalChildResource.urn -> {LogicalRootType \o "$" \o TopicType}
      [] urn = LogicalGrandchildResource.urn ->
            {LogicalRootType \o "$" \o TopicType \o "$" \o BucketType}
      [] OTHER -> {}

ExportWith(rows) == [stack |-> StackIdentity, resources |-> rows]
ValidExport == ExportWith(<<ResourceA, DeletedProviderRoot, ProviderRoot, ResourceB,
                            ProviderNested, ProviderParent>>)
DistinctValidExport ==
    ExportWith(<<ProviderNested, ResourceC, ProviderRoot, ResourceA, ProviderParent>>)
UnresolvedNestedProviderExport == ExportWith(<<ResourceA, ProviderRoot, ResourceB>>)
ProviderBindingExport == ExportWith(<<ProviderBindingRoot, ProviderBindingChild>>)
ProviderBindingReverseExport == ExportWith(<<ProviderBindingChild, ProviderBindingRoot>>)
ProviderCycleExport == ExportWith(<<ProviderCycleA, ProviderCycleB>>)
LogicalGrandparentExport ==
    ExportWith(<<LogicalGrandchildResource, LogicalRootResource, LogicalChildResource>>)
EmptyExport == [stack |-> NoStack, resources |-> <<>>]
MalformedExport == ExportWith(<<ResourceA, ProviderRoot, BadUrnResource>>)
SpoofExport == ExportWith(<<ResourceA, ProviderRoot, SpoofChild>>)
MissingQualifierExport ==
    ExportWith(<<ResourceA, ProviderRoot, ProviderNested, ProviderParent, MissingQualifierChild>>)
StackQualifiedExport == ExportWith(<<StackRootResource, StackQualifiedChild>>)
BareProviderExport == [ValidExport EXCEPT !.resources[1] = BareProviderResource]
WrongProviderIdExport == [ValidExport EXCEPT !.resources[4] = WrongProviderIdResource]
WrongRootProviderIdExport == [ValidExport EXCEPT !.resources[1] = StaleProviderConsumer]
ReverseOrder(rows) == [i \in DOMAIN rows |-> rows[Len(rows) + 1 - i]]
BothOrders(export) == {export, ExportWith(ReverseOrder(export.resources))}

AbsentProviderExport == ExportWith(<<StaleProviderConsumer>>)
DeletedOnlyProviderExport == ExportWith(<<StaleProviderConsumer, DeletedProviderRoot>>)
DeletedOnlyProviderExports == BothOrders(DeletedOnlyProviderExport)
UnreferencedDeletedProviderExport == ExportWith(<<DeletedProviderRoot>>)

ReplacementConsumer == [DependencyBucketA EXCEPT !.provider = ProviderRef]
RetiredConsumer == [ReplacementConsumer EXCEPT !.provider = WrongRootProviderRef,
                                              !.id = "retired-dep-a-id", !.deleting = TRUE]
ProviderReplacementExport ==
    ExportWith(<<RetiredConsumer, ProviderRoot, DeletedProviderRoot, ReplacementConsumer>>)
ProviderReplacementReverseExport == ExportWith(ReverseOrder(ProviderReplacementExport.resources))
ProviderReplacementExports == {ProviderReplacementExport, ProviderReplacementReverseExport}
RetiredProviderMismatchExport ==
    ExportWith(Append([ProviderReplacementExport.resources EXCEPT
                        ![1].provider = MismatchedHistoricalRef], ProviderBindingRoot))
RetiredProviderMismatchExports == BothOrders(RetiredProviderMismatchExport)

WithDependency(row, urn, direct) ==
    IF direct THEN [row EXCEPT !.dependencies = {urn}]
    ELSE [row EXCEPT !.propertyDependencies = {urn}]

MalformedDependencyExport(direct) ==
    ExportWith(<<DependencyBucketB, WithDependency(DependencyBucketA, MalformedDependencyUrn, direct)>>)
MalformedDependencyExports == {MalformedDependencyExport(TRUE), MalformedDependencyExport(FALSE)}

DependencyCycleExport(directAB, directBA) ==
    ExportWith(<<WithDependency(DependencyBucketA, DependencyBucketB.urn, directAB),
                 WithDependency(DependencyBucketB, DependencyBucketA.urn, directBA)>>)

DirectDependencyCycleExports == BothOrders(DependencyCycleExport(TRUE, TRUE))
PropertyDependencyCycleExports == BothOrders(DependencyCycleExport(FALSE, FALSE))
MixedDependencyCycleExport == DependencyCycleExport(TRUE, FALSE)
MixedDependencyCycleExports == BothOrders(MixedDependencyCycleExport)
DependencyCycleExports ==
    DirectDependencyCycleExports \cup PropertyDependencyCycleExports \cup MixedDependencyCycleExports

WithReplacement(row, urn) == [row EXCEPT !.replaceWith = {urn}]
ReplaceWithSource == WithReplacement(DependencyBucketA, DependencyBucketB.urn)
ReplaceWithDagExport == ExportWith(<<ReplaceWithSource, DependencyBucketB>>)
ReplaceWithDagReverseExport == ExportWith(ReverseOrder(ReplaceWithDagExport.resources))
ReplaceWithDagExports == {ReplaceWithDagExport, ReplaceWithDagReverseExport}
ReplaceWithSelfExport ==
    ExportWith(<<WithReplacement(DependencyBucketA, DependencyBucketA.urn), DependencyBucketB>>)
ReplaceWithCycleExport ==
    ExportWith(<<ReplaceWithSource, WithReplacement(DependencyBucketB, DependencyBucketA.urn)>>)
ReplaceWithCycleExports == BothOrders(ReplaceWithCycleExport)
MixedReplaceWithCycleExport ==
    ExportWith(<<ReplaceWithSource, WithDependency(DependencyBucketB, DependencyBucketA.urn, TRUE)>>)
MixedReplaceWithCycleExports == BothOrders(MixedReplaceWithCycleExport)
MalformedReplaceWithExport ==
    ExportWith(<<WithReplacement(DependencyBucketA, MalformedDependencyUrn), DependencyBucketB>>)
ReplaceWithExports ==
    ReplaceWithDagExports \cup ReplaceWithCycleExports \cup MixedReplaceWithCycleExports
    \cup {ReplaceWithSelfExport, MalformedReplaceWithExport}

ProviderFirstValidExport == ExportWith(ReverseOrder(ValidExport.resources))
MixedDagExport == ExportWith(<<ProviderParent, ProviderNested, MixedDagConsumer, LocalAlias>>)
MixedDagReverseExport == ExportWith(ReverseOrder(MixedDagExport.resources))
MixedCycleExport == [MixedDagExport EXCEPT !.resources[1].provider = ProviderRef2]
MixedCycleReverseExport == ExportWith(ReverseOrder(MixedCycleExport.resources))
MixedDagExports == {MixedDagExport, MixedDagReverseExport}
MixedCycleExports == {MixedCycleExport, MixedCycleReverseExport}
UnresolvedDependencyExport ==
    ExportWith(<<ProviderParent, ProviderNested,
                 [MixedDagConsumer EXCEPT !.propertyDependencies = {InferredDependencyUrn}]>>)
UnresolvedPropertyDependencyExport ==
    ExportWith(<<ProviderParent, ProviderNested,
                 [MixedDagConsumer EXCEPT !.dependencies = {InferredDependencyUrn}]>>)
InvalidLocalEvidenceExport == [MixedDagExport EXCEPT !.resources[4].custom = TRUE]
FailedInitExport == [MixedDagExport EXCEPT !.resources[3].initErrors = <<"create failed">>]
MixedEvidenceFailures ==
    {UnresolvedDependencyExport, UnresolvedPropertyDependencyExport,
     InvalidLocalEvidenceExport, FailedInitExport}
WrongIdExports ==
    {WrongProviderIdExport, WrongRootProviderIdExport,
     ExportWith(ReverseOrder(WrongProviderIdExport.resources)),
     ExportWith(ReverseOrder(WrongRootProviderIdExport.resources))}
DuplicateExport == ExportWith(Append(ValidExport.resources, ResourceA))
ConflictingParentFirstExport == ExportWith(<<ProviderRoot, ResourceA, ConflictChild>>)
ConflictingParentLastExport == ExportWith(<<ProviderRoot, ConflictChild, ResourceA>>)
StackParentFirstExport == ExportWith(<<StackRootResource, StackChildResource>>)
StackParentLastExport == ExportWith(<<StackChildResource, StackRootResource>>)
CustomStackParentExport == [StackParentFirstExport EXCEPT !.resources[1].custom = TRUE]
ParentlessStackQualifiedExport == ExportWith(<<ParentlessStackQualifiedChild>>)
NestedStackExport == ExportWith(<<NestedStackChild, NestedStackResource, StackRootResource>>)
UnqualifiedNestedStackExport ==
    [NestedStackExport EXCEPT !.resources[1] = UnqualifiedNestedStackChild]
ExportValues ==
     {ValidExport, ProviderFirstValidExport, DistinctValidExport, EmptyExport,
     MalformedExport, SpoofExport, MissingQualifierExport, StackQualifiedExport,
     BareProviderExport, UnresolvedNestedProviderExport, ProviderBindingExport,
     ProviderBindingReverseExport, ProviderCycleExport, LogicalGrandparentExport,
     DuplicateExport, ConflictingParentFirstExport, ConflictingParentLastExport,
     StackParentFirstExport, StackParentLastExport, CustomStackParentExport,
     ParentlessStackQualifiedExport, NestedStackExport, UnqualifiedNestedStackExport,
     AbsentProviderExport, UnreferencedDeletedProviderExport}
    \cup WrongIdExports \cup MixedDagExports \cup MixedCycleExports \cup MixedEvidenceFailures
    \cup DependencyCycleExports \cup MalformedDependencyExports \cup DeletedOnlyProviderExports
    \cup ProviderReplacementExports \cup RetiredProviderMismatchExports \cup ReplaceWithExports

UrnIndices(urn, rows) == {i \in DOMAIN rows : rows[i].urn = urn}

LiveUrnIndices(urn, rows) == {i \in UrnIndices(urn, rows) : ~rows[i].deleting}

MatchesProviderRow(reference, row) ==
    /\ row.type = ProviderType
    /\ row.custom
    /\ (row.qualifiedType = ProviderType \/ row.parent # NoParent)
    /\ row.id # NoId
    /\ reference = ProviderReferenceOf(row.urn, row.id)

ProviderReferenceCandidates(reference, rows) ==
    LET live == LiveUrnIndices(ProviderReferenceBase(reference), rows)
        matching == {i \in live : MatchesProviderRow(reference, rows[i])}
    IN {rows[i] : i \in matching}

ProviderReferenceAdmitted(reference, rows, historical) ==
    LET base == ProviderReferenceBase(reference)
        indexed == UrnIndices(base, rows)
    IN IF indexed = {}
       THEN base \in InferredProviderUrns
       ELSE IF historical
            THEN \E i \in indexed : MatchesProviderRow(reference, rows[i])
            ELSE LET live == {i \in indexed : ~rows[i].deleting}
                 IN Cardinality(live) = 1 /\ (\E i \in live : MatchesProviderRow(reference, rows[i]))

RuntimeProviderReference(reference, rows) == ProviderReferenceAdmitted(reference, rows, FALSE)

ReferenceEdges(rows) ==
    LET live == {i \in DOMAIN rows : ~rows[i].deleting}
        pairs == live \X live
    IN [parent |-> {edge \in pairs : rows[edge[1]].parent = rows[edge[2]].urn},
        provider |-> {edge \in pairs : MatchesProviderRow(rows[edge[1]].provider, rows[edge[2]])},
        dependencies |-> {edge \in pairs : rows[edge[2]].urn \in rows[edge[1]].dependencies},
        propertyDependencies |->
            {edge \in pairs : rows[edge[2]].urn \in rows[edge[1]].propertyDependencies},
        replaceWith |-> {edge \in pairs : rows[edge[2]].urn \in rows[edge[1]].replaceWith}]

RECURSIVE ReachesWithin(_, _, _, _)
ReachesWithin(edges, frontier, target, remaining) ==
    IF target \in frontier THEN TRUE
    ELSE IF remaining = 0 \/ frontier = {} THEN FALSE
    ELSE LET outgoing == {edge \in edges : edge[1] \in frontier}
         IN ReachesWithin(edges, {edge[2] : edge \in outgoing}, target, remaining - 1)

HasReferenceCycle(rows, edges) ==
    \E edge \in edges : ReachesWithin(edges, {edge[2]}, edge[1], Len(rows) - 1)

ProviderDependencyCycle(rows) == HasReferenceCycle(rows, ReferenceEdges(rows).provider)

ReferenceGraphFailure(rows) ==
    LET edges == ReferenceEdges(rows)
        fixed == edges.parent \cup edges.provider
        all == fixed \cup edges.dependencies \cup edges.propertyDependencies \cup edges.replaceWith
    IN IF ~HasReferenceCycle(rows, all)
       THEN NoError
       ELSE IF edges.provider # {} /\ HasReferenceCycle(rows, fixed)
            THEN InvalidProviderError ELSE InvalidExportError

ReferenceGraphAcyclic(rows) == ReferenceGraphFailure(rows) = NoError

ModeledTypePrefixes ==
    {GroupType, OtherType, ProviderParentType, StackType, LogicalRootType,
     LogicalRootType \o "$" \o TopicType}

RowTypeEvidenceMatches(rows, i) ==
    LET row == rows[i] IN
        /\ (row.custom => row.type \notin ComponentTypes)
        /\ ParsedUrnTypeCandidates(row.urn) = {row.qualifiedType}
        /\ IF row.parent = NoParent
           THEN /\ row.parentTypeEvidence = NoParent
                /\ (row.qualifiedType = row.type
                    \/ \E prefix \in ModeledTypePrefixes :
                           row.qualifiedType = prefix \o "$" \o row.type)
           ELSE \E j \in LiveUrnIndices(row.parent, rows) \ {i} :
                    LET parent == rows[j] IN
                        /\ parent.qualifiedType = row.parentTypeEvidence
                        /\ row.qualifiedType =
                              IF parent.parent = NoParent /\ parent.qualifiedType = StackType /\ ~parent.custom
                              THEN row.type
                              ELSE parent.qualifiedType \o "$" \o row.type

ParentEvidenceMatches(rows) ==
    \A i \in DOMAIN rows : RowTypeEvidenceMatches(rows, i)

DependencyReferenceMatches(urn, rows) ==
    LET live == LiveUrnIndices(urn, rows)
    IN IF live = {}
       THEN urn = InferredDependencyUrn
       ELSE /\ Cardinality(live) = 1
            /\ \A i \in live : RowTypeEvidenceMatches(rows, i)

RowFailure(rows, i) ==
    LET row == rows[i] IN
        IF row.initErrors # <<>> THEN IncompleteExportError
        ELSE IF ~RowTypeEvidenceMatches(rows, i)
                \/ (\E urn \in row.dependencies \cup row.propertyDependencies \cup row.replaceWith :
                        ~DependencyReferenceMatches(urn, rows))
             THEN InvalidExportError
        ELSE IF row.provider # NoProvider
                /\ ~ProviderReferenceAdmitted(row.provider, rows, row.deleting)
             THEN InvalidProviderError
        ELSE NoError

RowEvidenceMatches(rows, i) == RowFailure(rows, i) = NoError

ReferenceEvidenceMatches(rows) ==
    \A i \in DOMAIN rows : RowEvidenceMatches(rows, i)

PublicationKeyFailure(rows) ==
    LET liveCounts == {Cardinality(LiveUrnIndices(rows[i].urn, rows)) : i \in DOMAIN rows}
    IN IF \E n \in liveCounts : n > 1 THEN InvalidExportError
       ELSE IF 0 \in liveCounts THEN IncompleteExportError ELSE NoError

ExportFailure(export) ==
    LET rows == export.resources IN
        IF export.stack # (IF rows = <<>> THEN NoStack ELSE StackIdentity) THEN InvalidExportError
        ELSE LET failures == {i \in DOMAIN rows : ~RowEvidenceMatches(rows, i)}
             IN IF failures # {}
                THEN RowFailure(rows, CHOOSE i \in failures : \A j \in failures : i <= j)
                ELSE LET graphFailure == ReferenceGraphFailure(rows)
                     IN IF graphFailure # NoError THEN graphFailure ELSE PublicationKeyFailure(rows)

ValidExportValue(export) == ExportFailure(export) = NoError

ResourceDeclaration(resource) ==
    [urn |-> resource.urn,
     type |-> resource.type,
     provider |-> resource.provider,
     id |-> resource.id]

LiveRows(rows) == SelectSeq(rows, LAMBDA row : ~row.deleting)

DeclarationsFor(rows) ==
    LET live == LiveRows(rows)
    IN [i \in DOMAIN live |-> ResourceDeclaration(live[i])]

PublishedForUrn(urn, output) ==
    LET matching == {i \in DOMAIN output : output[i].urn = urn}
    IN {output[i] : i \in matching}

DeclarationA == ResourceDeclaration(ResourceA)
DeclarationB == ResourceDeclaration(ResourceB)
DeclarationC == ResourceDeclaration(ResourceC)
RootProviderDeclaration == ResourceDeclaration(ProviderRoot)
NestedProviderDeclaration == ResourceDeclaration(ProviderNested)
ProviderParentDeclaration == ResourceDeclaration(ProviderParent)
ProviderBindingRootDeclaration == ResourceDeclaration(ProviderBindingRoot)
ProviderBindingChildDeclaration == ResourceDeclaration(ProviderBindingChild)
LogicalRootDeclaration == ResourceDeclaration(LogicalRootResource)
LogicalChildDeclaration == ResourceDeclaration(LogicalChildResource)
LogicalGrandchildDeclaration == ResourceDeclaration(LogicalGrandchildResource)
ProviderBindingDeclarations == <<ProviderBindingRootDeclaration,
                                  ProviderBindingChildDeclaration>>
ProviderBindingReverseDeclarations == <<ProviderBindingChildDeclaration,
                                         ProviderBindingRootDeclaration>>
MixedDagDeclarations == <<ProviderParentDeclaration, NestedProviderDeclaration,
                           ResourceDeclaration(ProviderParentConsumer), ResourceDeclaration(LocalAlias)>>
MixedDagDeclarationsFor(export) ==
    IF export = MixedDagExport THEN MixedDagDeclarations ELSE ReverseOrder(MixedDagDeclarations)
LogicalGrandparentDeclarations == <<LogicalGrandchildDeclaration,
                                    LogicalRootDeclaration,
                                    LogicalChildDeclaration>>
ValidDeclarations == <<DeclarationA, RootProviderDeclaration, DeclarationB,
                        NestedProviderDeclaration, ProviderParentDeclaration>>
DistinctDeclarations == <<NestedProviderDeclaration, DeclarationC, RootProviderDeclaration,
                           DeclarationA, ProviderParentDeclaration>>
StackParentFirstDeclarations == <<ResourceDeclaration(StackRootResource),
                                   ResourceDeclaration(StackChildResource)>>
StackParentLastDeclarations == <<ResourceDeclaration(StackChildResource),
                                  ResourceDeclaration(StackRootResource)>>
ParentlessStackQualifiedDeclarations == <<ResourceDeclaration(ParentlessStackQualifiedChild)>>
NestedStackDeclarations == <<ResourceDeclaration(NestedStackChild),
                             ResourceDeclaration(NestedStackResource),
                             ResourceDeclaration(StackRootResource)>>
AbsentProviderDeclarations == <<ResourceDeclaration(StaleProviderConsumer)>>
ProviderReplacementDeclarations == <<RootProviderDeclaration, ResourceDeclaration(ReplacementConsumer)>>
ReplaceWithDagDeclarations == <<ResourceDeclaration(DependencyBucketA), ResourceDeclaration(DependencyBucketB)>>
ExpectedDeclarations(export) ==
    CASE export = ValidExport -> ValidDeclarations
      [] export = ProviderFirstValidExport -> ReverseOrder(ValidDeclarations)
      [] export = DistinctValidExport -> DistinctDeclarations
      [] export = StackParentFirstExport -> StackParentFirstDeclarations
      [] export = StackParentLastExport -> StackParentLastDeclarations
      [] export = ParentlessStackQualifiedExport -> ParentlessStackQualifiedDeclarations
      [] export = NestedStackExport -> NestedStackDeclarations
      [] export = AbsentProviderExport -> AbsentProviderDeclarations
      [] export = ProviderBindingExport -> ProviderBindingDeclarations
      [] export = ProviderBindingReverseExport -> ProviderBindingReverseDeclarations
      [] export = LogicalGrandparentExport -> LogicalGrandparentDeclarations
      [] export \in MixedDagExports -> MixedDagDeclarationsFor(export)
      [] export = ProviderReplacementExport -> ProviderReplacementDeclarations
      [] export = ProviderReplacementReverseExport -> ReverseOrder(ProviderReplacementDeclarations)
      [] export = ReplaceWithDagExport -> ReplaceWithDagDeclarations
      [] export = ReplaceWithDagReverseExport -> ReverseOrder(ReplaceWithDagDeclarations)
      [] OTHER -> <<>>

DeclarationValues == {ExpectedDeclarations(export) : export \in ExportValues}
NonemptyDeclarations == DeclarationValues \ {<<>>}
StackValues == {NoStack, StackIdentity}

FailureTrace == <<ValidExport, ValidExport, MalformedExport, DistinctValidExport,
                  DeletedOnlyProviderExport, AbsentProviderExport, MalformedDependencyExport(TRUE),
                  MixedDagExport, FailedInitExport, MixedDagExport, MixedCycleExport,
                  MixedDagReverseExport, MixedCycleReverseExport, MixedDagReverseExport,
                  RetiredProviderMismatchExport, ProviderReplacementReverseExport,
                  ReplaceWithSelfExport, ReplaceWithDagExport, ReplaceWithCycleExport,
                  ProviderReplacementExport, MixedReplaceWithCycleExport, ReplaceWithDagReverseExport,
                  MixedDependencyCycleExport, DistinctValidExport, EmptyExport>>
MaxAttempt == Len(FailureTrace)
Attempts == DOMAIN FailureTrace

FirstExports(scenario) ==
    CASE scenario = "edge" -> {EmptyExport}
      [] scenario = "happy" -> {ValidExport}
      [] scenario = "failure" -> {ValidExport}
      [] OTHER -> ExportValues

AllowedNext(scenario, n, previous) ==
    IF n \notin 2..MaxAttempt THEN {}
    ELSE CASE scenario = "happy" -> IF n = 2 THEN {ValidExport} ELSE {}
           [] scenario = "edge" -> {}
           [] scenario = "all" /\ n = 2 /\ previous = ValidExport -> ExportValues
           [] scenario = "all" /\ n = 2 /\ previous = ProviderFirstValidExport ->
                  WrongIdExports \cup {ProviderFirstValidExport}
           [] scenario = "all" /\ n = 3 /\ previous \in WrongIdExports \cup {SpoofExport, BareProviderExport} ->
                  {ValidExport}
           [] scenario = "all" /\ n = 3 /\ previous \in DependencyCycleExports -> MixedDagExports
           [] OTHER -> IF previous = FailureTrace[n - 1] THEN {FailureTrace[n]} ELSE {}

PendingOutcome == [tag |-> "Pending", stack |-> NoStack, resources |-> <<>>, error |-> NoError]
OutcomeValues ==
    {PendingOutcome, [tag |-> "Ok", stack |-> NoStack, resources |-> <<>>, error |-> NoError]}
    \cup {[tag |-> "Err", stack |-> NoStack, resources |-> <<>>, error |-> failure] :
             failure \in ExportErrors \ {NoError}}
    \cup {[tag |-> "Ok", stack |-> StackIdentity, resources |-> output, error |-> NoError] :
             output \in NonemptyDeclarations}

HistoryRange ==
    [attempt : Attempts,
     export : ExportValues,
     stack : StackValues,
     resources : DeclarationValues,
     accepted : BOOLEAN,
     error : ExportErrors]

HistoryEntry(export, outputStack, outputResources, wasAccepted, failure) ==
    [attempt |-> attempt,
     export |-> export,
     stack |-> outputStack,
     resources |-> outputResources,
     accepted |-> wasAccepted,
     error |-> failure]

ObservableOutcome ==
    IF stage = "input"
    THEN PendingOutcome
    ELSE [tag |-> IF rejected THEN "Err" ELSE "Ok",
          stack |-> parsedStack,
          resources |-> declarations,
          error |-> history[attempt].error]

ExpectedFailure(export) ==
    CASE export \in {FailedInitExport, UnreferencedDeletedProviderExport} -> IncompleteExportError
      [] export \in {BareProviderExport, UnresolvedNestedProviderExport, ProviderCycleExport}
                       \cup WrongIdExports \cup DeletedOnlyProviderExports \cup MixedCycleExports
                       \cup RetiredProviderMismatchExports -> InvalidProviderError
      [] OTHER -> InvalidExportError

BridgeOutcome(export) ==
    LET expected == ExpectedDeclarations(export)
    IN IF export = EmptyExport
       THEN [tag |-> "Ok", stack |-> NoStack, resources |-> <<>>, error |-> NoError]
       ELSE IF expected = <<>>
            THEN [tag |-> "Err", stack |-> NoStack, resources |-> <<>>,
                  error |-> ExpectedFailure(export)]
            ELSE [tag |-> "Ok", stack |-> StackIdentity, resources |-> expected, error |-> NoError]

Init ==
    /\ Scenario \in Scenarios
    /\ stage = "input"
    /\ attempt = 1
    /\ inputExport \in FirstExports(Scenario)
    /\ parsedStack = NoStack
    /\ declarations = <<>>
    /\ history = <<>>
    /\ rejected = FALSE
    /\ complete = FALSE

Parse ==
    /\ stage = "input"
    /\ LET rows == inputExport.resources
           failure == ExportFailure(inputExport)
           accepted == failure = NoError
           outputStack == IF accepted THEN inputExport.stack ELSE NoStack
           output == IF accepted THEN DeclarationsFor(rows) ELSE <<>>
       IN /\ parsedStack' = outputStack
          /\ declarations' = output
          /\ rejected' = ~accepted
          /\ complete' = accepted
          /\ history' = Append(history, HistoryEntry(inputExport, outputStack, output, accepted, failure))
    /\ stage' = "terminal"
    /\ UNCHANGED <<attempt, inputExport>>

Retry ==
    /\ stage = "terminal"
    /\ attempt < MaxAttempt
    /\ \E nextExport \in AllowedNext(Scenario, attempt + 1, inputExport) :
         /\ inputExport' = nextExport
         /\ attempt' = attempt + 1
         /\ stage' = "input"
         /\ parsedStack' = NoStack
         /\ declarations' = <<>>
         /\ rejected' = FALSE
         /\ complete' = FALSE
         /\ UNCHANGED history

TerminalStutter ==
    /\ stage = "terminal"
    /\ UNCHANGED vars

Next == Parse \/ Retry \/ TerminalStutter
Spec == Init /\ [][Next]_vars

TypeOK ==
    /\ Scenario \in Scenarios
    /\ stage \in Stages
    /\ attempt \in Attempts
    /\ inputExport \in ExportValues
    /\ parsedStack \in StackValues
    /\ declarations \in DeclarationValues
    /\ Len(history) <= MaxAttempt
    /\ \A i \in DOMAIN history : history[i] \in HistoryRange
    /\ rejected \in BOOLEAN
    /\ complete \in BOOLEAN

FailureIsNotComplete == rejected => ~complete
RejectedHasNoDeclarations ==
    rejected =>
        /\ ~complete
        /\ parsedStack = NoStack
        /\ declarations = <<>>
        /\ BridgeOutcome(inputExport).tag = "Err"

CompletedHasDeclarationsMatch ==
    complete =>
        /\ BridgeOutcome(inputExport).tag = "Ok"
        /\ parsedStack = inputExport.stack
        /\ declarations = ExpectedDeclarations(inputExport)
        /\ (Len(inputExport.resources) = 0 => parsedStack = NoStack)

EdgeEmptyIsValid ==
    (stage = "terminal" /\ inputExport = EmptyExport)
    => (complete /\ ~rejected /\ parsedStack = NoStack /\ declarations = <<>>)

HappyIsComplete ==
    (stage = "terminal" /\ inputExport \in {ValidExport, ProviderFirstValidExport})
    => /\ complete
       /\ ~rejected
       /\ parsedStack = StackIdentity
       /\ declarations = (IF inputExport = ValidExport
                           THEN ValidDeclarations ELSE ReverseOrder(ValidDeclarations))

DistinctValidIsExact ==
    (stage = "terminal" /\ inputExport = DistinctValidExport)
    => (complete /\ ~rejected /\ parsedStack = StackIdentity
        /\ declarations = DistinctDeclarations)

DistinctProviderIdsPreserved ==
    (stage = "terminal" /\ inputExport = DistinctValidExport)
    => /\ {d.id : d \in PublishedForUrn(ProviderUrn, declarations)} = {ProviderId}
       /\ {d.id : d \in PublishedForUrn(ProviderUrnNested, declarations)} = {ProviderId2}
       /\ {d.provider : d \in PublishedForUrn(ResourceA.urn, declarations)} = {ProviderRef}
       /\ {d.provider : d \in PublishedForUrn(ResourceC.urn, declarations)} = {ProviderRef2}
       /\ ProviderId # ProviderId2

ProviderGraphClassifications ==
    /\ ReferenceGraphAcyclic(ProviderBindingExport.resources)
    /\ ReferenceGraphAcyclic(ProviderBindingReverseExport.resources)
    /\ ReferenceEdges(ProviderCycleExport.resources).parent = {}
    /\ ProviderDependencyCycle(ProviderCycleExport.resources)
    /\ ~ValidExportValue(ProviderCycleExport)
    /\ ValidExportValue(ProviderBindingExport)
    /\ ValidExportValue(ProviderBindingReverseExport)

ExpectedInvalidMixedRowUrns(export) ==
    CASE export = InvalidLocalEvidenceExport -> {LocalAlias.urn, ProviderParentConsumer.urn}
      [] export \in MixedEvidenceFailures -> {ProviderParentConsumer.urn}
      [] OTHER -> {}

MixedGraphRowValidity ==
    inputExport \in MixedDagExports \cup MixedCycleExports \cup MixedEvidenceFailures
    => LET rows == inputExport.resources
           invalid == ExpectedInvalidMixedRowUrns(inputExport)
       IN \A i \in DOMAIN rows :
              RowEvidenceMatches(rows, i) <=> rows[i].urn \notin invalid

EdgesByUrn(rows, edges) == {<<rows[edge[1]].urn, rows[edge[2]].urn>> : edge \in edges}

MixedEdgesMatch(rows, cyclic) ==
    LET edges == ReferenceEdges(rows)
        parent == {<<ProviderNested.urn, ProviderParent.urn>>,
                   <<ProviderParentConsumer.urn, ProviderParent.urn>>}
        provider == {<<ProviderParentConsumer.urn, ProviderNested.urn>>}
        backEdge == <<ProviderParent.urn, ProviderNested.urn>>
        localDependency == {<<ProviderParentConsumer.urn, LocalAlias.urn>>}
    IN /\ EdgesByUrn(rows, edges.parent) = parent
       /\ EdgesByUrn(rows, edges.provider) = (IF cyclic THEN provider \cup {backEdge} ELSE provider)
       /\ EdgesByUrn(rows, edges.dependencies) = localDependency
       /\ EdgesByUrn(rows, edges.propertyDependencies) = localDependency

MixedDagAcceptedBothOrders ==
    inputExport \in MixedDagExports
    => /\ MixedEdgesMatch(inputExport.resources, FALSE)
       /\ (stage = "terminal"
           => /\ complete
              /\ ~rejected
              /\ parsedStack = StackIdentity
              /\ declarations = MixedDagDeclarationsFor(inputExport))

MixedProviderParentCycleRejected ==
    inputExport \in MixedCycleExports
    => /\ MixedEdgesMatch(inputExport.resources, TRUE)
       /\ (stage = "terminal"
           => /\ rejected
              /\ ~complete
              /\ parsedStack = NoStack
              /\ declarations = <<>>
              /\ ObservableOutcome.error = InvalidProviderError)

MalformedDependencyRejected ==
    inputExport \in MalformedDependencyExports
    => LET rows == inputExport.resources
           edges == ReferenceEdges(rows)
           owner == rows[2]
       IN /\ ParentEvidenceMatches(rows)
          /\ owner.dependencies \cup owner.propertyDependencies = {MalformedDependencyUrn}
          /\ edges.dependencies = {} /\ edges.propertyDependencies = {}
          /\ ReferenceGraphAcyclic(rows)
          /\ (stage = "terminal"
              => /\ rejected /\ ~complete
                 /\ parsedStack = NoStack /\ declarations = <<>>
                 /\ ObservableOutcome.error = InvalidExportError)

DependencyCyclesRejectedBothOrders ==
    inputExport \in DependencyCycleExports
    => LET rows == inputExport.resources
           edges == ReferenceEdges(rows)
           direct == EdgesByUrn(rows, edges.dependencies)
           property == EdgesByUrn(rows, edges.propertyDependencies)
           ab == <<DependencyBucketA.urn, DependencyBucketB.urn>>
           ba == <<DependencyBucketB.urn, DependencyBucketA.urn>>
       IN /\ ReferenceEvidenceMatches(rows)
          /\ edges.parent = {} /\ edges.provider = {}
          /\ CASE inputExport \in DirectDependencyCycleExports -> direct = {ab, ba} /\ property = {}
               [] inputExport \in PropertyDependencyCycleExports -> direct = {} /\ property = {ab, ba}
               [] OTHER -> direct = {ab} /\ property = {ba}
          /\ (stage = "terminal"
              => /\ rejected
                 /\ ~complete
                 /\ parsedStack = NoStack
                 /\ declarations = <<>>
                 /\ ObservableOutcome.error = InvalidExportError)

ReplaceWithClassifications ==
    inputExport \in ReplaceWithExports
    => LET rows == inputExport.resources
           edges == ReferenceEdges(rows)
           dag == inputExport \in ReplaceWithDagExports
           malformed == inputExport = MalformedReplaceWithExport
           ab == <<DependencyBucketA.urn, DependencyBucketB.urn>>
           ba == <<DependencyBucketB.urn, DependencyBucketA.urn>>
           aa == <<DependencyBucketA.urn, DependencyBucketA.urn>>
       IN /\ edges.parent = {} /\ edges.provider = {} /\ edges.propertyDependencies = {}
          /\ EdgesByUrn(rows, edges.replaceWith) =
                 CASE malformed -> {}
                   [] inputExport = ReplaceWithSelfExport -> {aa}
                   [] inputExport \in ReplaceWithCycleExports -> {ab, ba}
                   [] OTHER -> {ab}
          /\ EdgesByUrn(rows, edges.dependencies) =
                 (IF inputExport \in MixedReplaceWithCycleExports THEN {ba} ELSE {})
          /\ (ReferenceEvidenceMatches(rows) <=> ~malformed)
          /\ (stage = "terminal"
              => IF dag
                 THEN /\ complete /\ ~rejected
                      /\ parsedStack = StackIdentity
                      /\ declarations = ExpectedDeclarations(inputExport)
                 ELSE /\ rejected /\ ~complete
                      /\ parsedStack = NoStack /\ declarations = <<>>
                      /\ ObservableOutcome.error = InvalidExportError)

LogicalNameDelimitersPreserveType ==
    /\ ParsedUrnTypeCandidates(LogicalRootResource.urn) = {LogicalRootType}
    /\ LogicalRootResource.type = LogicalRootType
    /\ LogicalRootResource.qualifiedType = LogicalRootType
    /\ ParsedUrnTypeCandidates(LogicalGrandchildResource.urn) =
          {LogicalGrandchildResource.qualifiedType}
    /\ ValidExportValue(LogicalGrandparentExport)
    /\ ParentEvidenceMatches(LogicalGrandparentExport.resources)

ProviderReferenceHasRuntimeId ==
    /\ ProviderReferenceCandidates(ProviderRef, ValidExport.resources) = {ProviderRoot}
    /\ ProviderReferenceCandidates(ProviderRef2, ValidExport.resources) = {ProviderNested}
    /\ RuntimeProviderReference(ProviderRef, StackParentFirstExport.resources)
    /\ RuntimeProviderReference(ProviderRef, ValidExport.resources)
    /\ RuntimeProviderReference(ProviderRef2, ValidExport.resources)
    /\ ~RuntimeProviderReference(WrongProviderRef, ValidExport.resources)
    /\ ~RuntimeProviderReference(WrongRootProviderRef, ValidExport.resources)

ProviderAbsenceIsNotDeletion ==
    /\ (inputExport \in {AbsentProviderExport} \cup DeletedOnlyProviderExports
        => LET rows == inputExport.resources
               absent == inputExport = AbsentProviderExport
           IN /\ LiveUrnIndices(ProviderUrn, rows) = {}
              /\ (UrnIndices(ProviderUrn, rows) = {}) = absent
              /\ MatchesProviderRow(WrongRootProviderRef, DeletedProviderRoot)
              /\ RuntimeProviderReference(WrongRootProviderRef, rows) = absent
              /\ ReferenceEdges(rows).provider = {}
              /\ (stage = "terminal"
                  => IF absent
                     THEN /\ complete /\ ~rejected
                          /\ declarations = AbsentProviderDeclarations
                     ELSE /\ rejected /\ ~complete
                          /\ parsedStack = NoStack /\ declarations = <<>>
                          /\ ObservableOutcome.error = InvalidProviderError))
    /\ ((stage = "terminal" /\ inputExport = UnreferencedDeletedProviderExport)
        => /\ rejected /\ ~complete
           /\ parsedStack = NoStack /\ declarations = <<>>
           /\ ObservableOutcome.error = IncompleteExportError)

RetiredProviderBindings ==
    inputExport \in ProviderReplacementExports \cup RetiredProviderMismatchExports
    => LET rows == inputExport.resources
           valid == inputExport \in ProviderReplacementExports
           historical == IF valid THEN WrongRootProviderRef ELSE MismatchedHistoricalRef
       IN /\ ProviderReferenceAdmitted(historical, rows, TRUE) = valid
          /\ ~RuntimeProviderReference(historical, rows)
          /\ ReferenceEdges(rows).provider =
                 (LiveUrnIndices(ReplacementConsumer.urn, rows) \X LiveUrnIndices(ProviderUrn, rows))
          /\ (stage = "terminal"
              => IF valid
                 THEN /\ complete /\ ~rejected
                      /\ parsedStack = StackIdentity
                      /\ declarations = ExpectedDeclarations(inputExport)
                 ELSE /\ rejected /\ ~complete
                      /\ parsedStack = NoStack /\ declarations = <<>>
                      /\ ObservableOutcome.error = InvalidProviderError)

ValidRowsUseRuntimeProviderId ==
    (stage = "terminal" /\ complete)
    => \A i \in DOMAIN declarations :
           LET reference == declarations[i].provider IN
               reference # NoProvider => RuntimeProviderReference(reference, inputExport.resources)

QualifiedParentAccepted ==
    (stage = "terminal" /\ inputExport = ValidExport)
    => /\ complete
       /\ ResourceB.parent = ResourceA.urn
       /\ ResourceB.parentTypeEvidence = ResourceA.qualifiedType
       /\ ResourceB.qualifiedType = ResourceA.qualifiedType \o "$" \o ResourceB.type
       /\ ParsedUrnTypeCandidates(ResourceB.urn) = {ResourceB.qualifiedType}
       /\ PublishedForUrn(ResourceB.urn, declarations) = {DeclarationB}

GroupQualifiedUrnParses ==
    (stage = "terminal" /\ inputExport = ValidExport)
    => ParsedUrnTypeCandidates(ResourceA.urn) = {ResourceA.qualifiedType}

ParentQualificationsAreExact ==
    /\ ParentEvidenceMatches(StackParentFirstExport.resources)
    /\ ParentEvidenceMatches(StackParentLastExport.resources)
    /\ ~ParentEvidenceMatches(CustomStackParentExport.resources)
    /\ ~ParentEvidenceMatches(MissingQualifierExport.resources)
    /\ ~ParentEvidenceMatches(StackQualifiedExport.resources)
    /\ ParentEvidenceMatches(ParentlessStackQualifiedExport.resources)
    /\ ParentEvidenceMatches(NestedStackExport.resources)
    /\ ~ParentEvidenceMatches(UnqualifiedNestedStackExport.resources)

MissingQualifierUnderResolvedParentRejected ==
    (stage = "terminal" /\ inputExport = MissingQualifierExport)
    => /\ rejected
       /\ ~complete
       /\ parsedStack = NoStack
       /\ declarations = <<>>
       /\ MissingQualifierChild.parent = ResourceA.urn
       /\ MissingQualifierChild.qualifiedType = TopicType
       /\ MissingQualifierChild.qualifiedType #
              ResourceA.qualifiedType \o "$" \o MissingQualifierChild.type

QualifiedChildUnderStackRejected ==
    (stage = "terminal" /\ inputExport = StackQualifiedExport)
    => /\ rejected
       /\ ~complete
       /\ declarations = <<>>
       /\ StackQualifiedChild.parent = StackUrn
       /\ StackQualifiedChild.qualifiedType # StackQualifiedChild.type

StackParentAcceptedBothOrders ==
    /\ ValidExportValue(StackParentFirstExport)
    /\ ValidExportValue(StackParentLastExport)
    /\ ((stage = "terminal" /\ inputExport = StackParentFirstExport)
          => complete /\ ~rejected /\ declarations = StackParentFirstDeclarations)
    /\ ((stage = "terminal" /\ inputExport = StackParentLastExport)
          => complete /\ ~rejected /\ declarations = StackParentLastDeclarations)

SpoofedParentEvidenceRejected ==
    (stage = "terminal" /\ inputExport = SpoofExport)
    => /\ rejected
       /\ ~complete
       /\ declarations = <<>>
       /\ ~ParentEvidenceMatches(inputExport.resources)
       /\ SpoofChild.parentTypeEvidence # ResourceA.qualifiedType
       /\ Cardinality(ParsedUrnTypeCandidates(SpoofChild.urn)) = 2

ConflictingResolvedParentRejected ==
    /\ ~ValidExportValue(ConflictingParentFirstExport)
    /\ ~ValidExportValue(ConflictingParentLastExport)

BareProviderReferenceRejected ==
    (stage = "terminal" /\ inputExport = BareProviderExport)
    => /\ rejected
       /\ ~complete
       /\ declarations = <<>>
       /\ ~RuntimeProviderReference(BareProviderResource.provider, inputExport.resources)

WrongProviderIdRejected ==
    (stage = "terminal" /\ inputExport \in WrongIdExports)
    => /\ rejected
       /\ ~complete
       /\ parsedStack = NoStack
       /\ declarations = <<>>

ProviderReferenceMatchesResolvedRow ==
    (stage = "terminal" /\ inputExport \in {ValidExport, ProviderFirstValidExport})
    => /\ \A provider \in PublishedForUrn(ProviderUrn, declarations) :
              {d.provider : d \in PublishedForUrn(ResourceA.urn, declarations)} =
                  {ProviderReferenceOf(provider.urn, provider.id)}
       /\ \A provider \in PublishedForUrn(ProviderUrnNested, declarations) :
              {d.provider : d \in PublishedForUrn(ResourceB.urn, declarations)} =
                  {ProviderReferenceOf(provider.urn, provider.id)}
       /\ {d.id : d \in PublishedForUrn(ProviderUrn, declarations)} = {ProviderId}
       /\ {d.id : d \in PublishedForUrn(ProviderUrnNested, declarations)} = {ProviderId2}

ProviderBindingAcyclicAcceptedBothOrders ==
    /\ ValidExportValue(ProviderBindingExport)
    /\ ValidExportValue(ProviderBindingReverseExport)
    /\ ((stage = "terminal" /\ inputExport = ProviderBindingExport)
          => complete /\ ~rejected /\ declarations = ProviderBindingDeclarations)
    /\ ((stage = "terminal" /\ inputExport = ProviderBindingReverseExport)
          => complete /\ ~rejected /\ declarations = ProviderBindingReverseDeclarations)

ProviderCycleRejected ==
    (stage = "terminal" /\ inputExport = ProviderCycleExport)
    => /\ rejected
       /\ ~complete
       /\ parsedStack = NoStack
       /\ declarations = <<>>
       /\ ProviderDependencyCycle(inputExport.resources)
       /\ \A i \in DOMAIN inputExport.resources :
              RuntimeProviderReference(inputExport.resources[i].provider,
                                      inputExport.resources)

LogicalGrandparentAccepted ==
    (stage = "terminal" /\ inputExport = LogicalGrandparentExport)
    => /\ complete
       /\ ~rejected
       /\ declarations = LogicalGrandparentDeclarations
       /\ LogicalChildResource.parent = LogicalRootResource.urn
       /\ LogicalGrandchildResource.parent = LogicalChildResource.urn
       /\ LogicalGrandchildResource.parentTypeEvidence = LogicalChildResource.qualifiedType
       /\ LogicalGrandchildResource.qualifiedType =
              LogicalRootType \o "$" \o TopicType \o "$" \o BucketType

ProviderReferenceDisambiguatesNestedUrn ==
    /\ ((stage = "terminal" /\ inputExport = ValidExport)
          => /\ complete
             /\ ~rejected
             /\ ProviderReferenceCandidates(ResourceB.provider, inputExport.resources) = {ProviderNested}
             /\ {d.provider : d \in PublishedForUrn(ResourceB.urn, declarations)} =
                    {"urn:pulumi:dev::proj::app::Component$pulumi:providers:aws:::west::id"})
    /\ ((stage = "terminal" /\ inputExport = UnresolvedNestedProviderExport)
          => /\ rejected
             /\ ~complete
             /\ parsedStack = NoStack
             /\ declarations = <<>>)

HistoryIsExact ==
    Len(history) = (IF stage = "terminal" THEN attempt ELSE attempt - 1)

HistoryRespectsInputs ==
    \A i \in DOMAIN history :
        LET entry == history[i]
            expected == BridgeOutcome(entry.export)
        IN /\ entry.attempt = i
           /\ (entry.accepted <=> expected.tag = "Ok")
           /\ entry.stack = expected.stack
           /\ entry.resources = expected.resources
           /\ entry.error = expected.error

ScenarioShape ==
    /\ (Len(history) >= 1 => history[1].export \in FirstExports(Scenario))
    /\ (\A i \in 2..Len(history) :
           history[i].export \in AllowedNext(Scenario, i, history[i - 1].export))

AcceptedDeclarationsAreStable ==
    \A i \in 2..Len(history) :
        (history[i].accepted
            /\ history[i - 1].accepted
            /\ history[i].export = history[i - 1].export)
        => /\ history[i].stack = history[i - 1].stack
           /\ history[i].resources = history[i - 1].resources

SameExportRepeatIsStable ==
    Len(history) >= 2
       => ((history[Len(history)].accepted
            /\ history[Len(history) - 1].accepted
            /\ history[Len(history)].export = history[Len(history) - 1].export)
           => /\ history[Len(history)].stack = history[Len(history) - 1].stack
              /\ history[Len(history)].resources =
                    history[Len(history) - 1].resources)

AdverseClearsOutput ==
    (stage = "terminal" /\ Len(history) >= 2
        /\ ~history[Len(history)].accepted)
    => /\ ~complete
       /\ rejected
       /\ parsedStack = NoStack
       /\ declarations = <<>>
       /\ history[Len(history)].stack = NoStack
       /\ history[Len(history)].resources = <<>>

RepeatSuccessThenAdverseClearsOutput ==
    (Len(history) >= 3
        /\ history[1].accepted
        /\ history[2].accepted
        /\ history[1].export = history[2].export
        /\ ~history[3].accepted)
    => /\ history[1].resources = history[2].resources
       /\ history[3].resources = <<>>
       /\ history[3].stack = NoStack

DistinguishingRecovery(i) ==
    IF i \notin 3..Len(history) THEN FALSE
    ELSE LET before == history[i - 2]
             failure == history[i - 1]
             recovery == history[i]
         IN /\ before.accepted
            /\ ~failure.accepted
            /\ failure.error = InvalidExportError
            /\ failure.stack = NoStack /\ failure.resources = <<>>
            /\ recovery.accepted
            /\ recovery.export = DistinctValidExport
            /\ PublishedForUrn(ResourceC.urn, before.resources) = {}
            /\ PublishedForUrn(ResourceC.urn, recovery.resources) = {DeclarationC}
            /\ PublishedForUrn(ResourceB.urn, recovery.resources) = {}

RecoveryAfterAdverseRestoresKeys ==
    (stage = "terminal"
        /\ Len(history) >= 2
        /\ ~history[Len(history) - 1].accepted
        /\ history[Len(history)].accepted)
    => /\ ~rejected
       /\ complete
       /\ parsedStack = history[Len(history)].stack
       /\ declarations = history[Len(history)].resources
       /\ declarations = ExpectedDeclarations(inputExport)
       /\ (inputExport = DistinctValidExport => DistinguishingRecovery(Len(history)))

FailureTraceObserved ==
    /\ DOMAIN history \subseteq Attempts
    /\ \A i \in DOMAIN history \cap Attempts : history[i].export = FailureTrace[i]
    /\ HistoryRespectsInputs

FailureThenDistinctSuccessThenEmpty ==
    Scenario = "failure" => FailureTraceObserved

NoPartialPublication ==
    stage = "input"
    => /\ parsedStack = NoStack
       /\ declarations = <<>>
       /\ ~rejected
       /\ ~complete

OutcomeTagMatches ==
    stage = "terminal"
    => LET accepted == BridgeOutcome(inputExport).tag = "Ok"
       IN /\ complete = accepted
          /\ rejected = ~accepted

OutputFollowsCurrentInput ==
    stage = "terminal" => ObservableOutcome = BridgeOutcome(inputExport)

ObservableOutcomeTyped == ObservableOutcome \in OutcomeValues

DeclarationKeysUnique ==
    \A i \in 1..Len(declarations) :
        \A j \in 1..Len(declarations) :
            i # j => declarations[i].urn # declarations[j].urn

DeclarationProjectionMatchesSource ==
    stage = "terminal" /\ complete
    => LET rows == inputExport.resources
           live == {i \in DOMAIN rows : ~rows[i].deleting}
       IN /\ parsedStack = inputExport.stack
          /\ Len(declarations) = Cardinality(live)
          /\ \A i \in live :
                 LET position == Cardinality({j \in live : j <= i})
                 IN IF position \in DOMAIN declarations
                    THEN LET declaration == declarations[position] IN
                             /\ declaration.urn = rows[i].urn
                             /\ declaration.type = rows[i].type
                             /\ declaration.provider = rows[i].provider
                             /\ declaration.id = rows[i].id
                    ELSE FALSE

ReachedHappy ==
    /\ stage = "terminal"
    /\ attempt = 2
    /\ Len(history) = 2
    /\ history[1].export = ValidExport
    /\ history[2].export = ValidExport
    /\ history[1].accepted
    /\ history[2].accepted
    /\ history[1].resources = history[2].resources
    /\ history[1].resources = ValidDeclarations
    /\ inputExport = ValidExport
    /\ parsedStack = StackIdentity
    /\ declarations = ValidDeclarations
    /\ complete
    /\ ~rejected

ReachedFailure ==
    /\ stage = "terminal"
    /\ attempt = MaxAttempt
    /\ Len(history) = MaxAttempt
    /\ FailureTraceObserved
    /\ DistinguishingRecovery(4)
    /\ DistinguishingRecovery(MaxAttempt - 1)
    /\ inputExport = EmptyExport
    /\ complete
    /\ ~rejected
    /\ parsedStack = NoStack
    /\ declarations = <<>>

ReachedEdge ==
    /\ stage = "terminal"
    /\ attempt = 1
    /\ Len(history) = 1
    /\ history[1].export = EmptyExport
    /\ history[1].accepted
    /\ history[1].stack = NoStack
    /\ history[1].resources = <<>>
    /\ inputExport = EmptyExport
    /\ parsedStack = NoStack
    /\ declarations = <<>>
    /\ complete
    /\ ~rejected

NotReachedHappy == ~ReachedHappy
NotReachedFailure == ~ReachedFailure
NotReachedEdge == ~ReachedEdge

==========================================================================
