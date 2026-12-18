---- MODULE AssessmentAih01History ----
EXTENDS FiniteSets, Naturals

Partitions == {"aws", "aws-us-gov"}
FieldIds == {"field-left", "field-right", "field-shared"}
Scopes == {"scope-us-east-1", "scope-us-gov-west-1"}
Pairs == {<<scope, field>> : scope \in Scopes, field \in FieldIds}
Statuses == {"complete", "partial", "unavailable"}
Outcomes == {"none", "complete", "partial", "unavailable"}
Results == {"none", "comparable", "not-comparable"}
Reasons == {"none", "partition", "identity-schema", "scope-selection",
            "catalog", "snapshot-completeness"}

Snapshot(i) ==
  [partition |-> IF i \in {0, 1} THEN "aws" ELSE "aws-us-gov",
   identitySchema |-> "resource-identity-v1",
   identityFields |-> {"resource-id"},
   scopes |-> IF i \in {0, 1}
              THEN {"scope-us-east-1"}
              ELSE {"scope-us-gov-west-1"},
   catalogDigest |-> "catalog-v1",
   runtimeCatalogDigest |-> "catalog-v1",
   completeness |-> "partial",
   scopeOutcome |-> "partial",
   completeFields |-> {"field-shared"},
   scopeFieldCoverage |->
     [scope \in Scopes |->
       [field \in FieldIds |->
         IF scope # (IF i \in {0, 1}
                    THEN "scope-us-east-1"
                    ELSE "scope-us-gov-west-1")
         THEN "unavailable"
         ELSE IF field # "field-shared"
         THEN "unavailable"
         ELSE "complete"]],
   scopeOutcomes |-> [scope \in Scopes |-> "partial"],
   values |-> [scope \in Scopes |->
      [field \in FieldIds |->
        IF field # "field-shared" THEN "not-observed"
        ELSE IF scope = "scope-us-east-1" /\ i = 0 THEN "east-before"
        ELSE IF scope = "scope-us-east-1" /\ i = 1 THEN "east-after"
        ELSE IF scope = "scope-us-gov-west-1" /\ i = 2 THEN "west-before"
        ELSE "west-after"]]]

PairComparable(i) ==
  /\ i \in 0..2
  /\ Snapshot(i).partition = Snapshot(i + 1).partition
  /\ Snapshot(i).identitySchema = Snapshot(i + 1).identitySchema
  /\ Snapshot(i).identityFields = Snapshot(i + 1).identityFields
  /\ Snapshot(i).scopes = Snapshot(i + 1).scopes
  /\ Snapshot(i).catalogDigest = Snapshot(i + 1).catalogDigest
  /\ Snapshot(i).catalogDigest = Snapshot(i).runtimeCatalogDigest
  /\ Snapshot(i + 1).catalogDigest = Snapshot(i + 1).runtimeCatalogDigest
  /\ Snapshot(i).completeness # "unavailable"
  /\ Snapshot(i + 1).completeness # "unavailable"
  /\ Snapshot(i).scopes # {}
  /\ Snapshot(i + 1).scopes # {}
  /\ Snapshot(i).scopeOutcome \in {"complete", "partial"}
  /\ Snapshot(i + 1).scopeOutcome \in {"complete", "partial"}
  /\ \A scope \in Snapshot(i).scopes: Snapshot(i).scopeOutcomes[scope] \in {"complete", "partial"}
  /\ \A scope \in Snapshot(i + 1).scopes: Snapshot(i + 1).scopeOutcomes[scope] \in {"complete", "partial"}

PairReason(i) ==
  IF Snapshot(i).partition # Snapshot(i + 1).partition THEN "partition"
  ELSE IF Snapshot(i).identitySchema # Snapshot(i + 1).identitySchema
    THEN "identity-schema"
  ELSE IF Snapshot(i).identityFields # Snapshot(i + 1).identityFields
    THEN "identity-schema"
  ELSE IF Snapshot(i).scopes # Snapshot(i + 1).scopes THEN "scope-selection"
  ELSE IF Snapshot(i).catalogDigest # Snapshot(i + 1).catalogDigest
    THEN "catalog"
  ELSE IF Snapshot(i).catalogDigest # Snapshot(i).runtimeCatalogDigest
    THEN "catalog"
  ELSE IF Snapshot(i + 1).catalogDigest # Snapshot(i + 1).runtimeCatalogDigest
    THEN "catalog"
  ELSE IF Snapshot(i).completeness = "unavailable"
       \/ Snapshot(i + 1).completeness = "unavailable"
    THEN "snapshot-completeness"
  ELSE "partition"

ScopeFieldComparable(i, scope, field) ==
  /\ scope \in Snapshot(i).scopes
  /\ scope \in Snapshot(i + 1).scopes
  /\ field \in Snapshot(i).completeFields
  /\ field \in Snapshot(i + 1).completeFields
  /\ Snapshot(i).scopeFieldCoverage[scope][field] = "complete"
  /\ Snapshot(i + 1).scopeFieldCoverage[scope][field] = "complete"

ComparablePairs(i) ==
  {<<scope, field>> \in Pairs : ScopeFieldComparable(i, scope, field)}

CommonCompleteFields(i) ==
  {field \in FieldIds : \E scope \in Scopes: <<scope, field>> \in ComparablePairs(i)}

ChangedPairs(i) ==
  {<<scope, field>> \in ComparablePairs(i) :
    Snapshot(i).values[scope][field] # Snapshot(i + 1).values[scope][field]}

VARIABLES attempt, result, reason, publication, everPublished, everRejected
vars == <<attempt, result, reason, publication, everPublished, everRejected>>

NoPublication ==
  [kind |-> "none",
   baseIndex |-> 0,
   comparedFields |-> {},
   comparedPairs |-> {},
   changedFields |-> {},
   scopeChanges |-> {}]

Init ==
  /\ attempt = 0
  /\ result = "none"
  /\ reason = "none"
  /\ publication = NoPublication
  /\ everPublished = FALSE
  /\ everRejected = FALSE

PublishComparablePair ==
  /\ attempt \in {0, 2}
  /\ PairComparable(attempt)
  /\ result' = "comparable"
  /\ reason' = "none"
  /\ publication' =
       [kind |-> "published",
        baseIndex |-> attempt,
        comparedFields |-> CommonCompleteFields(attempt),
        comparedPairs |-> ComparablePairs(attempt),
        changedFields |-> ChangedPairs(attempt),
        scopeChanges |-> ChangedPairs(attempt)]
  /\ attempt' = attempt + 1
  /\ everPublished' = TRUE
  /\ UNCHANGED everRejected

RejectIncompatiblePair ==
  /\ attempt = 1
  /\ ~PairComparable(attempt)
  /\ PairReason(attempt) = "partition"
  /\ result' = "not-comparable"
  /\ reason' = PairReason(attempt)
  /\ publication' = NoPublication
  /\ attempt' = attempt + 1
  /\ UNCHANGED everPublished
  /\ everRejected' = TRUE

TerminalStutter ==
  /\ attempt = 3
  /\ UNCHANGED vars

Next == PublishComparablePair \/ RejectIncompatiblePair \/ TerminalStutter
Spec == Init /\ [][Next]_vars /\ WF_vars(PublishComparablePair) /\ WF_vars(RejectIncompatiblePair)

TypeOK ==
  /\ attempt \in 0..3
  /\ result \in Results
  /\ reason \in Reasons
  /\ publication.kind \in {"none", "published"}
  /\ publication.baseIndex \in 0..2
  /\ publication.comparedFields \subseteq FieldIds
  /\ publication.comparedPairs \subseteq Pairs
  /\ publication.changedFields \subseteq publication.comparedPairs
  /\ publication.scopeChanges = publication.changedFields
  /\ everPublished \in BOOLEAN
  /\ everRejected \in BOOLEAN

NoUnverifiedPublication ==
  result = "not-comparable" => publication = NoPublication

NoStalePublication ==
  publication = NoPublication
  \/ /\ result = "comparable"
     /\ publication.baseIndex + 1 = attempt
     /\ publication.baseIndex \in 0..2
     /\ PairComparable(publication.baseIndex)
     /\ publication.comparedFields = CommonCompleteFields(publication.baseIndex)
     /\ publication.comparedPairs = ComparablePairs(publication.baseIndex)
     /\ publication.changedFields = ChangedPairs(publication.baseIndex)
     /\ publication.scopeChanges = ChangedPairs(publication.baseIndex)

NoPriorResultOnRejection ==
  result = "not-comparable" =>
    /\ everPublished
    /\ reason = "partition"
    /\ publication = NoPublication
    /\ attempt = 2

RejectedSnapshotNotReused ==
  result = "not-comparable" => attempt = 2

PublicationIsLatestAttempt ==
  publication.kind = "published" =>
    /\ publication.baseIndex + 1 = attempt
    /\ publication.baseIndex \in 0..2
    /\ publication.comparedPairs = ComparablePairs(publication.baseIndex)
    /\ publication.changedFields = ChangedPairs(publication.baseIndex)
    /\ publication.scopeChanges = publication.changedFields

RejectedAttemptClearsPublication ==
  result = "not-comparable" => publication = NoPublication

OnlyCommonCompleteFieldsPublished ==
  publication.kind = "published" =>
    /\ publication.comparedFields = CommonCompleteFields(publication.baseIndex)
    /\ publication.comparedPairs = ComparablePairs(publication.baseIndex)
    /\ publication.changedFields \subseteq publication.comparedPairs
    /\ publication.scopeChanges = ChangedPairs(publication.baseIndex)

ScopeFieldCoverageRequired ==
  publication.kind = "published" =>
    /\ publication.comparedFields = CommonCompleteFields(publication.baseIndex)
    /\ publication.comparedPairs = ComparablePairs(publication.baseIndex)
    /\ publication.changedFields = ChangedPairs(publication.baseIndex)
    /\ publication.scopeChanges = ChangedPairs(publication.baseIndex)

ScopeLocalFieldChangesOnly ==
  publication.kind = "published" =>
    publication.changedFields = ChangedPairs(publication.baseIndex)

ReachedAccepted ==
  /\ everPublished
  /\ attempt = 1
  /\ result = "comparable"
  /\ publication.kind = "published"
  /\ publication.baseIndex = 0
  /\ publication.comparedFields = {"field-shared"}
  /\ publication.comparedPairs = {<<"scope-us-east-1", "field-shared">>}
  /\ publication.changedFields = {<<"scope-us-east-1", "field-shared">>}
  /\ publication.scopeChanges = {<<"scope-us-east-1", "field-shared">>}

ReachedRejectedAfterPublication ==
  /\ everPublished
  /\ everRejected
  /\ attempt = 2
  /\ result = "not-comparable"
  /\ reason = "partition"
  /\ publication = NoPublication
  /\ Snapshot(1).partition # Snapshot(2).partition

ReachedRecovery ==
  /\ everPublished
  /\ everRejected
  /\ attempt = 3
  /\ result = "comparable"
  /\ publication.kind = "published"
  /\ publication.baseIndex = 2
  /\ publication.comparedFields = {"field-shared"}
  /\ publication.comparedPairs = {<<"scope-us-gov-west-1", "field-shared">>}
  /\ publication.changedFields = {<<"scope-us-gov-west-1", "field-shared">>}
  /\ publication.scopeChanges = {<<"scope-us-gov-west-1", "field-shared">>}

NotReachedAccepted == ~ReachedAccepted
NotReachedRejectedAfterPublication == ~ReachedRejectedAfterPublication
NotReachedRecovery == ~ReachedRecovery
NotReachedConsumerFailure == ~ReachedRejectedAfterPublication
EventuallyPartitionMismatchAfterPublication == <>ReachedRejectedAfterPublication
EventuallyAcceptedThenRejectedAndRecovered ==
  <>ReachedAccepted /\ <>ReachedRejectedAfterPublication /\ <>ReachedRecovery
====
