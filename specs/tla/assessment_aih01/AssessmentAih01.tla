---- MODULE AssessmentAih01 ----
EXTENDS FiniteSets, Naturals, Sequences

CONSTANTS Scenario, MaxObservations, MaxEdges, MaxFieldMapEntries, MaxFieldComparisons, MaxScopes

Scenarios == {"happy", "failure", "edge", "scope-leak", "empty-scope",
              "identity-field-limit", "unknown-completeness", "schema-mismatch",
              "scope-mismatch", "catalog-mismatch", "observation-limit",
              "comparison-limit", "edge-provenance", "field-limit", "edge-limit",
              "scope-limit", "partial-scope-removal", "edge-multiplicity",
              "observation-scope-leak", "edge-scope-leak", "field-key-overlap",
              "identity-fields-mismatch", "catalog-digest-mismatch",
              "base-catalog-digest-mismatch"}
Partitions == {"aws", "aws-cn", "aws-us-gov"}
Schemas == {"identity-v1", "identity-v2"}
ScopeIds == {"scope-selected", "scope-other", "scope-third"}
ScopeOutcomes == {"none", "complete", "partial", "unavailable"}
Catalogs == {"catalog-v1", "catalog-v2"}
Completeness == {"complete", "partial", "unknown"}
ResourceIds == {"id-a", "id-b", "id-c", "id-d"}
ResourceScopeIds == ResourceIds \cup {"id-external"}
FieldName == <<"field", 1>>
FieldSize == <<"field", 2>>
FieldOwner == <<"field", 3>>
FieldRegion == <<"field", 4>>
FieldTags == <<"field", 5>>
Fields == {FieldName, FieldSize, FieldOwner, FieldRegion, FieldTags}
FieldMapEntryIds == {<<"field-map", i>> : i \in 1..257}
FieldIds == Fields \cup FieldMapEntryIds
FieldValues == {"alpha", "beta", "retained", "fresh", "10", "11", "20", "30", "unobserved"}
FieldChangeKinds == {"added", "removed", "uncertain-removed", "changed"}
EdgeSources == {"Model", "ReviewedRule", "InferredExact"}
EdgeUniverse == {<<"id-a", "id-b", "depends", "Model">>,
                 <<"id-a", "id-b", "depends", "ReviewedRule">>,
                 <<"id-a", "id-b", "depends", "InferredExact">>,
                 <<"id-a", "id-c", "depends", "Model">>,
                 <<"id-b", "id-c", "depends", "Model">>,
                 <<"id-a", "id-external", "depends", "Model">>}
EdgeChangeDomain ==
  {<<edge[1], edge[2], edge[3], edge[4], kind>> :
     edge \in EdgeUniverse, kind \in {"added", "removed"}}
NoEdgeMultiplicityChanges == [change \in EdgeChangeDomain |-> 0]
Phases == {"ready", "compared", "rejected"}
Results == {"none", "comparable", "not-comparable"}

SnapshotType ==
  [partition : Partitions,
   schema : Schemas,
   scopes : SUBSET ScopeIds,
   scopeOutcomes : [ScopeIds -> ScopeOutcomes],
   catalog : Catalogs,
   runtimeCatalog : Catalogs,
   inventory : Completeness,
   ids : SUBSET ResourceIds,
   resourceScopes : [ResourceScopeIds -> ScopeIds],
   values : [ResourceIds -> [FieldIds -> FieldValues]],
   fieldStatus : [FieldIds -> Completeness],
   fieldCompletenessKeys : SUBSET FieldIds,
   identityFields : SUBSET FieldIds,
   edges : Seq(EdgeUniverse),
   edgeStatus : Completeness]

BaseFixture ==
  [partition |-> "aws",
   schema |-> "identity-v1",
   scopes |-> IF Scenario = "empty-scope" THEN {}
             ELSE IF Scenario = "scope-limit" THEN ScopeIds
             ELSE {"scope-selected"},
   scopeOutcomes |-> [scope \in ScopeIds |->
     IF Scenario = "partial-scope-removal" /\ scope = "scope-selected"
     THEN "partial"
     ELSE IF Scenario = "scope-limit" THEN "complete"
     ELSE IF scope = "scope-selected" /\ Scenario # "empty-scope"
     THEN "complete" ELSE "none"],
   catalog |-> "catalog-v1",
   runtimeCatalog |-> IF Scenario = "base-catalog-digest-mismatch"
                      THEN "catalog-v2" ELSE "catalog-v1",
   inventory |-> IF Scenario = "edge" THEN "partial" ELSE "complete",
   ids |-> IF Scenario = "empty-scope" THEN {}
           ELSE IF Scenario = "field-key-overlap" THEN {"id-a"}
           ELSE IF Scenario = "comparison-limit" THEN {"id-a", "id-b", "id-c"}
           ELSE IF Scenario = "partial-scope-removal" THEN {"id-a", "id-b"}
           ELSE {"id-a", "id-b"},
   resourceScopes |-> [id \in ResourceScopeIds |-> "scope-selected"],
   values |->
     [id \in ResourceIds |->
       [field \in FieldIds |->
          IF id = "id-b" /\ field = FieldOwner /\ Scenario = "partial-scope-removal"
          THEN "retained"
          ELSE IF id = "id-a" /\ field = FieldName THEN "alpha"
         ELSE IF id = "id-a" /\ field = FieldSize THEN "10"
         ELSE IF id = "id-a" /\ field = FieldOwner THEN "retained"
         ELSE IF id = "id-b" /\ field = FieldOwner /\
                  (Scenario = "edge" \/ Scenario = "partial-scope-removal") THEN "retained"
         ELSE IF id = "id-b" /\ field = FieldName THEN "retained"
         ELSE IF id = "id-b" /\ field = FieldSize THEN "20"
         ELSE "unobserved"]],
   fieldStatus |-> [field \in FieldIds |-> IF field \in Fields THEN "complete" ELSE "partial"],
   fieldCompletenessKeys |->
     IF Scenario = "field-key-overlap" THEN {FieldName, FieldSize} ELSE Fields,
    identityFields |-> {FieldName},
   edges |-> IF Scenario = "empty-scope" THEN <<>>
             ELSE << <<"id-a", "id-b", "depends", "Model">> >>,
   edgeStatus |-> "complete"]

HeadFixture ==
  [partition |-> "aws",
   schema |-> IF Scenario = "schema-mismatch" THEN "identity-v2" ELSE "identity-v1",
   identityFields |-> IF Scenario = "identity-fields-mismatch" THEN {FieldSize}
                     ELSE IF Scenario = "identity-field-limit" THEN FieldMapEntryIds
                     ELSE {FieldName},
   scopes |-> IF Scenario = "empty-scope" THEN {}
             ELSE IF Scenario = "scope-mismatch" THEN {"scope-other"}
             ELSE IF Scenario = "scope-limit" THEN ScopeIds
             ELSE {"scope-selected"},
    scopeOutcomes |-> [scope \in ScopeIds |->
      IF Scenario = "partial-scope-removal" /\ scope = "scope-selected"
      THEN "partial"
      ELSE IF Scenario = "scope-limit" THEN "complete"
      ELSE IF scope = "scope-selected" /\ Scenario # "empty-scope"
        /\ Scenario # "scope-mismatch"
     THEN "complete"
     ELSE IF scope = "scope-other" /\ Scenario = "scope-mismatch"
     THEN "complete"
     ELSE IF scope = "scope-other" /\ Scenario = "scope-leak"
     THEN "complete"
     ELSE "none"],
   catalog |-> IF Scenario = "catalog-mismatch" THEN "catalog-v2" ELSE "catalog-v1",
   runtimeCatalog |-> IF Scenario \in {"catalog-mismatch", "catalog-digest-mismatch"} THEN "catalog-v2" ELSE "catalog-v1",
   inventory |-> IF Scenario = "edge" THEN "partial"
                 ELSE IF Scenario = "unknown-completeness" THEN "unknown"
                 ELSE "complete",
     ids |-> IF Scenario = "empty-scope" THEN {}
           ELSE IF Scenario = "field-key-overlap" THEN {"id-a"}
           ELSE IF Scenario = "observation-limit" THEN ResourceIds
           ELSE IF Scenario = "edge-provenance" THEN {"id-a", "id-b"}
           ELSE IF Scenario = "edge-limit" THEN {"id-a", "id-b", "id-c"}
           ELSE IF Scenario = "partial-scope-removal" THEN {"id-a", "id-c"}
           ELSE {"id-a", "id-c"},
   resourceScopes |-> [id \in ResourceScopeIds |->
     IF Scenario = "scope-mismatch" THEN "scope-other"
     ELSE IF (Scenario = "observation-scope-leak" /\ id = "id-c")
          \/ (Scenario = "edge-scope-leak" /\ id = "id-b")
     THEN "scope-other" ELSE "scope-selected"],
   values |->
     [id \in ResourceIds |->
        [field \in FieldIds |->
          IF id = "id-b" /\ field = FieldOwner /\ Scenario = "partial-scope-removal"
          THEN "retained"
          ELSE IF id = "id-a" /\ field = FieldName THEN "beta"
         ELSE IF id = "id-a" /\ field = FieldSize THEN "11"
         ELSE IF id = "id-a" /\ field = FieldOwner THEN
              IF Scenario = "edge" THEN "unobserved" ELSE "retained"
         ELSE IF id = "id-a" /\ field = FieldRegion THEN
              IF Scenario = "edge" THEN "fresh" ELSE "unobserved"
         ELSE IF id = "id-c" /\ field = FieldName THEN "fresh"
         ELSE IF id = "id-c" /\ field = FieldSize THEN "30"
         ELSE "unobserved"]],
   fieldStatus |->
     [field \in FieldIds |->
       IF field \notin Fields THEN "partial"
       ELSE IF Scenario = "edge" /\ field = FieldSize THEN "partial" ELSE "complete"],
   fieldCompletenessKeys |->
     IF Scenario = "field-limit" THEN FieldMapEntryIds
     ELSE IF Scenario = "field-key-overlap" THEN {FieldName} ELSE Fields,
   edges |-> IF Scenario = "empty-scope" THEN <<>>
             ELSE IF Scenario = "happy"
             THEN << <<"id-a", "id-b", "depends", "ReviewedRule">>,
                    <<"id-a", "id-c", "depends", "Model">> >>
             ELSE IF Scenario = "edge-provenance"
             THEN << <<"id-a", "id-b", "depends", "ReviewedRule">>,
                    <<"id-a", "id-c", "depends", "Model">> >>
             ELSE IF Scenario = "edge-scope-leak"
             THEN << <<"id-b", "id-c", "depends", "Model">> >>
             ELSE IF Scenario = "field-key-overlap"
             THEN << <<"id-a", "id-b", "depends", "Model">> >>
             ELSE IF Scenario = "edge-multiplicity"
              THEN << <<"id-a", "id-b", "depends", "Model">>,
                     <<"id-a", "id-b", "depends", "Model">>,
                     <<"id-a", "id-external", "depends", "Model">>,
                     <<"id-a", "id-external", "depends", "Model">> >>
             ELSE IF Scenario = "edge-limit"
             THEN << <<"id-a", "id-b", "depends", "ReviewedRule">>,
                    <<"id-a", "id-c", "depends", "Model">>,
                    <<"id-b", "id-c", "depends", "Model">>,
                    <<"id-a", "id-b", "depends", "InferredExact">> >>
             ELSE << <<"id-a", "id-c", "depends", "Model">> >>,
   edgeStatus |-> IF Scenario = "edge" THEN "partial" ELSE "complete"]

VARIABLES base, head, phase, attempt, result, comparable, published,
          everPublished, everRejected, additions, uncertainAdditions, knownRemovals,
          uncertainRemovals, fieldChanges, fieldsCompared, edgeChanges, edgeChangeCounts
vars == <<base, head, phase, attempt, result, comparable, published,
          everPublished, everRejected, additions, uncertainAdditions, knownRemovals,
          uncertainRemovals, fieldChanges, fieldsCompared, edgeChanges, edgeChangeCounts>>

Init ==
  /\ Scenario \in Scenarios
  /\ base = BaseFixture
  /\ head = HeadFixture
  /\ phase = "ready"
  /\ attempt = 0
  /\ result = "none"
  /\ comparable = FALSE
  /\ published = FALSE
  /\ everPublished = FALSE
  /\ everRejected = FALSE
  /\ additions = {}
  /\ uncertainAdditions = {}
  /\ knownRemovals = {}
  /\ uncertainRemovals = {}
  /\ fieldChanges = {}
  /\ fieldsCompared = {}
  /\ edgeChanges = {}
  /\ edgeChangeCounts = NoEdgeMultiplicityChanges

SameComparisonContext ==
  /\ base.partition = head.partition
  /\ base.schema = head.schema
  /\ base.identityFields = head.identityFields
  /\ base.scopes = head.scopes
  /\ base.catalog = base.runtimeCatalog
  /\ head.catalog = head.runtimeCatalog
  /\ base.runtimeCatalog = head.runtimeCatalog

ScopeOutcomeMembershipConsistent(snapshot) ==
  \A scope \in ScopeIds:
    (scope \in snapshot.scopes) <=> (snapshot.scopeOutcomes[scope] # "none")

ScopeOutcomesAdmitted(snapshot) ==
  \A scope \in snapshot.scopes:
    snapshot.scopeOutcomes[scope] \in {"complete", "partial"}

ObservationEvidenceWithinSelectedScopes(snapshot) ==
  \A id \in snapshot.ids:
    snapshot.resourceScopes[id] \in snapshot.scopes

EdgeSourcesWithinSelectedScopes(snapshot) ==
  \A index \in 1..Len(snapshot.edges):
    snapshot.resourceScopes[snapshot.edges[index][1]] \in snapshot.scopes

EvidenceWithinSelectedScopes ==
  /\ ScopeOutcomeMembershipConsistent(base)
  /\ ScopeOutcomeMembershipConsistent(head)
  /\ ObservationEvidenceWithinSelectedScopes(base)
  /\ ObservationEvidenceWithinSelectedScopes(head)
  /\ EdgeSourcesWithinSelectedScopes(base)
  /\ EdgeSourcesWithinSelectedScopes(head)

ScopeEvidenceAdmitted ==
  /\ base.scopes # {}
  /\ head.scopes # {}
  /\ EvidenceWithinSelectedScopes
  /\ ScopeOutcomesAdmitted(base)
  /\ ScopeOutcomesAdmitted(head)

SnapshotCompletenessAdmitted ==
  /\ base.inventory # "unknown"
  /\ head.inventory # "unknown"

ComparableFields ==
  {field \in FieldIds :
    /\ field \in base.fieldCompletenessKeys
    /\ field \in head.fieldCompletenessKeys
    /\ base.fieldStatus[field] = "complete"
    /\ head.fieldStatus[field] = "complete"}

SnapshotFieldMapsAdmitted(snapshot) ==
  /\ Cardinality(snapshot.fieldCompletenessKeys) <= MaxFieldMapEntries
  /\ Cardinality(snapshot.identityFields) <= MaxFieldMapEntries

SnapshotLimitsExceptObservationsAdmitted(snapshot) ==
  /\ Len(snapshot.edges) <= MaxEdges
  /\ Cardinality(snapshot.scopes) <= MaxScopes

SnapshotLimitsExceptEdgesAdmitted(snapshot) ==
  /\ Cardinality(snapshot.ids) <= MaxObservations
  /\ Cardinality(snapshot.scopes) <= MaxScopes

SnapshotLimitsExceptFieldsAdmitted(snapshot) ==
  /\ Cardinality(snapshot.ids) <= MaxObservations
  /\ Len(snapshot.edges) <= MaxEdges
  /\ Cardinality(snapshot.scopes) <= MaxScopes

SnapshotLimitsExceptScopesAdmitted(snapshot) ==
  /\ Cardinality(snapshot.ids) <= MaxObservations
  /\ Len(snapshot.edges) <= MaxEdges

SnapshotLimitsAdmitted(snapshot) ==
  /\ Cardinality(snapshot.ids) <= MaxObservations
  /\ Len(snapshot.edges) <= MaxEdges
  /\ Cardinality(snapshot.scopes) <= MaxScopes

ComparisonLimitAdmitted ==
  Cardinality(ComparableFields) * Cardinality(base.ids) <= MaxFieldComparisons

ComparisonAdmitted ==
  /\ SameComparisonContext
  /\ ScopeEvidenceAdmitted
  /\ SnapshotCompletenessAdmitted
  /\ SnapshotLimitsAdmitted(base)
  /\ SnapshotLimitsAdmitted(head)
  /\ SnapshotFieldMapsAdmitted(base)
  /\ SnapshotFieldMapsAdmitted(head)
  /\ ComparisonLimitAdmitted

NoPublishedComparison ==
  /\ ~published
  /\ result # "comparable"
  /\ fieldsCompared = {}
  /\ additions = {}
  /\ uncertainAdditions = {}
  /\ knownRemovals = {}
  /\ uncertainRemovals = {}
  /\ fieldChanges = {}
  /\ edgeChanges = {}
  /\ edgeChangeCounts = NoEdgeMultiplicityChanges

CommonIds == base.ids \cap head.ids
MissingFromHead == base.ids \ head.ids
MissingFromBase == head.ids \ base.ids

PartialSnapshotAdditionWitness ==
  /\ phase = "compared"
  /\ result = "comparable"
  /\ published
  /\ "id-c" \in MissingFromBase
  /\ base.inventory = "partial"
  /\ additions = {}
  /\ uncertainAdditions = {}

SnapshotIsComplete(snapshot) ==
  /\ snapshot.inventory = "complete"
  /\ \A scope \in snapshot.scopes:
       snapshot.scopeOutcomes[scope] = "complete"

ExpectedAdditions ==
  IF SnapshotIsComplete(base) THEN MissingFromBase ELSE {}
ExpectedUncertainAdditions == {}
ExpectedKnownRemovals ==
  IF ScopeEvidenceAdmitted /\ SnapshotIsComplete(head)
  THEN MissingFromHead ELSE {}
ExpectedUncertainRemovals ==
  IF ScopeEvidenceAdmitted /\ SnapshotIsComplete(head)
  THEN {} ELSE MissingFromHead

ExpectedFieldAdditions ==
  {change \in (CommonIds \X FieldIds \X {"added"}) :
    LET id == change[1]
        field == change[2]
    IN  /\ field \in ComparableFields
        /\ base.values[id][field] = "unobserved"
        /\ head.values[id][field] # "unobserved"}

ExpectedFieldRemovals ==
  {change \in (base.ids \X FieldIds \X {"removed"}) :
    LET id == change[1]
        field == change[2]
    IN  /\ field \in ComparableFields
        /\ base.values[id][field] # "unobserved"
        /\ head.fieldStatus[field] = "complete"
        /\ ((id \in head.ids /\ head.values[id][field] = "unobserved")
            \/ (id \notin head.ids /\ SnapshotIsComplete(head)))}

ExpectedUncertainFieldRemovals ==
  {change \in (MissingFromHead \X FieldIds \X {"uncertain-removed"}) :
    LET id == change[1]
        field == change[2]
    IN  /\ ~SnapshotIsComplete(head)
        /\ field \in ComparableFields
        /\ head.fieldStatus[field] = "complete"
        /\ base.values[id][field] # "unobserved"}

ExpectedFieldValueChanges ==
  {change \in (CommonIds \X FieldIds \X {"changed"}) :
    LET id == change[1]
        field == change[2]
    IN  /\ field \in ComparableFields
        /\ head.fieldStatus[field] = "complete"
        /\ base.values[id][field] # "unobserved"
        /\ head.values[id][field] # "unobserved"
        /\ base.values[id][field] # head.values[id][field]}

ExpectedFieldChanges ==
  UNION {ExpectedFieldAdditions, ExpectedFieldRemovals,
         ExpectedUncertainFieldRemovals, ExpectedFieldValueChanges}

EdgeMultiplicity(snapshot, edge) ==
  Cardinality({index \in 1..Len(snapshot.edges) : snapshot.edges[index] = edge})

ExpectedEdgeChangeCounts ==
  IF base.edgeStatus = "complete" /\ head.edgeStatus = "complete"
  THEN [change \in EdgeChangeDomain |->
    LET edge == <<change[1], change[2], change[3], change[4]>>
        before == EdgeMultiplicity(base, edge)
        after == EdgeMultiplicity(head, edge)
    IN  IF change[5] = "added"
        THEN IF after > before THEN after - before ELSE 0
        ELSE IF before > after THEN before - after ELSE 0]
  ELSE NoEdgeMultiplicityChanges

ExpectedEdgeChanges ==
  IF base.edgeStatus = "complete" /\ head.edgeStatus = "complete"
  THEN {<<change[1], change[2], change[3], change[4]>> :
          change \in {candidate \in EdgeChangeDomain :
                         ExpectedEdgeChangeCounts[candidate] > 0}}
  ELSE {}
SameEdgeExceptProvenance(before, after) ==
  /\ before[1] = after[1]
  /\ before[2] = after[2]
  /\ before[3] = after[3]
  /\ before[4] # after[4]

EdgeProvenanceReplacementWitness ==
  /\ published
  /\ base.edgeStatus = "complete"
  /\ head.edgeStatus = "complete"
  /\ \E index \in 1..Len(base.edges):
       base.edges[index] = <<"id-a", "id-b", "depends", "Model">>
  /\ \E index \in 1..Len(head.edges):
       head.edges[index] = <<"id-a", "id-b", "depends", "ReviewedRule">>
  /\ SameEdgeExceptProvenance(<<"id-a", "id-b", "depends", "Model">>,
                               <<"id-a", "id-b", "depends", "ReviewedRule">>)
  /\ <<"id-a", "id-b", "depends", "Model">> \in edgeChanges
  /\ <<"id-a", "id-b", "depends", "ReviewedRule">> \in edgeChanges

ReachedHappy ==
  /\ Scenario = "happy"
  /\ SameComparisonContext
  /\ phase = "compared"
  /\ attempt = 1
  /\ result = "comparable"
  /\ comparable
  /\ published
  /\ everPublished
  /\ additions = {"id-c"}
  /\ knownRemovals = {"id-b"}
  /\ uncertainRemovals = {}
  /\ fieldsCompared = Fields
  /\ fieldChanges =
       {<<"id-a", FieldName, "changed">>,
        <<"id-a", FieldSize, "changed">>,
        <<"id-b", FieldName, "removed">>,
        <<"id-b", FieldSize, "removed">>}
  /\ EdgeProvenanceReplacementWitness
  /\ edgeChanges =
       {<<"id-a", "id-b", "depends", "Model">>,
        <<"id-a", "id-b", "depends", "ReviewedRule">>,
        <<"id-a", "id-c", "depends", "Model">>}

ReachedEdgeProvenanceReplacement ==
  /\ Scenario \in {"happy", "edge-provenance"}
  /\ phase = "compared"
  /\ attempt = 1
  /\ result = "comparable"
  /\ comparable
  /\ published
  /\ EdgeProvenanceReplacementWitness
  /\ <<"id-a", "id-b", "depends", "Model">> \in edgeChanges
  /\ <<"id-a", "id-b", "depends", "ReviewedRule">> \in edgeChanges

InitialFieldLimitProbe ==
  /\ Scenario = "field-limit"
  /\ phase = "rejected"
  /\ attempt = 1
  /\ Cardinality(head.fieldCompletenessKeys) > MaxFieldMapEntries
  /\ Cardinality(head.identityFields) <= MaxFieldMapEntries
  /\ SnapshotFieldMapsAdmitted(base)
  /\ SnapshotLimitsExceptFieldsAdmitted(base)
  /\ SnapshotLimitsExceptFieldsAdmitted(head)
  /\ SameComparisonContext
  /\ ScopeEvidenceAdmitted
  /\ SnapshotCompletenessAdmitted
  /\ ComparisonLimitAdmitted
  /\ result = "not-comparable"
  /\ ~published
  /\ additions = {} /\ uncertainAdditions = {}
  /\ knownRemovals = {} /\ uncertainRemovals = {}
  /\ fieldChanges = {} /\ edgeChanges = {}

InitialIdentityFieldLimitProbe ==
  /\ Scenario = "identity-field-limit"
  /\ phase = "rejected"
  /\ attempt = 1
  /\ Cardinality(base.identityFields) <= MaxFieldMapEntries
  /\ Cardinality(head.identityFields) > MaxFieldMapEntries
  /\ Cardinality(base.fieldCompletenessKeys) <= MaxFieldMapEntries
  /\ Cardinality(head.fieldCompletenessKeys) <= MaxFieldMapEntries
  /\ SnapshotFieldMapsAdmitted(base)
  /\ SnapshotLimitsExceptFieldsAdmitted(base)
  /\ SnapshotLimitsExceptFieldsAdmitted(head)
  /\ ScopeEvidenceAdmitted
  /\ SnapshotCompletenessAdmitted
  /\ ComparisonLimitAdmitted
  /\ result = "not-comparable"
  /\ ~published
  /\ additions = {} /\ uncertainAdditions = {}
  /\ knownRemovals = {} /\ uncertainRemovals = {}
  /\ fieldChanges = {} /\ edgeChanges = {}

ReachedIdentityFieldLimitProbe == InitialIdentityFieldLimitProbe

InitialObservationLimitProbe ==
  /\ Scenario = "observation-limit"
  /\ phase = "rejected"
  /\ attempt = 1
  /\ Cardinality(head.ids) > MaxObservations
  /\ SnapshotLimitsExceptObservationsAdmitted(base)
  /\ SnapshotLimitsExceptObservationsAdmitted(head)
  /\ SameComparisonContext
  /\ ScopeEvidenceAdmitted
  /\ SnapshotCompletenessAdmitted
  /\ ComparisonLimitAdmitted
  /\ result = "not-comparable"
  /\ ~published
  /\ additions = {} /\ uncertainAdditions = {}
  /\ knownRemovals = {} /\ uncertainRemovals = {}
  /\ fieldChanges = {} /\ edgeChanges = {}

InitialScopeLimitProbe ==
  /\ Scenario = "scope-limit"
  /\ phase = "rejected"
  /\ attempt = 1
  /\ Cardinality(head.scopes) > MaxScopes
  /\ SnapshotLimitsExceptScopesAdmitted(base)
  /\ SnapshotLimitsExceptScopesAdmitted(head)
  /\ SameComparisonContext
  /\ ScopeEvidenceAdmitted
  /\ SnapshotCompletenessAdmitted
  /\ ComparisonLimitAdmitted
  /\ result = "not-comparable"
  /\ ~published
  /\ additions = {} /\ uncertainAdditions = {}
  /\ knownRemovals = {} /\ uncertainRemovals = {}
  /\ fieldChanges = {} /\ edgeChanges = {}

ReachedObservationLimitRejection ==
  /\ Scenario = "observation-limit"
  /\ phase = "rejected"
  /\ attempt = 1
  /\ Cardinality(head.ids) > MaxObservations
  /\ SnapshotLimitsExceptObservationsAdmitted(base)
  /\ SnapshotLimitsExceptObservationsAdmitted(head)
  /\ SameComparisonContext
  /\ ScopeEvidenceAdmitted
  /\ SnapshotCompletenessAdmitted
  /\ ComparisonLimitAdmitted
  /\ result = "not-comparable"
  /\ ~published
  /\ additions = {} /\ uncertainAdditions = {}
  /\ knownRemovals = {} /\ uncertainRemovals = {}
  /\ fieldChanges = {} /\ edgeChanges = {}

ReachedComparisonLimitRejection ==
  /\ Scenario = "comparison-limit"
  /\ phase = "rejected"
  /\ attempt = 1
  /\ Cardinality(ComparableFields) * Cardinality(base.ids) > MaxFieldComparisons
  /\ SnapshotLimitsAdmitted(base)
  /\ SnapshotLimitsAdmitted(head)
  /\ SameComparisonContext
  /\ ScopeEvidenceAdmitted
  /\ SnapshotCompletenessAdmitted
  /\ result = "not-comparable"
  /\ ~published
  /\ additions = {} /\ uncertainAdditions = {}
  /\ knownRemovals = {} /\ uncertainRemovals = {}
  /\ fieldChanges = {} /\ edgeChanges = {}

ReachedPartitionMismatchAfterPublication ==
  /\ Scenario = "failure"
  /\ phase = "rejected"
  /\ attempt = 2
  /\ everPublished
  /\ fieldsCompared = {}
  /\ base.partition # head.partition
  /\ result = "not-comparable"
  /\ ~comparable
  /\ ~published
  /\ additions = {}
  /\ uncertainAdditions = {}
  /\ knownRemovals = {}
  /\ uncertainRemovals = {}
  /\ fieldChanges = {}
  /\ edgeChanges = {}
  /\ edgeChangeCounts = NoEdgeMultiplicityChanges
NotReachedConsumerFailure == ~ReachedPartitionMismatchAfterPublication
EventuallyPartitionMismatchAfterPublication == <>ReachedPartitionMismatchAfterPublication

SharedResourceFieldAdditionWitness ==
  /\ "id-a" \in CommonIds
  /\ base.inventory = "partial"
  /\ head.inventory = "partial"
  /\ base.fieldStatus[FieldRegion] = "complete"
  /\ head.fieldStatus[FieldRegion] = "complete"
  /\ base.values["id-a"][FieldRegion] = "unobserved"
  /\ head.values["id-a"][FieldRegion] # "unobserved"
  /\ <<"id-a", FieldRegion, "added">> \in fieldChanges

ReachedEdgeLimitProbe ==
  /\ Scenario = "edge-limit"
  /\ phase = "rejected"
  /\ attempt = 1
  /\ Len(head.edges) > MaxEdges
  /\ SnapshotLimitsExceptEdgesAdmitted(base)
  /\ SnapshotLimitsExceptEdgesAdmitted(head)
  /\ SameComparisonContext
  /\ ScopeEvidenceAdmitted
  /\ SnapshotCompletenessAdmitted
  /\ ComparisonLimitAdmitted
  /\ result = "not-comparable"
  /\ ~published
  /\ additions = {} /\ uncertainAdditions = {}
  /\ knownRemovals = {} /\ uncertainRemovals = {}
  /\ fieldChanges = {} /\ edgeChanges = {}

ReachedEdgeLimitRejection ==
  /\ Scenario = "edge-limit"
  /\ phase = "rejected"
  /\ attempt = 1
  /\ Len(head.edges) > MaxEdges
  /\ SnapshotLimitsExceptEdgesAdmitted(base)
  /\ SnapshotLimitsExceptEdgesAdmitted(head)
  /\ SameComparisonContext
  /\ ScopeEvidenceAdmitted
  /\ SnapshotCompletenessAdmitted
  /\ ComparisonLimitAdmitted
  /\ result = "not-comparable"
  /\ ~published
  /\ additions = {} /\ uncertainAdditions = {}
  /\ knownRemovals = {} /\ uncertainRemovals = {}
  /\ fieldChanges = {} /\ edgeChanges = {}

ReachedScopeLimitProbe ==
  /\ Scenario = "scope-limit"
  /\ phase = "rejected"
  /\ attempt = 1
  /\ Cardinality(head.scopes) > MaxScopes
  /\ SnapshotLimitsExceptScopesAdmitted(base)
  /\ SnapshotLimitsExceptScopesAdmitted(head)
  /\ SameComparisonContext
  /\ ScopeEvidenceAdmitted
  /\ SnapshotCompletenessAdmitted
  /\ ComparisonLimitAdmitted
  /\ result = "not-comparable"
  /\ ~published
  /\ additions = {} /\ uncertainAdditions = {}
  /\ knownRemovals = {} /\ uncertainRemovals = {}
  /\ fieldChanges = {} /\ edgeChanges = {}

SharedResourceFieldRemovalWitness ==
  /\ "id-a" \in CommonIds
  /\ base.inventory = "partial"
  /\ head.inventory = "partial"
  /\ base.fieldStatus[FieldOwner] = "complete"
  /\ head.fieldStatus[FieldOwner] = "complete"
  /\ base.values["id-a"][FieldOwner] # "unobserved"
  /\ head.values["id-a"][FieldOwner] = "unobserved"
  /\ <<"id-a", FieldOwner, "removed">> \in fieldChanges

PartialSnapshotRemovalWitness ==
  /\ "id-b" \in MissingFromHead
  /\ head.inventory = "partial"
  /\ "id-b" \in uncertainRemovals
  /\ "id-b" \notin knownRemovals

PartialSnapshotFieldRemovalWitness ==
  /\ "id-b" \in MissingFromHead
  /\ head.inventory = "partial"
  /\ base.fieldStatus[FieldOwner] = "complete"
  /\ head.fieldStatus[FieldOwner] = "complete"
  /\ base.values["id-b"][FieldOwner] # "unobserved"
  /\ <<"id-b", FieldOwner, "uncertain-removed">> \in fieldChanges

PartialScopeRemovalWitness ==
  /\ Scenario = "partial-scope-removal"
  /\ phase = "compared"
  /\ attempt = 1
  /\ result = "comparable"
  /\ published
  /\ base.scopes = head.scopes
  /\ "scope-selected" \in base.scopes
  /\ base.scopeOutcomes["scope-selected"] = "partial"
  /\ head.scopeOutcomes["scope-selected"] = "partial"
  /\ "id-b" \in MissingFromHead
  /\ "id-b" \in uncertainRemovals
  /\ "id-b" \notin knownRemovals
  /\ fieldsCompared = Fields
  /\ fieldChanges =
       {<<"id-a", FieldName, "changed">>,
        <<"id-a", FieldSize, "changed">>,
        <<"id-b", FieldName, "uncertain-removed">>,
        <<"id-b", FieldSize, "uncertain-removed">>,
        <<"id-b", FieldOwner, "uncertain-removed">>}
  /\ <<"id-b", FieldOwner, "removed">> \notin fieldChanges

GlobalFieldCompletenessWitness ==
  /\ Scenario = "edge"
  /\ phase = "compared"
  /\ published
  /\ "id-a" \in CommonIds
  /\ base.fieldStatus[FieldSize] = "complete"
  /\ head.fieldStatus[FieldSize] = "partial"
  /\ base.values["id-a"][FieldSize] # "unobserved"
  /\ head.values["id-a"][FieldSize] # "unobserved"
  /\ base.values["id-a"][FieldSize] # head.values["id-a"][FieldSize]
  /\ <<"id-a", FieldSize, "changed">> \notin fieldChanges

ReachedObservationScopeLeakRejection ==
  /\ Scenario = "observation-scope-leak"
  /\ phase = "rejected"
  /\ attempt = 1
  /\ SameComparisonContext
  /\ ScopeOutcomeMembershipConsistent(base)
  /\ ScopeOutcomeMembershipConsistent(head)
  /\ ScopeOutcomesAdmitted(base)
  /\ ScopeOutcomesAdmitted(head)
  /\ ObservationEvidenceWithinSelectedScopes(base)
  /\ ~ObservationEvidenceWithinSelectedScopes(head)
  /\ EdgeSourcesWithinSelectedScopes(base)
  /\ EdgeSourcesWithinSelectedScopes(head)
  /\ SnapshotCompletenessAdmitted
  /\ SnapshotLimitsAdmitted(base)
  /\ SnapshotLimitsAdmitted(head)
  /\ ComparisonLimitAdmitted
  /\ result = "not-comparable"
  /\ NoPublishedComparison

ReachedEdgeSourceScopeLeakRejection ==
  /\ Scenario = "edge-scope-leak"
  /\ phase = "rejected"
  /\ attempt = 1
  /\ SameComparisonContext
  /\ ScopeOutcomeMembershipConsistent(base)
  /\ ScopeOutcomeMembershipConsistent(head)
  /\ ScopeOutcomesAdmitted(base)
  /\ ScopeOutcomesAdmitted(head)
  /\ ObservationEvidenceWithinSelectedScopes(base)
  /\ ObservationEvidenceWithinSelectedScopes(head)
  /\ EdgeSourcesWithinSelectedScopes(base)
  /\ ~EdgeSourcesWithinSelectedScopes(head)
  /\ SnapshotCompletenessAdmitted
  /\ SnapshotLimitsAdmitted(base)
  /\ SnapshotLimitsAdmitted(head)
  /\ ComparisonLimitAdmitted
  /\ result = "not-comparable"
  /\ NoPublishedComparison

ReachedOutOfScopeRejection ==
  /\ Scenario = "scope-leak"
  /\ phase = "rejected"
  /\ attempt = 1
  /\ base.partition = head.partition
  /\ base.schema = head.schema
  /\ base.scopes = head.scopes
  /\ base.catalog = head.catalog
  /\ base.scopes = {"scope-selected"}
  /\ head.scopes = {"scope-selected"}
  /\ head.scopeOutcomes["scope-other"] = "complete"
  /\ ~EvidenceWithinSelectedScopes
  /\ result = "not-comparable"
  /\ ~comparable
  /\ ~published
  /\ additions = {}
  /\ uncertainAdditions = {}
  /\ knownRemovals = {}
  /\ uncertainRemovals = {}
  /\ fieldChanges = {}
  /\ edgeChanges = {}

 ReachedEmptyScopeRejection ==
   /\ Scenario = "empty-scope"
   /\ phase = "rejected"
   /\ attempt = 1
   /\ base.partition = head.partition
   /\ base.schema = head.schema
   /\ base.scopes = head.scopes
   /\ base.catalog = head.catalog
   /\ base.scopes = {}
   /\ head.scopes = {}
   /\ ScopeOutcomeMembershipConsistent(base)
   /\ ScopeOutcomeMembershipConsistent(head)
   /\ ScopeOutcomesAdmitted(base)
   /\ ScopeOutcomesAdmitted(head)
   /\ ObservationEvidenceWithinSelectedScopes(base)
   /\ ObservationEvidenceWithinSelectedScopes(head)
   /\ EdgeSourcesWithinSelectedScopes(base)
   /\ EdgeSourcesWithinSelectedScopes(head)
   /\ base.ids = {}
   /\ head.ids = {}
   /\ base.edges = <<>>
   /\ head.edges = <<>>
   /\ ~ScopeEvidenceAdmitted
   /\ SnapshotCompletenessAdmitted
   /\ SnapshotLimitsAdmitted(base)
   /\ SnapshotLimitsAdmitted(head)
   /\ SnapshotFieldMapsAdmitted(base)
   /\ SnapshotFieldMapsAdmitted(head)
   /\ ComparisonLimitAdmitted
   /\ result = "not-comparable"
   /\ ~comparable
   /\ ~published
   /\ additions = {}
   /\ uncertainAdditions = {}
   /\ knownRemovals = {}
   /\ uncertainRemovals = {}
   /\ fieldChanges = {}
   /\ edgeChanges = {}

ReachedFailure ==
  /\ Scenario = "failure"
  /\ phase = "rejected"
  /\ attempt = 2
  /\ everPublished
  /\ everRejected
  /\ fieldsCompared = {}
  /\ base.partition # head.partition
  /\ result = "not-comparable"
  /\ ~comparable
  /\ ~published
  /\ additions = {}
  /\ uncertainAdditions = {}
  /\ knownRemovals = {}
  /\ uncertainRemovals = {}
  /\ fieldChanges = {}
  /\ edgeChanges = {}
  /\ edgeChangeCounts = NoEdgeMultiplicityChanges

ReachedUnknownCompletenessRejection ==
  /\ Scenario = "unknown-completeness"
  /\ phase = "rejected"
  /\ attempt = 1
  /\ base.inventory = "complete"
  /\ head.inventory = "unknown"
  /\ result = "not-comparable"
  /\ ~comparable
  /\ ~published
  /\ additions = {}
  /\ uncertainAdditions = {}
  /\ knownRemovals = {}
  /\ uncertainRemovals = {}
  /\ fieldChanges = {}
  /\ edgeChanges = {}

ReachedIdentityFieldsMismatchRejection ==
  /\ Scenario = "identity-fields-mismatch"
  /\ base.schema = head.schema
  /\ HeadFixture.identityFields = {FieldSize}
  /\ phase = "rejected"
  /\ base.identityFields = {FieldName}
  /\ head.identityFields = {FieldSize}
  /\ attempt = 1
  /\ base.partition = head.partition
  /\ base.schema = "identity-v1"
  /\ head.schema = base.schema
  /\ base.identityFields = {FieldName}
  /\ head.identityFields = {FieldSize}
  /\ base.identityFields # head.identityFields
  /\ base.catalog = head.catalog
  /\ base.scopes = head.scopes
  /\ base.fieldCompletenessKeys = Fields
  /\ head.fieldCompletenessKeys = Fields
  /\ base.fieldStatus[FieldName] = "complete"
  /\ head.fieldStatus[FieldName] = "complete"
  /\ base.fieldStatus[FieldSize] = "complete"
  /\ head.fieldStatus[FieldSize] = "complete"
  /\ result = "not-comparable"
  /\ ~comparable
  /\ ~published
  /\ additions = {}
  /\ uncertainAdditions = {}
  /\ knownRemovals = {}
  /\ uncertainRemovals = {}
  /\ fieldChanges = {}
  /\ fieldsCompared = {}
  /\ edgeChanges = {}

ReachedBaseCatalogDigestMismatchRejection ==
  /\ Scenario = "base-catalog-digest-mismatch"
  /\ BaseFixture.runtimeCatalog = "catalog-v2"
  /\ phase = "rejected"
  /\ attempt = 1
  /\ base.catalog = "catalog-v1"
  /\ base.runtimeCatalog = "catalog-v2"
  /\ head.catalog = "catalog-v1"
  /\ head.runtimeCatalog = "catalog-v1"
  /\ base.catalog # base.runtimeCatalog
  /\ head.catalog = head.runtimeCatalog
  /\ base.catalog = head.catalog
  /\ base.partition = head.partition
  /\ base.schema = head.schema
  /\ base.identityFields = head.identityFields
  /\ base.scopes = head.scopes
  /\ base.fieldCompletenessKeys = Fields
  /\ head.fieldCompletenessKeys = Fields
  /\ result = "not-comparable"
  /\ ~comparable
  /\ ~published
  /\ fieldsCompared = {}
  /\ additions = {}
  /\ uncertainAdditions = {}
  /\ knownRemovals = {}
  /\ uncertainRemovals = {}
  /\ fieldChanges = {}
  /\ edgeChanges = {}

ReachedCatalogDigestMismatchRejection ==
  /\ Scenario = "catalog-digest-mismatch"
  /\ HeadFixture.runtimeCatalog = "catalog-v2"
  /\ phase = "rejected"
  /\ attempt = 1
  /\ base.catalog = "catalog-v1"
  /\ head.catalog = "catalog-v1"
  /\ base.runtimeCatalog = "catalog-v1"
  /\ head.runtimeCatalog = "catalog-v2"
  /\ head.catalog # head.runtimeCatalog
  /\ base.catalog = head.catalog
  /\ base.catalog = base.runtimeCatalog
  /\ base.partition = head.partition
  /\ base.schema = head.schema
  /\ base.identityFields = head.identityFields
  /\ base.scopes = head.scopes
  /\ base.fieldCompletenessKeys = Fields
  /\ head.fieldCompletenessKeys = Fields
  /\ base.fieldStatus[FieldName] = "complete"
  /\ head.fieldStatus[FieldName] = "complete"
  /\ base.fieldStatus[FieldSize] = "complete"
  /\ head.fieldStatus[FieldSize] = "complete"
  /\ ~published
  /\ result = "not-comparable"
  /\ ~comparable
  /\ fieldsCompared = {}
  /\ additions = {}
  /\ uncertainAdditions = {}
  /\ knownRemovals = {}
  /\ uncertainRemovals = {}
  /\ fieldChanges = {}
  /\ edgeChanges = {}

ReachedFieldKeyOverlap ==
  /\ Scenario = "field-key-overlap"
  /\ HeadFixture.fieldCompletenessKeys = {FieldName}
  /\ phase = "compared"
  /\ attempt = 1
  /\ result = "comparable"
  /\ comparable
  /\ published
  /\ base.fieldCompletenessKeys = {FieldName, FieldSize}
  /\ ComparableFields = {FieldName}
  /\ head.fieldCompletenessKeys = {FieldName}
  /\ fieldsCompared = {FieldName}
  /\ base.values["id-a"][FieldName] = "alpha"
  /\ head.values["id-a"][FieldName] = "beta"
  /\ base.values["id-a"][FieldSize] = "10"
  /\ head.values["id-a"][FieldSize] = "11"
  /\ head.fieldCompletenessKeys \subseteq base.fieldCompletenessKeys
  /\ ~(base.fieldCompletenessKeys \subseteq head.fieldCompletenessKeys)
  /\ base.fieldStatus[FieldSize] = "complete"
  /\ head.fieldStatus[FieldSize] = "complete"
  /\ <<"id-a", FieldSize, "changed">> \notin fieldChanges
  /\ <<"id-a", FieldName, "changed">> \in fieldChanges
  /\ additions = {}
  /\ uncertainAdditions = {}
  /\ knownRemovals = {}
  /\ uncertainRemovals = {}
  /\ fieldChanges = {<<"id-a", FieldName, "changed">>}
  /\ edgeChanges = {}
ReachedSchemaMismatchRejection ==
  /\ Scenario = "schema-mismatch"
  /\ phase = "rejected"
  /\ attempt = 1
  /\ base.partition = head.partition
  /\ base.schema # head.schema
  /\ base.scopes = head.scopes
  /\ base.catalog = head.catalog
  /\ result = "not-comparable"
  /\ ~comparable
  /\ ~published
  /\ additions = {}
  /\ uncertainAdditions = {}
  /\ knownRemovals = {}
  /\ uncertainRemovals = {}
  /\ fieldChanges = {}
  /\ edgeChanges = {}

ReachedScopeMismatchRejection ==
  /\ Scenario = "scope-mismatch"
  /\ phase = "rejected"
  /\ attempt = 1
  /\ base.partition = head.partition
  /\ base.schema = head.schema
  /\ base.scopes # head.scopes
  /\ base.scopes # {}
  /\ head.scopes # {}
  /\ base.catalog = head.catalog
  /\ EvidenceWithinSelectedScopes
  /\ result = "not-comparable"
  /\ ~comparable
  /\ ~published
  /\ additions = {}
  /\ uncertainAdditions = {}
  /\ knownRemovals = {}
  /\ uncertainRemovals = {}
  /\ fieldChanges = {}
  /\ edgeChanges = {}

ReachedCatalogMismatchRejection ==
  /\ Scenario = "catalog-mismatch"
  /\ phase = "rejected"
  /\ attempt = 1
  /\ base.partition = head.partition
  /\ base.schema = head.schema
  /\ base.identityFields = head.identityFields
  /\ base.scopes = head.scopes
  /\ base.catalog = "catalog-v1"
  /\ head.catalog = "catalog-v2"
  /\ base.catalog # head.catalog
  /\ result = "not-comparable"
  /\ base.runtimeCatalog = "catalog-v1"
  /\ head.runtimeCatalog = "catalog-v2"
  /\ ~comparable
  /\ ~published
  /\ additions = {}
  /\ uncertainAdditions = {}
  /\ knownRemovals = {}
  /\ uncertainRemovals = {}
  /\ fieldChanges = {}
  /\ edgeChanges = {}

NotReachedCatalogMismatchRejection == ~ReachedCatalogMismatchRejection

ReachedEdgeSharedFieldCompleteness ==
  /\ Scenario = "edge"
  /\ phase = "compared"
  /\ published
  /\ SharedResourceFieldAdditionWitness
  /\ SharedResourceFieldRemovalWitness
  /\ PartialSnapshotFieldRemovalWitness
  /\ GlobalFieldCompletenessWitness
  /\ PartialSnapshotAdditionWitness
  /\ PartialSnapshotRemovalWitness

ReachedEdge ==
  /\ Scenario = "edge"
  /\ phase = "compared"
  /\ base.inventory = "partial"
  /\ head.inventory = "partial"
  /\ attempt = 1
  /\ result = "comparable"
  /\ comparable
  /\ published
  /\ additions = {}
  /\ uncertainAdditions = {}
  /\ knownRemovals = {}
  /\ uncertainRemovals = {"id-b"}
  /\ fieldsCompared = {FieldName, FieldOwner, FieldRegion, FieldTags}
  /\ fieldChanges =
       {<<"id-a", FieldName, "changed">>,
        <<"id-a", FieldRegion, "added">>,
        <<"id-a", FieldOwner, "removed">>,
        <<"id-b", FieldName, "uncertain-removed">>,
        <<"id-b", FieldOwner, "uncertain-removed">>}
  /\ SharedResourceFieldAdditionWitness
  /\ SharedResourceFieldRemovalWitness
  /\ PartialSnapshotFieldRemovalWitness
  /\ GlobalFieldCompletenessWitness
  /\ PartialSnapshotAdditionWitness
  /\ PartialSnapshotRemovalWitness
  /\ edgeChanges = {}

EvaluateComparable ==
  /\ phase = "ready"
  /\ attempt < 3
  /\ ComparisonAdmitted
  /\ phase' = "compared"
  /\ attempt' = attempt + 1
  /\ result' = "comparable"
  /\ comparable' = TRUE
  /\ published' = TRUE
  /\ everPublished' = TRUE
  /\ everRejected' = everRejected
  /\ additions' = ExpectedAdditions
  /\ uncertainAdditions' = ExpectedUncertainAdditions
  /\ knownRemovals' = ExpectedKnownRemovals
  /\ uncertainRemovals' = ExpectedUncertainRemovals
  /\ fieldChanges' = ExpectedFieldChanges
  /\ fieldsCompared' = ComparableFields
  /\ edgeChanges' = ExpectedEdgeChanges
  /\ edgeChangeCounts' = ExpectedEdgeChangeCounts
  /\ UNCHANGED <<base, head>>

EvaluateIncomparable ==
  /\ phase = "ready"
  /\ attempt < 2
  /\ ~ComparisonAdmitted
  /\ phase' = "rejected"
  /\ attempt' = attempt + 1
  /\ result' = "not-comparable"
  /\ comparable' = FALSE
  /\ published' = FALSE
  /\ additions' = {}
  /\ uncertainAdditions' = {}
  /\ knownRemovals' = {}
  /\ uncertainRemovals' = {}
  /\ fieldChanges' = {}
  /\ fieldsCompared' = {}
  /\ edgeChanges' = {}
  /\ edgeChangeCounts' = NoEdgeMultiplicityChanges
  /\ UNCHANGED <<base, head, everPublished>>
  /\ everRejected' = TRUE

RetryWithDifferentPartition ==
  /\ Scenario = "failure"
  /\ phase = "compared"
  /\ attempt = 1
  /\ phase' = "ready"
  /\ head' = [head EXCEPT !.partition = "aws-cn"]
  /\ result' = "none"
  /\ comparable' = FALSE
  /\ published' = FALSE
  /\ additions' = {}
  /\ uncertainAdditions' = {}
  /\ knownRemovals' = {}
  /\ uncertainRemovals' = {}
  /\ fieldChanges' = {}
  /\ fieldsCompared' = {}
  /\ edgeChanges' = {}
  /\ edgeChangeCounts' = NoEdgeMultiplicityChanges
  /\ UNCHANGED <<base, attempt, everPublished, everRejected>>

RetryAfterPartitionMismatch ==
  /\ Scenario = "failure"
  /\ phase = "rejected"
  /\ attempt = 2
  /\ everRejected
  /\ head.partition = "aws-cn"
  /\ phase' = "ready"
  /\ head' = [head EXCEPT !.partition = "aws"]
  /\ result' = "none"
  /\ comparable' = FALSE
  /\ published' = FALSE
  /\ additions' = {}
  /\ uncertainAdditions' = {}
  /\ knownRemovals' = {}
  /\ uncertainRemovals' = {}
  /\ fieldChanges' = {}
  /\ fieldsCompared' = {}
  /\ edgeChanges' = {}
  /\ edgeChangeCounts' = NoEdgeMultiplicityChanges
  /\ UNCHANGED <<base, attempt, everPublished, everRejected>>

TerminalStutter ==
  /\ phase \in {"compared", "rejected"}
  /\ UNCHANGED vars

Next == EvaluateComparable \/ EvaluateIncomparable \/ RetryWithDifferentPartition \/ RetryAfterPartitionMismatch \/ TerminalStutter
Spec == Init /\ [][Next]_vars
    /\ WF_vars(EvaluateComparable)
    /\ WF_vars(EvaluateIncomparable)
    /\ WF_vars(RetryWithDifferentPartition)
    /\ WF_vars(RetryAfterPartitionMismatch)

TypeOK ==
  /\ Scenario \in Scenarios
  /\ MaxObservations \in Nat
  /\ MaxEdges \in Nat
  /\ MaxFieldMapEntries \in Nat
  /\ MaxFieldComparisons \in Nat
  /\ MaxScopes \in Nat
  /\ base \in SnapshotType
  /\ head \in SnapshotType
  /\ phase \in Phases
  /\ attempt \in 0..3
  /\ result \in Results
  /\ comparable \in BOOLEAN
  /\ published \in BOOLEAN
  /\ everPublished \in BOOLEAN
  /\ everRejected \in BOOLEAN
  /\ additions \subseteq ResourceIds
  /\ uncertainAdditions \subseteq ResourceIds
  /\ knownRemovals \subseteq ResourceIds
  /\ uncertainRemovals \subseteq ResourceIds
  /\ fieldChanges \subseteq
       {<<id, field, kind>> :
         id \in ResourceIds, field \in FieldIds, kind \in FieldChangeKinds}
  /\ edgeChanges \subseteq EdgeUniverse
  /\ edgeChangeCounts \in [EdgeChangeDomain -> 0..MaxEdges]

RecoveryAfterRejectionSafety ==
  (everRejected /\ published) =>
    /\ attempt >= 3
    /\ everPublished
    /\ phase = "compared"
    /\ comparable
    /\ result = "comparable"

ComparisonSafety ==
  /\ (published <=> comparable)
  /\ (everPublished => attempt > 0)
  /\ (everRejected => attempt > 0)
  /\ (comparable <=> result = "comparable")
  /\ (published =>
       /\ (~SnapshotIsComplete(head) \/ ~ScopeEvidenceAdmitted =>
            knownRemovals = {} /\ uncertainRemovals = MissingFromHead))
  /\ (published =>
       /\ phase = "compared"
       /\ additions = ExpectedAdditions
       /\ uncertainAdditions = ExpectedUncertainAdditions
       /\ knownRemovals = ExpectedKnownRemovals
       /\ uncertainRemovals = ExpectedUncertainRemovals
       /\ fieldChanges = ExpectedFieldChanges
       /\ fieldsCompared = ComparableFields
       /\ edgeChanges = ExpectedEdgeChanges)
  /\ (result = "not-comparable" =>
       /\ phase = "rejected"
       /\ ~ComparisonAdmitted
       /\ ~published
       /\ additions = {}
       /\ uncertainAdditions = {}
       /\ knownRemovals = {}
       /\ uncertainRemovals = {}
       /\ fieldChanges = {}
       /\ edgeChanges = {})
  /\ (phase = "ready" =>
       /\ ~published
       /\ result = "none"
       /\ additions = {}
       /\ uncertainAdditions = {}
       /\ knownRemovals = {}
       /\ uncertainRemovals = {}
       /\ fieldChanges = {}
       /\ edgeChanges = {})

ScopeEvidenceSafety ==
  /\ (published => ScopeEvidenceAdmitted)
  /\ (~ScopeEvidenceAdmitted =>
       /\ ~published
       /\ result # "comparable"
       /\ additions = {}
       /\ uncertainAdditions = {}
       /\ knownRemovals = {}
       /\ uncertainRemovals = {}
       /\ fieldChanges = {}
       /\ edgeChanges = {})

ObservationScopeEvidenceSafety ==
  (~ObservationEvidenceWithinSelectedScopes(base) \/
   ~ObservationEvidenceWithinSelectedScopes(head)) => NoPublishedComparison

EdgeSourceScopeEvidenceSafety ==
  (~EdgeSourcesWithinSelectedScopes(base) \/
   ~EdgeSourcesWithinSelectedScopes(head)) => NoPublishedComparison

UnselectedScopeEvidenceRejectionSafety ==
  ~EvidenceWithinSelectedScopes =>
    /\ ~published
    /\ result # "comparable"
    /\ additions = {}
    /\ uncertainAdditions = {}
    /\ knownRemovals = {}
    /\ uncertainRemovals = {}
    /\ fieldChanges = {}
    /\ edgeChanges = {}

ResourceAdditionEvidenceSafety ==
  published =>
    /\ additions \subseteq MissingFromBase
    /\ (~SnapshotIsComplete(base) => additions = {})
    /\ uncertainAdditions = {}

SnapshotLimitSafety ==
  published => SnapshotLimitsAdmitted(base) /\ SnapshotLimitsAdmitted(head)

FieldComparisonLimitSafety ==
  published => ComparisonLimitAdmitted

FieldMapLimitSafety ==
  /\ (published =>
       SnapshotFieldMapsAdmitted(base) /\ SnapshotFieldMapsAdmitted(head))
  /\ ((~SnapshotFieldMapsAdmitted(base) \/ ~SnapshotFieldMapsAdmitted(head)) =>
       /\ ~published
       /\ fieldsCompared = {}
       /\ result # "comparable"
       /\ additions = {}
       /\ uncertainAdditions = {}
       /\ knownRemovals = {}
       /\ uncertainRemovals = {}
       /\ fieldChanges = {}
       /\ edgeChanges = {})

RejectedWorkNotPublishedSafety ==
  result = "not-comparable" =>
    /\ ~published
    /\ fieldsCompared = {}
    /\ additions = {}
    /\ uncertainAdditions = {}
    /\ knownRemovals = {}
    /\ uncertainRemovals = {}
    /\ fieldChanges = {}
    /\ edgeChanges = {}

GlobalFieldCompletenessSafety ==
  published =>
    /\ \A change \in fieldChanges:
       /\ change[2] \in base.fieldCompletenessKeys
       /\ change[2] \in head.fieldCompletenessKeys
       /\ base.fieldStatus[change[2]] = "complete"
       /\ head.fieldStatus[change[2]] = "complete"
    /\ fieldChanges = ExpectedFieldChanges

RemovalCertaintySafety ==
  published =>
    /\ (SnapshotIsComplete(head) /\ ScopeEvidenceAdmitted =>
         knownRemovals = MissingFromHead /\ uncertainRemovals = {})
    /\ (~SnapshotIsComplete(head) \/ ~ScopeEvidenceAdmitted =>
         knownRemovals = {} /\ uncertainRemovals = MissingFromHead)

FieldEvidenceSafety ==
  /\ (published =>
       /\ fieldChanges \subseteq
            {<<id, field, kind>> :
              id \in base.ids, field \in FieldIds, kind \in FieldChangeKinds}
       /\ {change \in fieldChanges : change[3] = "added"} = ExpectedFieldAdditions
       /\ {change \in fieldChanges : change[3] = "removed"} = ExpectedFieldRemovals
       /\ {change \in fieldChanges : change[3] = "uncertain-removed"} = ExpectedUncertainFieldRemovals
       /\ {change \in fieldChanges : change[3] = "changed"} = ExpectedFieldValueChanges)
   /\ (published /\ ~SnapshotIsComplete(head) => knownRemovals = {})
  /\ (published /\ (base.edgeStatus # "complete" \/ head.edgeStatus # "complete") =>
       edgeChanges = {})

ContextIsolationSafety ==
  ~SameComparisonContext =>
    /\ ~published
    /\ result # "comparable"
    /\ additions = {}
    /\ uncertainAdditions = {}
    /\ knownRemovals = {}
    /\ uncertainRemovals = {}
    /\ fieldChanges = {}
    /\ edgeChanges = {}

PartitionMismatchClearsPriorPublicationSafety ==
  base.partition # head.partition =>
    /\ attempt \in {1, 2}
    /\ everPublished
    /\ ~published
    /\ ~comparable
    /\ result # "comparable"
    /\ additions = {}
    /\ uncertainAdditions = {}
    /\ knownRemovals = {}
    /\ uncertainRemovals = {}
    /\ fieldChanges = {}
    /\ edgeChanges = {}

SnapshotCompletenessSafety ==
  ((base.inventory = "unknown") \/ (head.inventory = "unknown")) =>
    /\ ~published
    /\ edgeChangeCounts = NoEdgeMultiplicityChanges
    /\ result # "comparable"
    /\ additions = {}
    /\ uncertainAdditions = {}
    /\ knownRemovals = {}
    /\ uncertainRemovals = {}
    /\ fieldChanges = {}
    /\ edgeChanges = {}

PartialScopeRemovalSafety ==
  (published /\ (\E scope \in head.scopes:
     head.scopeOutcomes[scope] = "partial"))
  =>
    /\ knownRemovals = {}
    /\ uncertainRemovals = MissingFromHead
    /\ \A change \in fieldChanges:
         change[1] \in MissingFromHead =>
           change[3] = "uncertain-removed"

PartialFieldRemovalSafety ==
  /\ (published =>
       {change \in fieldChanges : change[3] = "uncertain-removed"}
         = ExpectedUncertainFieldRemovals)
  /\ (published /\ ~SnapshotIsComplete(head) =>
       \A change \in fieldChanges:
         change[3] = "uncertain-removed" =>
           /\ change[1] \in MissingFromHead
           /\ base.values[change[1]][change[2]] # "unobserved")

EdgeProvenanceSafety ==
  published
    /\ base.edgeStatus = "complete"
    /\ head.edgeStatus = "complete"
    => \A before \in {base.edges[index] : index \in 1..Len(base.edges)}:
         \A after \in {head.edges[index] : index \in 1..Len(head.edges)}:
           SameEdgeExceptProvenance(before, after)
             => before \in edgeChanges /\ after \in edgeChanges

EdgeMultiplicitySafety ==
  /\ (published =>
       /\ edgeChangeCounts = ExpectedEdgeChangeCounts
       /\ edgeChanges = ExpectedEdgeChanges)
  /\ (~published =>
       /\ edgeChangeCounts = NoEdgeMultiplicityChanges
       /\ edgeChanges = {})

EdgeMultiplicityConservationSafety ==
  (published /\ base.edgeStatus = "complete" /\
     head.edgeStatus = "complete")
  =>
    \A edge \in EdgeUniverse:
      EdgeMultiplicity(head, edge) =
        EdgeMultiplicity(base, edge)
        - edgeChangeCounts[<<edge[1], edge[2], edge[3], edge[4], "removed">>]
        + edgeChangeCounts[<<edge[1], edge[2], edge[3], edge[4], "added">>]

CrossSnapshotTargetEdgeWitness ==
  /\ Scenario = "edge-multiplicity"
  /\ published
  /\ <<"id-a", "id-external", "depends", "Model">> \in edgeChanges
  /\ edgeChangeCounts[<<"id-a", "id-external", "depends", "Model", "added">>] = 2
  /\ "id-a" \in head.ids
  /\ "id-external" \notin head.ids

DuplicateEdgeMultiplicityWitness ==
  /\ Scenario = "edge-multiplicity"
  /\ published
  /\ EdgeMultiplicity(base, <<"id-a", "id-b", "depends", "Model">>) = 1
  /\ EdgeMultiplicity(head, <<"id-a", "id-b", "depends", "Model">>) = 2
  /\ edgeChangeCounts[<<"id-a", "id-b", "depends", "Model", "added">>] = 1
  /\ edgeChangeCounts[<<"id-a", "id-b", "depends", "Model", "removed">>] = 0

RecoveredEdgeChangeCounts ==
  [change \in EdgeChangeDomain |->
    IF change = <<"id-a", "id-b", "depends", "Model", "removed">>
       \/ change = <<"id-a", "id-c", "depends", "Model", "added">>
    THEN 1 ELSE 0]

ReachedRecoveredComparison ==
  /\ Scenario = "failure"
  /\ attempt = 3
  /\ phase = "compared"
  /\ everRejected
  /\ everPublished
  /\ base.partition = head.partition
  /\ result = "comparable"
  /\ comparable
  /\ published
  /\ additions = {"id-c"}
  /\ uncertainAdditions = {}
  /\ knownRemovals = {"id-b"}
  /\ uncertainRemovals = {}
  /\ fieldsCompared = Fields
  /\ fieldChanges =
       {<<"id-a", FieldName, "changed">>,
        <<"id-a", FieldSize, "changed">>,
        <<"id-b", FieldName, "removed">>,
        <<"id-b", FieldSize, "removed">>}
  /\ edgeChanges = ExpectedEdgeChanges
  /\ edgeChangeCounts = ExpectedEdgeChangeCounts

NotReachedPartialScopeRemoval == ~PartialScopeRemovalWitness
NotReachedCrossSnapshotTargetEdge == ~CrossSnapshotTargetEdgeWitness
NotReachedDuplicateEdgeMultiplicity == ~DuplicateEdgeMultiplicityWitness
NotReachedRecoveredComparison == ~ReachedRecoveredComparison
NotReachedHappy == ~ReachedHappy
NotReachedFailure == ~ReachedFailure
NotReachedPartitionMismatchAfterPublication == ~ReachedPartitionMismatchAfterPublication
NotReachedFieldLimitProbe == ~InitialFieldLimitProbe
NotReachedIdentityFieldLimitProbe == ~ReachedIdentityFieldLimitProbe
NotReachedEdge == ~ReachedEdge
NotReachedEdgeSharedFieldCompleteness == ~ReachedEdgeSharedFieldCompleteness
NotReachedEdgeLimitProbe == ~ReachedEdgeLimitProbe
NotReachedScopeLimitProbe == ~ReachedScopeLimitProbe
NotReachedPartialSnapshotAddition == ~PartialSnapshotAdditionWitness
NotReachedEdgeProvenanceReplacement == ~ReachedEdgeProvenanceReplacement
NotReachedGlobalFieldCompleteness == ~GlobalFieldCompletenessWitness
NotReachedPartialSnapshotFieldRemoval == ~PartialSnapshotFieldRemovalWitness
NotReachedOutOfScopeRejection == ~ReachedOutOfScopeRejection
NotReachedObservationScopeLeakRejection == ~ReachedObservationScopeLeakRejection
NotReachedEdgeSourceScopeLeakRejection == ~ReachedEdgeSourceScopeLeakRejection
NotReachedObservationLimitRejection == ~ReachedObservationLimitRejection
NotReachedComparisonLimitRejection == ~ReachedComparisonLimitRejection
NotReachedEmptyScopeRejection == ~ReachedEmptyScopeRejection
NotReachedUnknownCompletenessRejection == ~ReachedUnknownCompletenessRejection
NotReachedSchemaMismatchRejection == ~ReachedSchemaMismatchRejection
NotReachedScopeMismatchRejection == ~ReachedScopeMismatchRejection
NotReachedIdentityFieldsMismatchRejection == ~ReachedIdentityFieldsMismatchRejection
NotReachedCatalogDigestMismatchRejection == ~ReachedCatalogDigestMismatchRejection
NotReachedBaseCatalogDigestMismatchRejection == ~ReachedBaseCatalogDigestMismatchRejection
NotReachedFieldKeyOverlap == ~ReachedFieldKeyOverlap

====
